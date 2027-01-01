use crate::trae_api::CreditPack;
use serde::{Deserialize, Serialize};

pub const ACCOUNT_TYPE_TRAE: &str = "trae";
pub const ACCOUNT_TYPE_WORKBUDDY: &str = "workbuddy";

/// 账号所属服务类型；旧数据与未知值统一按 Trae 处理。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountType {
    Trae,
    Workbuddy,
}

impl AccountType {
    pub fn as_str(&self) -> &'static str {
        match self {
            AccountType::Trae => ACCOUNT_TYPE_TRAE,
            AccountType::Workbuddy => ACCOUNT_TYPE_WORKBUDDY,
        }
    }

    /// 解析前端/数据库中的类型字符串；未知值记录 warn 并按 Trae 兼容处理。
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            ACCOUNT_TYPE_WORKBUDDY => AccountType::Workbuddy,
            ACCOUNT_TYPE_TRAE | "" => AccountType::Trae,
            other => {
                log::warn!("未知账号类型 {other}，按 trae 处理");
                AccountType::Trae
            }
        }
    }
}

impl Default for AccountType {
    fn default() -> Self {
        AccountType::Trae
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub uid: String,
    pub remark: String,
    /// Trae 资料接口返回的账号昵称 / WorkBuddy 登录展示名，仅作展示；失败时为 None
    pub nickname: Option<String>,
    pub device_id: String,
    pub enabled: bool,
    pub created_at: i64,
    pub last_login_at: Option<i64>,
    pub last_refresh_at: Option<i64>,
    pub last_status: String,
    pub cooldown_until: Option<i64>,
    pub last_message: Option<String>,
    pub account_type: AccountType,
    pub enterprise_id: Option<String>,
    pub domain: Option<String>,
    pub access_expires_at: Option<i64>,
    pub refresh_expires_at: Option<i64>,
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
    pub account_type: AccountType,
    /// 冷却结束的 Unix 秒时间戳；前端据此显示剩余时间并在到点后自动恢复
    pub cooldown_until: Option<i64>,
    /// 最近一次失败的服务端原文，供前端悬停展示与排障
    pub last_message: Option<String>,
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

/// 登录时提交的账号基础信息（不含加密凭据）。
#[derive(Debug, Clone)]
pub struct NewAccount {
    pub account_type: AccountType,
    pub uid: String,
    pub remark: String,
    pub nickname: Option<String>,
    pub enterprise_id: Option<String>,
    pub domain: Option<String>,
    pub device_id: String,
    pub machine_id: Option<String>,
    pub enabled: bool,
    /// 登录前预分配的账号 ID，让该账号的 WebView 数据目录与账号一一对应；
    /// 为空时由数据库随机生成。
    pub id: Option<String>,
}

/// 登录时提交的凭据明文，由 `db::save_login` 统一加密落库。
#[derive(Debug, Clone)]
pub struct NewCredentials {
    pub access: String,
    pub session: String,
    pub refresh: Option<String>,
    pub access_expires_at: Option<i64>,
    pub refresh_expires_at: Option<i64>,
    /// Trae 设备绑定续期使用的 ECDSA P-256 私钥（PKCS8 PEM 明文）
    pub device_key: Option<String>,
}

/// 解密后的账号凭据，供领域层调用第三方接口使用。
#[derive(Debug, Clone)]
pub struct Credentials {
    pub access: String,
    pub session: String,
    pub refresh: Option<String>,
    pub access_expires_at: Option<i64>,
    pub refresh_expires_at: Option<i64>,
    pub domain: Option<String>,
    pub enterprise_id: Option<String>,
    pub machine_id: Option<String>,
    pub device_key: Option<String>,
}

/// 用量看板返回给前端的聚合结果。
#[derive(Debug, Clone, Serialize)]
pub struct UsageSummary {
    pub range: String,
    pub total_credits: f64,
    /// 项目数（首层聚合条数）
    pub project_count: u32,
    /// 仅 7 天/30 天范围提供；今日为 None
    pub avg_daily_credits: Option<f64>,
    pub buckets: Vec<UsageBucket>,
    pub models: Vec<ModelUsage>,
    /// 是否提供按日/按模型明细；WorkBuddy 无明细接口时为 false
    pub detail_available: bool,
    pub notice: Option<String>,
    pub quota: Option<QuotaOverview>,
    /// WorkBuddy 额度概览使用的套餐分布
    pub quota_packages: Vec<CreditPack>,
}

/// WorkBuddy 当前周期额度概览。
#[derive(Debug, Clone, Serialize)]
pub struct QuotaOverview {
    pub plan: Option<String>,
    pub used: f64,
    pub total: f64,
    pub remaining: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct UsageBucket {
    /// 今日为小时（00、01…），7/30 天为日期（MM-DD）
    pub label: String,
    pub credits: f64,
    pub projects: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelUsage {
    pub name: String,
    pub credits: f64,
    pub projects: u32,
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
