use crate::model::{
    Account, AccountType, AccountView, CheckinResult, RecordView, ACCOUNT_TYPE_TRAE,
    ACCOUNT_TYPE_WORKBUDDY,
};
use crate::state::AppState;
use std::collections::HashSet;
use tauri::State;
use tauri_plugin_autostart::ManagerExt;

fn find_account(state: &State<'_, AppState>, id: &str) -> Result<Account, String> {
    state
        .db
        .list_accounts()?
        .into_iter()
        .find(|a| a.id == id)
        .ok_or_else(|| "账号不存在".into())
}

/// 获取 Trae 访问令牌；必要时按设备绑定/cloudide/session/静默重登顺序续期。
async fn ensure_trae_jwt(state: &State<'_, AppState>, account: &Account) -> Result<String, String> {
    match crate::trae_auth::refresh_if_needed(state, account, false).await {
        Ok(jwt) => Ok(jwt),
        Err(e) => {
            let msg = e.message();
            log::warn!(
                "Trae 令牌续期失败: remark={} id={} err={}",
                account.remark,
                account.id,
                msg
            );
            if matches!(e, crate::trae_auth::TraeAuthError::ReLogin(_)) {
                crate::checkin::mark_needs_login(state, &account.id, &account.remark, &msg);
                Err("登录已失效，请重新登录".into())
            } else {
                Err(msg)
            }
        }
    }
}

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
                account_type: a.account_type,
                cooldown_until: a.cooldown_until,
                last_message: a.last_message,
            })
        })
        .collect()
}

#[tauri::command]
pub async fn login_account(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    remark: String,
    account_type: String,
    relogin_id: Option<String>,
) -> Result<AccountView, String> {
    let ty = match account_type.trim().to_ascii_lowercase().as_str() {
        ACCOUNT_TYPE_TRAE | "" => AccountType::Trae,
        ACCOUNT_TYPE_WORKBUDDY => AccountType::Workbuddy,
        other => return Err(format!("不支持的账号类型: {other}")),
    };
    let max = max_accounts(&state);
    let before: HashSet<String> = state.db.list_accounts()?.into_iter().map(|a| a.id).collect();
    if relogin_id.is_none() && before.len() as i64 >= max {
        log::warn!("登录被拒绝: 已达账号上限 {}", max);
        return Err(format!("已达账号上限 {max}，请先在设置中调整"));
    }
    log::info!(
        "开始内嵌登录: remark={} type={} relogin_id={:?}",
        remark,
        ty.as_str(),
        relogin_id
    );
    // 重新登录复用目标账号的目录；新增账号用新目录，登录成功后目录名即账号 ID
    let profile_id = relogin_id
        .clone()
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let account = match ty {
        AccountType::Trae => {
            crate::login::login_with_webview(&app, &state.db, remark.clone(), &profile_id).await?
        }
        AccountType::Workbuddy => {
            crate::workbuddy_auth::login_embedded(&app, &state.db, remark.clone(), &profile_id).await?
        }
    };
    // 重新登录时若登录态解析成了另一个新账号，且总数超过上限，则回滚新账号并提示
    if let Some(target_id) = relogin_id {
        if account.id != target_id && !before.contains(&account.id) {
            let total = state.db.list_accounts()?.len() as i64;
            if total > max {
                let _ = state.db.delete_account(&account.id);
                return Err(format!("已达账号上限 {max}，无法添加新账号"));
            }
        }
    }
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

/// 翻页取区间内的首层聚合（项目维度），用于项目数与模型分布。
/// 翻页只能用响应里的 next_cursor，page_num 大于 1 会被接口判为参数错误。
async fn fetch_primaries(
    state: &State<'_, AppState>,
    jwt: &str,
    device_id: &str,
    start_date: &str,
    end_date: &str,
) -> Result<(Vec<crate::trae_api::PrimaryUsageItem>, u32), String> {
    let mut items = Vec::new();
    let mut total = 0u32;
    let mut cursor: Option<String> = None;
    let mut pages = 0u32;
    loop {
        let resp = state
            .api
            .usage_primary(jwt, device_id, start_date, end_date, cursor.as_deref())
            .await
            .map_err(|e| crate::error_map::friendly(&e.message, "请求失败，请检查网络或代理设置"))?;
        pages += 1;
        if pages == 1 {
            total = resp.total;
        }
        let has_more = resp.has_more;
        let next_cursor = resp.next_cursor;
        items.extend(resp.items);
        if !has_more {
            break;
        }
        let Some(next) = next_cursor else { break };
        if pages >= 50 {
            log::warn!("用量聚合翻页达到上限，提前结束: 已取={}", items.len());
            break;
        }
        cursor = Some(next);
        // 翻页之间稍作间隔，降低触发风控的概率
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }
    let count = total.max(items.len() as u32);
    Ok((items, count))
}

/// 查询单账号用量看板：Trae 走官方网页同源用量接口；WorkBuddy 返回额度概览与套餐分布。
/// `end_date` 为锚点日期（YYYY-MM-DD），空或 None 表示今天。
#[tauri::command]
pub async fn get_usage(
    state: State<'_, AppState>,
    id: String,
    range: String,
    end_date: Option<String>,
) -> Result<crate::model::UsageSummary, String> {
    use chrono::Timelike;
    log::info!("查询用量看板: id={} range={} end_date={:?}", id, range, end_date);
    let now = chrono::Local::now();
    let today = now.date_naive();
    let anchor = match end_date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(text) => chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d")
            .map_err(|_| "日期格式必须是 YYYY-MM-DD".to_string())?,
        None => today,
    };
    if anchor > today {
        return Err("不能选择未来日期".into());
    }
    let (start_date, end_date) = crate::usage::resolve_range(&range, anchor)?;
    let end_str = end_date.format("%Y-%m-%d").to_string();
    let start_str = start_date.format("%Y-%m-%d").to_string();
    // 选历史日期时按整天展示小时分布
    let now_hour = if end_date == today { now.hour() } else { 23 };

    let account = find_account(&state, &id)?;
    if account.account_type == AccountType::Workbuddy {
        return crate::workbuddy_usage::usage_summary(&state, &account, &range).await;
    }
    let jwt = ensure_trae_jwt(&state, &account).await?;

    let device_id = account.device_id.as_str();
    let summary = if range == "today" {
        let (primaries, primary_total) =
            fetch_primaries(&state, &jwt, device_id, &end_str, &end_str).await?;
        // 明细只用于小时分布，查询失败时退回首层聚合的最近发生时间
        let mut details = Vec::new();
        for item in &primaries {
            let mut cursor: Option<String> = None;
            let mut pages = 0u32;
            loop {
                let page = match state
                    .api
                    .usage_detail(&jwt, device_id, item, &end_str, &end_str, cursor.as_deref())
                    .await
                {
                    Ok(page) => page,
                    Err(e) => {
                        log::warn!("用量明细查询失败，跳过小时分布: id={} err={}", id, e.message);
                        break;
                    }
                };
                pages += 1;
                let has_more = page.has_more;
                details.extend(page.items);
                let Some(next) = page.next_cursor else { break };
                // 单项目明细翻页设上限，避免异常数据拉取过多
                if !has_more || pages >= 10 {
                    break;
                }
                cursor = Some(next);
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            }
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        }
        let total = state
            .api
            .usage_window(&jwt, device_id, &end_str, &end_str)
            .await
            .map_err(|e| crate::error_map::friendly(&e.message, "请求失败，请检查网络或代理设置"))?;
        crate::usage::summarize_today(now_hour, total, primary_total, &primaries, &details)
    } else {
        // 逐日调用汇总接口，保证每日柱与网页看板一致
        let mut daily = Vec::new();
        let mut day = start_date;
        while day <= end_date {
            let date = day.format("%Y-%m-%d").to_string();
            let amount = state
                .api
                .usage_window(&jwt, device_id, &date, &date)
                .await
                .map_err(|e| crate::error_map::friendly(&e.message, "请求失败，请检查网络或代理设置"))?;
            daily.push((day, amount));
            day += chrono::Duration::days(1);
            if day <= end_date {
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            }
        }
        let (primaries, primary_total) =
            fetch_primaries(&state, &jwt, device_id, &start_str, &end_str).await?;
        crate::usage::summarize_daily(&range, &daily, &primaries, primary_total)
    };

    log::info!(
        "用量看板查询完成: remark={} range={} 至={} 积分={} 项目数={}",
        account.remark,
        range,
        end_str,
        summary.total_credits,
        summary.project_count
    );
    Ok(summary)
}

#[tauri::command]
pub async fn get_balance(state: State<'_, AppState>, id: String) -> Result<f64, String> {
    log::info!("查询剩余积分: id={}", id);
    let account = find_account(&state, &id)?;
    if account.account_type == AccountType::Workbuddy {
        return crate::workbuddy_usage::balance(&state, &account).await;
    }
    let jwt = ensure_trae_jwt(&state, &account).await?;
    state
        .api
        .balance(&jwt, &account.device_id)
        .await
        .map_err(|e| crate::error_map::friendly(&e.message, "请求失败，请检查网络或代理设置"))
}

#[tauri::command]
pub async fn get_credits_history(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<crate::trae_api::CreditPack>, String> {
    log::info!("查询积分明细: id={}", id);
    let account = find_account(&state, &id)?;
    if account.account_type == AccountType::Workbuddy {
        return crate::workbuddy_usage::credits_history(&state, &account).await;
    }
    let jwt = ensure_trae_jwt(&state, &account).await?;
    let packs = state
        .api
        .credits_history(&jwt, &account.device_id)
        .await
        .map_err(|e| crate::error_map::friendly(&e.message, "请求失败，请检查网络或代理设置"))?;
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

/// 连续签到天数：跨月从数据库整体取数，不受历史页所选月份影响。
#[tauri::command]
pub fn get_streak(state: State<'_, AppState>, account_id: String) -> Result<i64, String> {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    state.db.streak(&account_id, &today)
}

/// 首次「关闭到托盘」时的一次性提示，避免用户以为程序被退出了。
#[tauri::command]
pub fn notify_tray_hint(app: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_notification::NotificationExt;
    app.notification()
        .builder()
        .title("Trae 签到")
        .body("已最小化到托盘，签到仍在后台进行。点击托盘图标可重新打开。")
        .show()
        .map_err(|e| e.to_string())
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

/// 拉取并缓存 Trae 账号昵称；WorkBuddy 展示名已在登录时保存，直接返回缓存。
#[tauri::command]
pub async fn refresh_nickname(state: State<'_, AppState>, id: String) -> Result<Option<String>, String> {
    log::info!("刷新账号昵称: id={}", id);
    let account = find_account(&state, &id)?;
    if account.account_type == AccountType::Workbuddy {
        log::info!("WorkBuddy 账号使用登录时保存的展示名: id={}", id);
        return Ok(account.nickname);
    }
    let jwt = ensure_trae_jwt(&state, &account).await?;
    let profile = state.api.user_info(&jwt).await.map_err(|e| crate::error_map::friendly(&e.message, "请求失败，请检查网络或代理设置"))?;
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
    state.db.delete_account(&id)?;
    // 账号已删，连带清理它独立的 WebView 数据目录；失败只记录，不影响删除结果
    let dir = crate::paths::webview_dir_for_account(&id);
    if dir.exists() {
        match std::fs::remove_dir_all(&dir) {
            Ok(_) => log::info!("已清理账号 WebView 目录: {dir:?}"),
            Err(e) => log::warn!("清理账号 WebView 目录失败: {dir:?} err={e}"),
        }
    }
    Ok(())
}

#[tauri::command]
pub fn renew_device_id(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let account = find_account(&state, &id)?;
    if account.account_type == AccountType::Workbuddy {
        return Err("WorkBuddy 账号不支持重置设备号".into());
    }
    let accounts = state.db.list_accounts()?;
    let used: HashSet<String> = accounts.iter().map(|a| a.device_id.clone()).collect();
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

fn to_view(state: &State<'_, AppState>, account: &Account) -> AccountView {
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
        account_type: account.account_type,
        cooldown_until: account.cooldown_until,
        last_message: account.last_message.clone(),
    }
}
