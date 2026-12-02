#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // WebView2 在所有窗口创建前读取该变量，确保登录缓存也落在便携目录
    let webview_dir = tare_checkin_lib::paths::webview_dir();
    let _ = std::fs::create_dir_all(&webview_dir);
    std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &webview_dir);
    tare_checkin_lib::logging::init();
    tare_checkin_lib::run()
}
