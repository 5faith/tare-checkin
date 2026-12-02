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
pub mod security;
pub mod state;
pub mod trae_api;
pub mod tray;
pub mod webview2_probe;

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
        .setup(|app| {
            let db = db::Db::open(&paths::db_path())?;
            let state = state::AppState {
                db,
                api: trae_api::TraeApi::new(),
                checkin_lock: tokio::sync::Mutex::new(()),
            };
            app.manage(state);
            tray::setup(app.handle())?;
            log::info!("应用初始化完成：状态已托管，托盘已就绪");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_accounts,
            commands::login_account,
            commands::import_local_account,
            commands::checkin_account,
            commands::checkin_all,
            commands::get_balance,
            commands::get_credits_history,
            commands::get_history,
            commands::set_enabled,
            commands::update_remark,
            commands::refresh_nickname,
            commands::delete_account,
            commands::renew_device_id,
            commands::get_max_accounts,
            commands::set_max_accounts
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
