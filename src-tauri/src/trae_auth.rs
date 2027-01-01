use crate::model::Account;
use crate::state::AppState;
use base64::Engine;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::pkcs8::{DecodePrivateKey, EncodePrivateKey, EncodePublicKey, LineEnding};
use rand::{Rng, RngCore};
use serde_json::{json, Value};
use std::time::Duration;

const AUTH_BASE: &str = "https://api.trae.cn";
const DEVICE_EXCHANGE_PATH: &str = "/trae/api/v3/oauth/ExchangeToken";
const CLOUDIDE_EXCHANGE_PATH: &str = "/cloudide/api/v3/trae/oauth/ExchangeToken";
const CLIENT_ID: &str = "ono9krqynydwx5";
const DEVICE_CLIENTS: [(&str, &str, &str); 2] = [
    ("en1oxy7wnw8j9n", "SOLO_PC", "0.1.64"),
    ("ono9krqynydwx5", "IDE_PC", "3.3.99"),
];
const DEVICE_BRAND: &str = "ASUS TUF Gaming A15 FA507RM_FA507RM";
const HTTP_TIMEOUT_SECS: u64 = 20;

#[derive(Debug, Clone)]
pub enum TraeAuthError {
    ReLogin(String),
    Retry(String),
}

impl TraeAuthError {
    pub fn message(&self) -> String {
        match self {
            TraeAuthError::ReLogin(m) | TraeAuthError::Retry(m) => m.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TraeDevice {
    pub device_id: String,
    pub machine_id: String,
    pub private_key_pem: String,
    pub public_key_pem: String,
}

#[derive(Debug, Clone)]
pub struct TraeTokens {
    pub token: String,
    pub refresh: String,
    pub expires_at: Option<i64>,
    pub refresh_expires_at: Option<i64>,
}

fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    rand::thread_rng().fill_bytes(&mut buf);
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

/// 生成 Trae CN 设备信息：15 位设备号、64-hex 机器标识与 ECDSA P-256 密钥对。
pub fn generate_device() -> TraeDevice {
    let mut rng = rand::thread_rng();
    let device_id = rng
        .gen_range(100_000_000_000_000u64..1_000_000_000_000_000u64)
        .to_string();
    let mut mid = [0u8; 32];
    rng.fill_bytes(&mut mid);
    let machine_id = mid.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let secret = p256::SecretKey::random(&mut rand::rngs::OsRng);
    let private_key_pem = secret
        .to_pkcs8_pem(LineEnding::LF)
        .expect("pkcs8 pem")
        .as_str()
        .to_string();
    let public_key_pem = secret
        .public_key()
        .to_public_key_pem(LineEnding::LF)
        .expect("spki pem");
    TraeDevice {
        device_id,
        machine_id,
        private_key_pem,
        public_key_pem,
    }
}

fn public_key_from_private(private_key_pem: &str) -> Result<String, String> {
    let secret = p256::SecretKey::from_pkcs8_pem(private_key_pem).map_err(|e| e.to_string())?;
    secret
        .public_key()
        .to_public_key_pem(LineEnding::LF)
        .map_err(|e| e.to_string())
}

/// 生成 DeviceProof 签名：`POST\n{path}\n{clientId}\n{refresh}\n{timestamp}\n{nonce}` 的 ECDSA-SHA256 DER Base64。
pub fn sign_proof(
    path: &str,
    client_id: &str,
    refresh: &str,
    private_key_pem: &str,
    timestamp: i64,
    nonce: &str,
) -> Result<String, String> {
    let secret = p256::SecretKey::from_pkcs8_pem(private_key_pem).map_err(|e| e.to_string())?;
    let signing_key = SigningKey::from(&secret);
    let text = format!("POST\n{path}\n{client_id}\n{refresh}\n{timestamp}\n{nonce}");
    let sig: Signature = signing_key.sign(text.as_bytes());
    let der = sig.to_der();
    Ok(base64::engine::general_purpose::STANDARD.encode(der.as_bytes()))
}

fn opt_str(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

fn value_i64(v: Option<&Value>) -> Option<i64> {
    match v {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Some(Value::String(s)) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

pub(crate) fn when_secs(v: Option<&Value>) -> Option<i64> {
    match v {
        Some(Value::Number(n)) => {
            let n = n.as_f64()?;
            if n <= 0.0 {
                None
            } else if n < 1e11 {
                Some(n as i64)
            } else {
                Some((n / 1000.0) as i64)
            }
        }
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                return None;
            }
            if let Ok(n) = t.parse::<f64>() {
                return when_secs(Some(&Value::from(n)));
            }
            chrono::DateTime::parse_from_rfc3339(t)
                .ok()
                .map(|d| d.timestamp())
        }
        _ => None,
    }
}

fn text_field(v: &Value, a: &str, b: &str) -> Option<String> {
    opt_str(v.get(a).or_else(|| v.get(b)))
}

fn parse_exchange_response(
    status: u16,
    text: &str,
    old_refresh: &str,
    old_refresh_exp: Option<i64>,
    now: i64,
) -> Result<TraeTokens, (u16, Option<i64>, String)> {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    let r = v
        .get("Result")
        .or_else(|| v.get("result"))
        .unwrap_or(&v);
    let token = text_field(r, "Token", "token").unwrap_or_default();
    if status < 400 && !token.is_empty() {
        let refresh = text_field(r, "RefreshToken", "refreshToken")
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| old_refresh.to_string());
        let expires_at = when_secs(r.get("TokenExpireAt").or_else(|| r.get("tokenExpireAt")))
            .or_else(|| crate::jwt::expires_at(&token));
        let named_refresh_exp =
            when_secs(r.get("RefreshExpireAt").or_else(|| r.get("refreshExpireAt")))
                .filter(|t| *t > now);
        let refresh_expires_at = named_refresh_exp.or_else(|| {
            if refresh == old_refresh {
                old_refresh_exp
            } else {
                None
            }
        });
        return Ok(TraeTokens {
            token,
            refresh,
            expires_at,
            refresh_expires_at,
        });
    }
    let code = value_i64(v.get("code")).or_else(|| value_i64(r.get("code")));
    let msg = text_field(&v, "message", "msg")
        .or_else(|| text_field(r, "message", "msg"))
        .or_else(|| {
            let t = text.trim();
            (!t.is_empty()).then(|| t.chars().take(200).collect::<String>())
        })
        .unwrap_or_else(|| format!("HTTP {status}"));
    Err((status, code, msg))
}

fn classify_cloudide_error(status: u16, code: Option<i64>, msg: &str) -> TraeAuthError {
    let lower = msg.to_ascii_lowercase();
    let expired = matches!(status, 400 | 401 | 403)
        || code == Some(10101)
        || ["refresh", "expired", "invalid", "not matched", "revoked", "unauthori"]
            .iter()
            .any(|k| lower.contains(k));
    if expired {
        TraeAuthError::ReLogin(format!("Trae 登录已失效({msg})，请重新登录"))
    } else {
        TraeAuthError::Retry(format!("Trae 续期失败({status}): {msg}"))
    }
}

/// 回退方式：`/cloudide/api/v3/trae/oauth/ExchangeToken`，可能轮换 refresh token。
pub async fn exchange_cloudide(
    refresh: &str,
    old_refresh_exp: Option<i64>,
) -> Result<TraeTokens, TraeAuthError> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(HTTP_TIMEOUT_SECS))
        .build()
        .map_err(|e| TraeAuthError::Retry(crate::logging::reqwest_error(&e)))?;
    let resp = client
        .post(format!("{AUTH_BASE}{CLOUDIDE_EXCHANGE_PATH}"))
        .json(&json!({
            "ClientID": CLIENT_ID,
            "RefreshToken": refresh,
            "ClientSecret": "-",
            "UserID": ""
        }))
        .send()
        .await
        .map_err(|e| TraeAuthError::Retry(format!("Trae 续期请求失败: {}", crate::logging::reqwest_error(&e))))?;
    let status = resp.status().as_u16();
    let text = resp
        .text()
        .await
        .map_err(|e| TraeAuthError::Retry(crate::logging::reqwest_error(&e)))?;
    let now = chrono::Utc::now().timestamp();
    parse_exchange_response(status, &text, refresh, old_refresh_exp, now)
        .map_err(|(status, code, msg)| classify_cloudide_error(status, code, &msg))
}

/// 设备绑定续期：`/trae/api/v3/oauth/ExchangeToken`，依次尝试 SOLO 与 IDE 客户端。
pub async fn exchange_device_bound(
    token: Option<&str>,
    refresh: &str,
    device_id: &str,
    machine_id: &str,
    private_key_pem: &str,
    old_refresh_exp: Option<i64>,
) -> Result<TraeTokens, TraeAuthError> {
    let public_key_pem =
        public_key_from_private(private_key_pem).map_err(TraeAuthError::Retry)?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(HTTP_TIMEOUT_SECS))
        .build()
        .map_err(|e| TraeAuthError::Retry(crate::logging::reqwest_error(&e)))?;
    let now = chrono::Utc::now().timestamp();
    let mut last_err = TraeAuthError::Retry("Trae 设备绑定续期失败".into());
    for (client_id, platform, version) in DEVICE_CLIENTS {
        let nonce = random_hex(16);
        let signature = sign_proof(
            DEVICE_EXCHANGE_PATH,
            client_id,
            refresh,
            private_key_pem,
            now,
            &nonce,
        )
        .map_err(TraeAuthError::Retry)?;
        let body = json!({
            "ClientID": client_id,
            "ClientSecret": "",
            "RefreshToken": refresh,
            "DeviceInfo": {
                "DeviceID": device_id,
                "MachineID": machine_id,
                "PlatformCode": platform,
                "DeviceType": "PC",
                "DeviceName": "",
                "DeviceModel": "",
                "ClientVersion": version,
                "DevicePublicKey": public_key_pem,
                "DeviceBrand": DEVICE_BRAND,
                "DeviceCPU": "AMD",
                "OSInfo": "Windows",
                "OSVersion": "10.0.22631"
            },
            "DeviceProof": {
                "Signature": signature,
                "Timestamp": now,
                "Nonce": nonce
            },
            "IDEVersion": version
        });
        let mut req = client.post(format!("{AUTH_BASE}{DEVICE_EXCHANGE_PATH}")).json(&body);
        if let Some(t) = token.filter(|t| !t.trim().is_empty()) {
            req = req.header("Authorization", format!("Cloud-IDE-JWT {t}"));
        }
        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                last_err = TraeAuthError::Retry(format!(
                    "Trae 设备绑定请求失败: {}",
                    crate::logging::reqwest_error(&e)
                ));
                continue;
            }
        };
        let status = resp.status().as_u16();
        let text = match resp.text().await {
            Ok(t) => t,
            Err(e) => {
                last_err = TraeAuthError::Retry(crate::logging::reqwest_error(&e));
                continue;
            }
        };
        match parse_exchange_response(status, &text, refresh, old_refresh_exp, now) {
            Ok(tokens) => return Ok(tokens),
            Err((status, code, msg)) => {
                last_err = classify_cloudide_error(status, code, &msg);
                log::warn!(
                    "Trae 设备绑定续期尝试失败: client={client_id} http={status} msg={msg}"
                );
            }
        }
    }
    Err(last_err)
}

fn persist_tokens(
    state: &AppState,
    account: &Account,
    tokens: &TraeTokens,
    session: Option<&str>,
) -> Result<(), TraeAuthError> {
    state
        .db
        .update_trae_tokens(
            &account.id,
            &tokens.token,
            Some(&tokens.refresh),
            session,
            tokens.expires_at,
            tokens.refresh_expires_at,
            false,
        )
        .map_err(|e| TraeAuthError::Retry(format!("保存凭据失败: {e}")))
}

/// Trae 续期：优先设备绑定 refresh token，回退 cloudide，再回退 session 与 WebView 静默重登。
pub async fn refresh_if_needed(
    state: &AppState,
    account: &Account,
    force: bool,
) -> Result<String, TraeAuthError> {
    let lock = crate::state::account_lock(&account.id);
    let _guard = lock.lock().await;
    let now = chrono::Utc::now().timestamp();
    let cred = state
        .db
        .get_credentials(&account.id)
        .map_err(TraeAuthError::Retry)?
        .ok_or_else(|| TraeAuthError::ReLogin("缺少凭据，请重新登录".into()))?;
    if !force && !crate::jwt::needs_refresh(&cred.access, now) {
        log::info!("Trae 凭据未过期，跳过续期: remark={} id={}", account.remark, account.id);
        return Ok(cred.access);
    }
    let mut last_err: Option<String> = None;
    let refresh = cred
        .refresh
        .clone()
        .filter(|s| !s.trim().is_empty());
    if let Some(refresh) = refresh.as_deref() {
        match (cred.machine_id.as_deref(), cred.device_key.as_deref()) {
            (Some(machine_id), Some(device_key)) => {
                match exchange_device_bound(
                    Some(&cred.access),
                    refresh,
                    &account.device_id,
                    machine_id,
                    device_key,
                    cred.refresh_expires_at,
                )
                .await
                {
                    Ok(tokens) => {
                        persist_tokens(state, account, &tokens, None)?;
                        log::info!(
                            "Trae 设备绑定续期成功: remark={} id={} 轮换刷新令牌={}",
                            account.remark,
                            account.id,
                            tokens.refresh != refresh
                        );
                        return Ok(tokens.token);
                    }
                    Err(e) => {
                        log::warn!(
                            "Trae 设备绑定续期失败，回退 cloudide: remark={} id={} err={}",
                            account.remark,
                            account.id,
                            e.message()
                        );
                    }
                }
            }
            (machine_id, device_key) => {
                log::warn!(
                    "Trae 设备绑定续期跳过: remark={} id={} 原因=缺少设备信息 machine_id={} device_key={}",
                    account.remark,
                    account.id,
                    machine_id.is_some(),
                    device_key.is_some()
                );
            }
        }
        match exchange_cloudide(refresh, cred.refresh_expires_at).await {
            Ok(tokens) => {
                persist_tokens(state, account, &tokens, None)?;
                log::info!(
                    "Trae cloudide 续期成功: remark={} id={} 轮换刷新令牌={}",
                    account.remark,
                    account.id,
                    tokens.refresh != refresh
                );
                return Ok(tokens.token);
            }
            Err(e) => {
                log::warn!(
                    "Trae cloudide 续期失败: remark={} id={} err={}",
                    account.remark,
                    account.id,
                    e.message()
                );
                last_err = Some(e.message());
            }
        }
    } else {
        log::warn!(
            "Trae refresh 续期跳过: remark={} id={} 原因=未保存 refresh token，只能依赖 session 或静默重登",
            account.remark,
            account.id
        );
    }
    if !cred.session.trim().is_empty() {
        match state.api.get_user_token(&cred.session).await {
            Ok(new_jwt) => {
                state
                    .db
                    .update_trae_tokens(
                        &account.id,
                        &new_jwt,
                        None,
                        None,
                        crate::jwt::expires_at(&new_jwt),
                        None,
                        false,
                    )
                    .map_err(TraeAuthError::Retry)?;
                log::info!("Trae session 换 Token 成功: remark={} id={}", account.remark, account.id);
                return Ok(new_jwt);
            }
            Err(e) => {
                log::warn!(
                    "Trae session 换 Token 失败: remark={} id={} err={}",
                    account.remark,
                    account.id,
                    e.message
                );
                last_err = Some(e.message);
            }
        }
    }
    match crate::login::relogin_trae_silent(&state.app, &state.db, account).await {
        Ok(()) => {
            let cred = state
                .db
                .get_credentials(&account.id)
                .map_err(TraeAuthError::Retry)?
                .ok_or_else(|| TraeAuthError::ReLogin("静默重登后未读取到凭据".into()))?;
            if cred.access.trim().is_empty() {
                return Err(TraeAuthError::ReLogin("静默重登后未读取到凭据".into()));
            }
            log::info!(
                "Trae 静默重登成功，继续操作: remark={} id={}",
                account.remark,
                account.id
            );
            Ok(cred.access)
        }
        Err(err) => {
            let detail = last_err.map(|m| format!("{err}; {m}")).unwrap_or(err);
            log::warn!(
                "Trae 静默重登失败: remark={} id={} err={}",
                account.remark,
                account.id,
                detail
            );
            Err(TraeAuthError::ReLogin(detail))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::signature::Verifier;
    use p256::ecdsa::VerifyingKey;

    #[test]
    fn generates_expected_device_shape() {
        let d = generate_device();
        assert_eq!(d.device_id.len(), 15);
        assert!(d.device_id.chars().all(|c| c.is_ascii_digit()));
        assert_eq!(d.machine_id.len(), 64);
        assert!(d.machine_id.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(d.private_key_pem.contains("BEGIN PRIVATE KEY"));
        assert!(d.public_key_pem.contains("BEGIN PUBLIC KEY"));
    }

    #[test]
    fn proof_signature_verifies() {
        let d = generate_device();
        let at = 1_800_000_000;
        let nonce = "abc123";
        let b64 = sign_proof(DEVICE_EXCHANGE_PATH, CLIENT_ID, "refresh-x", &d.private_key_pem, at, nonce)
            .unwrap();
        let der = base64::engine::general_purpose::STANDARD.decode(b64).unwrap();
        let sig = Signature::from_der(&der).unwrap();
        let secret = p256::SecretKey::from_pkcs8_pem(&d.private_key_pem).unwrap();
        let signing = SigningKey::from(&secret);
        let verifying: &VerifyingKey = signing.verifying_key();
        let text = format!("POST\n{DEVICE_EXCHANGE_PATH}\n{CLIENT_ID}\nrefresh-x\n{at}\n{nonce}");
        verifying.verify(text.as_bytes(), &sig).unwrap();
    }

    #[test]
    fn parses_exchange_response_and_preserves_refresh_expiry() {
        let ok = serde_json::json!({
            "Result": {"Token": "jwt-new", "RefreshToken": "refresh-x", "TokenExpireAt": 1_800_000_000}
        })
        .to_string();
        let t = parse_exchange_response(200, &ok, "refresh-x", Some(1_900_000_000), 1_700_000_000).unwrap();
        assert_eq!(t.token, "jwt-new");
        assert_eq!(t.refresh, "refresh-x");
        assert_eq!(t.expires_at, Some(1_800_000_000));
        assert_eq!(t.refresh_expires_at, Some(1_900_000_000));

        let bad = serde_json::json!({"code": 10101, "message": "refresh token invalid"}).to_string();
        let (status, code, msg) = parse_exchange_response(400, &bad, "r", None, 1_700_000_000).unwrap_err();
        let err = classify_cloudide_error(status, code, &msg);
        assert!(matches!(err, TraeAuthError::ReLogin(_)));
    }
}
