use crate::db::Db;
use crate::jwt;
use crate::model::{Account, AccountType, NewAccount, NewCredentials};
use crate::trae_auth;
use crate::webview2_probe;
use serde_json::Value;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const AUTHORIZE_URL: &str = "https://www.trae.cn/authorization";
const COOKIE_URI: &str = "https://www.trae.cn";
const COOKIE_NAME: &str = "X-Cloudide-Session";
const LOGIN_WINDOW_LABEL: &str = "login";
const SILENT_WINDOW_LABEL: &str = "login-silent";
const PLUGIN_VERSION: &str = "2.3.24254";
const IDE_VERSION: &str = "3.3.65";
const DEVICE_BRAND: &str = "ASUS TUF Gaming A15 FA507RM_FA507RM";
const CALLBACK_TIMEOUT: Duration = Duration::from_secs(300);
const SILENT_TIMEOUT: Duration = Duration::from_secs(25);

fn str_field(v: &Value, a: &str, b: &str) -> Option<String> {
    v.get(a)
        .or_else(|| v.get(b))
        .and_then(|x| match x {
            Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
}

async fn respond(stream: &mut tokio::net::TcpStream, status: u16, body: &str) {
    let reason = if status == 200 { "OK" } else if status == 204 { "No Content" } else { "Not Found" };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

/// 启动本地回调监听，返回端口与接收回调参数的通道。
async fn start_callback_server(
) -> Result<(u16, tokio::sync::oneshot::Receiver<Result<HashMap<String, String>, String>>), String> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("启动登录回调监听失败: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| e.to_string())?
        .port();
    let (tx, rx) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        let mut tx = Some(tx);
        loop {
            let Ok(Ok((mut stream, _))) =
                tokio::time::timeout(CALLBACK_TIMEOUT, listener.accept()).await
            else {
                break;
            };
            let mut buf = vec![0u8; 16384];
            let n = match stream.read(&mut buf).await {
                Ok(n) => n,
                Err(_) => continue,
            };
            let req = String::from_utf8_lossy(&buf[..n]);
            let first = req.lines().next().unwrap_or("");
            let mut parts = first.split_whitespace();
            let method = parts.next().unwrap_or("");
            let target = parts.next().unwrap_or("/");
            if method == "OPTIONS" {
                respond(&mut stream, 204, "").await;
                continue;
            }
            let (path, query) = target.split_once('?').unwrap_or((target, ""));
            if path != "/authorize" {
                respond(&mut stream, 404, "not found").await;
                continue;
            }
            let params: HashMap<String, String> =
                url::form_urlencoded::parse(query.as_bytes()).into_owned().collect();
            let body = "<!doctype html><meta charset=\"utf-8\"><title>Trae 登录</title><p>登录已完成，可以关闭此页面。</p>";
            respond(&mut stream, 200, body).await;
            if let Some(t) = tx.take() {
                let _ = t.send(Ok(params));
            }
            break;
        }
    });
    Ok((port, rx))
}

fn build_authorize_url(port: u16, device: &trae_auth::TraeDevice, trace_id: &str) -> Result<String, String> {
    let callback = format!("http://127.0.0.1:{port}/authorize");
    let mut url = url::Url::parse(AUTHORIZE_URL).map_err(|e| e.to_string())?;
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("login_version", "1")
            .append_pair("auth_from", "solo")
            .append_pair("login_channel", "native_ide")
            .append_pair("plugin_version", PLUGIN_VERSION)
            .append_pair("auth_type", "local")
            .append_pair("client_id", "ono9krqynydwx5")
            .append_pair("redirect", "0")
            .append_pair("login_trace_id", trace_id)
            .append_pair("auth_callback_url", &callback)
            .append_pair("machine_id", &device.machine_id)
            .append_pair("device_id", &device.device_id)
            .append_pair("x_device_id", &device.device_id)
            .append_pair("x_machine_id", &device.machine_id)
            .append_pair("x_device_brand", DEVICE_BRAND)
            .append_pair("x_device_type", "windows")
            .append_pair("x_os_version", "Windows 10 Pro")
            .append_pair("x_env", "")
            .append_pair("x_app_version", IDE_VERSION)
            .append_pair("x_app_type", "stable")
            .append_pair("hide_saas_login", "false");
    }
    Ok(url.to_string())
}

fn parse_callback_tokens(params: &HashMap<String, String>) -> (String, String, Option<i64>, Option<i64>) {
    let jwt = params
        .get("userJwt")
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .unwrap_or(Value::Null);
    let token = str_field(&jwt, "Token", "token").unwrap_or_default();
    let refresh = str_field(&jwt, "RefreshToken", "refreshToken")
        .or_else(|| params.get("refreshToken").cloned())
        .unwrap_or_default();
    let expires = trae_auth::when_secs(jwt.get("TokenExpireAt").or_else(|| jwt.get("tokenExpireAt")));
    let refresh_exp = trae_auth::when_secs(
        jwt.get("RefreshExpireAt")
            .or_else(|| jwt.get("refreshExpireAt")),
    )
    .or_else(|| {
        params
            .get("refreshExpireAt")
            .and_then(|s| s.trim().parse::<i64>().ok())
            .filter(|n| *n > 0)
            .map(|n| if n >= 100_000_000_000 { n / 1000 } else { n })
    });
    (token, refresh, expires, refresh_exp)
}

fn parse_callback_account(params: &HashMap<String, String>, token: &str) -> (String, Option<String>) {
    let info = params
        .get("userInfo")
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .unwrap_or(Value::Null);
    let uid = str_field(&info, "UserID", "userId")
        .or_else(|| params.get("userId").cloned())
        .or_else(|| jwt::parse_uid(token))
        .unwrap_or_default();
    let name = str_field(&info, "ScreenName", "screenName");
    (uid, name)
}

/// Trae 内嵌登录：打开授权页并等待本地回调，换取 JWT、refresh token 与设备信息。
/// `profile_id` 既作为该账号的 WebView 数据目录名，也作为新账号的 ID，
/// 保证登录态与账号一一对应，多账号之间不会互相顶掉。
pub async fn login_with_webview(app: &AppHandle, db: &Db, remark: String, profile_id: &str) -> Result<Account, String> {
    let started = Instant::now();
    log::info!("Trae 登录开始: remark={remark} profile={profile_id}");
    if let Some(w) = app.get_webview_window(LOGIN_WINDOW_LABEL) {
        let _ = w.close();
    }
    let device = trae_auth::generate_device();
    let (port, mut rx) = start_callback_server().await?;
    let trace = uuid::Uuid::new_v4().to_string();
    let auth_url = build_authorize_url(port, &device, &trace)?;
    let parsed_url: url::Url = auth_url
        .parse()
        .map_err(|e| format!("登录地址解析失败: {e}"))?;
    let window = tauri::WebviewWindowBuilder::new(
        app,
        LOGIN_WINDOW_LABEL,
        tauri::WebviewUrl::External(parsed_url),
    )
    .title("登录 Trae")
    .inner_size(480.0, 720.0)
    .data_directory(crate::paths::webview_dir_for_account(profile_id))
    .build()
    .map_err(|e| e.to_string())?;
    // 豆包 SSO 会通过 window.open 打开 accounts.doubao.com，必须在用户点击前接管新窗口请求
    if let Err(e) = webview2_probe::install_same_window_handler_in(app, LOGIN_WINDOW_LABEL) {
        log::warn!("注册登录窗口新窗口处理器失败，登录可能无法跳转豆包 SSO: {e}");
    }
    // 只清理 Trae 域名下的 Cookie，避免破坏 WorkBuddy 等其它账号的持久化登录态
    tokio::time::sleep(Duration::from_millis(1500)).await;
    match webview2_probe::delete_cookies_for_uri_in(app, LOGIN_WINDOW_LABEL, COOKIE_URI) {
        Ok(_) => log::info!("Trae 登录窗口已清理 trae.cn Cookie"),
        Err(e) => log::warn!("清理 Trae Cookie 失败: {e}"),
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    if let Ok(url_json) = serde_json::to_string(&auth_url) {
        if let Err(e) = window.eval(&format!("window.location.href = {url_json};")) {
            log::warn!("重新加载 Trae 授权页失败: {e}");
        }
    }

    let result = async {
        let deadline = Instant::now() + CALLBACK_TIMEOUT;
        let params = loop {
            if app.get_webview_window(LOGIN_WINDOW_LABEL).is_none() {
                return Err("登录已取消".to_string());
            }
            match rx.try_recv() {
                Ok(Ok(p)) => break p,
                Ok(Err(e)) => return Err(e),
                Err(tokio::sync::oneshot::error::TryRecvError::Empty) => {}
                Err(tokio::sync::oneshot::error::TryRecvError::Closed) => {
                    return Err("登录回调监听已结束".to_string())
                }
            }
            if Instant::now() > deadline {
                return Err("登录超时".to_string());
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        };
        if let Some(err) = params.get("error") {
            let desc = params
                .get("error_description")
                .cloned()
                .unwrap_or_else(|| err.clone());
            return Err(desc);
        }
        let (mut token, mut refresh, mut expires, mut refresh_exp) = parse_callback_tokens(&params);
        if token.is_empty() && !refresh.is_empty() {
            let tokens = trae_auth::exchange_cloudide(&refresh, refresh_exp)
                .await
                .map_err(|e| e.message())?;
            token = tokens.token;
            refresh = tokens.refresh;
            expires = tokens.expires_at;
            refresh_exp = tokens.refresh_expires_at;
        }
        if token.is_empty() {
            return Err("登录回调缺少令牌".into());
        }
        if refresh.is_empty() {
            return Err("登录回调缺少 refresh token".into());
        }
        let (uid, name) = parse_callback_account(&params, &token);
        if uid.is_empty() {
            return Err("无法从登录结果解析账号 ID".into());
        }
        // 授权页下发的 JWT 尚未绑定设备，这里按客户端方式绑定到新生成的设备
        match trae_auth::exchange_device_bound(
            Some(&token),
            &refresh,
            &device.device_id,
            &device.machine_id,
            &device.private_key_pem,
            refresh_exp,
        )
        .await
        {
            Ok(tokens) => {
                token = tokens.token;
                refresh = tokens.refresh;
                expires = tokens.expires_at.or(expires);
                refresh_exp = tokens.refresh_expires_at.or(refresh_exp);
                log::info!("Trae 登录令牌已绑定设备: uid={uid}");
            }
            Err(e) => {
                log::warn!("Trae 登录设备绑定失败，保留原令牌: uid={uid} err={}", e.message());
            }
        }
        let session = webview2_probe::read_cookie_in(app, LOGIN_WINDOW_LABEL, COOKIE_URI, COOKIE_NAME)
            .ok()
            .flatten()
            .unwrap_or_default();
        let draft = NewAccount {
            account_type: AccountType::Trae,
            uid: uid.clone(),
            remark: remark.clone(),
            nickname: name.filter(|s| !s.trim().is_empty()),
            enterprise_id: None,
            domain: None,
            device_id: device.device_id.clone(),
            machine_id: Some(device.machine_id.clone()),
            enabled: true,
            id: Some(profile_id.to_string()),
        };
        let cred = NewCredentials {
            access: token,
            session,
            refresh: Some(refresh),
            access_expires_at: expires,
            refresh_expires_at: refresh_exp,
            device_key: Some(device.private_key_pem.clone()),
        };
        let (account, created) = db
            .save_login(&draft, &cred)
            .map_err(|e| format!("保存凭据失败: {e}"))?;
        log::info!(
            "Trae 登录成功: remark={} uid={} account_id={} 新增={} 耗时={}ms",
            account.remark,
            account.uid,
            account.id,
            created,
            started.elapsed().as_millis()
        );
        Ok(account)
    }
    .await;
    let _ = window.close();
    if let Err(e) = &result {
        log::warn!("Trae 登录失败: remark={remark} 原因={e} 耗时={}ms", started.elapsed().as_millis());
    }
    result
}

/// 静默重登：Session Cookie 过期且 refresh token 续期失败后，用持久化的 WebView 登录态自动换取新凭据。
///
/// 打开一个不可见窗口访问 trae.cn（不清理 Cookie/localStorage），若豆包 SSO 会话仍有效，
/// 页面会自动签发新的 Cloud-IDE-Token 与 X-Cloudide-Session；轮询读取并校验 uid
/// 与目标账号一致后写回数据库。SSO 已失效时超时返回错误，由调用方标记 needs_login 提醒用户。
pub async fn relogin_trae_silent(app: &AppHandle, db: &Db, account: &Account) -> Result<(), String> {
    let _guard = crate::state::silent_lock().lock().await;
    if app.get_webview_window(LOGIN_WINDOW_LABEL).is_some()
        || app.get_webview_window("login-wb").is_some()
    {
        return Err("登录窗口已打开，跳过静默重登".into());
    }
    if let Some(w) = app.get_webview_window(SILENT_WINDOW_LABEL) {
        let _ = w.close();
    }
    log::info!("开始 Trae 静默重登: remark={} uid={}", account.remark, account.uid);
    let home_url: url::Url = COOKIE_URI.parse().map_err(|e| format!("登录地址解析失败: {e}"))?;
    // 只读取该账号自己的数据目录，避免读到别的账号的登录态
    let profile_dir = crate::paths::webview_dir_for_account(&account.id);
    if !profile_dir.exists() {
        // 升级前的账号只有共享登录态，直接提示重登，不必空等超时
        log::warn!("Trae 静默重登跳过: remark={} 原因=账号尚无独立登录态", account.remark);
        return Err("该账号还没有独立登录态，请点重新登录".into());
    }
    let window = tauri::WebviewWindowBuilder::new(
        app,
        SILENT_WINDOW_LABEL,
        tauri::WebviewUrl::External(home_url),
    )
    .title("正在恢复登录")
    .visible(false)
    .inner_size(480.0, 720.0)
    .data_directory(crate::paths::webview_dir_for_account(&account.id))
    .build()
    .map_err(|e| e.to_string())?;
    if let Err(e) = webview2_probe::install_same_window_handler_in(app, SILENT_WINDOW_LABEL) {
        log::warn!("静默重登窗口注册新窗口处理器失败: {e}");
    }

    let deadline = Instant::now() + SILENT_TIMEOUT;
    let outcome = loop {
        // 用户手动打开登录窗口时让路，避免两个窗口争用同一份 Cookie
        if app.get_webview_window(LOGIN_WINDOW_LABEL).is_some()
            || app.get_webview_window("login-wb").is_some()
        {
            break Err("用户已打开登录窗口，中止静默重登".to_string());
        }
        if app.get_webview_window(SILENT_WINDOW_LABEL).is_none() {
            break Err("静默重登窗口已被关闭".to_string());
        }
        let token = webview2_probe::execute_script_in(app, SILENT_WINDOW_LABEL, "localStorage.getItem('Cloud-IDE-Token')")
            .ok()
            .and_then(|raw| serde_json::from_str::<Option<String>>(&raw).ok().flatten());
        let session = webview2_probe::read_cookie_in(app, SILENT_WINDOW_LABEL, COOKIE_URI, COOKIE_NAME)
            .ok()
            .flatten();
        if let (Some(token), Some(session)) = (token, session) {
            if token.len() >= 40 && !session.is_empty() {
                match jwt::parse_uid(&token) {
                    Some(uid) if uid == account.uid => {
                        db.update_trae_tokens(
                            &account.id,
                            &token,
                            None,
                            Some(&session),
                            jwt::expires_at(&token),
                            None,
                            false,
                        )?;
                        db.update_status(&account.id, "ready", None, None)?;
                        log::info!("Trae 静默重登成功: remark={} uid={}", account.remark, account.uid);
                        break Ok(());
                    }
                    Some(uid) => {
                        // 持久化登录态属于其他账号，继续等待也不会改变，直接失败
                        break Err(format!("当前登录态属于其他账号({uid})，无法自动恢复"));
                    }
                    None => {}
                }
            }
        }
        if Instant::now() > deadline {
            break Err("静默重登超时，豆包登录态已失效".to_string());
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    };
    let _ = window.close();
    match &outcome {
        Ok(()) => log::info!("Trae 静默重登结束: remark={} 结果=成功", account.remark),
        Err(e) => log::warn!("Trae 静默重登结束: remark={} 结果=失败({})", account.remark, e),
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_callback_tokens_and_account() {
        let jwt_json = serde_json::json!({
            "Token": "jwt-1",
            "RefreshToken": "refresh-1",
            "TokenExpireAt": 1_800_000_000i64,
            "RefreshExpireAt": 1_900_000_000i64
        })
        .to_string();
        let info_json = serde_json::json!({
            "UserID": "1234567890123456",
            "ScreenName": "小主"
        })
        .to_string();
        let mut params = HashMap::new();
        params.insert("userJwt".into(), jwt_json);
        params.insert("userInfo".into(), info_json);
        let (token, refresh, exp, rexp) = parse_callback_tokens(&params);
        assert_eq!(token, "jwt-1");
        assert_eq!(refresh, "refresh-1");
        assert_eq!(exp, Some(1_800_000_000));
        assert_eq!(rexp, Some(1_900_000_000));
        let (uid, name) = parse_callback_account(&params, &token);
        assert_eq!(uid, "1234567890123456");
        assert_eq!(name.as_deref(), Some("小主"));
    }
}
