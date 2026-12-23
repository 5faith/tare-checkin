use crate::db::Db;
use crate::trae_api::TraeApi;

pub struct AppState {
    /// 供静默重登等场景创建窗口、发送通知使用
    pub app: tauri::AppHandle,
    pub db: Db,
    pub api: TraeApi,
    pub checkin_lock: tokio::sync::Mutex<()>,
    /// 定时签到配置变更时唤醒调度器，立即重新评估
    pub schedule_notify: tokio::sync::Notify,
}
