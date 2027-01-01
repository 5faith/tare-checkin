use crate::device;
use crate::model::{Account, AccountType, NewAccount, NewCredentials};
use crate::state::AppState;
use crate::webview2_probe;
use crate::workbuddy_api::{
    self, LoginAccount, TokenBundle, WbCtx, WbError, WorkBuddyApi, APP_VERSION, DEFAULT_BASE,
};
use std::collections::HashSet;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const LOGIN_WINDOW_LABEL: &str = "login-wb";
const SILENT_WINDOW_LABEL: &str = "login-wb-silent";
const POLL_INTERVAL: Duration = Duration::from_secs(1);
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);
const SILENT_TIMEOUT: Duration = Duration::from_secs(25);
const CONSECUTIVE_UNANSWERED: u32 = 3;
const TOKEN_NOT_READY_CODE: i64 = 11217;
const LOGIN_NOT_READY_CODE: i64 = 12151;
const REFRESH_LEAD_SECS: i64 = 60;
const LONG_LIVED_SECS: i64 = 20 * 86400;
const LONG_LIVED_AHEAD_SECS: i64 = 10 * 86400;
const LONG_LIVED_AGE_SECS: i64 = 86400;
const SAVE_RETRIES: u32 = 3;

fn default_domain() -> String {
    url::Url::parse(DEFAULT_BASE)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| "copilot.tencent.com".into())
}

fn effective_domain(domain: Option<&str>) -> String {
    domain
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(default_domain)
}

fn random_hex(bytes: usize) -> String {
    use rand::RngCore;
    let mut buf = vec![0u8; bytes];
    rand::thread_rng().fill_bytes(&mut buf);
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

fn build_auth_url(auth_url: &str) -> Result<String, String> {
    let mut url = url::Url::parse(auth_url).map_err(|e| format!("登录地址无效: {e}"))?;
    if url.scheme() != "https" {
        return Err("WorkBuddy 返回的登录地址不是 https".into());
    }
    url.query_pairs_mut()
        .append_pair("version", APP_VERSION)
        .append_pair("loginSessionId", &random_hex(16));
    Ok(url.to_string())
}

fn is_not_ready(e: &WbError, retry_code: i64) -> bool {
    e.code == Some(retry_code) || e.http_status == Some(408) || e.http_status == Some(429)
}

async fn poll_token<F: Fn() -> Option<String>>(
    api: &WorkBuddyApi,
    state: &str,
    deadline: Instant,
    cancelled: F,
    timeout_msg: &str,
) -> Result<TokenBundle, String> {
    let mut missed = 0u32;
    loop {
        if let Some(reason) = cancelled() {
            return Err(reason);
        }
        if Instant::now() > deadline {
            return Err(timeout_msg.to_string());
        }
        match api.auth_token(state).await {
            Ok(bundle) if !bundle.access_token.is_empty() => return Ok(bundle),
            Ok(_) => {
                missed = 0;
            }
            Err(e) if is_not_ready(&e, TOKEN_NOT_READY_CODE) => {
                missed = 0;
            }
            Err(e) if e.http_status.is_none() => {
                missed += 1;
                log::warn!("WorkBuddy 令牌轮询无响应({missed}/{CONSECUTIVE_UNANSWERED}): {}", e.message);
                if missed >= CONSECUTIVE_UNANSWERED {
                    return Err(format!("登录失败: {}", e.message));
                }
            }
            Err(e) => return Err(e.message),
        }
        tokio::time::sleep(POLL_INTERVAL).await;
    }
}

async fn poll_login_account<F: Fn() -> Option<String>>(
    api: &WorkBuddyApi,
    state: &str,
    access: &str,
    domain: &str,
    deadline: Instant,
    cancelled: F,
    timeout_msg: &str,
) -> Result<LoginAccount, String> {
    let mut missed = 0u32;
    loop {
        if let Some(reason) = cancelled() {
            return Err(reason);
        }
        if Instant::now() > deadline {
            return Err(timeout_msg.to_string());
        }
        match api.login_account(state, access, domain).await {
            Ok(who) if !who.uid.is_empty() => return Ok(who),
            Ok(_) => {
                missed = 0;
            }
            Err(e) if is_not_ready(&e, LOGIN_NOT_READY_CODE) => {
                missed = 0;
            }
            Err(e) if e.http_status.is_none() => {
                missed += 1;
                log::warn!("WorkBuddy 账号信息轮询无响应({missed}/{CONSECUTIVE_UNANSWERED}): {}", e.message);
                if missed >= CONSECUTIVE_UNANSWERED {
                    return Err(format!("登录失败: {}", e.message));
                }
            }
            Err(e) => return Err(e.message),
        }
        tokio::time::sleep(POLL_INTERVAL).await;
    }
}

fn resolve_enterprise(who: &LoginAccount, list: &[workbuddy_api::AccountEntry]) -> (String, String) {
    let mine: Vec<&workbuddy_api::AccountEntry> = list
        .iter()
        .filter(|x| {
            x.uid == who.uid
                && x.enterprise_id
                    .as_deref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false)
        })
        .collect();
    let own = who.enterprise_id.clone().unwrap_or_default().trim().to_string();
    if !own.is_empty() {
        let name = mine
            .iter()
            .find(|x| x.enterprise_id.as_deref().map(str::trim) == Some(own.as_str()))
            .and_then(|x| x.enterprise_name.clone())
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let name = who
            .enterprise_name
            .clone()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or(name);
        return (own, name);
    }
    let ty = who.account_type.clone().unwrap_or_default().trim().to_ascii_lowercase();
    let same: Vec<&workbuddy_api::AccountEntry> = mine
        .iter()
        .copied()
        .filter(|x| {
            x.account_type
                .as_deref()
                .map(|t| t.trim().to_ascii_lowercase() == ty)
                .unwrap_or(false)
        })
        .collect();
    let last: Vec<&workbuddy_api::AccountEntry> = mine.iter().copied().filter(|x| x.last_login).collect();
    let pick = if same.len() == 1 {
        Some(same[0])
    } else if last.len() == 1 {
        Some(last[0])
    } else if mine.len() == 1 {
        Some(mine[0])
    } else {
        None
    };
    match pick {
        Some(p) => (
            p.enterprise_id.clone().unwrap_or_default().trim().to_string(),
            p.enterprise_name.clone().unwrap_or_default().trim().to_string(),
        ),
        None => (String::new(), String::new()),
    }
}

fn display_name(who: &LoginAccount, enterprise_id: &str, enterprise_name: &str) -> String {
    let person = who
        .nickname
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| who.phone_number.clone().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| who.uid.clone());
    if enterprise_id.is_empty() {
        return person;
    }
    let team = if enterprise_name.trim().is_empty() {
        let tail: String = enterprise_id
            .chars()
            .rev()
            .take(6)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!("enterprise {tail}")
    } else {
        enterprise_name.trim().to_string()
    };
    if person.is_empty() {
        team
    } else {
        format!("{person} · {team}")
    }
}

/// WorkBuddy 内嵌登录：WebView 打开授权页，HTTP 轮询 token 与账号信息并落库。
/// `profile_id` 既作为该账号的 WebView 数据目录名，也作为新账号的 ID。
pub async fn login_embedded(
    app: &AppHandle,
    db: &crate::db::Db,
    remark: String,
    profile_id: &str,
) -> Result<Account, String> {
    let api = WorkBuddyApi::new();
    let started = Instant::now();
    log::info!("WorkBuddy 登录开始: remark={remark} profile={profile_id}");
    if let Some(w) = app.get_webview_window(LOGIN_WINDOW_LABEL) {
        let _ = w.close();
    }
    let auth_state = api
        .auth_state()
        .await
        .map_err(|e| format!("获取 WorkBuddy 登录地址失败: {}", e.message))?;
    if auth_state.state.is_empty() || auth_state.auth_url.is_empty() {
        return Err("WorkBuddy 未返回登录地址".into());
    }
    let url = build_auth_url(&auth_state.auth_url)?;
    let login_url: url::Url = url.parse().map_err(|e| format!("登录地址解析失败: {e}"))?;
    let _window = tauri::WebviewWindowBuilder::new(
        app,
        LOGIN_WINDOW_LABEL,
        tauri::WebviewUrl::External(login_url),
    )
    .title("登录 WorkBuddy")
    .inner_size(480.0, 720.0)
    .data_directory(crate::paths::webview_dir_for_account(profile_id))
    .build()
    .map_err(|e| e.to_string())?;
    if let Err(e) = webview2_probe::install_same_window_handler_in(app, LOGIN_WINDOW_LABEL) {
        log::warn!("WorkBuddy 登录窗口注册新窗口处理器失败: {e}");
    }

    let result = async {
        let deadline = Instant::now() + LOGIN_TIMEOUT;
        let cancelled = || {
            app.get_webview_window(LOGIN_WINDOW_LABEL)
                .is_none()
                .then(|| "登录已取消".to_string())
        };
        let token = poll_token(&api, &auth_state.state, deadline, cancelled, "登录超时").await?;
        let domain = effective_domain(token.domain.as_deref());
        let cancelled = || {
            app.get_webview_window(LOGIN_WINDOW_LABEL)
                .is_none()
                .then(|| "登录已取消".to_string())
        };
        let who = poll_login_account(
            &api,
            &auth_state.state,
            &token.access_token,
            &domain,
            deadline,
            cancelled,
            "登录超时",
        )
        .await?;

        let mut ent_id = who.enterprise_id.clone().unwrap_or_default().trim().to_string();
        let mut ent_name = who.enterprise_name.clone().unwrap_or_default().trim().to_string();
        let ty = who.account_type.clone().unwrap_or_default().trim().to_ascii_lowercase();
        let is_personal = ty.is_empty() || ty == "personal";
        if !(ent_id.is_empty() && is_personal) && (ent_id.is_empty() || ent_name.is_empty()) {
            match api.accounts(&token.access_token, &domain, None).await {
                Ok(list) => {
                    let (id, name) = resolve_enterprise(&who, &list);
                    if ent_id.is_empty() {
                        ent_id = id;
                    }
                    if ent_name.is_empty() {
                        ent_name = name;
                    }
                }
                Err(e) => log::warn!("解析 WorkBuddy 企业信息失败，沿用登录接口结果: {}", e.message),
            }
        }
        let nickname = display_name(&who, &ent_id, &ent_name);
        let existing_ids: HashSet<String> = db
            .list_accounts()
            .unwrap_or_default()
            .into_iter()
            .map(|a| a.device_id)
            .collect();
        let draft = NewAccount {
            account_type: AccountType::Workbuddy,
            uid: who.uid.clone(),
            remark: remark.clone(),
            nickname: Some(nickname.clone()),
            enterprise_id: (!ent_id.is_empty()).then(|| ent_id.clone()),
            domain: token.domain.clone().or_else(|| Some(domain.clone())),
            device_id: device::generate_unique(&existing_ids),
            machine_id: None,
            enabled: true,
            id: Some(profile_id.to_string()),
        };
        let cred = NewCredentials {
            access: token.access_token.clone(),
            session: String::new(),
            refresh: token.refresh_token.clone().filter(|s| !s.trim().is_empty()),
            access_expires_at: token.access_expires_at,
            refresh_expires_at: token.refresh_expires_at,
            device_key: None,
        };
        let (account, created) = db
            .save_login(&draft, &cred)
            .map_err(|e| format!("保存凭据失败: {e}"))?;
        log::info!(
            "WorkBuddy 登录成功: remark={} uid={} account_id={} 新增={} 企业={} 耗时={}ms",
            account.remark,
            account.uid,
            account.id,
            created,
            ent_id,
            started.elapsed().as_millis()
        );
        Ok(account)
    }
    .await;
    if let Some(w) = app.get_webview_window(LOGIN_WINDOW_LABEL) {
        let _ = w.close();
    }
    if let Err(e) = &result {
        log::warn!("WorkBuddy 登录失败: remark={remark} 原因={e} 耗时={}ms", started.elapsed().as_millis());
    }
    result
}

/// WorkBuddy 静默重登：隐藏 WebView 复用持久化登录态，校验身份一致后更新凭据。
pub async fn relogin_silent(app: &AppHandle, db: &crate::db::Db, account: &Account) -> Result<(), String> {
    let _guard = crate::state::silent_lock().lock().await;
    if app.get_webview_window(LOGIN_WINDOW_LABEL).is_some() || app.get_webview_window("login").is_some() {
        return Err("登录窗口已打开，跳过静默重登".into());
    }
    if let Some(w) = app.get_webview_window(SILENT_WINDOW_LABEL) {
        let _ = w.close();
    }
    let started = Instant::now();
    log::info!("WorkBuddy 静默重登开始: remark={} id={}", account.remark, account.id);
    // 只读取该账号自己的数据目录，避免读到别的账号的登录态
    if !crate::paths::webview_dir_for_account(&account.id).exists() {
        log::warn!("WorkBuddy 静默重登跳过: remark={} 原因=账号尚无独立登录态", account.remark);
        return Err("该账号还没有独立登录态，请点重新登录".into());
    }
    let api = WorkBuddyApi::new();
    let result = async {
        let auth_state = api
            .auth_state()
            .await
            .map_err(|e| format!("获取授权地址失败: {}", e.message))?;
        let url = build_auth_url(&auth_state.auth_url)?;
        let login_url: url::Url = url.parse().map_err(|e| format!("登录地址解析失败: {e}"))?;
        let _window = tauri::WebviewWindowBuilder::new(
            app,
            SILENT_WINDOW_LABEL,
            tauri::WebviewUrl::External(login_url),
        )
        .title("正在恢复 WorkBuddy 登录")
        .visible(false)
        .inner_size(480.0, 720.0)
        .data_directory(crate::paths::webview_dir_for_account(&account.id))
        .build()
        .map_err(|e| e.to_string())?;
        if let Err(e) = webview2_probe::install_same_window_handler_in(app, SILENT_WINDOW_LABEL) {
            log::warn!("WorkBuddy 静默重登窗口注册新窗口处理器失败: {e}");
        }
        let deadline = Instant::now() + SILENT_TIMEOUT;
        let cancelled = || {
            if app.get_webview_window(LOGIN_WINDOW_LABEL).is_some() || app.get_webview_window("login").is_some() {
                return Some("用户已打开登录窗口，中止静默重登".to_string());
            }
            if app.get_webview_window(SILENT_WINDOW_LABEL).is_none() {
                return Some("静默重登窗口已被关闭".to_string());
            }
            None
        };
        let token = poll_token(&api, &auth_state.state, deadline, cancelled, "静默重登超时").await?;
        let domain = effective_domain(token.domain.as_deref());
        let cancelled = || {
            if app.get_webview_window(LOGIN_WINDOW_LABEL).is_some() || app.get_webview_window("login").is_some() {
                return Some("用户已打开登录窗口，中止静默重登".to_string());
            }
            if app.get_webview_window(SILENT_WINDOW_LABEL).is_none() {
                return Some("静默重登窗口已被关闭".to_string());
            }
            None
        };
        let who = poll_login_account(
            &api,
            &auth_state.state,
            &token.access_token,
            &domain,
            deadline,
            cancelled,
            "静默重登超时",
        )
        .await?;
        let who_ent = who.enterprise_id.clone().unwrap_or_default().trim().to_string();
        let acc_ent = account.enterprise_id.clone().unwrap_or_default().trim().to_string();
        if who.uid != account.uid || who_ent != acc_ent {
            return Err(format!("当前登录态属于其他账号({})，无法自动恢复", who.uid));
        }
        let old = db.get_credentials(&account.id).ok().flatten();
        let old_refresh = old.as_ref().and_then(|c| c.refresh.clone()).unwrap_or_default();
        let old_refresh_exp = old.as_ref().and_then(|c| c.refresh_expires_at);
        let new_refresh = token
            .refresh_token
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| old_refresh.clone());
        if new_refresh.trim().is_empty() {
            return Err("未获取到刷新令牌".into());
        }
        let access_exp = token
            .access_expires_at
            .or_else(|| crate::jwt::expires_at(&token.access_token))
            .unwrap_or(0);
        let refresh_exp = token.refresh_expires_at.or_else(|| {
            if new_refresh == old_refresh {
                old_refresh_exp
            } else {
                None
            }
        });
        db.update_workbuddy_tokens(
            &account.id,
            &token.access_token,
            &new_refresh,
            access_exp,
            refresh_exp,
            false,
        )?;
        log::info!(
            "WorkBuddy 静默重登成功: remark={} id={} 耗时={}ms",
            account.remark,
            account.id,
            started.elapsed().as_millis()
        );
        Ok(())
    }
    .await;
    if let Some(w) = app.get_webview_window(SILENT_WINDOW_LABEL) {
        let _ = w.close();
    }
    if let Err(e) = &result {
        log::warn!(
            "WorkBuddy 静默重登失败: remark={} id={} 原因={} 耗时={}ms",
            account.remark,
            account.id,
            e,
            started.elapsed().as_millis()
        );
    }
    result
}

fn should_refresh(cred: &crate::model::Credentials, now: i64) -> bool {
    let exp = cred
        .access_expires_at
        .or_else(|| crate::jwt::expires_at(&cred.access));
    let Some(exp) = exp else {
        return false;
    };
    if exp - now <= REFRESH_LEAD_SECS {
        return true;
    }
    if let Some(iat) = crate::jwt::issued_at(&cred.access) {
        let life = exp - iat;
        if life > LONG_LIVED_SECS && (exp - now <= LONG_LIVED_AHEAD_SECS || now - iat > LONG_LIVED_AGE_SECS) {
            return true;
        }
    }
    false
}

fn ctx_from(account: &Account, cred: &crate::model::Credentials) -> WbCtx {
    WbCtx {
        access: cred.access.clone(),
        uid: account.uid.clone(),
        domain: effective_domain(cred.domain.as_deref().or(account.domain.as_deref())),
        enterprise_id: account
            .enterprise_id
            .clone()
            .or_else(|| cred.enterprise_id.clone()),
    }
}

fn wb_err(message: impl Into<String>, invalid_token: bool) -> WbError {
    WbError {
        http_status: None,
        code: None,
        message: message.into(),
        invalid_token,
    }
}

async fn handle_gone(state: &AppState, account: &Account) -> Result<WbCtx, WbError> {
    log::warn!("WorkBuddy 刷新令牌失效，尝试静默重登: remark={} id={}", account.remark, account.id);
    match relogin_silent(&state.app, &state.db, account).await {
        Ok(()) => {
            let cred = state
                .db
                .get_credentials(&account.id)
                .map_err(|e| wb_err(e, false))?
                .ok_or_else(|| wb_err("登录已失效，请重新登录", true))?;
            if cred.access.trim().is_empty() {
                return Err(wb_err("登录已失效，请重新登录", true));
            }
            log::info!("WorkBuddy 静默重登后继续操作: remark={} id={}", account.remark, account.id);
            Ok(ctx_from(account, &cred))
        }
        Err(err) => {
            crate::checkin::mark_needs_login(state, &account.id, &account.remark, &err);
            Err(wb_err("登录已失效，请重新登录", true))
        }
    }
}

/// 按需刷新访问令牌（账号级锁内串行）；刷新令牌失效时先尝试静默重登。
async fn refresh_credentials(
    state: &AppState,
    account: &Account,
    force: bool,
    now: i64,
) -> Result<WbCtx, WbError> {
    let lock = crate::state::account_lock(&account.id);
    let _guard = lock.lock().await;
    let cred = state
        .db
        .get_credentials(&account.id)
        .map_err(|e| wb_err(e, false))?
        .ok_or_else(|| wb_err("缺少凭据，请重新登录", true))?;
    if !force && !should_refresh(&cred, now) {
        return Ok(ctx_from(account, &cred));
    }
    let Some(refresh) = cred
        .refresh
        .clone()
        .filter(|s| !s.trim().is_empty())
    else {
        return handle_gone(state, account).await;
    };
    if cred.refresh_expires_at.map(|e| e <= now).unwrap_or(false) {
        return handle_gone(state, account).await;
    }
    let domain = effective_domain(cred.domain.as_deref().or(account.domain.as_deref()));
    let enterprise = account
        .enterprise_id
        .clone()
        .or_else(|| cred.enterprise_id.clone());
    match state
        .wb_api
        .refresh(&refresh, &domain, enterprise.as_deref())
        .await
    {
        Ok(bundle) => {
            let access = bundle.access_token.trim().to_string();
            if access.is_empty() {
                return Err(wb_err("WorkBuddy 刷新未返回访问令牌", false));
            }
            let new_refresh = bundle
                .refresh_token
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| refresh.clone());
            let access_exp = bundle
                .access_expires_at
                .or_else(|| crate::jwt::expires_at(&access))
                .unwrap_or(0);
            let refresh_exp = bundle.refresh_expires_at.or_else(|| {
                if new_refresh == refresh {
                    cred.refresh_expires_at
                } else {
                    None
                }
            });
            let mut saved = false;
            for attempt in 0..SAVE_RETRIES {
                match state.db.update_workbuddy_tokens(
                    &account.id,
                    &access,
                    &new_refresh,
                    access_exp,
                    refresh_exp,
                    false,
                ) {
                    Ok(()) => {
                        saved = true;
                        break;
                    }
                    Err(e) => {
                        log::warn!(
                            "保存 WorkBuddy 刷新凭据失败({}/{}): remark={} id={} err={}",
                            attempt + 1,
                            SAVE_RETRIES,
                            account.remark,
                            account.id,
                            e
                        );
                        if attempt + 1 < SAVE_RETRIES {
                            tokio::time::sleep(Duration::from_millis(200)).await;
                        }
                    }
                }
            }
            if !saved {
                crate::checkin::mark_needs_login(
                    state,
                    &account.id,
                    &account.remark,
                    "保存刷新凭据失败",
                );
                return Err(wb_err("保存刷新凭据失败，请重新登录", true));
            }
            log::info!(
                "WorkBuddy 令牌刷新成功: remark={} id={} 轮换刷新令牌={}",
                account.remark,
                account.id,
                new_refresh != refresh
            );
            Ok(WbCtx {
                access,
                uid: account.uid.clone(),
                domain,
                enterprise_id: enterprise,
            })
        }
        Err(e) if e.invalid_token || e.http_status == Some(401) || workbuddy_api::refresh_token_gone(&e) => {
            log::warn!(
                "WorkBuddy 刷新令牌被拒绝: remark={} id={} http={:?} code={:?} msg={}",
                account.remark,
                account.id,
                e.http_status,
                e.code,
                e.message
            );
            handle_gone(state, account).await
        }
        Err(e) => {
            if force {
                return Err(e);
            }
            log::warn!(
                "WorkBuddy 令牌刷新失败，继续使用旧令牌: remark={} id={} err={}",
                account.remark,
                account.id,
                e.message
            );
            Ok(ctx_from(account, &cred))
        }
    }
}

/// 调用前确保访问令牌可用；刷新失败返回错误文案。
pub async fn ensure_fresh(state: &AppState, account: &Account, now: i64) -> Result<WbCtx, String> {
    refresh_credentials(state, account, false, now)
        .await
        .map_err(|e| e.message)
}

/// 先确保令牌新鲜再调用接口；401 时强制刷新一次并重试原请求一次。
pub async fn with_fresh_auth<T, F, Fut>(
    state: &AppState,
    account: &Account,
    call: F,
) -> Result<T, WbError>
where
    F: Fn(WbCtx) -> Fut,
    Fut: std::future::Future<Output = Result<T, WbError>>,
{
    let now = chrono::Utc::now().timestamp();
    let ctx = refresh_credentials(state, account, false, now).await?;
    match call(ctx).await {
        Ok(v) => Ok(v),
        Err(e) if e.http_status == Some(401) => {
            log::warn!(
                "WorkBuddy 接口返回 401，刷新后重试: remark={} id={}",
                account.remark,
                account.id
            );
            let ctx2 = refresh_credentials(state, account, true, chrono::Utc::now().timestamp()).await?;
            call(ctx2).await
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};

    fn make_jwt(iat: i64, exp: i64) -> String {
        let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256"}"#);
        let body = URL_SAFE_NO_PAD.encode(serde_json::json!({"iat": iat, "exp": exp}).to_string());
        format!("{header}.{body}.sig")
    }

    fn cred(access: String, exp: Option<i64>) -> crate::model::Credentials {
        crate::model::Credentials {
            access,
            session: String::new(),
            refresh: Some("r".into()),
            access_expires_at: exp,
            refresh_expires_at: None,
            domain: None,
            enterprise_id: None,
            machine_id: None,
            device_key: None,
        }
    }

    #[test]
    fn refresh_rules_short_and_long_lived_tokens() {
        let now = 1_800_000_000;
        // 临期 60 秒内刷新
        let short = cred(make_jwt(now - 100, now + 30), Some(now + 30));
        assert!(should_refresh(&short, now));
        let fresh = cred(make_jwt(now - 100, now + 3600), Some(now + 3600));
        assert!(!should_refresh(&fresh, now));
        // 长寿命令牌（28 天）签发超过 1 天即刷新
        let long = cred(make_jwt(now - 2 * 86400, now + 26 * 86400), None);
        assert!(should_refresh(&long, now));
        // 刚签发的长寿命令牌不刷新
        let long_new = cred(make_jwt(now - 60, now + 27 * 86400), None);
        assert!(!should_refresh(&long_new, now));
        // 剩余不足 10 天刷新
        let long_ahead = cred(make_jwt(now - 20 * 86400, now + 8 * 86400), None);
        assert!(should_refresh(&long_ahead, now));
    }

    #[test]
    fn display_name_joins_enterprise() {
        let who = LoginAccount {
            uid: "u1".into(),
            nickname: Some("小明".into()),
            ..Default::default()
        };
        assert_eq!(display_name(&who, "", ""), "小明");
        assert_eq!(display_name(&who, "ent-123456789", ""), "小明 · enterprise 456789");
        assert_eq!(display_name(&who, "ent1", "团队"), "小明 · 团队");
    }

    #[test]
    fn resolves_enterprise_from_account_list() {
        let who = LoginAccount {
            uid: "u1".into(),
            account_type: Some("enterprise".into()),
            ..Default::default()
        };
        let list = vec![
            workbuddy_api::AccountEntry {
                uid: "u1".into(),
                enterprise_id: Some("e1".into()),
                enterprise_name: Some("团队A".into()),
                account_type: Some("enterprise".into()),
                last_login: true,
            },
            workbuddy_api::AccountEntry {
                uid: "u1".into(),
                enterprise_id: Some("e2".into()),
                enterprise_name: Some("团队B".into()),
                account_type: Some("personal".into()),
                last_login: false,
            },
        ];
        assert_eq!(resolve_enterprise(&who, &list), ("e1".into(), "团队A".into()));
    }
}
