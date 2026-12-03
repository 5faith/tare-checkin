use crate::db::Db;
use crate::device;
use crate::jwt;
use crate::model::Account;
use crate::paths;
use crate::webview2_probe;
use chrono::Utc;
use std::collections::HashSet;
use std::path::Path;
use tauri::AppHandle;
use uuid::Uuid;

const LOGIN_URL: &str = "https://www.trae.cn/";
const COOKIE_NAME: &str = "X-Cloudide-Session";

pub struct LocalCreds {
    pub token: Option<String>,
    pub session: Option<String>,
    pub device_id: Option<String>,
}

pub fn parse_storage_text(text: &str) -> LocalCreds {
    let jwt_re = regex::Regex::new(r"eyJ[A-Za-z0-9_\-]{6,}\.[A-Za-z0-9_\-]{6,}\.[A-Za-z0-9_\-]{6,}").unwrap();
    let dev_re = regex::Regex::new(r#""iCubeAuthInfo://icube-dc:(\d{8,})""#).unwrap();
    // 原始字符串内含双引号，必须使用 r#"..."# 形式
    let session_re = regex::Regex::new(r#"X-Cloudide-Session["\x00-\x20:=]+([A-Za-z0-9_\-.+:]{16,})"#).unwrap();
    LocalCreds {
        token: jwt_re.find(text).map(|m| m.as_str().to_string()),
        device_id: dev_re.captures(text).map(|c| c[1].to_string()),
        session: session_re.captures(text).map(|c| c[1].to_string()),
    }
}

pub async fn import_local(app: &AppHandle, db: &Db, remark: String) -> Result<Account, String> {
    let appdata = std::env::var("APPDATA").map_err(|_| "找不到 %APPDATA%".to_string())?;
    let names = ["TRAE", "TRAE CN", "TRAE SOLO CN", "Trae CN", "TRAE SOLO", "Trae"];
    let mut creds = LocalCreds { token: None, session: None, device_id: None };
    for name in names {
        let dir = Path::new(&appdata).join(name);
        if !dir.exists() {
            continue;
        }
        for file in candidate_files(&dir) {
            if let Ok(text) = read_text(&file) {
                let hit = parse_storage_text(&text);
                creds.device_id = creds.device_id.or(hit.device_id);
                creds.session = creds.session.or(hit.session);
                creds.token = creds.token.or(hit.token);
            }
            if creds.token.is_some() {
                break;
            }
        }
        if creds.token.is_some() {
            break;
        }
    }
    let token = match creds.token {
        Some(t) => t,
        None => {
            let session = creds.session.as_deref().ok_or("未找到本机客户端登录凭据，请改用内嵌登录")?;
            let api = crate::trae_api::TraeApi::new();
            api.get_user_token(session).await.map_err(|e| e.message)?
        }
    };
    let uid = jwt::parse_uid(&token).ok_or("无法从 JWT 解析账号 ID")?;
    let account = match db.find_by_uid(&uid)? {
        Some(existing) => {
            db.update_credentials(&existing.id, &token, creds.session.as_deref())?;
            existing
        }
        None => {
            let existing_ids: HashSet<String> = db.list_accounts()?.into_iter().map(|a| a.device_id).collect();
            let device_id = creds.device_id.unwrap_or_else(|| device::generate_unique(&existing_ids));
            let account = Account {
                id: Uuid::new_v4().to_string(),
                uid,
                remark,
                nickname: None,
                device_id,
                enabled: true,
                created_at: Utc::now().timestamp(),
                last_login_at: Some(Utc::now().timestamp()),
                last_refresh_at: None,
                last_status: "ready".into(),
                cooldown_until: None,
                last_message: None,
            };
            db.insert_account(&account, &token, creds.session.as_deref().unwrap_or(""))?;
            account
        }
    };
    let _ = app;
    log::info!("本机凭据导入完成: uid={}", account.uid);
    Ok(account)
}

fn candidate_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = vec![dir.join("User").join("globalStorage").join("storage.json")];
    for root in ["Local Storage", "Session Storage"] {
        if let Ok(entries) = std::fs::read_dir(dir.join(root).join("leveldb")) {
            for e in entries.flatten().take(200) {
                out.push(e.path());
            }
        }
    }
    out.into_iter().filter(|p| p.is_file()).collect()
}

fn read_text(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&bytes).to_string())
}

pub async fn login_with_webview(app: &AppHandle, db: &Db, remark: String) -> Result<Account, String> {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window("login") {
        let _ = w.close();
    }
    let window = tauri::WebviewWindowBuilder::new(app, "login", tauri::WebviewUrl::External(LOGIN_URL.parse().unwrap()))
        .title("登录 Trae")
        .inner_size(480.0, 720.0)
        .build()
        .map_err(|e| e.to_string())?;
    // 豆包 SSO 会通过 window.open 打开 accounts.doubao.com，必须在用户点击前接管新窗口请求
    if let Err(e) = webview2_probe::install_same_window_handler(app) {
        log::warn!("注册登录窗口新窗口处理器失败，登录可能无法跳转豆包 SSO: {e}");
    }
    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
    // 只删 Cookie 时页面仍会显示“已登录”（SPA 不刷新），必须同时清 localStorage 并刷新，
    // 让用户看到真正的未登录页面，避免误以为登录态还在
    let _ = webview2_probe::delete_all_cookies(app);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let reset_script = "localStorage.removeItem('Cloud-IDE-Token'); \
                        localStorage.removeItem('X-Cloudide-Session'); \
                        location.reload(); 'ok'";
    match webview2_probe::execute_script(app, reset_script) {
        Ok(_) => log::info!("登录窗口已重置，等待用户完成登录"),
        Err(e) => {
            // execute_script 在页面导航瞬间可能失败，用 eval 兜底重试一次
            log::warn!("重置登录态失败，改用 eval 兜底: {e}");
            let _ = window.eval(reset_script);
            log::info!("登录窗口已重置（eval 兜底），等待用户完成登录");
        }
    }

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(300);
    let mut last_state = (false, false);
    loop {
        if app.get_webview_window("login").is_none() {
            return Err("登录已取消".into());
        }
        // 页面刷新/导航期间读取可能瞬时失败，这里只记录并继续轮询，不中断登录流程
        let token = match webview2_probe::execute_script(app, "localStorage.getItem('Cloud-IDE-Token')") {
            Ok(raw) => serde_json::from_str::<Option<String>>(&raw).ok().flatten(),
            Err(e) => {
                log::warn!("读取 token 失败，稍后重试: {e}");
                None
            }
        };
        let session = match webview2_probe::read_cookie(app, LOGIN_URL, COOKIE_NAME) {
            Ok(s) => s,
            Err(e) => {
                log::warn!("读取 Cookie 失败，稍后重试: {e}");
                None
            }
        };
        let state = (token.is_some(), session.is_some());
        if state != last_state {
            log::info!("凭据状态: token={} session={}", state.0, state.1);
            last_state = state;
        }
        if let (Some(token), Some(session)) = (token, session) {
            if token.len() >= 40 && !session.is_empty() {
                let uid = jwt::parse_uid(&token).ok_or("无法从 JWT 解析账号 ID")?;
                let existing_ids: HashSet<String> = db.list_accounts()?.into_iter().map(|a| a.device_id).collect();
                let account = match db.find_by_uid(&uid)? {
                    Some(existing) => {
                        db.update_credentials(&existing.id, &token, Some(&session))?;
                        existing
                    }
                    None => {
                        let acc = Account {
                            id: Uuid::new_v4().to_string(),
                            uid,
                            remark,
                            nickname: None,
                            device_id: device::generate_unique(&existing_ids),
                            enabled: true,
                            created_at: Utc::now().timestamp(),
                            last_login_at: Some(Utc::now().timestamp()),
                            last_refresh_at: None,
                            last_status: "ready".into(),
                            cooldown_until: None,
                            last_message: None,
                        };
                        db.insert_account(&acc, &token, &session)?;
                        acc
                    }
                };
                log::info!("内嵌登录成功: uid={}", account.uid);
                let _ = webview2_probe::delete_all_cookies(app);
                let _ = window.close();
                let _ = paths::ensure_dirs();
                return Ok(account);
            }
        }
        if std::time::Instant::now() > deadline {
            let _ = window.close();
            return Err("登录超时".into());
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_local_storage_text() {
        // 计划夹具中的签名段只有 3 个字符（.sig），而生产正则要求第三段至少 6 个字符，
        // 这里把签名段改为 .signature，避免测试夹具与生产逻辑互相矛盾。
        let jwt = "eyJhbGciOiJub25lIn0.eyJkYXRhIjp7ImlkIjoiMTIzNDU2Nzg5MDEyMzQ1NiJ9fQ.signature";
        let text = format!(
            r#"{{"iCubeAuthInfo://icube-dc:1234567890123456":"x","Cloud-IDE-Token":"{jwt}","X-Cloudide-Session":"abcdefghijklmnop"}}"#
        );
        let parsed = parse_storage_text(&text);
        assert_eq!(parsed.device_id.as_deref(), Some("1234567890123456"));
        assert_eq!(parsed.token.as_deref(), Some(jwt));
        assert_eq!(parsed.session.as_deref(), Some("abcdefghijklmnop"));
    }
}
