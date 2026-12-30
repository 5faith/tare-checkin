use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::Value;

fn payload(jwt: &str) -> Option<Value> {
    let part = jwt.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD.decode(part).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn parse_uid(jwt: &str) -> Option<String> {
    let value = payload(jwt)?;
    value.get("data")?.get("id")?.as_str().map(str::to_string)
}

/// 令牌签发时间（`iat`），用于判断长寿命令牌是否已签发超过 1 天。
pub fn issued_at(jwt: &str) -> Option<i64> {
    payload(jwt)?.get("iat")?.as_i64()
}

pub fn expires_at(jwt: &str) -> Option<i64> {
    let value = payload(jwt)?;
    value
        .get("exp")
        .or_else(|| value.get("data")?.get("exp"))
        .and_then(Value::as_i64)
}

/// JWT 在 2 小时内过期（或无法解析过期时间）时返回 true。
pub fn needs_refresh(jwt: &str, now: i64) -> bool {
    expires_at(jwt).map(|exp| exp - now < 7200).unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};

    fn make_jwt(payload: serde_json::Value) -> String {
        let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"none"}"#);
        let body = URL_SAFE_NO_PAD.encode(payload.to_string());
        format!("{header}.{body}.sig")
    }

    #[test]
    fn parses_uid_and_expiry() {
        let jwt = make_jwt(serde_json::json!({
            "exp": 1_800_000_000,
            "data": { "id": "1234567890123456" }
        }));
        assert_eq!(parse_uid(&jwt).as_deref(), Some("1234567890123456"));
        assert_eq!(expires_at(&jwt), Some(1_800_000_000));
        assert!(needs_refresh(&jwt, 1_800_000_000 - 3600));
        assert!(!needs_refresh(&jwt, 1_800_000_000 - 10_000));
    }

    #[test]
    fn rejects_bad_jwt() {
        assert_eq!(parse_uid("not-a-jwt"), None);
    }
}
