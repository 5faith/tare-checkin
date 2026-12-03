#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorAction {
    RetryOnce,
    ReLogin,
    Cooldown(i64),
    DeviceMismatch,
    AlreadySigned,
    Fatal,
}

pub fn map(code: Option<i64>, http_status: u16, _message: &str) -> ErrorAction {
    match (code, http_status) {
        (Some(1005), _) => ErrorAction::Cooldown(12 * 3600),
        (Some(4017), _) => ErrorAction::Cooldown(3600),
        // 9074 = ErrWorkRiskControlBanned：服务端风控拦截，官方文案包装成“参与用户太多”，短冷却后再试
        (Some(9074), _) => ErrorAction::Cooldown(600),
        (Some(20403), _) | (Some(20405), _) => ErrorAction::DeviceMismatch,
        (Some(9095), _) => ErrorAction::AlreadySigned,
        (Some(20101), _) => ErrorAction::ReLogin,
        (Some(_), _) => ErrorAction::Fatal,
        (None, 401) => ErrorAction::ReLogin,
        (None, 429) => ErrorAction::Cooldown(3600),
        (None, s) if s >= 500 => ErrorAction::RetryOnce,
        (None, _) => ErrorAction::Fatal,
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
}
