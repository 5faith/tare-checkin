pub mod checkin;
pub mod commands;
pub mod db;
pub mod device;
pub mod error_map;
pub mod jwt;
pub mod login;
pub mod logging;
pub mod model;
pub mod paths;
pub mod schedule;
pub mod security;
pub mod state;
pub mod trae_api;
pub mod trae_auth;
pub mod tray;
pub mod usage;
pub mod webview2_probe;
pub mod workbuddy_api;
pub mod workbuddy_auth;
pub mod workbuddy_usage;

use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--silent"]),
        ))
        .setup(|app| {
            let db = db::Db::open(&paths::db_path())?;
            let state = state::AppState {
                app: app.handle().clone(),
                db,
                api: trae_api::TraeApi::new(),
                wb_api: workbuddy_api::WorkBuddyApi::new(),
                checkin_lock: tokio::sync::Mutex::new(()),
                schedule_notify: tokio::sync::Notify::new(),
            };
            app.manage(state);
            tray::setup(app.handle())?;
            schedule::spawn(app.handle().clone());
            // 开机自启时静默驻留托盘，手动启动仍显示主窗口
            let silent = std::env::args().any(|a| a == "--silent");
            if !silent {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            sync_autostart(app.handle());
            log::info!("应用初始化完成：状态已托管，托盘与调度器已就绪");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_accounts,
            commands::login_account,
            commands::checkin_account,
            commands::checkin_all,
            commands::get_balance,
            commands::get_usage,
            commands::get_credits_history,
            commands::get_history,
            commands::get_streak,
            commands::notify_tray_hint,
            commands::set_enabled,
            commands::update_remark,
            commands::refresh_nickname,
            commands::delete_account,
            commands::renew_device_id,
            commands::get_max_accounts,
            commands::set_max_accounts,
            commands::get_schedule,
            commands::set_schedule,
            commands::set_auto_start
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// 按设置同步开机自启状态。开发模式跳过，避免把调试版 exe 注册为启动项。
fn sync_autostart(app: &tauri::AppHandle) {
    use tauri::Manager;
    use tauri_plugin_autostart::ManagerExt;

    let state = app.state::<state::AppState>();
    let enabled = state
        .db
        .get_setting("auto_start")
        .ok()
        .flatten()
        .map(|v| v != "0")
        .unwrap_or(true);
    if cfg!(debug_assertions) {
        log::info!("开发模式跳过开机自启同步（配置值 enabled={enabled}）");
        return;
    }
    let result = if enabled {
        app.autolaunch().enable()
    } else {
        app.autolaunch().disable()
    };
    match result {
        Ok(_) => log::info!("开机自启已同步: enabled={enabled}"),
        Err(e) => log::warn!("同步开机自启失败: {e}"),
    }
}
