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

pub fn db_path() -> PathBuf { data_dir().join("checkin.db") }

pub fn ensure_dirs() -> std::io::Result<()> {
    std::fs::create_dir_all(data_dir())?;
    std::fs::create_dir_all(log_dir())?;
    std::fs::create_dir_all(webview_dir())?;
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
}
