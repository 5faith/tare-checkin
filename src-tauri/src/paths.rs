use std::path::{Path, PathBuf};

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn data_dir() -> PathBuf { exe_dir().join("data") }
pub fn log_dir() -> PathBuf { exe_dir().join("logs") }

/// 主窗口使用的 WebView 数据目录。
pub fn webview_main_dir_for(exe: &Path) -> PathBuf {
    exe.join("data").join("webview-main")
}

pub fn webview_main_dir() -> PathBuf { webview_main_dir_for(&exe_dir()) }

/// 旧版本所有窗口共用的数据目录。它让多个账号的登录态互相顶掉，
/// 已由 webview-main 与 webview-accounts 取代，启动时清理。
pub fn legacy_webview_dir_for(exe: &Path) -> PathBuf {
    exe.join("data").join("webview")
}

pub fn legacy_webview_dir() -> PathBuf { legacy_webview_dir_for(&exe_dir()) }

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
    std::fs::create_dir_all(webview_main_dir())?;
    std::fs::create_dir_all(webview_accounts_dir())?;
    Ok(())
}

/// 删除旧版共享的 WebView 目录。它残留着某个账号的登录态，
/// 留着既占空间又容易让人误以为登录态还能复用；失败只记录不阻塞启动。
pub fn cleanup_legacy_webview() {
    let dir = legacy_webview_dir();
    if !dir.exists() {
        return;
    }
    match std::fs::remove_dir_all(&dir) {
        Ok(_) => log::info!("已清理旧共享 WebView 目录: {dir:?}"),
        Err(e) => log::warn!("清理旧共享 WebView 目录失败: {dir:?} err={e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webview_dirs_live_under_exe_data() {
        let exe = std::path::Path::new("C:/apps/trae");
        assert_eq!(
            webview_main_dir_for(exe),
            std::path::PathBuf::from("C:/apps/trae/data/webview-main")
        );
        assert_eq!(
            legacy_webview_dir_for(exe),
            std::path::PathBuf::from("C:/apps/trae/data/webview")
        );
    }

    #[test]
    fn account_webview_dir_is_separate_from_shared_one() {
        let exe = std::path::Path::new("C:/apps/trae");
        assert_eq!(
            webview_accounts_dir_for(exe),
            std::path::PathBuf::from("C:/apps/trae/data/webview-accounts")
        );
        assert!(!webview_accounts_dir_for(exe).starts_with(webview_main_dir_for(exe)));
        assert!(!webview_accounts_dir_for(exe).starts_with(legacy_webview_dir_for(exe)));
    }
}
