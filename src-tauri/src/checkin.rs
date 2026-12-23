use crate::error_map::{map, ErrorAction};
use crate::model::CheckinResult;
use crate::state::AppState;
use chrono::{Local, Utc};
use tokio::time::{sleep, Duration};

pub const SOURCE_MANUAL: &str = "manual";
pub const SOURCE_SCHEDULED: &str = "scheduled";

pub async fn checkin_one(state: &AppState, account_id: &str, force_refresh: bool, source: &str) -> CheckinResult {
    let _guard = state.checkin_lock.lock().await;
    let account = match state.db.list_accounts() {
        Ok(list) => match list.into_iter().find(|a| a.id == account_id) {
            Some(a) => a,
            None => return fail(account_id, "账号不存在", None, None),
        },
        Err(e) => return fail(account_id, "读取账号失败", None, Some(e)),
    };
    log::info!("开始签到: remark={} id={}", account.remark, account.id);
    if !account.enabled {
        return skip(&account, "已停用");
    }
    let now = Utc::now().timestamp();
    // 手动签到由用户主动触发，不受冷却限制；定时/自动签到仍需等待冷却结束
    if source != SOURCE_MANUAL {
        if let Some(until) = account.cooldown_until {
            if until > now {
                log::warn!("账号仍在冷却中: remark={} 剩余={}s", account.remark, until - now);
                return CheckinResult {
                    account_id: account.id,
                    remark: account.remark,
                    status: "skipped".into(),
                    credits: 0.0,
                    error_code: None,
                    message: Some(format!("冷却中，{} 后重试", until - now)),
                };
            }
        }
    }
    let Some((mut jwt, session)) = state.db.get_credentials(&account.id).ok().flatten() else {
        return fail(&account.id, "缺少凭据，请重新登录", None, None);
    };
    if force_refresh || crate::jwt::needs_refresh(&jwt, now) {
        match state.api.get_user_token(&session).await {
            Ok(new_jwt) => {
                jwt = new_jwt.clone();
                let _ = state.db.update_credentials(&account.id, &new_jwt, None);
            }
            Err(e) => {
                log::warn!("JWT 刷新失败: remark={} err={}", account.remark, e.message);
                // Session 已过期，JWT 无法再续：尝试用持久化 WebView 登录态静默重登一次
                match crate::login::relogin_silent(&state.app, &state.db, &account).await {
                    Ok(()) => {
                        match state.db.get_credentials(&account.id).ok().flatten() {
                            Some((new_jwt, _)) => {
                                log::info!("静默重登成功，继续签到: remark={}", account.remark);
                                jwt = new_jwt;
                            }
                            None => {
                                let msg = "静默重登后未读取到凭据".to_string();
                                let _ = state.db.update_status(&account.id, "needs_login", None, Some(&msg));
                                notify_needs_login(&state.app, &account.remark);
                                return fail(&account.id, "登录已失效，请重新登录", None, Some(msg));
                            }
                        }
                    }
                    Err(err) => {
                        let _ = state.db.update_status(&account.id, "needs_login", None, Some(&err));
                        notify_needs_login(&state.app, &account.remark);
                        return fail(&account.id, "登录已失效，请重新登录", None, Some(err));
                    }
                }
            }
        }
    }

    // 签到接口只认 15 位设备号，直接用账号的 16 位设备号会被风控拒绝（9074）
    let checkin_device = crate::device::for_checkin(&account.device_id, &account.uid);
    match state.api.status(&jwt, &checkin_device).await {
        Ok(status) if status.checked_in => {
            let _ = state.db.upsert_record(&account.id, &today(), "already", status.credits, None, None, source);
            let _ = state.db.update_status(&account.id, "ready", None, None);
            log::info!("签到结果: remark={} status=already credits={}", account.remark, status.credits);
            return CheckinResult {
                account_id: account.id,
                remark: account.remark,
                status: "already".into(),
                credits: status.credits,
                error_code: None,
                message: Some("今日已签到".into()),
            };
        }
        Ok(_) => {}
        Err(e) => return handle_error(state, &account.id, &account.remark, e, source).await,
    }

    match state.api.claim(&jwt, &checkin_device).await {
        Ok(status) => {
            // 领取响应通常只返回 {code:0,message:"success"}，不含积分字段；
            // 成功后回查一次状态，用状态里的 credits 作为本次到账积分（两者不叠加）
            let mut credits = if status.credits > 0.0 { status.credits } else { status.extra_credits };
            if status.code == 0 && credits == 0.0 {
                match state.api.status(&jwt, &checkin_device).await {
                    Ok(readback) => {
                        credits = if readback.credits > 0.0 { readback.credits } else { readback.extra_credits };
                        log::info!("签到积分回查: remark={} credits={} extra={}", account.remark, readback.credits, readback.extra_credits);
                    }
                    Err(e) => log::warn!("签到积分回查失败: remark={} err={}", account.remark, e.message),
                }
            }
            let status_text = if status.code == 0 { "success" } else { "failed" };
            let error_code = if status.code == 0 { None } else { Some(status.code.to_string()) };
            let _ = state.db.upsert_record(&account.id, &today(), status_text, credits, error_code.as_deref(), status.message.as_deref(), source);
            if status.code == 0 {
                let _ = state.db.update_status(&account.id, "ready", None, None);
            } else {
                log::warn!(
                    "签到领取失败: remark={} code={} message={}",
                    account.remark,
                    status.code,
                    status.message.as_deref().unwrap_or_default()
                );
                // 9074（风控拦截）等业务码按冷却写入，避免状态页显示为普通错误
                match map(Some(status.code), 200, "") {
                    ErrorAction::Cooldown(secs) => {
                        let until = Utc::now().timestamp() + secs;
                        let _ = state.db.update_status(&account.id, "cooldown", Some(until), status.message.as_deref());
                    }
                    _ => {
                        let _ = state.db.update_status(&account.id, "error", None, status.message.as_deref());
                    }
                }
            }
            log::info!("签到结果: remark={} status={} credits={}", account.remark, status_text, credits);
            CheckinResult {
                account_id: account.id,
                remark: account.remark,
                status: status_text.into(),
                credits,
                error_code,
                message: status.message,
            }
        }
        Err(e) => handle_error(state, &account.id, &account.remark, e, source).await,
    }
}

async fn handle_error(state: &AppState, account_id: &str, remark: &str, e: crate::trae_api::ApiError, source: &str) -> CheckinResult {
    let action = map(e.code, e.http_status.unwrap_or(0), &e.message);
    let code = e.code.map(|c| c.to_string());
    log::warn!("签到失败: remark={} code={:?} http={:?}", remark, code, e.http_status);
    let _ = state.db.upsert_record(account_id, &today(), "failed", 0.0, code.as_deref(), Some(&e.message), source);
    match action {
        ErrorAction::Cooldown(secs) => {
            log::warn!("进入冷却: remark={} 时长={}s", remark, secs);
            let until = Utc::now().timestamp() + secs;
            let _ = state.db.update_status(account_id, "cooldown", Some(until), Some(&e.message));
            CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "failed".into(), credits: 0.0, error_code: code, message: Some(format!("冷却中：{}", e.message)) }
        }
        ErrorAction::ReLogin => {
            let _ = state.db.update_status(account_id, "needs_login", None, Some(&e.message));
            CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "failed".into(), credits: 0.0, error_code: code, message: Some("登录已失效，请重新登录".into()) }
        }
        ErrorAction::DeviceMismatch => {
            let _ = state.db.update_status(account_id, "device_mismatch", None, Some(&e.message));
            CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "failed".into(), credits: 0.0, error_code: code, message: Some("设备号被拒绝，可手动重置设备号".into()) }
        }
        ErrorAction::AlreadySigned => CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "already".into(), credits: 0.0, error_code: code, message: Some("该设备今日已签到".into()) },
        ErrorAction::RetryOnce => {
            sleep(Duration::from_secs(2)).await;
            let _ = state.db.update_status(account_id, "error", None, Some(&e.message));
            CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "failed".into(), credits: 0.0, error_code: code, message: Some(format!("网络错误：{}", e.message)) }
        }
        ErrorAction::Fatal => CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "failed".into(), credits: 0.0, error_code: code, message: Some(e.message) },
    }
}

pub async fn checkin_all(state: &AppState, source: &str) -> Vec<CheckinResult> {
    let accounts: Vec<_> = state.db.list_accounts().unwrap_or_default().into_iter().filter(|a| a.enabled).collect();
    log::info!("一键签到开始: 启用的账号数={} source={}", accounts.len(), source);
    let mut results = Vec::new();
    for (i, account) in accounts.iter().enumerate() {
        if i > 0 {
            let wait = 3 + rand::random::<u64>() % 8;
            sleep(Duration::from_secs(wait)).await;
        }
        results.push(checkin_one(state, &account.id, false, source).await);
    }
    results
}

/// 定时签到：仅处理当天尚未成功（success/already）的启用账号。
pub async fn checkin_scheduled(state: &AppState) -> Vec<CheckinResult> {
    let date = today();
    let accounts: Vec<_> = state
        .db
        .list_accounts()
        .unwrap_or_default()
        .into_iter()
        .filter(|a| a.enabled)
        .filter(|a| {
            // 已成功或已签到的账号不再请求接口
            match state.db.today_record(&a.id, &date) {
                Ok(Some(r)) => r.status != "success" && r.status != "already",
                _ => true,
            }
        })
        .collect();
    log::info!("定时签到开始: 待处理账号数={}", accounts.len());
    let mut results = Vec::new();
    for (i, account) in accounts.iter().enumerate() {
        if i > 0 {
            let wait = 3 + rand::random::<u64>() % 8;
            sleep(Duration::from_secs(wait)).await;
        }
        // 执行前再次确认，避免与手动签到并发时重复请求
        let done = matches!(
            state.db.today_record(&account.id, &date),
            Ok(Some(r)) if r.status == "success" || r.status == "already"
        );
        if done {
            log::info!("定时签到跳过已完成账号: remark={}", account.remark);
            continue;
        }
        results.push(checkin_one(state, &account.id, false, SOURCE_SCHEDULED).await);
    }
    results
}

/// 一键签到结束后发送系统通知；通知失败不影响签到结果。
pub fn notify_summary(app: &tauri::AppHandle, results: &[CheckinResult]) {
    use tauri_plugin_notification::NotificationExt;
    if results.is_empty() {
        return;
    }
    let success = results.iter().filter(|r| r.status == "success").count();
    let already = results.iter().filter(|r| r.status == "already").count();
    let failed = results.iter().filter(|r| r.status == "failed").count();
    let body = format!("成功 {success} · 已签 {already} · 失败 {failed}");
    if let Err(e) = app
        .notification()
        .builder()
        .title("Trae 签到完成")
        .body(body)
        .show()
    {
        log::warn!("发送系统通知失败: {e}");
    }
}

/// 登录失效且静默重登失败时提醒用户手动处理；通知失败不影响签到流程。
pub fn notify_needs_login(app: &tauri::AppHandle, remark: &str) {
    use tauri_plugin_notification::NotificationExt;
    if let Err(e) = app
        .notification()
        .builder()
        .title("需要重新登录 Trae")
        .body(format!("账号「{remark}」登录已失效，请打开应用重新登录"))
        .show()
    {
        log::warn!("发送登录失效通知失败: {e}");
    }
}

fn today() -> String { Local::now().format("%Y-%m-%d").to_string() }

fn fail(account_id: &str, message: &str, code: Option<String>, detail: Option<String>) -> CheckinResult {
    CheckinResult {
        account_id: account_id.into(),
        remark: String::new(),
        status: "failed".into(),
        credits: 0.0,
        error_code: code,
        message: Some(detail.unwrap_or_else(|| message.to_string())),
    }
}

fn skip(account: &crate::model::Account, message: &str) -> CheckinResult {
    CheckinResult {
        account_id: account.id.clone(),
        remark: account.remark.clone(),
        status: "skipped".into(),
        credits: 0.0,
        error_code: None,
        message: Some(message.into()),
    }
}
