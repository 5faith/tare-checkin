use crate::error_map::{cooldown_message, friendly, map, ErrorAction};
use crate::model::{Account, AccountType, CheckinResult};
use crate::state::AppState;
use crate::workbuddy_api::{WbCtx, WbError, WorkBuddyApi};
use chrono::{Local, Utc};
use tokio::time::{sleep, Duration};

pub const SOURCE_MANUAL: &str = "manual";
pub const SOURCE_SCHEDULED: &str = "scheduled";

const WB_RETRY_WAITS_MS: [u64; 2] = [2000, 4000];
/// Trae 侧传输层错误与 5xx 的重试等待（毫秒）；业务码错误不重试
const TRAE_RETRY_WAITS_MS: [u64; 1] = [2000];
const BEIJING_OFFSET_SECS: i64 = 8 * 3600;
const DAY_SECS: i64 = 24 * 3600;
const BLOCKED_PATTERN: &str = "blocked for security";

pub async fn checkin_one(state: &AppState, account_id: &str, force_refresh: bool, source: &str) -> CheckinResult {
    let _guard = state.checkin_lock.lock().await;
    let account = match state.db.list_accounts() {
        Ok(list) => match list.into_iter().find(|a| a.id == account_id) {
            Some(a) => a,
            None => return fail(account_id, "", "账号不存在", None, None),
        },
        Err(e) => return fail(account_id, "", "读取账号失败", None, Some(e)),
    };
    log::info!(
        "开始签到: remark={} id={} type={} source={}",
        account.remark,
        account.id,
        account.account_type.as_str(),
        source
    );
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
    match account.account_type {
        AccountType::Trae => checkin_trae_one(state, &account, force_refresh, source).await,
        AccountType::Workbuddy => checkin_workbuddy_one(state, &account, source).await,
    }
}

async fn checkin_trae_one(state: &AppState, account: &Account, force_refresh: bool, source: &str) -> CheckinResult {
    let jwt = match crate::trae_auth::refresh_if_needed(state, account, force_refresh).await {
        Ok(jwt) => jwt,
        Err(e) => {
            let msg = e.message();
            log::warn!("Trae 续期失败: remark={} id={} err={}", account.remark, account.id, msg);
            mark_needs_login(state, &account.id, &account.remark, &msg);
            return fail(&account.id, &account.remark, "登录已失效，请重新登录", None, Some(msg));
        }
    };
    // 签到接口只认 15 位设备号，直接用账号的 16 位设备号会被风控拒绝（9074）
    let checkin_device = crate::device::for_checkin(&account.device_id, &account.uid);
    let status_result = call_with_retry(&state.api, TraeCall::Status, &jwt, &checkin_device, &account.remark).await;
    match status_result {
        Ok(status) if status.checked_in => {
            let _ = state.db.upsert_record(&account.id, &today(), "already", status.credits, None, None, source);
            let _ = state.db.update_status(&account.id, "ready", None, None);
            log::info!("签到结果: remark={} status=already credits={}", account.remark, status.credits);
            return CheckinResult {
                account_id: account.id.clone(),
                remark: account.remark.clone(),
                status: "already".into(),
                credits: status.credits,
                error_code: None,
                message: Some("今日已签到".into()),
            };
        }
        Ok(_) => {}
        Err(e) => return handle_trae_error(state, &account.id, &account.remark, "status", e, source).await,
    }

    let claim_result = call_with_retry(&state.api, TraeCall::Claim, &jwt, &checkin_device, &account.remark).await;
    match claim_result {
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
            let action = map(Some(status.code), 200, "");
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
                match action {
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
                account_id: account.id.clone(),
                remark: account.remark.clone(),
                status: status_text.into(),
                credits,
                error_code,
                // 服务端原文留在记录与日志里，界面只说用户能据以行动的结论
                message: match action {
                    ErrorAction::Cooldown(secs) => Some(cooldown_message(secs)),
                    ErrorAction::DeviceMismatch => Some("设备号被拒绝，可重置设备号".into()),
                    _ => status.message,
                },
            }
        }
        Err(e) => handle_trae_error(state, &account.id, &account.remark, "claim", e, source).await,
    }
}

async fn handle_trae_error(
    state: &AppState,
    account_id: &str,
    remark: &str,
    stage: &str,
    e: crate::trae_api::ApiError,
    source: &str,
) -> CheckinResult {
    let action = map(e.code, e.http_status.unwrap_or(0), &e.message);
    let code = e.code.map(|c| c.to_string());
    log::warn!(
        "签到失败: remark={} 阶段={} code={:?} http={:?} msg={}",
        remark,
        stage,
        code,
        e.http_status,
        e.message
    );
    let _ = state.db.upsert_record(account_id, &today(), "failed", 0.0, code.as_deref(), Some(&e.message), source);
    match action {
        ErrorAction::Cooldown(secs) => {
            log::warn!("进入冷却: remark={} 时长={}s", remark, secs);
            let until = Utc::now().timestamp() + secs;
            let _ = state.db.update_status(account_id, "cooldown", Some(until), Some(&e.message));
            CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "failed".into(), credits: 0.0, error_code: code, message: Some(cooldown_message(secs)) }
        }
        ErrorAction::ReLogin => {
            mark_needs_login(state, account_id, remark, &e.message);
            CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "failed".into(), credits: 0.0, error_code: code, message: Some("登录已失效，请重新登录".into()) }
        }
        ErrorAction::DeviceMismatch => {
            let _ = state.db.update_status(account_id, "device_mismatch", None, Some(&e.message));
            CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "failed".into(), credits: 0.0, error_code: code, message: Some("设备号被拒绝，可手动重置设备号".into()) }
        }
        ErrorAction::AlreadySigned => CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "already".into(), credits: 0.0, error_code: code, message: Some("该设备今日已签到".into()) },
        ErrorAction::RetryOnce => {
            // 重试已在 call_with_retry 里做完，走到这里说明退避重试后仍然失败
            let _ = state.db.update_status(account_id, "error", None, Some(&e.message));
            CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "failed".into(), credits: 0.0, error_code: code, message: Some(friendly(&e.message, "网络不可达，请检查网络或代理设置")) }
        }
        ErrorAction::Fatal => CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "failed".into(), credits: 0.0, error_code: code, message: Some(friendly(&e.message, "请求失败，请稍后重试")) },
    }
}

/// 只有传输层错误与 5xx 值得在同一账号上再试一次，业务码错误重试无意义。
fn should_retry(e: &crate::trae_api::ApiError) -> bool {
    matches!(map(e.code, e.http_status.unwrap_or(0), &e.message), ErrorAction::RetryOnce)
}

#[derive(Debug, Clone, Copy)]
enum TraeCall {
    Status,
    Claim,
}

impl TraeCall {
    fn label(self) -> &'static str {
        match self {
            TraeCall::Status => "查询签到状态",
            TraeCall::Claim => "领取签到积分",
        }
    }
}

/// 调用签到接口，遇到可重试错误时按 TRAE_RETRY_WAITS_MS 退避后再试。
/// 查询状态是幂等读；领取重试若撞上已领取，会由 9095 归为“该设备今日已签到”，不会重复发放。
async fn call_with_retry(
    api: &crate::trae_api::TraeApi,
    call: TraeCall,
    jwt: &str,
    device: &str,
    remark: &str,
) -> Result<crate::trae_api::ApiStatus, crate::trae_api::ApiError> {
    let mut attempt = 0usize;
    loop {
        let result = match call {
            TraeCall::Status => api.status(jwt, device).await,
            TraeCall::Claim => api.claim(jwt, device).await,
        };
        match result {
            Err(e) if should_retry(&e) && attempt < TRAE_RETRY_WAITS_MS.len() => {
                log::warn!(
                    "签到{}失败，{}ms 后重试: remark={} code={:?} http={:?} msg={}",
                    call.label(),
                    TRAE_RETRY_WAITS_MS[attempt],
                    remark,
                    e.code,
                    e.http_status,
                    e.message
                );
                sleep(Duration::from_millis(TRAE_RETRY_WAITS_MS[attempt])).await;
                attempt += 1;
            }
            other => return other,
        }
    }
}

enum WbOutcome {
    Inactive,
    Already(f64),
    Claimed { credits: f64, message: Option<String> },
    Ineligible(String),
    Blocked(String),
    Failed { code: Option<String>, message: String },
}

fn is_blocked(message: &str) -> bool {
    message.to_ascii_lowercase().contains(BLOCKED_PATTERN)
}

fn finite_credit(value: Option<f64>) -> f64 {
    value.filter(|v| v.is_finite() && *v > 0.0).unwrap_or(0.0)
}

fn is_transient(e: &WbError) -> bool {
    if is_blocked(&e.message) {
        return false;
    }
    e.http_status.map(|s| s >= 500).unwrap_or(true) || e.code == Some(10000)
}

/// 次日北京时间 00:00 的时间戳，用于安全拦截后的冷却截止。
pub fn next_beijing_midnight(now: i64) -> i64 {
    ((now + BEIJING_OFFSET_SECS).div_euclid(DAY_SECS) + 1) * DAY_SECS - BEIJING_OFFSET_SECS
}

async fn wb_checkin_flow(api: &WorkBuddyApi, ctx: &WbCtx) -> Result<WbOutcome, WbError> {
    let mut attempt = 0usize;
    let status = loop {
        match api.checkin_status(ctx).await {
            Ok(s) => break s,
            Err(e) => {
                if e.code == Some(1001) {
                    return Ok(WbOutcome::Already(0.0));
                }
                if e.http_status == Some(401) {
                    return Err(e);
                }
                if is_blocked(&e.message) {
                    return Ok(WbOutcome::Blocked(e.message));
                }
                if is_transient(&e) && attempt < WB_RETRY_WAITS_MS.len() {
                    sleep(Duration::from_millis(WB_RETRY_WAITS_MS[attempt])).await;
                    attempt += 1;
                    continue;
                }
                if e.http_status.is_some() {
                    return Ok(WbOutcome::Failed {
                        code: e.code.map(|c| c.to_string()),
                        message: e.message,
                    });
                }
                return Err(e);
            }
        }
    };
    if !status.active {
        return Ok(WbOutcome::Inactive);
    }
    if status.today_checked_in {
        let credit = finite_credit(status.today_credit.or(status.daily_credit));
        return Ok(WbOutcome::Already(credit));
    }
    let mut attempt = 0usize;
    loop {
        match api.daily_checkin(ctx).await {
            Ok(claim) => {
                return Ok(WbOutcome::Claimed {
                    credits: finite_credit(claim.credit),
                    message: claim.message,
                });
            }
            Err(e) => {
                if e.code == Some(1001) {
                    return Ok(WbOutcome::Already(0.0));
                }
                if e.code == Some(1002) {
                    return Ok(WbOutcome::Ineligible(e.message));
                }
                if e.code == Some(1003) {
                    return Ok(WbOutcome::Inactive);
                }
                if e.http_status == Some(401) {
                    return Err(e);
                }
                if is_blocked(&e.message) {
                    return Ok(WbOutcome::Blocked(e.message));
                }
                if is_transient(&e) && attempt < WB_RETRY_WAITS_MS.len() {
                    sleep(Duration::from_millis(WB_RETRY_WAITS_MS[attempt])).await;
                    attempt += 1;
                    continue;
                }
                return Ok(WbOutcome::Failed {
                    code: e.code.map(|c| c.to_string()),
                    message: e.message,
                });
            }
        }
    }
}

fn wb_finish(
    state: &AppState,
    account: &Account,
    date: &str,
    source: &str,
    result: CheckinResult,
    account_status: &str,
    cooldown: Option<i64>,
    status_message: Option<&str>,
) -> CheckinResult {
    let _ = state.db.upsert_record(
        &account.id,
        date,
        &result.status,
        result.credits,
        result.error_code.as_deref(),
        result.message.as_deref(),
        source,
    );
    let _ = state
        .db
        .update_status(&account.id, account_status, cooldown, status_message);
    log::info!(
        "WorkBuddy 签到结果: remark={} status={} credits={} code={:?} message={}",
        account.remark,
        result.status,
        result.credits,
        result.error_code,
        result.message.as_deref().unwrap_or("")
    );
    result
}

async fn checkin_workbuddy_one(state: &AppState, account: &Account, source: &str) -> CheckinResult {
    let api = state.wb_api.clone();
    let outcome = crate::workbuddy_auth::with_fresh_auth(state, account, move |ctx| {
        let api = api.clone();
        async move { wb_checkin_flow(&api, &ctx).await }
    })
    .await;
    let date = today();
    match outcome {
        Ok(WbOutcome::Inactive) => {
            let msg = "签到活动未开启".to_string();
            wb_finish(
                state,
                account,
                &date,
                source,
                CheckinResult {
                    account_id: account.id.clone(),
                    remark: account.remark.clone(),
                    status: "failed".into(),
                    credits: 0.0,
                    error_code: Some("inactive".into()),
                    message: Some(msg.clone()),
                },
                "error",
                None,
                Some(&msg),
            )
        }
        Ok(WbOutcome::Already(credits)) => wb_finish(
            state,
            account,
            &date,
            source,
            CheckinResult {
                account_id: account.id.clone(),
                remark: account.remark.clone(),
                status: "already".into(),
                credits,
                error_code: None,
                message: Some("今日已签到".into()),
            },
            "ready",
            None,
            None,
        ),
        Ok(WbOutcome::Claimed { credits, message }) => wb_finish(
            state,
            account,
            &date,
            source,
            CheckinResult {
                account_id: account.id.clone(),
                remark: account.remark.clone(),
                status: "success".into(),
                credits,
                error_code: None,
                message,
            },
            "ready",
            None,
            None,
        ),
        Ok(WbOutcome::Ineligible(msg)) => wb_finish(
            state,
            account,
            &date,
            source,
            CheckinResult {
                account_id: account.id.clone(),
                remark: account.remark.clone(),
                status: "failed".into(),
                credits: 0.0,
                error_code: Some("ineligible".into()),
                message: Some(friendly(&msg, "不满足签到条件")),
            },
            "error",
            None,
            Some(&msg),
        ),
        Ok(WbOutcome::Blocked(msg)) => {
            let until = next_beijing_midnight(Utc::now().timestamp());
            log::warn!(
                "WorkBuddy 安全拦截，冷却至次日 00:00: remark={} until={}",
                account.remark,
                until
            );
            wb_finish(
                state,
                account,
                &date,
                source,
                CheckinResult {
                    account_id: account.id.clone(),
                    remark: account.remark.clone(),
                    status: "failed".into(),
                    credits: 0.0,
                    error_code: Some("blocked".into()),
                    message: Some(friendly(&msg, "触发安全拦截，请在官方客户端手动签到")),
                },
                "cooldown",
                Some(until),
                Some(&msg),
            )
        }
        Ok(WbOutcome::Failed { code, message }) => wb_finish(
            state,
            account,
            &date,
            source,
            CheckinResult {
                account_id: account.id.clone(),
                remark: account.remark.clone(),
                status: "failed".into(),
                credits: 0.0,
                error_code: code,
                message: Some(friendly(&message, "签到失败，请稍后重试")),
            },
            "error",
            None,
            Some(&message),
        ),
        Err(e) => {
            if e.http_status == Some(401) {
                let api_probe = state.wb_api.clone();
                let probe = crate::workbuddy_auth::with_fresh_auth(state, account, move |ctx| {
                    let api = api_probe.clone();
                    async move { api.resource_summary(&ctx).await }
                })
                .await;
                if probe.is_ok() {
                    let msg = "需在 WorkBuddy 官方客户端签到".to_string();
                    return wb_finish(
                        state,
                        account,
                        &date,
                        source,
                        CheckinResult {
                            account_id: account.id.clone(),
                            remark: account.remark.clone(),
                            status: "failed".into(),
                            credits: 0.0,
                            error_code: Some("ineligible".into()),
                            message: Some(msg.clone()),
                        },
                        "error",
                        None,
                        Some(&msg),
                    );
                }
                let msg = "登录已失效，请重新登录".to_string();
                mark_needs_login(state, &account.id, &account.remark, &msg);
                return wb_finish(
                    state,
                    account,
                    &date,
                    source,
                    CheckinResult {
                        account_id: account.id.clone(),
                        remark: account.remark.clone(),
                        status: "failed".into(),
                        credits: 0.0,
                        error_code: Some("401".into()),
                        message: Some(msg.clone()),
                    },
                    "needs_login",
                    None,
                    Some(&msg),
                );
            }
            let code = e.code.map(|c| c.to_string());
            let msg = e.message.clone();
            if e.invalid_token {
                mark_needs_login(state, &account.id, &account.remark, &msg);
            }
            let status = if e.invalid_token { "needs_login" } else { "error" };
            wb_finish(
                state,
                account,
                &date,
                source,
                CheckinResult {
                    account_id: account.id.clone(),
                    remark: account.remark.clone(),
                    status: "failed".into(),
                    credits: 0.0,
                    error_code: code,
                    message: Some(if e.invalid_token {
                        "登录已失效，请重新登录".to_string()
                    } else {
                        friendly(&msg, "网络不可达，请检查网络或代理设置")
                    }),
                },
                status,
                None,
                Some(&msg),
            )
        }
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

/// 定时签到：仅处理当天尚未成功（success/already）且不在冷却期的启用账号。
pub async fn checkin_scheduled(state: &AppState) -> Vec<CheckinResult> {
    let date = today();
    let now = Utc::now().timestamp();
    let accounts: Vec<_> = state
        .db
        .list_accounts()
        .unwrap_or_default()
        .into_iter()
        .filter(|a| a.enabled)
        .filter(|a| !a.cooldown_until.map(|u| u > now).unwrap_or(false))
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
        .title("签到完成")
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
        .title("需要重新登录")
        .body(format!("账号「{remark}」登录已失效，请打开应用重新登录"))
        .show()
    {
        log::warn!("发送登录失效通知失败: {e}");
    }
}

/// 标记账号需重新登录；仅在状态从非 needs_login 变为 needs_login 时发送一次通知。
pub fn mark_needs_login(state: &AppState, account_id: &str, remark: &str, message: &str) {
    let already = state
        .db
        .list_accounts()
        .ok()
        .map(|list| {
            list.into_iter()
                .any(|a| a.id == account_id && a.last_status == "needs_login")
        })
        .unwrap_or(false);
    let _ = state.db.update_status(account_id, "needs_login", None, Some(message));
    if !already {
        notify_needs_login(&state.app, remark);
    }
}

fn today() -> String { Local::now().format("%Y-%m-%d").to_string() }

fn fail(account_id: &str, remark: &str, message: &str, code: Option<String>, detail: Option<String>) -> CheckinResult {
    CheckinResult {
        account_id: account_id.into(),
        remark: remark.into(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_beijing_midnight_is_next_day_utc8() {
        // 2026-12-30 10:00:00 +08:00 = 2026-12-30 02:00:00 UTC
        let now = 1_798_596_000;
        let until = next_beijing_midnight(now);
        // 2026-12-31 00:00:00 +08:00 = 2026-12-30 16:00:00 UTC
        assert_eq!(until, 1_798_646_400);
        assert!(until > now);
        // 已过北京时间 23:59 仍指向次日 00:00
        let late = until - 60;
        assert_eq!(next_beijing_midnight(late), until);
    }

    #[test]
    fn detects_security_block_case_insensitive() {
        assert!(is_blocked("This check-in was blocked for security reasons."));
        assert!(is_blocked("BLOCKED FOR SECURITY"));
        assert!(!is_blocked("network timeout"));
    }

    #[test]
    fn retries_only_transport_and_server_errors() {
        let transport = crate::trae_api::ApiError { http_status: None, code: None, message: "dns error".into() };
        assert!(should_retry(&transport));
        let server = crate::trae_api::ApiError { http_status: Some(503), code: None, message: "busy".into() };
        assert!(should_retry(&server));
        // 业务码错误重试无意义
        let business = crate::trae_api::ApiError { http_status: Some(200), code: Some(1005), message: "cooldown".into() };
        assert!(!should_retry(&business));
    }
}
