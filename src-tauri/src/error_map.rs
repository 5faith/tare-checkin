#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorAction {
    RetryOnce,
    ReLogin,
    Cooldown(i64),
    DeviceMismatch,
    AlreadySigned,
    Fatal,
}

/// 按业务码与 HTTP 状态归类异常。`http_status` 传 0 表示没有拿到任何 HTTP 响应，
/// 即传输层失败（DNS、连接、TLS、超时），这类错误可以安全重试。
pub fn map(code: Option<i64>, http_status: u16, _message: &str) -> ErrorAction {
    match (code, http_status) {
        (Some(1005), _) => ErrorAction::Cooldown(12 * 3600),
        (Some(4017), _) => ErrorAction::Cooldown(3600),
        // 9074 = ErrWorkRiskControlBanned：服务端风控拦截，官方文案包装成“参与用户太多”，短冷却后再试
        (Some(9074), _) => ErrorAction::Cooldown(600),
        (Some(20403), _) | (Some(20405), _) => ErrorAction::DeviceMismatch,
        (Some(9095), _) => ErrorAction::AlreadySigned,
        (Some(20101), _) => ErrorAction::ReLogin,
        // 未识别的业务码遇到 401 时以 HTTP 状态为准，避免把登录失效吞成普通失败
        (Some(_), 401) => ErrorAction::ReLogin,
        (Some(_), _) => ErrorAction::Fatal,
        (None, 0) => ErrorAction::RetryOnce,
        (None, 401) => ErrorAction::ReLogin,
        (None, 429) => ErrorAction::Cooldown(3600),
        (None, s) if s >= 500 => ErrorAction::RetryOnce,
        (None, _) => ErrorAction::Fatal,
    }
}

/// 文案里是否含中文。服务端业务提示基本是中文，reqwest、JSON 解析这类底层错误是英文。
fn has_chinese(text: &str) -> bool {
    text.chars()
        .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

/// 组装面向用户的提示：中文文案原样保留，英文（传输层、解析层）换成中文结论，
/// 详细原因已由日志记录，不再抛给用户。
pub fn friendly(message: &str, fallback: &str) -> String {
    if has_chinese(message) {
        message.to_string()
    } else {
        fallback.to_string()
    }
}

/// 冷却时长的用户文案：不足 1 小时按分钟，否则按小时。
/// 服务端原文（如「当前参与用户太多」）会让用户误以为是平台繁忙，这里统一换成本产品的话术。
pub fn cooldown_message(secs: i64) -> String {
    if secs >= 3600 {
        let hours = (secs as f64 / 3600.0).ceil() as i64;
        format!("触发平台风控，{hours} 小时后再试")
    } else {
        let minutes = (secs / 60).max(1);
        format!("触发平台风控，{minutes} 分钟后再试")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_errors() {
        assert_eq!(map(Some(1005), 200, ""), ErrorAction::Cooldown(12 * 3600));
        assert_eq!(map(Some(4017), 200, ""), ErrorAction::Cooldown(3600));
        assert_eq!(map(Some(9074), 200, ""), ErrorAction::Cooldown(600));
        assert_eq!(map(Some(9095), 200, ""), ErrorAction::AlreadySigned);
        assert_eq!(map(Some(20403), 200, ""), ErrorAction::DeviceMismatch);
        assert_eq!(map(Some(20101), 200, ""), ErrorAction::ReLogin);
        assert_eq!(map(None, 401, ""), ErrorAction::ReLogin);
        assert_eq!(map(None, 429, ""), ErrorAction::Cooldown(3600));
        assert_eq!(map(None, 500, ""), ErrorAction::RetryOnce);
        assert_eq!(map(Some(9999), 200, "unknown"), ErrorAction::Fatal);
    }

    #[test]
    fn transport_error_is_retryable() {
        // 没有 HTTP 响应（DNS/连接/TLS/超时）属于可重试错误
        assert_eq!(map(None, 0, "dns error"), ErrorAction::RetryOnce);
    }

    #[test]
    fn unknown_code_with_401_is_relogin() {
        // 业务码不认识时不能盖掉 401 的登录失效语义
        assert_eq!(map(Some(9999), 401, ""), ErrorAction::ReLogin);
        assert_eq!(map(Some(0), 401, ""), ErrorAction::ReLogin);
    }

    #[test]
    fn keeps_chinese_message_and_replaces_english() {
        // 服务端中文提示原样保留
        assert_eq!(friendly("当前参与用户太多", "略过"), "当前参与用户太多");
        // 传输层英文换成中文结论
        let raw = "error sending request for url (https://api.trae.cn/…)";
        assert_eq!(friendly(raw, "网络不可达"), "网络不可达");
        assert_eq!(friendly("", "网络不可达"), "网络不可达");
    }

    #[test]
    fn cooldown_message_uses_hours_or_minutes() {
        // 不足 1 小时按分钟，避免「0 小时」这种读不下去的文案
        assert_eq!(cooldown_message(600), "触发平台风控，10 分钟后再试");
        assert_eq!(cooldown_message(30), "触发平台风控，1 分钟后再试");
        assert_eq!(cooldown_message(3600), "触发平台风控，1 小时后再试");
        assert_eq!(cooldown_message(12 * 3600), "触发平台风控，12 小时后再试");
    }
}
