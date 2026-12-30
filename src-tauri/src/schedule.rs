use crate::state::AppState;
use chrono::{Local, Timelike};
use std::time::Duration;
use tauri::Manager;

/// 调度器检查周期：兼顾及时性与开销
const TICK_SECS: u64 = 30;
/// 失败后的自动重试间隔
const RETRY_INTERVAL_SECS: i64 = 30 * 60;
/// 当天最多自动重试次数（不含首次执行）
const MAX_RETRIES: i64 = 2;

const KEY_ENABLED: &str = "schedule_enabled";
const KEY_TIME: &str = "schedule_time";
const KEY_RETRY_DATE: &str = "schedule_retry_date";
const KEY_RETRY_COUNT: &str = "schedule_retry_count";
const KEY_NEXT_RETRY_AT: &str = "schedule_next_retry_at";

#[derive(Debug, PartialEq)]
enum RunKind {
    Initial,
    Retry,
}

#[derive(Debug, Default)]
struct RetryState {
    date: String,
    retries_done: i64,
    next_at: i64,
}

/// 解析 HH:MM，返回当天的分钟数。格式非法时返回 None。
pub fn parse_hm(value: &str) -> Option<u32> {
    let (h, m) = value.split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    let hour: u32 = h.parse().ok()?;
    let minute: u32 = m.parse().ok()?;
    if hour > 23 || minute > 59 {
        return None;
    }
    Some(hour * 60 + minute)
}

pub fn spawn(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        log::info!("定时签到调度器已启动");
        loop {
            {
                let state = app.state::<AppState>();
                run_if_due(&app, &state).await;
            }
            let state = app.state::<AppState>();
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(TICK_SECS)) => {}
                _ = state.schedule_notify.notified() => {
                    log::info!("定时签到配置已变更，立即重新评估");
                }
            }
        }
    });
}

async fn run_if_due(app: &tauri::AppHandle, state: &AppState) {
    let enabled = read_setting(state, KEY_ENABLED)
        .map(|v| v != "0")
        .unwrap_or(true);
    let time = read_setting(state, KEY_TIME).unwrap_or_else(|| "09:00".into());
    let Some(schedule_minutes) = parse_hm(&time) else {
        log::warn!("定时签到时间格式非法: {time}");
        return;
    };

    let now = Local::now();
    let date = now.format("%Y-%m-%d").to_string();
    if !has_pending(state, &date) {
        return;
    }

    let retry = load_retry_state(state);
    let Some(kind) = decide(
        enabled,
        now.hour() * 60 + now.minute(),
        &date,
        now.timestamp(),
        schedule_minutes,
        &retry,
    ) else {
        return;
    };

    match kind {
        RunKind::Initial => log::info!("定时签到到点执行: time={time} date={date}"),
        RunKind::Retry => log::info!(
            "定时签到重试: 第 {}/{} 次 date={date}",
            retry.retries_done + 1,
            MAX_RETRIES
        ),
    }

    let results = crate::checkin::checkin_scheduled(state).await;
    if results.is_empty() {
        log::info!("定时签到无待处理账号，可能已被手动签到");
        clear_retry_state(state);
        return;
    }
    crate::checkin::notify_summary(app, &results);

    if !results.iter().any(|r| r.status == "failed") {
        clear_retry_state(state);
        return;
    }

    let done = if retry.date == date {
        retry.retries_done + 1
    } else {
        0
    };
    let _ = state.db.set_setting(KEY_RETRY_DATE, &date);
    let _ = state.db.set_setting(KEY_RETRY_COUNT, &done.to_string());
    if done < MAX_RETRIES {
        let next = now.timestamp() + RETRY_INTERVAL_SECS;
        let _ = state.db.set_setting(KEY_NEXT_RETRY_AT, &next.to_string());
        log::info!(
            "定时签到存在失败账号，{} 分钟后重试（{}/{}）",
            RETRY_INTERVAL_SECS / 60,
            done + 1,
            MAX_RETRIES
        );
    } else {
        let _ = state.db.set_setting(KEY_NEXT_RETRY_AT, "0");
        log::warn!("定时签到重试次数已用尽，当天不再自动重试");
    }
}

/// 是否仍有启用且不在冷却期的账号当天未签到成功
fn has_pending(state: &AppState, date: &str) -> bool {
    let now = chrono::Utc::now().timestamp();
    state
        .db
        .list_accounts()
        .unwrap_or_default()
        .into_iter()
        .filter(|a| a.enabled && !a.cooldown_until.map(|u| u > now).unwrap_or(false))
        .any(|a| match state.db.today_record(&a.id, date) {
            Ok(Some(r)) => r.status != "success" && r.status != "already",
            _ => true,
        })
}

fn decide(
    enabled: bool,
    now_minutes: u32,
    now_date: &str,
    now_ts: i64,
    schedule_minutes: u32,
    retry: &RetryState,
) -> Option<RunKind> {
    if !enabled || now_minutes < schedule_minutes {
        return None;
    }
    if retry.date == now_date {
        if retry.retries_done >= MAX_RETRIES {
            return None;
        }
        if now_ts < retry.next_at {
            return None;
        }
        return Some(RunKind::Retry);
    }
    Some(RunKind::Initial)
}

fn read_setting(state: &AppState, key: &str) -> Option<String> {
    state.db.get_setting(key).ok().flatten()
}

fn load_retry_state(state: &AppState) -> RetryState {
    RetryState {
        date: read_setting(state, KEY_RETRY_DATE).unwrap_or_default(),
        retries_done: read_setting(state, KEY_RETRY_COUNT)
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        next_at: read_setting(state, KEY_NEXT_RETRY_AT)
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
    }
}

fn clear_retry_state(state: &AppState) {
    let _ = state.db.remove_setting(KEY_RETRY_DATE);
    let _ = state.db.remove_setting(KEY_RETRY_COUNT);
    let _ = state.db.remove_setting(KEY_NEXT_RETRY_AT);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn retry(date: &str, done: i64, next_at: i64) -> RetryState {
        RetryState {
            date: date.into(),
            retries_done: done,
            next_at,
        }
    }

    #[test]
    fn parses_valid_time() {
        assert_eq!(parse_hm("09:00"), Some(540));
        assert_eq!(parse_hm("23:59"), Some(1439));
        assert_eq!(parse_hm("9:00"), None);
        assert_eq!(parse_hm("24:00"), None);
        assert_eq!(parse_hm("09:60"), None);
    }

    #[test]
    fn skips_before_time_or_disabled() {
        let r = RetryState::default();
        assert_eq!(decide(false, 600, "2026-12-02", 0, 540, &r), None);
        assert_eq!(decide(true, 539, "2026-12-02", 0, 540, &r), None);
    }

    #[test]
    fn runs_initial_after_time() {
        let r = RetryState::default();
        assert_eq!(
            decide(true, 540, "2026-12-02", 1000, 540, &r),
            Some(RunKind::Initial)
        );
    }

    #[test]
    fn waits_until_retry_due() {
        let r = retry("2026-12-02", 0, 2000);
        assert_eq!(decide(true, 600, "2026-12-02", 1999, 540, &r), None);
        assert_eq!(
            decide(true, 600, "2026-12-02", 2000, 540, &r),
            Some(RunKind::Retry)
        );
    }

    #[test]
    fn stops_after_max_retries_and_resets_next_day() {
        let r = retry("2026-12-02", MAX_RETRIES, 0);
        assert_eq!(decide(true, 600, "2026-12-02", 9999, 540, &r), None);
        assert_eq!(
            decide(true, 600, "2026-12-03", 9999, 540, &r),
            Some(RunKind::Initial)
        );
    }
}
