use crate::model::{AccountView, CheckinResult, RecordView};
use crate::state::AppState;
use tauri::State;
use tauri_plugin_autostart::ManagerExt;

#[tauri::command]
pub fn list_accounts(state: State<'_, AppState>) -> Result<Vec<AccountView>, String> {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    state
        .db
        .list_accounts()?
        .into_iter()
        .map(|a| {
            let record = state.db.today_record(&a.id, &today)?;
            Ok(AccountView {
                id: a.id,
                remark: a.remark,
                nickname: a.nickname,
                enabled: a.enabled,
                last_status: a.last_status,
                today_status: record.as_ref().map(|r| r.status.clone()),
                today_credits: record.map(|r| r.credits),
            })
        })
        .collect()
}

#[tauri::command]
pub async fn login_account(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    remark: String,
) -> Result<AccountView, String> {
    let max = max_accounts(&state);
    if state.db.list_accounts()?.len() as i64 >= max {
        log::warn!("登录被拒绝: 已达账号上限 {}", max);
        return Err(format!("已达账号上限 {max}，请先在设置中调整"));
    }
    log::info!("开始内嵌登录: remark={}", remark);
    let account = crate::login::login_with_webview(&app, &state.db, remark).await?;
    Ok(to_view(&state, &account))
}

#[tauri::command]
pub async fn import_local_account(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    remark: String,
) -> Result<AccountView, String> {
    log::info!("开始导入本机账号: remark={}", remark);
    let account = crate::login::import_local(&app, &state.db, remark).await?;
    Ok(to_view(&state, &account))
}

#[tauri::command]
pub async fn checkin_account(state: State<'_, AppState>, id: String) -> Result<CheckinResult, String> {
    log::info!("手动签到: id={}", id);
    Ok(crate::checkin::checkin_one(&state, &id, false, crate::checkin::SOURCE_MANUAL).await)
}

#[tauri::command]
pub async fn checkin_all(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<CheckinResult>, String> {
    let results = crate::checkin::checkin_all(&state, crate::checkin::SOURCE_MANUAL).await;
    crate::checkin::notify_summary(&app, &results);
    Ok(results)
}

/// 查询单账号用量看板：后端分页拉全量记录后按范围聚合，前端只需展示。
#[tauri::command]
pub async fn get_usage(
    state: State<'_, AppState>,
    id: String,
    range: String,
) -> Result<crate::model::UsageSummary, String> {
    use chrono::{TimeZone, Timelike};
    log::info!("查询用量看板: id={} range={}", id, range);
    let now = chrono::Local::now();
    let today = now.date_naive();
    let start_date = match range.as_str() {
        "today" => today,
        "7d" => today - chrono::Duration::days(6),
        "30d" => today - chrono::Duration::days(29),
        _ => return Err("range 必须是 today、7d 或 30d".into()),
    };
    let start = chrono::Local
        .from_local_datetime(&start_date.and_hms_opt(0, 0, 0).unwrap())
        .earliest()
        .ok_or("无法计算时间范围")?
        .timestamp();
    let end = now.timestamp();

    let account = state
        .db
        .list_accounts()?
        .into_iter()
        .find(|a| a.id == id)
        .ok_or("账号不存在")?;
    let (mut jwt, session) = state
        .db
        .get_credentials(&id)?
        .ok_or("缺少凭据，请重新登录")?;
    if crate::jwt::needs_refresh(&jwt, chrono::Utc::now().timestamp()) {
        match state.api.get_user_token(&session).await {
            Ok(new_jwt) => {
                jwt = new_jwt.clone();
                let _ = state.db.update_credentials(&id, &new_jwt, None);
            }
            Err(e) => {
                let _ = state.db.update_status(&id, "needs_login", None, Some(&e.message));
                return Err("登录已失效，请重新登录".into());
            }
        }
    }

    let mut records = Vec::new();
    let mut page = 1u32;
    loop {
        let resp = state
            .api
            .usage_sessions(&jwt, start, end, page)
            .await
            .map_err(|e| e.message)?;
        let total = resp.total;
        if resp.sessions.is_empty() {
            break;
        }
        records.extend(resp.sessions);
        if records.len() as u32 >= total {
            break;
        }
        page += 1;
        if page > 100 {
            log::warn!("用量分页达到上限，提前结束: id={} 已取={}", id, records.len());
            break;
        }
        // 分页请求之间稍作间隔，降低触发风控的概率
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }
    log::info!(
        "用量看板查询完成: remark={} range={} 记录数={}",
        account.remark,
        range,
        records.len()
    );
    Ok(crate::usage::aggregate(&range, start_date, today, now.hour(), &records))
}

#[tauri::command]
pub async fn get_balance(state: State<'_, AppState>, id: String) -> Result<f64, String> {
    log::info!("查询剩余积分: id={}", id);
    let account = state
        .db
        .list_accounts()?
        .into_iter()
        .find(|a| a.id == id)
        .ok_or("账号不存在")?;
    let (mut jwt, session) = state
        .db
        .get_credentials(&id)?
        .ok_or("缺少凭据，请重新登录")?;
    if crate::jwt::needs_refresh(&jwt, chrono::Utc::now().timestamp()) {
        match state.api.get_user_token(&session).await {
            Ok(new_jwt) => {
                jwt = new_jwt.clone();
                let _ = state.db.update_credentials(&id, &new_jwt, None);
            }
            Err(e) => {
                let _ = state.db.update_status(&id, "needs_login", None, Some(&e.message));
                return Err("登录已失效，请重新登录".into());
            }
        }
    }
    state
        .api
        .balance(&jwt, &account.device_id)
        .await
        .map_err(|e| e.message)
}

#[tauri::command]
pub async fn get_credits_history(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<crate::trae_api::CreditPack>, String> {
    log::info!("查询积分明细: id={}", id);
    let account = state
        .db
        .list_accounts()?
        .into_iter()
        .find(|a| a.id == id)
        .ok_or("账号不存在")?;
    let (mut jwt, session) = state
        .db
        .get_credentials(&id)?
        .ok_or("缺少凭据，请重新登录")?;
    if crate::jwt::needs_refresh(&jwt, chrono::Utc::now().timestamp()) {
        match state.api.get_user_token(&session).await {
            Ok(new_jwt) => {
                jwt = new_jwt.clone();
                let _ = state.db.update_credentials(&id, &new_jwt, None);
            }
            Err(e) => {
                let _ = state.db.update_status(&id, "needs_login", None, Some(&e.message));
                return Err("登录已失效，请重新登录".into());
            }
        }
    }
    let packs = state
        .api
        .credits_history(&jwt, &account.device_id)
        .await
        .map_err(|e| e.message)?;
    log::info!("积分明细条数: {}", packs.len());
    Ok(packs)
}

#[tauri::command]
pub fn get_history(
    state: State<'_, AppState>,
    account_id: String,
    month: String,
) -> Result<Vec<RecordView>, String> {
    state.db.records_for_month(&account_id, &month)
}

#[tauri::command]
pub fn set_enabled(state: State<'_, AppState>, id: String, enabled: bool) -> Result<(), String> {
    log::info!("更新账号启用状态: id={} enabled={}", id, enabled);
    state.db.set_enabled(&id, enabled)
}

#[tauri::command]
pub fn update_remark(state: State<'_, AppState>, id: String, remark: String) -> Result<(), String> {
    state.db.update_remark(&id, &remark)
}

/// 拉取并缓存 Trae 账号昵称。昵称只用于展示，失败不影响签到与积分查询。
#[tauri::command]
pub async fn refresh_nickname(state: State<'_, AppState>, id: String) -> Result<Option<String>, String> {
    log::info!("刷新账号昵称: id={}", id);
    let (mut jwt, session) = state
        .db
        .get_credentials(&id)?
        .ok_or("缺少凭据，请重新登录")?;
    if crate::jwt::needs_refresh(&jwt, chrono::Utc::now().timestamp()) {
        match state.api.get_user_token(&session).await {
            Ok(new_jwt) => {
                jwt = new_jwt.clone();
                let _ = state.db.update_credentials(&id, &new_jwt, None);
            }
            Err(e) => {
                let _ = state.db.update_status(&id, "needs_login", None, Some(&e.message));
                return Err("登录已失效，请重新登录".into());
            }
        }
    }
    let profile = state.api.user_info(&jwt).await.map_err(|e| e.message)?;
    if let Some(nickname) = profile.nickname.as_deref() {
        state.db.update_nickname(&id, nickname)?;
        log::info!("账号昵称更新成功: id={}", id);
    } else {
        log::warn!("账号资料缺少昵称字段: id={}", id);
    }
    Ok(profile.nickname)
}

#[tauri::command]
pub fn delete_account(state: State<'_, AppState>, id: String) -> Result<(), String> {
    log::info!("删除账号: id={}", id);
    state.db.delete_account(&id)
}

#[tauri::command]
pub fn renew_device_id(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let accounts = state.db.list_accounts()?;
    let used: std::collections::HashSet<String> = accounts.iter().map(|a| a.device_id.clone()).collect();
    let fresh = crate::device::generate_unique(&used);
    state.db.update_device_id(&id, &fresh)?;
    log::info!("重置设备号: id={} device_id={}", id, fresh);
    Ok(fresh)
}

/// 定时签到与开机自启配置
#[derive(serde::Serialize)]
pub struct ScheduleConfig {
    pub enabled: bool,
    pub time: String,
    pub auto_start: bool,
}

#[tauri::command]
pub fn get_schedule(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<ScheduleConfig, String> {
    let enabled = state
        .db
        .get_setting("schedule_enabled")?
        .map(|v| v != "0")
        .unwrap_or(true);
    let time = state
        .db
        .get_setting("schedule_time")?
        .unwrap_or_else(|| "09:00".into());
    let auto_start = match app.autolaunch().is_enabled() {
        Ok(v) => v,
        Err(e) => {
            log::warn!("读取开机自启状态失败: {e}");
            state
                .db
                .get_setting("auto_start")?
                .map(|v| v != "0")
                .unwrap_or(true)
        }
    };
    Ok(ScheduleConfig {
        enabled,
        time,
        auto_start,
    })
}

#[tauri::command]
pub fn set_schedule(
    state: State<'_, AppState>,
    enabled: bool,
    time: String,
) -> Result<(), String> {
    if crate::schedule::parse_hm(&time).is_none() {
        return Err("时间格式应为 HH:MM".into());
    }
    state
        .db
        .set_setting("schedule_enabled", if enabled { "1" } else { "0" })?;
    state.db.set_setting("schedule_time", &time)?;
    // 配置变更后清除当天的重试状态，交由调度器立即重新评估（可能触发补签）
    let _ = state.db.remove_setting("schedule_retry_date");
    let _ = state.db.remove_setting("schedule_retry_count");
    let _ = state.db.remove_setting("schedule_next_retry_at");
    state.schedule_notify.notify_one();
    log::info!("更新定时签到配置: enabled={enabled} time={time}");
    Ok(())
}

#[tauri::command]
pub fn set_auto_start(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    let manager = app.autolaunch();
    let result = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    result.map_err(|e| format!("设置开机自启失败: {e}"))?;
    state
        .db
        .set_setting("auto_start", if enabled { "1" } else { "0" })?;
    log::info!("更新开机自启: enabled={enabled}");
    Ok(())
}

#[tauri::command]
pub fn get_max_accounts(state: State<'_, AppState>) -> Result<i64, String> {
    Ok(max_accounts(&state))
}

#[tauri::command]
pub fn set_max_accounts(state: State<'_, AppState>, value: i64) -> Result<(), String> {
    let value = value.clamp(1, 10);
    log::info!("更新账号上限: {}", value);
    state.db.set_setting("max_accounts", &value.to_string())
}

fn max_accounts(state: &State<'_, AppState>) -> i64 {
    state
        .db
        .get_setting("max_accounts")
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3)
}

fn to_view(state: &State<'_, AppState>, account: &crate::model::Account) -> AccountView {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let record = state.db.today_record(&account.id, &today).ok().flatten();
    AccountView {
        id: account.id.clone(),
        remark: account.remark.clone(),
        nickname: account.nickname.clone(),
        enabled: account.enabled,
        last_status: account.last_status.clone(),
        today_status: record.as_ref().map(|r| r.status.clone()),
        today_credits: record.map(|r| r.credits),
    }
}
