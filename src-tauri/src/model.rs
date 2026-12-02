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

#[derive(Debug, Serialize)]
pub struct RecordView {
    pub date: String,
    pub status: String,
    pub credits: f64,
    pub error_code: Option<String>,
    pub message: Option<String>,
}
