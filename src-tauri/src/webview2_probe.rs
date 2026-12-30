#![cfg(windows)]

//! WebView2 登录探针：验证能否通过 `with_webview` 读取 HttpOnly Cookie 与 localStorage。
//!
//! 所有 COM 调用都必须在 `with_webview` 回调（UI 线程）中发起，结果通过 channel
//! 传回调用线程，避免阻塞 WebView2 的消息泵。

use std::sync::mpsc;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2CookieList, ICoreWebView2_2,
};
use webview2_com::{
    ExecuteScriptCompletedHandler, GetCookiesCompletedHandler, NewWindowRequestedEventHandler,
};
use windows_core::Interface;
use windows_strings::{HSTRING, PWSTR};

/// 在登录窗口执行一段脚本并返回执行结果（通常是 JSON 字符串）。
pub fn execute_script(app: &AppHandle, script: &str) -> Result<String, String> {
    execute_script_in(app, "login", script)
}

/// 在指定标签的窗口执行脚本，静默重登窗口复用同一套读取逻辑。
pub fn execute_script_in(app: &AppHandle, label: &str, script: &str) -> Result<String, String> {
    let (tx, rx) = mpsc::channel();
    let script = script.to_string();
    let window = app.get_webview_window(label).ok_or("登录窗口不存在")?;
    window
        .with_webview(move |platform| {
            let result = (|| -> Result<(), String> {
                let controller = platform.controller();
                let core = unsafe { controller.CoreWebView2() }.map_err(|e| e.to_string())?;
                // 0.39 的 completed callback 已把 HRESULT 与 PCWSTR 转换成 Result<()> 与 String
                let handler = ExecuteScriptCompletedHandler::create(Box::new(
                    move |_hr, script_result: String| {
                        let _ = tx.send(script_result);
                        Ok(())
                    },
                ));
                unsafe { core.ExecuteScript(&HSTRING::from(script), &handler) }
                    .map_err(|e| e.to_string())?;
                Ok(())
            })();
            if let Err(e) = result {
                log::error!("ExecuteScript 失败: {e}");
            }
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(3))
        .map_err(|e| e.to_string())
}

/// 读取指定 URI 下名称为 `name` 的 Cookie（HttpOnly Cookie 同样可见）。
pub fn read_cookie(app: &AppHandle, uri: &str, name: &str) -> Result<Option<String>, String> {
    read_cookie_in(app, "login", uri, name)
}

/// 在指定标签的窗口读取 Cookie。
pub fn read_cookie_in(app: &AppHandle, label: &str, uri: &str, name: &str) -> Result<Option<String>, String> {
    let (tx, rx) = mpsc::channel();
    let name = name.to_string();
    let uri = uri.to_string();
    let window = app.get_webview_window(label).ok_or("登录窗口不存在")?;
    window
        .with_webview(move |platform| {
            let result = (|| -> Result<(), String> {
                let controller = platform.controller();
                let core = unsafe { controller.CoreWebView2() }.map_err(|e| e.to_string())?;
                let core2: ICoreWebView2_2 = core.cast().map_err(|e| e.to_string())?;
                let manager = unsafe { core2.CookieManager() }.map_err(|e| e.to_string())?;
                let handler = GetCookiesCompletedHandler::create(Box::new(
                    move |_hr, list: Option<ICoreWebView2CookieList>| {
                        let found = list.and_then(|list| find_cookie(&list, &name));
                        let _ = tx.send(found);
                        Ok(())
                    },
                ));
                unsafe { manager.GetCookies(&HSTRING::from(uri), &handler) }
                    .map_err(|e| e.to_string())?;
                Ok(())
            })();
            if let Err(e) = result {
                log::error!("读取 Cookie 失败: {e}");
            }
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(3))
        .map_err(|e| e.to_string())
}

fn find_cookie(list: &ICoreWebView2CookieList, name: &str) -> Option<String> {
    let mut count = 0u32;
    unsafe { list.Count(&mut count) }.ok()?;
    for i in 0..count {
        // 0.39 的 GetValueAtIndex 直接返回结果接口，不再使用 out 指针
        let Ok(cookie) = (unsafe { list.GetValueAtIndex(i) }) else {
            continue;
        };
        let mut n = PWSTR(std::ptr::null_mut());
        let mut v = PWSTR(std::ptr::null_mut());
        if unsafe { cookie.Name(&mut n) }.is_err() || unsafe { cookie.Value(&mut v) }.is_err() {
            continue;
        }
        let name_text = unsafe { n.to_string() }.unwrap_or_default();
        let value_text = unsafe { v.to_string() }.unwrap_or_default();
        unsafe {
            windows_sys::Win32::System::Com::CoTaskMemFree(n.0 as _);
            windows_sys::Win32::System::Com::CoTaskMemFree(v.0 as _);
        }
        if name_text == name {
            return Some(value_text);
        }
    }
    None
}

/// 登录入口会通过 window.open 打开豆包 SSO（accounts.doubao.com）。
/// wry 默认拦截新窗口请求，导致内嵌窗口停在登录页、始终拿不到会话；
/// 这里把新窗口地址改为在当前登录窗口内导航，保证 Cookie/localStorage 落在同一 WebView。
pub fn install_same_window_handler(app: &AppHandle) -> Result<(), String> {
    install_same_window_handler_in(app, "login")
}

/// 在指定标签的窗口接管新窗口请求，静默重登时同样需要处理豆包 SSO 跳转。
pub fn install_same_window_handler_in(app: &AppHandle, label: &str) -> Result<(), String> {
    let window = app.get_webview_window(label).ok_or("登录窗口不存在")?;
    window
        .with_webview(|platform| {
            let result = (|| -> Result<(), String> {
                let controller = platform.controller();
                let core = unsafe { controller.CoreWebView2() }.map_err(|e| e.to_string())?;
                let handler = NewWindowRequestedEventHandler::create(Box::new(|sender, args| {
                    let (Some(sender), Some(args)) = (sender, args) else {
                        return Ok(());
                    };
                    let mut uri = PWSTR::null();
                    if unsafe { args.Uri(&mut uri) }.is_err() || uri.0.is_null() {
                        return Ok(());
                    }
                    let url = unsafe { uri.to_string() }.unwrap_or_default();
                    unsafe { windows_sys::Win32::System::Com::CoTaskMemFree(uri.0 as _) };
                    if !url.is_empty() {
                        // 只记录路径，避免把回调 URL 中的票据写进日志
                        let brief = url.split('?').next().unwrap_or(&url);
                        log::info!("登录窗口收到新窗口请求，改为当前窗口打开: {brief}");
                        unsafe { sender.Navigate(&HSTRING::from(url.as_str())) }.ok();
                        let _ = unsafe { args.SetHandled(true) };
                    }
                    Ok(())
                }));
                let mut token = 0;
                unsafe { core.add_NewWindowRequested(&handler, &mut token) }
                    .map_err(|e| e.to_string())?;
                log::info!("登录窗口已注册新窗口处理器");
                Ok(())
            })();
            if let Err(e) = result {
                log::error!("注册登录窗口新窗口处理器失败: {e}");
            }
        })
        .map_err(|e| e.to_string())
}

/// 清理指定 URI 下的 Cookie（保留其它域名的登录态，避免影响 WorkBuddy 静默重登）。
pub fn delete_cookies_for_uri_in(app: &AppHandle, label: &str, uri: &str) -> Result<(), String> {
    let (tx, rx) = mpsc::channel();
    let uri = uri.to_string();
    let window = app.get_webview_window(label).ok_or("登录窗口不存在")?;
    window
        .with_webview(move |platform| {
            let result = (|| -> Result<(), String> {
                let controller = platform.controller();
                let core = unsafe { controller.CoreWebView2() }.map_err(|e| e.to_string())?;
                let core2: ICoreWebView2_2 = core.cast().map_err(|e| e.to_string())?;
                let manager = unsafe { core2.CookieManager() }.map_err(|e| e.to_string())?;
                let manager_cb = manager.clone();
                let tx_cb = tx.clone();
                let handler = GetCookiesCompletedHandler::create(Box::new(move |_hr, list: Option<ICoreWebView2CookieList>| {
                    if let Some(list) = list {
                        let mut count = 0u32;
                        if unsafe { list.Count(&mut count) }.is_ok() {
                            for i in 0..count {
                                if let Ok(cookie) = unsafe { list.GetValueAtIndex(i) } {
                                    let _ = unsafe { manager_cb.DeleteCookie(&cookie) };
                                }
                            }
                        }
                    }
                    let _ = tx_cb.send(Ok(()));
                    Ok(())
                }));
                unsafe { manager.GetCookies(&HSTRING::from(uri), &handler) }
                    .map_err(|e| e.to_string())?;
                Ok(())
            })();
            if let Err(e) = result {
                let _ = tx.send(Err(e));
            }
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(3))
        .map_err(|e| e.to_string())?
}
