use std::path::{Path, PathBuf};

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn data_dir() -> PathBuf { exe_dir().join("data") }
pub fn log_dir() -> PathBuf { exe_dir().join("logs") }

pub fn webview_dir_for(exe: &Path) -> PathBuf {
    exe.join("data").join("webview")
}

pub fn webview_dir() -> PathBuf { webview_dir_for(&exe_dir()) }

/// 账号级 WebView 数据目录的父目录。
/// 每个账号单独一份数据目录，各自的 SSO 登录态才能同时存活，静默重登不会互相顶掉。
pub fn webview_accounts_dir_for(exe: &Path) -> PathBuf {
    exe.join("data").join("webview-accounts")
}

pub fn webview_accounts_dir() -> PathBuf { webview_accounts_dir_for(&exe_dir()) }

pub fn webview_dir_for_account(account_id: &str) -> PathBuf {
    webview_accounts_dir().join(account_id)
}

pub fn db_path() -> PathBuf { data_dir().join("checkin.db") }

pub fn ensure_dirs() -> std::io::Result<()> {
    std::fs::create_dir_all(data_dir())?;
    std::fs::create_dir_all(log_dir())?;
    std::fs::create_dir_all(webview_dir())?;
    std::fs::create_dir_all(webview_accounts_dir())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webview_dir_lives_under_exe_data() {
        let dir = webview_dir_for(std::path::Path::new("C:/apps/trae"));
        assert_eq!(dir, std::path::PathBuf::from("C:/apps/trae/data/webview"));
    }

    #[test]
    fn account_webview_dir_is_separate_from_shared_one() {
        let exe = std::path::Path::new("C:/apps/trae");
        assert_eq!(
            webview_accounts_dir_for(exe),
            std::path::PathBuf::from("C:/apps/trae/data/webview-accounts")
        );
        assert!(!webview_accounts_dir_for(exe).starts_with(webview_dir_for(exe)));
    }
}
