use crate::error_map::{map, ErrorAction};
use crate::model::CheckinResult;
use crate::state::AppState;
use chrono::{Local, Utc};
use tokio::time::{sleep, Duration};

pub async fn checkin_one(state: &AppState, account_id: &str, force_refresh: bool) -> CheckinResult {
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
                let _ = state.db.update_status(&account.id, "needs_login", None, Some(&e.message));
                return fail(&account.id, "登录已失效，请重新登录", None, Some(e.message));
            }
        }
    }

    match state.api.status(&jwt, &account.device_id).await {
        Ok(status) if status.checked_in => {
            let _ = state.db.upsert_record(&account.id, &today(), "already", status.credits, None, None);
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
        Err(e) => return handle_error(state, &account.id, &account.remark, e).await,
    }

    match state.api.claim(&jwt, &account.device_id).await {
        Ok(status) => {
            let credits = status.credits + status.extra_credits;
            let status_text = if status.code == 0 { "success" } else { "failed" };
            let error_code = if status.code == 0 { None } else { Some(status.code.to_string()) };
            let _ = state.db.upsert_record(&account.id, &today(), status_text, credits, error_code.as_deref(), status.message.as_deref());
            let _ = state.db.update_status(&account.id, if status.code == 0 { "ready" } else { "error" }, None, status.message.as_deref());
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
        Err(e) => handle_error(state, &account.id, &account.remark, e).await,
    }
}

async fn handle_error(state: &AppState, account_id: &str, remark: &str, e: crate::trae_api::ApiError) -> CheckinResult {
    let action = map(e.code, e.http_status.unwrap_or(0), &e.message);
    let code = e.code.map(|c| c.to_string());
    log::warn!("签到失败: remark={} code={:?} http={:?}", remark, code, e.http_status);
    let _ = state.db.upsert_record(account_id, &today(), "failed", 0.0, code.as_deref(), Some(&e.message));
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

pub async fn checkin_all(state: &AppState) -> Vec<CheckinResult> {
    let accounts: Vec<_> = state.db.list_accounts().unwrap_or_default().into_iter().filter(|a| a.enabled).collect();
    log::info!("一键签到开始: 启用的账号数={}", accounts.len());
    let mut results = Vec::new();
    for (i, account) in accounts.iter().enumerate() {
        if i > 0 {
            let wait = 3 + rand::random::<u64>() % 8;
            sleep(Duration::from_secs(wait)).await;
        }
        results.push(checkin_one(state, &account.id, false).await);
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
