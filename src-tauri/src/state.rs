use crate::db::Db;
use crate::trae_api::TraeApi;
use crate::workbuddy_api::WorkBuddyApi;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

pub struct AppState {
    /// 供静默重登等场景创建窗口、发送通知使用
    pub app: tauri::AppHandle,
    pub db: Db,
    pub api: TraeApi,
    pub wb_api: WorkBuddyApi,
    pub checkin_lock: tokio::sync::Mutex<()>,
    /// 定时签到配置变更时唤醒调度器，立即重新评估
    pub schedule_notify: tokio::sync::Notify,
}

static ACCOUNT_LOCKS: OnceLock<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> = OnceLock::new();
static SILENT_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

/// 同一账号的令牌刷新串行执行，避免并发消费轮换 refresh token。
pub fn account_lock(account_id: &str) -> Arc<tokio::sync::Mutex<()>> {
    let map = ACCOUNT_LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    guard
        .entry(account_id.to_string())
        .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
        .clone()
}

/// 静默重登窗口全局互斥，避免 Trae 与 WorkBuddy 的隐藏窗口互相争用 WebView 登录态。
pub fn silent_lock() -> &'static tokio::sync::Mutex<()> {
    SILENT_LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}
