use tauri::menu::{Menu, MenuItem};
use tauri::tray::{TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示 / 隐藏", true, None::<&str>)?;
    let checkin = MenuItem::with_id(app, "checkin", "一键签到", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &checkin, &quit])?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .tooltip("Trae 签到")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => toggle_window(app),
            "checkin" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let state = app.state::<crate::state::AppState>();
                    let results = crate::checkin::checkin_all(&state, crate::checkin::SOURCE_MANUAL).await;
                    crate::checkin::notify_summary(&app, &results);
                });
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            // 只处理抬起事件：Windows 会同时上报 Down/Up，两个都处理会导致单次点击切换两次
            if let TrayIconEvent::Click {
                button: tauri::tray::MouseButton::Left,
                button_state: tauri::tray::MouseButtonState::Up,
                ..
            } = event
            {
                log::info!("托盘图标单击，切换窗口显示");
                toggle_window(tray.app_handle());
            }
        });

    // 图标来自 tauri.conf.json 的 bundle.icon，缺失时托盘会不可见，故记录日志便于排查
    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    } else {
        log::warn!("未找到默认窗口图标，托盘图标将不可见");
    }
    builder.build(app)?;
    log::info!("托盘图标初始化完成");
    Ok(())
}

fn toggle_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            let _ = w.show();
            let _ = w.set_focus();
        }
    }
}
