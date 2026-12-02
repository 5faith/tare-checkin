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
use webview2_com::{ExecuteScriptCompletedHandler, GetCookiesCompletedHandler};
use windows_core::Interface;
use windows_strings::{HSTRING, PWSTR};

/// 在登录窗口执行一段脚本并返回执行结果（通常是 JSON 字符串）。
pub fn execute_script(app: &AppHandle, script: &str) -> Result<String, String> {
    let (tx, rx) = mpsc::channel();
    let script = script.to_string();
    let window = app.get_webview_window("login").ok_or("登录窗口不存在")?;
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
    let (tx, rx) = mpsc::channel();
    let name = name.to_string();
    let uri = uri.to_string();
    let window = app.get_webview_window("login").ok_or("登录窗口不存在")?;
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

/// 清空登录窗口的全部 Cookie，便于重新登录另一个账号。
pub fn delete_all_cookies(app: &AppHandle) -> Result<(), String> {
    let window = app.get_webview_window("login").ok_or("登录窗口不存在")?;
    window
        .with_webview(|platform| {
            let result = (|| -> Result<(), String> {
                let controller = platform.controller();
                let core = unsafe { controller.CoreWebView2() }.map_err(|e| e.to_string())?;
                let core2: ICoreWebView2_2 = core.cast().map_err(|e| e.to_string())?;
                let manager = unsafe { core2.CookieManager() }.map_err(|e| e.to_string())?;
                unsafe { manager.DeleteAllCookies() }.map_err(|e| e.to_string())?;
                Ok(())
            })();
            if let Err(e) = result {
                log::error!("清空 Cookie 失败: {e}");
            }
        })
        .map_err(|e| e.to_string())
}
