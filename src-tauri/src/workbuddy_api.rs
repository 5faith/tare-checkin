use serde_json::Value;
use std::time::Duration;

/// WorkBuddy 国内版接口基址与版本常量（升级只需调整这里）。
pub const DEFAULT_BASE: &str = "https://copilot.tencent.com";
pub const APP_VERSION: &str = "5.13.2";
pub const UA_PLAIN: &str = "WorkBuddy/5.13.2";
/// 签到两个接口在 5.12+ 使用桌面端 Electron UA。
pub const UA_CHECKIN: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) WorkBuddy/5.13.2 Chrome/138.0.7204.251 Electron/37.10.3 Safari/537.36";

const PATH_AUTH_STATE: &str = "/v2/plugin/auth/state";
const PATH_AUTH_TOKEN: &str = "/v2/plugin/auth/token";
const PATH_LOGIN_ACCOUNT: &str = "/v2/plugin/login/account";
const PATH_ACCOUNTS: &str = "/v2/plugin/accounts";
const PATH_REFRESH: &str = "/v2/plugin/auth/token/refresh";
pub const PATH_CHECKIN_STATUS: &str = "/v2/billing/meter/checkin-activity-status";
pub const PATH_CHECKIN_CLAIM: &str = "/v2/billing/meter/daily-checkin";
pub const PATH_RESOURCE_SUMMARY: &str = "/billing/meter/get-user-resource-summary";
const PATH_PAID_PACKAGES: &str = "/billing/meter/get-user-resource-paid-packages";
const PATH_FREE_PACKAGES: &str = "/billing/meter/get-user-resource-free-packages";
const PATH_ENTERPRISE_USAGE: &str = "/billing/meter/get-enterprise-user-usage";

const PAID_PACKAGE_CODES: [&str; 10] = [
    "TCACA_code_002_AkiJS3ZHF5",
    "TCACA_code_005_maRGyrHhw1",
    "TCACA_code_003_FAnt7lcmRT",
    "TCACA_code_023_4xbGhMrE6q",
    "TCACA_code_026_BaESVICNoi",
    "TCACA_code_027_0FCGVA6vSa",
    "TCACA_code_043_6oIkxT7Z0S",
    "TCACA_code_009_0XmEQc2xOf",
    "TCACA_code_038_OhvqZtiPKr",
    "TCACA_code_036_lupO5WgNdG",
];
const FREE_PACKAGE_CODES: [&str; 11] = [
    "TCACA_code_001_PqouKr6QWV",
    "TCACA_code_008_cfWoLwvjU4",
    "TCACA_code_035_ArVxJcGDsm",
    "TCACA_code_006_DbXS0lrypC",
    "TCACA_code_039_KRcQj7wUat",
    "TCACA_code_040_mi9rCYg46x",
    "TCACA_code_007_nzdH5h4Nl0",
    "TCACA_code_028_NtpWi0jzXs",
    "TCACA_code_037_WxOD3MpI2o",
    "TCACA_code_029_6wCGEWquYy",
    "TCACA_code_030_BjSt89qTvr",
];

const PAGE_SIZE: i64 = 200;
const MAX_PAGES: i64 = 10;

#[derive(Debug, Clone)]
pub struct WbError {
    pub http_status: Option<u16>,
    pub code: Option<i64>,
    pub message: String,
    /// 401 且 WWW-Authenticate 含 invalid_token，或刷新令牌被判定失效
    pub invalid_token: bool,
}

impl WbError {
    pub fn message(&self) -> String {
        self.message.clone()
    }
}

/// 调用计费/签到接口所需的账号上下文。
#[derive(Debug, Clone)]
pub struct WbCtx {
    pub access: String,
    pub uid: String,
    pub domain: String,
    pub enterprise_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct AuthState {
    pub state: String,
    pub auth_url: String,
}

#[derive(Debug, Clone, Default)]
pub struct TokenBundle {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub access_expires_at: Option<i64>,
    pub refresh_expires_at: Option<i64>,
    pub domain: Option<String>,
    pub token_type: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct LoginAccount {
    pub uid: String,
    pub nickname: Option<String>,
    pub phone_number: Option<String>,
    pub enterprise_id: Option<String>,
    pub enterprise_name: Option<String>,
    /// 登录接口返回的账号类型：personal / enterprise / ...
    pub account_type: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct AccountEntry {
    pub uid: String,
    pub enterprise_id: Option<String>,
    pub enterprise_name: Option<String>,
    pub account_type: Option<String>,
    pub last_login: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CheckinStatus {
    pub active: bool,
    pub today_checked_in: bool,
    pub today_credit: Option<f64>,
    pub daily_credit: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct CheckinClaim {
    pub credit: Option<f64>,
    pub streak_days: Option<i64>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct WbPackage {
    pub package_code: Option<String>,
    pub package_name: Option<String>,
    pub cycle_total_capacity: Option<f64>,
    pub cycle_used_capacity: Option<f64>,
    pub cycle_remain_capacity: Option<f64>,
    pub cycle_capacity_size_precise: Option<f64>,
    pub cycle_capacity_size: Option<f64>,
    pub cycle_capacity_remain_precise: Option<f64>,
    pub cycle_capacity_remain: Option<f64>,
    pub capacity_type: Option<String>,
    /// 毫秒时间戳
    pub deduction_end_time: Option<i64>,
    pub expired_time: Option<String>,
    pub cycle_end_time: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct CreditGroup {
    pub kind: Option<String>,
    pub cycle_total_capacity: Option<f64>,
    pub cycle_used_capacity: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct ResourceSummary {
    pub packages: Vec<WbPackage>,
    pub credit_groups: Vec<CreditGroup>,
    pub subscription_package_code: Option<String>,
    pub is_paid_user: bool,
}

#[derive(Debug, Clone, Default)]
pub struct EnterpriseUsage {
    pub limit_num: f64,
    pub credit: f64,
    pub cycle_start_time: Option<String>,
    pub cycle_reset_time: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageKind {
    Paid,
    Free,
}

fn opt_str(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

fn value_f64(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                t.parse::<f64>().ok()
            }
        }
        _ => None,
    }
}

fn value_i64(v: Option<&Value>) -> Option<i64> {
    match v {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Some(Value::String(s)) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

/// 把秒/毫秒时间戳统一为秒。
fn when_secs(v: Option<&Value>) -> Option<i64> {
    match v {
        Some(Value::Number(n)) => {
            let n = n.as_f64()?;
            if n <= 0.0 {
                None
            } else if n < 1e11 {
                Some(n as i64)
            } else {
                Some((n / 1000.0) as i64)
            }
        }
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                return None;
            }
            if let Ok(n) = t.parse::<f64>() {
                return when_secs(Some(&Value::from(n)));
            }
            chrono::DateTime::parse_from_rfc3339(t)
                .ok()
                .map(|d| d.timestamp())
        }
        _ => None,
    }
}

/// 解析 WorkBuddy 的北京时间字符串（`YYYY-MM-DD HH:MM:SS`，UTC+8）。
pub fn parse_beijing_time_secs(value: &str) -> Option<i64> {
    use chrono::TimeZone;
    let t = value.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(t, "%Y-%m-%d %H:%M:%S") {
        let offset = chrono::FixedOffset::east_opt(8 * 3600)?;
        return offset.from_local_datetime(&dt).single().map(|d| d.timestamp());
    }
    chrono::DateTime::parse_from_rfc3339(t).ok().map(|d| d.timestamp())
}

fn parse_token_bundle(data: &Value, now: i64) -> TokenBundle {
    let access = opt_str(data.get("accessToken").or_else(|| data.get("access_token"))).unwrap_or_default();
    let refresh = opt_str(data.get("refreshToken").or_else(|| data.get("refresh_token")));
    let access_exp = when_secs(data.get("expiresAt").or_else(|| data.get("expires_at"))).or_else(|| {
        value_i64(data.get("expiresIn").or_else(|| data.get("expires_in")))
            .filter(|v| *v > 0)
            .map(|v| now + v)
    });
    let refresh_exp = when_secs(
        data.get("refreshExpiresAt").or_else(|| data.get("refresh_expires_at")),
    )
    .or_else(|| {
        value_i64(data.get("refreshExpiresIn").or_else(|| data.get("refresh_expires_in")))
            .filter(|v| *v > 0)
            .map(|v| now + v)
    })
    .or_else(|| refresh.as_deref().and_then(crate::jwt::expires_at));
    TokenBundle {
        access_token: access,
        refresh_token: refresh,
        access_expires_at: access_exp,
        refresh_expires_at: refresh_exp,
        domain: opt_str(data.get("domain")),
        token_type: opt_str(data.get("tokenType").or_else(|| data.get("token_type"))),
    }
}

fn parse_login_account(data: &Value) -> LoginAccount {
    LoginAccount {
        uid: opt_str(data.get("uid").or_else(|| data.get("userId"))).unwrap_or_default(),
        nickname: opt_str(data.get("nickname")),
        phone_number: opt_str(data.get("phoneNumber").or_else(|| data.get("phone_number"))),
        enterprise_id: opt_str(data.get("enterpriseId").or_else(|| data.get("enterprise_id"))),
        enterprise_name: opt_str(data.get("enterpriseName").or_else(|| data.get("enterprise_name"))),
        account_type: opt_str(data.get("type").or_else(|| data.get("accountType"))),
    }
}

fn parse_account_entry(v: &Value) -> AccountEntry {
    AccountEntry {
        uid: opt_str(v.get("uid")).unwrap_or_default(),
        enterprise_id: opt_str(v.get("enterpriseId").or_else(|| v.get("enterprise_id"))),
        enterprise_name: opt_str(v.get("enterpriseName").or_else(|| v.get("enterprise_name"))),
        account_type: opt_str(v.get("type").or_else(|| v.get("accountType"))),
        last_login: v.get("lastLogin").and_then(Value::as_bool).unwrap_or(false),
    }
}

fn parse_package(v: &Value) -> WbPackage {
    WbPackage {
        package_code: opt_str(v.get("PackageCode").or_else(|| v.get("packageCode"))),
        package_name: opt_str(v.get("PackageName").or_else(|| v.get("packageName"))),
        cycle_total_capacity: value_f64(v.get("CycleTotalCapacity")),
        cycle_used_capacity: value_f64(v.get("CycleUsedCapacity")),
        cycle_remain_capacity: value_f64(v.get("CycleRemainCapacity")),
        cycle_capacity_size_precise: value_f64(v.get("CycleCapacitySizePrecise")),
        cycle_capacity_size: value_f64(v.get("CycleCapacitySize")),
        cycle_capacity_remain_precise: value_f64(v.get("CycleCapacityRemainPrecise")),
        cycle_capacity_remain: value_f64(v.get("CycleCapacityRemain")),
        capacity_type: opt_str(v.get("CapacityType").or_else(|| v.get("capacityType"))),
        deduction_end_time: value_i64(v.get("DeductionEndTime").or_else(|| v.get("deductionEndTime"))),
        expired_time: opt_str(v.get("ExpiredTime").or_else(|| v.get("expiredTime"))),
        cycle_end_time: opt_str(v.get("CycleEndTime").or_else(|| v.get("cycleEndTime"))),
    }
}

fn parse_resource_summary(data: &Value) -> ResourceSummary {
    let packages = data
        .get("Packages")
        .and_then(Value::as_array)
        .map(|list| list.iter().map(parse_package).collect())
        .unwrap_or_default();
    let credit_groups = data
        .get("CreditGroups")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .map(|g| CreditGroup {
                    kind: opt_str(g.get("Kind").or_else(|| g.get("kind"))),
                    cycle_total_capacity: value_f64(g.get("CycleTotalCapacity")),
                    cycle_used_capacity: value_f64(g.get("CycleUsedCapacity")),
                })
                .collect()
        })
        .unwrap_or_default();
    ResourceSummary {
        packages,
        credit_groups,
        subscription_package_code: opt_str(
            data.get("SubscriptionPackageCode").or_else(|| data.get("subscriptionPackageCode")),
        ),
        is_paid_user: data
            .get("IsPaidUser")
            .or_else(|| data.get("isPaidUser"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
    }
}

fn parse_enterprise_usage(data: &Value) -> EnterpriseUsage {
    EnterpriseUsage {
        limit_num: value_f64(data.get("limitNum").or_else(|| data.get("limit_num"))).unwrap_or(0.0),
        credit: value_f64(data.get("credit")).unwrap_or(0.0),
        cycle_start_time: opt_str(data.get("cycleStartTime").or_else(|| data.get("cycle_start_time"))),
        cycle_reset_time: opt_str(data.get("cycleResetTime").or_else(|| data.get("cycle_reset_time"))),
    }
}

/// 刷新令牌是否被 WorkBuddy 判定为彻底失效（需要重新登录）。
pub fn refresh_token_gone(e: &WbError) -> bool {
    let said = e.message.to_ascii_lowercase();
    said.contains("invalid_grant")
        || ((e.code == Some(12153) || e.http_status == Some(401)) && said.contains("revoked"))
}

fn is_cloud_hosted(domain: &str) -> bool {
    const IOA: [&str; 2] = ["tencent.sso.copilot.tencent.com", "tencent.sso.codebuddy.cn"];
    if IOA.contains(&domain) {
        return false;
    }
    let valid_label = |label: &str| !label.is_empty() && label.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    let suffix_match = |suffix: &str| -> bool {
        domain
            .strip_suffix(suffix)
            .map(|prefix| valid_label(prefix.trim_end_matches('.')) && !prefix.contains('.'))
            .unwrap_or(false)
    };
    suffix_match(".sso.copilot.tencent.com")
        || suffix_match(".copilot.qq.com")
        || suffix_match(".sso.codebuddy.cn")
}

fn body_snippet(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut s: String = trimmed.chars().take(200).collect();
    if trimmed.chars().count() > 200 {
        s.push('…');
    }
    s
}

#[derive(Clone)]
pub struct WorkBuddyApi {
    client: reqwest::Client,
    base: String,
}

impl WorkBuddyApi {
    pub fn new() -> Self {
        Self::with_base(DEFAULT_BASE.into())
    }

    pub fn with_base(base: String) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("http client");
        Self { client, base }
    }

    fn endpoint_for(&self, domain: &str) -> String {
        let d = domain.trim().to_ascii_lowercase();
        if is_cloud_hosted(&d) {
            format!("https://{d}")
        } else {
            self.base.clone()
        }
    }

    fn default_domain(&self) -> String {
        url::Url::parse(&self.base)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_else(|| "copilot.tencent.com".into())
    }

    async fn call(
        &self,
        method: reqwest::Method,
        path: &str,
        headers: &[(&str, String)],
        body: Option<Value>,
    ) -> Result<Value, WbError> {
        let url = format!("{}{}", self.base, path);
        let mut req = self
            .client
            .request(method, url)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .header("User-Agent", UA_PLAIN);
        for (k, v) in headers {
            req = req.header(*k, v.as_str());
        }
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req.send().await.map_err(|e| WbError {
            http_status: None,
            code: None,
            message: crate::logging::reqwest_error(&e),
            invalid_token: false,
        })?;
        let status = resp.status().as_u16();
        let www_auth = resp
            .headers()
            .get("www-authenticate")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let text = resp.text().await.map_err(|e| WbError {
            http_status: Some(status),
            code: None,
            message: crate::logging::reqwest_error(&e),
            invalid_token: false,
        })?;
        let env: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        let code = value_i64(env.get("code"));
        let msg = opt_str(env.get("msg"))
            .or_else(|| opt_str(env.get("message")))
            .or_else(|| opt_str(env.pointer("/error/message")));
        if status >= 400 {
            let message = msg.unwrap_or_else(|| {
                let s = body_snippet(&text);
                if s.is_empty() { format!("HTTP {status}") } else { s }
            });
            return Err(WbError {
                http_status: Some(status),
                code,
                message,
                invalid_token: status == 401 && www_auth.to_ascii_lowercase().contains("invalid_token"),
            });
        }
        if let Some(c) = code.filter(|c| *c != 0) {
            return Err(WbError {
                http_status: Some(status),
                code: Some(c),
                message: msg.unwrap_or_else(|| format!("error {c}")),
                invalid_token: false,
            });
        }
        Ok(env.get("data").cloned().unwrap_or(Value::Null))
    }

    pub async fn auth_state(&self) -> Result<AuthState, WbError> {
        let data = self
            .call(
                reqwest::Method::POST,
                &format!("{PATH_AUTH_STATE}?platform=workbuddy"),
                &[
                    ("X-No-Authorization", "true".into()),
                    ("X-No-User-Id", "true".into()),
                    ("X-No-Enterprise-Id", "true".into()),
                    ("X-No-Department-Info", "true".into()),
                ],
                Some(serde_json::json!({})),
            )
            .await?;
        Ok(AuthState {
            state: opt_str(data.get("state")).unwrap_or_default(),
            auth_url: opt_str(data.get("authUrl").or_else(|| data.get("auth_url"))).unwrap_or_default(),
        })
    }

    pub async fn auth_token(&self, state: &str) -> Result<TokenBundle, WbError> {
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("state", state)
            .finish();
        let data = self
            .call(reqwest::Method::GET, &format!("{PATH_AUTH_TOKEN}?{query}"), &[], None)
            .await?;
        Ok(parse_token_bundle(&data, chrono::Utc::now().timestamp()))
    }

    pub async fn login_account(&self, state: &str, access: &str, domain: &str) -> Result<LoginAccount, WbError> {
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("state", state)
            .finish();
        let data = self
            .call(
                reqwest::Method::GET,
                &format!("{PATH_LOGIN_ACCOUNT}?{query}"),
                &[
                    ("Authorization", format!("Bearer {access}")),
                    ("X-Domain", domain.to_string()),
                    ("X-No-User-Id", "true".into()),
                    ("X-No-Enterprise-Id", "true".into()),
                ],
                None,
            )
            .await?;
        Ok(parse_login_account(&data))
    }

    pub async fn accounts(
        &self,
        access: &str,
        domain: &str,
        _enterprise_id: Option<&str>,
    ) -> Result<Vec<AccountEntry>, WbError> {
        let data = self
            .call(
                reqwest::Method::GET,
                PATH_ACCOUNTS,
                &[
                    ("Authorization", format!("Bearer {access}")),
                    ("X-Domain", domain.to_string()),
                ],
                None,
            )
            .await?;
        Ok(data
            .get("accounts")
            .and_then(Value::as_array)
            .map(|list| list.iter().map(parse_account_entry).collect())
            .unwrap_or_default())
    }

    pub async fn refresh(
        &self,
        refresh: &str,
        domain: &str,
        enterprise_id: Option<&str>,
    ) -> Result<TokenBundle, WbError> {
        let mut headers = vec![
            ("X-Refresh-Token", refresh.to_string()),
            ("X-Auth-Refresh-Source", "plugin".into()),
            ("X-Domain", if domain.trim().is_empty() { self.default_domain() } else { domain.to_string() }),
        ];
        if let Some(id) = enterprise_id.map(str::trim).filter(|s| !s.is_empty()) {
            headers.push(("X-Enterprise-Id", id.to_string()));
            headers.push(("X-Tenant-Id", id.to_string()));
        }
        match self
            .call(reqwest::Method::POST, PATH_REFRESH, &headers, Some(serde_json::json!({})))
            .await
        {
            Ok(data) => Ok(parse_token_bundle(&data, chrono::Utc::now().timestamp())),
            Err(mut e) => {
                let gone = refresh_token_gone(&e);
                e.invalid_token = gone;
                Err(e)
            }
        }
    }

    /// 调用计费/签到接口，按路径选择 UA、Accept-Language 与端点。
    pub async fn meter(&self, ctx: &WbCtx, path: &str, body: Value) -> Result<Value, WbError> {
        let endpoint = self.endpoint_for(&ctx.domain);
        let url = format!("{endpoint}{path}");
        let is_checkin = path == PATH_CHECKIN_STATUS || path == PATH_CHECKIN_CLAIM;
        let is_resource = path == PATH_RESOURCE_SUMMARY
            || path == PATH_PAID_PACKAGES
            || path == PATH_FREE_PACKAGES
            || path == PATH_ENTERPRISE_USAGE;
        let ua = if is_checkin { UA_CHECKIN } else { UA_PLAIN };
        let mut req = self
            .client
            .post(url)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .header("User-Agent", ua)
            .header("Authorization", format!("Bearer {}", ctx.access))
            .header("X-User-Id", ctx.uid.clone())
            .header("X-Domain", ctx.domain.clone())
            .header("X-Product", "SaaS")
            .header("X-IDE-Type", "WorkBuddy");
        if is_resource {
            req = req.header("Accept-Language", "zh");
        }
        if let Some(id) = ctx.enterprise_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            req = req.header("X-Enterprise-Id", id).header("X-Tenant-Id", id);
        }
        let resp = req.json(&body).send().await.map_err(|e| WbError {
            http_status: None,
            code: None,
            message: crate::logging::reqwest_error(&e),
            invalid_token: false,
        })?;
        let status = resp.status().as_u16();
        let www_auth = resp
            .headers()
            .get("www-authenticate")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let text = resp.text().await.map_err(|e| WbError {
            http_status: Some(status),
            code: None,
            message: crate::logging::reqwest_error(&e),
            invalid_token: false,
        })?;
        let env: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        let code = value_i64(env.get("code"));
        let msg = opt_str(env.get("msg"))
            .or_else(|| opt_str(env.get("message")))
            .or_else(|| opt_str(env.pointer("/error/message")));
        if status >= 400 {
            let message = msg.unwrap_or_else(|| {
                let s = body_snippet(&text);
                if s.is_empty() { format!("HTTP {status}") } else { s }
            });
            return Err(WbError {
                http_status: Some(status),
                code,
                message,
                invalid_token: status == 401 && www_auth.to_ascii_lowercase().contains("invalid_token"),
            });
        }
        if let Some(c) = code.filter(|c| *c != 0) {
            return Err(WbError {
                http_status: Some(status),
                code: Some(c),
                message: msg.unwrap_or_else(|| format!("error {c}")),
                invalid_token: false,
            });
        }
        Ok(env.get("data").cloned().unwrap_or(Value::Null))
    }

    pub async fn checkin_status(&self, ctx: &WbCtx) -> Result<CheckinStatus, WbError> {
        let data = self.meter(ctx, PATH_CHECKIN_STATUS, serde_json::json!({})).await?;
        Ok(CheckinStatus {
            active: data.get("active").and_then(Value::as_bool).unwrap_or(false),
            today_checked_in: data
                .get("today_checked_in")
                .or_else(|| data.get("todayCheckedIn"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
            today_credit: value_f64(data.get("today_credit").or_else(|| data.get("todayCredit"))),
            daily_credit: value_f64(data.get("daily_credit").or_else(|| data.get("dailyCredit"))),
        })
    }

    pub async fn daily_checkin(&self, ctx: &WbCtx) -> Result<CheckinClaim, WbError> {
        let data = self.meter(ctx, PATH_CHECKIN_CLAIM, serde_json::json!({})).await?;
        Ok(CheckinClaim {
            credit: value_f64(data.get("credit")),
            streak_days: value_i64(data.get("streak_days").or_else(|| data.get("streakDays"))),
            message: opt_str(data.get("message")),
        })
    }

    pub async fn resource_summary(&self, ctx: &WbCtx) -> Result<ResourceSummary, WbError> {
        let data = self.meter(ctx, PATH_RESOURCE_SUMMARY, serde_json::json!({})).await?;
        Ok(parse_resource_summary(&data))
    }

    pub async fn resource_packages(&self, ctx: &WbCtx, kind: PackageKind) -> Result<Vec<WbPackage>, WbError> {
        let now = chrono::Utc::now();
        let offset = chrono::FixedOffset::east_opt(8 * 3600).unwrap();
        let day = now.with_timezone(&offset).format("%Y-%m-%d").to_string();
        let path = match kind {
            PackageKind::Paid => PATH_PAID_PACKAGES,
            PackageKind::Free => PATH_FREE_PACKAGES,
        };
        let mut out = Vec::new();
        for page in 1..=MAX_PAGES {
            let body = match kind {
                PackageKind::Paid => serde_json::json!({
                    "PageNumber": page,
                    "PageSize": PAGE_SIZE,
                    "Status": [0, 3],
                    "PackageCodes": PAID_PACKAGE_CODES,
                    "NeedRenewInfo": true
                }),
                PackageKind::Free => serde_json::json!({
                    "PageNumber": page,
                    "PageSize": PAGE_SIZE,
                    "Status": [0, 3],
                    "PackageCodes": FREE_PACKAGE_CODES,
                    "SlicePeriodStartTime": format!("{day} 00:00:00"),
                    "SlicePeriodEndTime": format!("{day} 23:59:59")
                }),
            };
            let data = self.meter(ctx, path, body).await?;
            let got: Vec<WbPackage> = data
                .get("Accounts")
                .and_then(Value::as_array)
                .map(|list| list.iter().map(parse_package).collect())
                .unwrap_or_default();
            let total_count = value_i64(data.get("TotalCount")).unwrap_or(0);
            let got_len = got.len();
            out.extend(got);
            if got_len < PAGE_SIZE as usize || out.len() as i64 >= total_count {
                break;
            }
        }
        Ok(out)
    }

    pub async fn enterprise_usage(&self, ctx: &WbCtx) -> Result<EnterpriseUsage, WbError> {
        let data = self.meter(ctx, PATH_ENTERPRISE_USAGE, serde_json::json!({})).await?;
        Ok(parse_enterprise_usage(&data))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{header, header_regex, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn parses_token_bundle_seconds_and_millis() {
        let data = serde_json::json!({
            "accessToken": "a",
            "refreshToken": "r",
            "expiresAt": 1_800_000_000_000i64,
            "refreshExpiresIn": 3600,
            "domain": "copilot.tencent.com"
        });
        let b = parse_token_bundle(&data, 1000);
        assert_eq!(b.access_token, "a");
        assert_eq!(b.refresh_token.as_deref(), Some("r"));
        assert_eq!(b.access_expires_at, Some(1_800_000_000));
        assert_eq!(b.refresh_expires_at, Some(4600));
        assert_eq!(b.domain.as_deref(), Some("copilot.tencent.com"));
    }

    #[test]
    fn parses_beijing_time() {
        assert_eq!(parse_beijing_time_secs("2026-12-31 00:00:00"), Some(1798646400));
    }

    #[test]
    fn detects_cloud_hosted_domains() {
        assert!(is_cloud_hosted("acme.sso.copilot.tencent.com"));
        assert!(is_cloud_hosted("acme.copilot.qq.com"));
        assert!(is_cloud_hosted("acme.sso.codebuddy.cn"));
        assert!(!is_cloud_hosted("tencent.sso.copilot.tencent.com"));
        assert!(!is_cloud_hosted("copilot.tencent.com"));
        assert!(!is_cloud_hosted("evil.com/x"));
    }

    #[tokio::test]
    async fn auth_state_and_token_login_flow() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v2/plugin/auth/state"))
            .and(query_param("platform", "workbuddy"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 0, "data": {"state": "s1", "authUrl": "https://auth.example/login"}
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/v2/plugin/auth/token"))
            .and(query_param("state", "s1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 0, "data": {"accessToken": "acc", "refreshToken": "ref", "expiresIn": 60}
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/v2/plugin/login/account"))
            .and(query_param("state", "s1"))
            .and(header("authorization", "Bearer acc"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 0,
                "data": {"uid": 12345, "nickname": "小明", "enterpriseId": "ent1", "enterpriseName": "团队", "type": "enterprise"}
            })))
            .mount(&server)
            .await;
        let api = WorkBuddyApi::with_base(server.uri());
        let state = api.auth_state().await.unwrap();
        assert_eq!(state.state, "s1");
        let token = api.auth_token("s1").await.unwrap();
        assert_eq!(token.access_token, "acc");
        let who = api.login_account("s1", "acc", "copilot.tencent.com").await.unwrap();
        assert_eq!(who.uid, "12345");
        assert_eq!(who.nickname.as_deref(), Some("小明"));
        assert_eq!(who.enterprise_id.as_deref(), Some("ent1"));
    }

    #[tokio::test]
    async fn refresh_marks_invalid_grant_as_gone() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v2/plugin/auth/token/refresh"))
            .and(header("x-refresh-token", "old"))
            .and(header("x-auth-refresh-source", "plugin"))
            .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({
                "code": 12153, "msg": "refresh token failed: invalid_grant: Invalid refresh token"
            })))
            .mount(&server)
            .await;
        let api = WorkBuddyApi::with_base(server.uri());
        let err = api.refresh("old", "copilot.tencent.com", None).await.unwrap_err();
        assert!(err.invalid_token);
        assert!(refresh_token_gone(&err));
    }

    #[tokio::test]
    async fn meter_checkin_maps_status_and_claim() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(PATH_CHECKIN_STATUS))
            .and(header_regex("user-agent", &regex::escape(UA_CHECKIN)))
            .and(header("x-user-id", "u1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 0, "data": {"active": true, "today_checked_in": false, "daily_credit": 50}
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path(PATH_CHECKIN_CLAIM))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 0, "data": {"credit": 50, "streak_days": 3}
            })))
            .mount(&server)
            .await;
        let api = WorkBuddyApi::with_base(server.uri());
        let ctx = WbCtx {
            access: "acc".into(),
            uid: "u1".into(),
            domain: "copilot.tencent.com".into(),
            enterprise_id: Some("ent".into()),
        };
        let status = api.checkin_status(&ctx).await.unwrap();
        assert!(status.active);
        assert!(!status.today_checked_in);
        assert_eq!(status.daily_credit, Some(50.0));
        let claim = api.daily_checkin(&ctx).await.unwrap();
        assert_eq!(claim.credit, Some(50.0));
        assert_eq!(claim.streak_days, Some(3));
    }

    #[tokio::test]
    async fn resource_summary_and_packages_parse() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(PATH_RESOURCE_SUMMARY))
            .and(header("accept-language", "zh"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 0,
                "data": {
                    "IsPaidUser": true,
                    "SubscriptionPackageCode": "TCACA_code_002_AkiJS3ZHF5",
                    "CreditGroups": [
                        {"Kind": "plan_base", "CycleTotalCapacity": "500", "CycleUsedCapacity": "120"},
                        {"Kind": "addon", "CycleTotalCapacity": 50, "CycleUsedCapacity": 10}
                    ],
                    "Packages": []
                }
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path(PATH_PAID_PACKAGES))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 0,
                "data": {
                    "TotalCount": 1,
                    "Accounts": [{
                        "PackageCode": "TCACA_code_002_AkiJS3ZHF5",
                        "PackageName": "Pro 月度",
                        "CycleCapacitySizePrecise": "500",
                        "CycleCapacityRemainPrecise": "380",
                        "DeductionEndTime": 1798646400000i64
                    }]
                }
            })))
            .mount(&server)
            .await;
        let api = WorkBuddyApi::with_base(server.uri());
        let ctx = WbCtx {
            access: "acc".into(),
            uid: "u1".into(),
            domain: "copilot.tencent.com".into(),
            enterprise_id: None,
        };
        let summary = api.resource_summary(&ctx).await.unwrap();
        assert_eq!(summary.credit_groups.len(), 2);
        assert_eq!(summary.credit_groups[0].cycle_total_capacity, Some(500.0));
        let packs = api.resource_packages(&ctx, PackageKind::Paid).await.unwrap();
        assert_eq!(packs.len(), 1);
        assert_eq!(packs[0].package_name.as_deref(), Some("Pro 月度"));
        assert_eq!(packs[0].cycle_capacity_remain_precise, Some(380.0));
        assert_eq!(packs[0].deduction_end_time, Some(1798646400000));
    }
}
