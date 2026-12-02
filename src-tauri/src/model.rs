use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub uid: String,
    pub remark: String,
    /// Trae 资料接口返回的账号昵称，仅作展示；拉取失败时为 None
    pub nickname: Option<String>,
    pub device_id: String,
    pub enabled: bool,
    pub created_at: i64,
    pub last_login_at: Option<i64>,
    pub last_refresh_at: Option<i64>,
    pub last_status: String,
    pub cooldown_until: Option<i64>,
    pub last_message: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AccountView {
    pub id: String,
    pub remark: String,
    pub nickname: Option<String>,
    pub enabled: bool,
    pub last_status: String,
    pub today_status: Option<String>,
    pub today_credits: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct CheckinResult {
    pub account_id: String,
    pub remark: String,
    pub status: String,
    pub credits: f64,
    pub error_code: Option<String>,
    pub message: Option<String>,
}

/// 用量看板返回给前端的聚合结果。
#[derive(Debug, Clone, Serialize)]
pub struct UsageSummary {
    pub range: String,
    pub total_credits: f64,
    pub session_count: u32,
    /// 仅 7 天/30 天范围提供；今日为 None
    pub avg_daily_credits: Option<f64>,
    pub tokens: TokenUsage,
    pub buckets: Vec<UsageBucket>,
    pub models: Vec<ModelUsage>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct TokenUsage {
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct UsageBucket {
    /// 今日为小时（00、01…），7/30 天为日期（MM-DD）
    pub label: String,
    pub credits: f64,
    pub sessions: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelUsage {
    pub name: String,
    pub credits: f64,
    pub sessions: u32,
}

#[derive(Debug, Serialize)]
pub struct RecordView {
    pub date: String,
    pub status: String,
    pub credits: f64,
    pub error_code: Option<String>,
    pub message: Option<String>,
    /// 签到来源：manual（手动）/ scheduled（定时）
    pub source: String,
}
