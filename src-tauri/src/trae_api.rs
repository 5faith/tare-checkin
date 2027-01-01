use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Debug, Deserialize)]
pub struct ApiStatus {
    #[serde(default)]
    pub enable: bool,
    #[serde(default)]
    pub checked_in: bool,
    #[serde(default)]
    pub credits: f64,
    #[serde(default)]
    pub extra_credits: f64,
    #[serde(default)]
    pub code: i64,
    #[serde(default)]
    pub message: Option<String>,
}

/// 一笔历史积分记录，对应 Trae 网页“历史积分明细”的一行。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditPack {
    pub title: String,
    pub expire_time: i64,
    pub total: f64,
    pub used: f64,
}

/// 官方用量接口（网页版看板同源）中的一条首层聚合记录。
/// 只保留看板需要的字段，响应中的其他隐私内容不进入结构体。
#[derive(Debug, Default, Deserialize)]
pub struct PrimaryUsageItem {
    /// 聚合标识是字符串哈希，不是数字
    #[serde(default)]
    pub primary_aggregation_id: String,
    #[serde(default)]
    pub primary_aggregation_type: i64,
    #[serde(default)]
    pub primary_display_name: String,
    #[serde(default)]
    pub source_product: i64,
    /// 该聚合项的积分消耗
    #[serde(default)]
    pub usage_amount: f64,
    /// 最近一次发生时间（毫秒）
    #[serde(default)]
    pub last_occurred_at: i64,
    #[serde(default)]
    pub models: Vec<UsageModel>,
}

#[derive(Debug, Deserialize)]
pub struct UsageModel {
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub model_display_name: String,
}

impl UsageModel {
    /// 优先展示可读名称，缺失时回退到模型标识
    pub fn display(&self) -> &str {
        let name = self.model_display_name.trim();
        if name.is_empty() {
            self.model.trim()
        } else {
            name
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct PrimaryUsagePage {
    /// 仅首页返回；翻页响应没有该字段
    #[serde(default)]
    pub total: u32,
    #[serde(default)]
    pub has_more: bool,
    #[serde(default)]
    pub next_cursor: Option<String>,
    #[serde(default)]
    pub items: Vec<PrimaryUsageItem>,
}

/// 首层聚合下的明细记录，用于按小时分布。
/// 明细里的 secondary_display_name 是提问内容，刻意不进结构体。
#[derive(Debug, Default, Deserialize)]
pub struct UsageDetailItem {
    #[serde(default)]
    pub usage_amount: f64,
    #[serde(default)]
    pub first_occurred_at: i64,
    #[serde(default)]
    pub last_occurred_at: i64,
}

#[derive(Debug, Deserialize)]
pub struct UsageDetailPage {
    #[serde(default)]
    pub total: u32,
    #[serde(default)]
    pub has_more: bool,
    #[serde(default)]
    pub next_cursor: Option<String>,
    #[serde(default)]
    pub items: Vec<UsageDetailItem>,
}

/// Trae 账号资料，目前只取展示用的昵称。
#[derive(Debug, Default)]
pub struct UserProfile {
    pub nickname: Option<String>,
}

#[derive(Debug)]
pub struct ApiError {
    pub http_status: Option<u16>,
    pub code: Option<i64>,
    pub message: String,
}

pub struct TraeApi {
    client: reqwest::Client,
    base: String,
}

/// 签到请求来源标识（官方枚举：0=官网 1=IDE 2=Lite 3=SoloWeb ...）。
/// 实测缺少该字段时领取接口会返回 9074（ErrWorkRiskControlBanned，风控拦截）。
const REQ_SOURCE_IDE: i64 = 1;

/// 统一记录接口响应概要：HTTP 状态、业务码、消息、顶层字段名与耗时。
/// 只记录结构不记录数据，便于后续对比官方接口变更，同时避免把 JWT、积分明细等写入日志。
fn log_response(op: &str, path: &str, http: u16, value: &serde_json::Value, elapsed: Duration) {
    let code = value
        .get("code")
        .and_then(|v| v.as_i64())
        .or_else(|| {
            value
                .pointer("/ResponseMetadata/Error/Code")
                .and_then(|v| v.as_str())
                .and_then(|s| s.parse().ok())
        });
    let message = value
        .get("message")
        .and_then(|v| v.as_str())
        .or_else(|| value.pointer("/ResponseMetadata/Error/Message").and_then(|v| v.as_str()))
        .unwrap_or("");
    let keys: Vec<&str> = value
        .as_object()
        .map(|o| o.keys().map(String::as_str).collect())
        .unwrap_or_default();
    log::info!(
        "{op} 响应: path={path} http={http} code={code:?} msg={message} 顶层字段={keys:?} 耗时={}ms",
        elapsed.as_millis()
    );
}

impl TraeApi {
    pub fn new() -> Self {
        Self::with_base("https://api.trae.cn".into())
    }

    pub fn with_base(base: String) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("http client");
        Self { client, base }
    }

    async fn post(&self, path: &str, jwt: Option<&str>, device_id: Option<&str>, body: &str) -> Result<ApiStatus, ApiError> {
        let started = Instant::now();
        let mut req = self.client.post(format!("{}{}", self.base, path)).body(body.to_string());
        if let Some(jwt) = jwt {
            req = req.header("Authorization", format!("Cloud-IDE-JWT {jwt}"));
        }
        if let Some(device_id) = device_id {
            req = req.header("x-device-id", device_id);
        }
        req = req.header("X-User-Region", "cn");
        let resp = req.send().await.map_err(|e| ApiError { http_status: None, code: None, message: crate::logging::reqwest_error(&e) })?;
        let status = resp.status().as_u16();
        let text = resp.text().await.map_err(|e| ApiError { http_status: Some(status), code: None, message: crate::logging::reqwest_error(&e) })?;
        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| {
                log::warn!("签到接口响应解析失败: path={path} http={status} len={} err={e}", text.len());
                ApiError { http_status: Some(status), code: None, message: format!("响应解析失败: {e}") }
            })?;
        log_response("签到接口", path, status, &value, started.elapsed());
        // code 为 0 表示无业务错误，统一按“没有业务码”处理，
        // 否则 401 这类只有 HTTP 状态的响应会被 Some(0) 盖成普通失败
        let code = value.get("code").and_then(|v| v.as_i64()).filter(|c| *c != 0);
        let parsed: ApiStatus = serde_json::from_value(value).map_err(|e| ApiError {
            http_status: Some(status), code, message: format!("字段解析失败: {e}"),
        })?;
        if status >= 400 {
            return Err(ApiError { http_status: Some(status), code, message: parsed.message.unwrap_or_default() });
        }
        Ok(parsed)
    }

    pub async fn status(&self, jwt: &str, device_id: &str) -> Result<ApiStatus, ApiError> {
        self.post("/trae/api/v2/ug/checkin_credits/status", Some(jwt), Some(device_id), "{}").await
    }

    pub async fn claim(&self, jwt: &str, device_id: &str) -> Result<ApiStatus, ApiError> {
        // 必须带 req_source，否则服务端风控按匿名来源处理，返回 9074 风控拦截
        let body = serde_json::json!({ "req_source": REQ_SOURCE_IDE }).to_string();
        self.post("/trae/api/v2/ug/checkin_credits/claim", Some(jwt), Some(device_id), &body).await
    }

    async fn post_json(&self, path: &str, jwt: &str, device_id: &str, body: &str) -> Result<serde_json::Value, ApiError> {
        let started = Instant::now();
        let resp = self
            .client
            .post(format!("{}{path}", self.base))
            .header("Authorization", format!("Cloud-IDE-JWT {jwt}"))
            .header("x-device-id", device_id)
            .header("X-User-Region", "cn")
            .header("Content-Type", "application/json")
            .body(body.to_owned())
            .send()
            .await
            .map_err(|e| ApiError { http_status: None, code: None, message: crate::logging::reqwest_error(&e) })?;
        let status = resp.status().as_u16();
        let text = resp.text().await.map_err(|e| ApiError { http_status: Some(status), code: None, message: crate::logging::reqwest_error(&e) })?;
        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| {
                log::warn!("业务接口响应解析失败: path={path} http={status} len={} err={e}", text.len());
                ApiError { http_status: Some(status), code: None, message: format!("响应解析失败: {e}") }
            })?;
        log_response("业务接口", path, status, &value, started.elapsed());
        if status >= 400 {
            return Err(ApiError {
                http_status: Some(status),
                code: value.get("code").and_then(|v| v.as_i64()).filter(|c| *c != 0),
                message: value.get("message").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            });
        }
        Ok(value)
    }

    /// 查询账号当前剩余积分；`/pay/web_user_ent_usage` 的 total_balance 与网页显示一致。
    pub async fn balance(&self, jwt: &str, device_id: &str) -> Result<f64, ApiError> {
        let value = self.post_json("/trae/api/v2/pay/web_user_ent_usage", jwt, device_id, "{}").await?;
        value
            .get("total_balance")
            .and_then(|v| v.as_f64())
            .ok_or(ApiError { http_status: None, code: None, message: "响应缺少 total_balance".into() })
    }

    /// 用量接口统一入口：调用 post_json 后校验业务码并反序列化成目标结构。
    async fn post_usage<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        jwt: &str,
        device_id: &str,
        body: serde_json::Value,
        label: &str,
    ) -> Result<T, ApiError> {
        let value = self.post_json(path, jwt, device_id, &body.to_string()).await?;
        let code = value.get("code").and_then(|v| v.as_i64());
        if code.unwrap_or(0) != 0 {
            let message = value.get("message").and_then(|v| v.as_str()).unwrap_or_default().to_string();
            log::warn!("{label} 业务失败: code={code:?} msg={message}");
            return Err(ApiError { http_status: None, code, message });
        }
        serde_json::from_value(value).map_err(|e| ApiError {
            http_status: None,
            code,
            message: format!("{label} 字段解析失败: {e}"),
        })
    }

    /// 区间积分汇总（含首尾日）。日期格式 YYYY-MM-DD。
    pub async fn usage_window(
        &self,
        jwt: &str,
        device_id: &str,
        start_date: &str,
        end_date: &str,
    ) -> Result<f64, ApiError> {
        #[derive(Deserialize)]
        struct Resp {
            #[serde(default)]
            total_usage_amount: f64,
        }
        let body = serde_json::json!({ "start_date": start_date, "end_date": end_date });
        let resp: Resp = self
            .post_usage("/trae/api/v1/pay/query_user_usage_window", jwt, device_id, body, "用量汇总")
            .await?;
        Ok(resp.total_usage_amount)
    }

    /// 首层聚合（项目维度）查询。page_size 上限实测为 20，超过返回 code=4001；
    /// 翻页必须用响应里的 next_cursor 作为 cursor 参数，page_num 只接受 1。
    pub async fn usage_primary(
        &self,
        jwt: &str,
        device_id: &str,
        start_date: &str,
        end_date: &str,
        cursor: Option<&str>,
    ) -> Result<PrimaryUsagePage, ApiError> {
        let mut body = serde_json::json!({
            "start_date": start_date,
            "end_date": end_date,
            "page_num": 1,
            "page_size": 20
        });
        if let Some(cursor) = cursor {
            body["cursor"] = serde_json::Value::String(cursor.to_string());
        }
        let page: PrimaryUsagePage = self
            .post_usage("/trae/api/v1/pay/query_user_usage_primary", jwt, device_id, body, "用量聚合")
            .await?;
        log::info!(
            "用量聚合 分页: cursor={} total={} items={} has_more={}",
            cursor.is_some(),
            page.total,
            page.items.len(),
            page.has_more
        );
        Ok(page)
    }

    /// 首层聚合下的明细，按项目翻页查询，翻页同样走 cursor。
    pub async fn usage_detail(
        &self,
        jwt: &str,
        device_id: &str,
        item: &PrimaryUsageItem,
        start_date: &str,
        end_date: &str,
        cursor: Option<&str>,
    ) -> Result<UsageDetailPage, ApiError> {
        let mut body = serde_json::json!({
            "source_product": item.source_product,
            "primary_aggregation_id": item.primary_aggregation_id,
            "primary_aggregation_type": item.primary_aggregation_type,
            "start_date": start_date,
            "end_date": end_date,
            "page_num": 1,
            "page_size": 20
        });
        if let Some(cursor) = cursor {
            body["cursor"] = serde_json::Value::String(cursor.to_string());
        }
        self.post_usage("/trae/api/v1/pay/query_user_usage_detail", jwt, device_id, body, "用量明细")
            .await
    }

    /// 历史积分明细：合并“在用/获得的积分包”和“已过期积分包”，对应 Trae 网页的历史明细。
    pub async fn credits_history(&self, jwt: &str, device_id: &str) -> Result<Vec<CreditPack>, ApiError> {
        let usage = self.post_json("/trae/api/v2/pay/web_user_ent_usage", jwt, device_id, "{}").await?;
        let expired = self.post_json("/trae/api/v2/pay/expired_ents", jwt, device_id, "{}").await?;

        let mut packs = Vec::new();
        if let Some(list) = usage.get("user_entitlement_pack_list").and_then(|v| v.as_array()) {
            for p in list {
                // 积分额度在 entitlement_base_info.quota 下；无额度字段的是功能权益，跳过
                let total = p
                    .pointer("/entitlement_base_info/quota/credits_limit")
                    .or_else(|| p.pointer("/quota/credits_limit"))
                    .and_then(|v| v.as_f64());
                let Some(total) = total else { continue };
                packs.push(CreditPack {
                    title: p.get("display_desc").and_then(|v| v.as_str()).unwrap_or("积分").to_string(),
                    expire_time: p.get("expire_time").and_then(|v| v.as_i64()).unwrap_or(0),
                    total,
                    used: p
                        .pointer("/usage/used_credits_amount")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0),
                });
            }
        }
        if let Some(list) = expired.get("expired_ent_list").and_then(|v| v.as_array()) {
            for p in list {
                // expire_time_ms 是毫秒时间戳字符串，统一转成秒给前端
                let expire_ms = p
                    .get("expire_time_ms")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse::<i64>().ok())
                    .or_else(|| p.get("expire_time_ms").and_then(|v| v.as_i64()))
                    .unwrap_or(0);
                packs.push(CreditPack {
                    title: p.get("name").and_then(|v| v.as_str()).unwrap_or("积分").to_string(),
                    expire_time: expire_ms / 1000,
                    total: p.get("credits_limit").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    used: p.get("used_credits_amount").and_then(|v| v.as_f64()).unwrap_or(0.0),
                });
            }
        }

        // 两个接口可能有重叠，同名同到期时间只保留一条
        let mut seen = std::collections::HashSet::new();
        packs.retain(|p| seen.insert((p.title.clone(), p.expire_time)));
        packs.sort_by(|a, b| b.expire_time.cmp(&a.expire_time));
        Ok(packs)
    }

    /// 查询账号资料。IDE 客户端调用该接口时只带 x-cloudide-token，不带 Authorization。
    pub async fn user_info(&self, jwt: &str) -> Result<UserProfile, ApiError> {
        let started = Instant::now();
        let body = serde_json::json!({ "ReqSource": "IDE", "GetUIDFusionInfo": true });
        let resp = self
            .client
            .post(format!("{}/cloudide/api/v3/trae/GetUserInfo", self.base))
            .header("x-cloudide-token", jwt)
            .header("X-User-Region", "cn")
            .json(&body)
            .send()
            .await
            .map_err(|e| ApiError { http_status: None, code: None, message: crate::logging::reqwest_error(&e) })?;
        let status = resp.status().as_u16();
        let text = resp.text().await.map_err(|e| ApiError { http_status: Some(status), code: None, message: crate::logging::reqwest_error(&e) })?;
        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| ApiError { http_status: Some(status), code: None, message: format!("响应解析失败: {e}") })?;
        log_response("用户资料", "/cloudide/api/v3/trae/GetUserInfo", status, &value, started.elapsed());
        if status >= 400 {
            return Err(ApiError {
                http_status: Some(status),
                code: value.get("code").and_then(|v| v.as_i64()).filter(|c| *c != 0),
                message: value.get("message").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            });
        }
        // 实测 GetUserInfo 的昵称在 Result.ScreenName；保留 Data.UserInfo.Name 兼容旧结构
        let nickname = value
            .pointer("/Result/ScreenName")
            .or_else(|| value.pointer("/Result/Data/UserInfo/Name"))
            .or_else(|| value.pointer("/Data/UserInfo/Name"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if nickname.is_none() {
            // 接口结构随版本变化，昵称为空时只记录字段名便于排查（避免打印邮箱等敏感值）
            let keys = |v: Option<&serde_json::Value>| -> Vec<String> {
                v.and_then(|v| v.as_object())
                    .map(|o| o.keys().cloned().collect())
                    .unwrap_or_default()
            };
            log::warn!(
                "GetUserInfo 缺少昵称: top={:?} result={:?} data={:?} userinfo={:?}",
                keys(Some(&value)),
                keys(value.get("Result")),
                keys(value.pointer("/Result/Data")),
                keys(value.pointer("/Result/Data/UserInfo"))
            );
        }
        Ok(UserProfile { nickname })
    }

    pub async fn get_user_token(&self, session: &str) -> Result<String, ApiError> {
        let started = Instant::now();
        let resp = self.client
            .post(format!("{}/cloudide/api/v3/common/GetUserToken", self.base))
            .header("Cookie", format!("X-Cloudide-Session={session}"))
            .header("Referer", "https://www.trae.cn/")
            .header("Origin", "https://www.trae.cn")
            .send()
            .await
            .map_err(|e| ApiError { http_status: None, code: None, message: crate::logging::reqwest_error(&e) })?;
        let status = resp.status().as_u16();
        let text = resp.text().await.map_err(|e| ApiError { http_status: Some(status), code: None, message: crate::logging::reqwest_error(&e) })?;
        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| ApiError { http_status: Some(status), code: None, message: format!("响应解析失败: {e}") })?;
        log_response("会话换Token", "/cloudide/api/v3/common/GetUserToken", status, &value, started.elapsed());
        let token = value.get("Result").and_then(|r| r.get("Token")).and_then(|t| t.as_str()).map(str::to_string);
        log::info!("会话换Token: http={status} token_present={}", token.is_some());
        token.ok_or(ApiError { http_status: Some(status), code: None, message: "响应缺少 Result.Token".into() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn user_info_parses_nickname() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/cloudide/api/v3/trae/GetUserInfo"))
            .and(header("x-cloudide-token", "jwt"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "Result": { "ScreenName": "小主", "UserID": "123" }
            })))
            .mount(&server)
            .await;
        let api = TraeApi::with_base(server.uri());
        let profile = api.user_info("jwt").await.unwrap();
        assert_eq!(profile.nickname.as_deref(), Some("小主"));
    }

    #[tokio::test]
    async fn history_merges_usage_and_expired_packs() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/trae/api/v2/pay/web_user_ent_usage"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "user_entitlement_pack_list": [
                    {
                        "display_desc": "签到奖励",
                        "expire_time": 1798767624,
                        "entitlement_base_info": {"quota": {"credits_limit": 100}}
                    },
                    {
                        "display_desc": "免费",
                        "expire_time": 1798732799,
                        "entitlement_base_info": {"quota": {}}
                    }
                ]
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/trae/api/v2/pay/expired_ents"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "expired_ent_list": [
                    {
                        "credits_limit": 500,
                        "expire_time_ms": "1796054399999",
                        "name": "原速通次数兑换",
                        "used_credits_amount": 168.6636
                    }
                ]
            })))
            .mount(&server)
            .await;
        let api = TraeApi::with_base(server.uri());
        let packs = api.credits_history("jwt", "1234567890123456").await.unwrap();
        assert_eq!(packs.len(), 2);
        // 按到期时间倒序
        assert_eq!(packs[0].title, "签到奖励");
        assert_eq!(packs[0].total, 100.0);
        assert_eq!(packs[1].title, "原速通次数兑换");
        assert_eq!(packs[1].total, 500.0);
        assert_eq!(packs[1].expire_time, 1796054399);
        assert!((packs[1].used - 168.6636).abs() < 0.001);
    }

    #[tokio::test]
    async fn balance_parses_total_balance() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/trae/api/v2/pay/web_user_ent_usage"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "total_balance": 2800
            })))
            .mount(&server)
            .await;
        let api = TraeApi::with_base(server.uri());
        let balance = api.balance("jwt", "1234567890123456").await.unwrap();
        assert_eq!(balance, 2800.0);
    }

    #[tokio::test]
    async fn status_parses_checked_in() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/trae/api/v2/ug/checkin_credits/status"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 0, "checked_in": true, "credits": 150.0, "enable": true
            })))
            .mount(&server)
            .await;
        let api = TraeApi::with_base(server.uri());
        let status = api.status("jwt", "1234567890123456").await.unwrap();
        assert!(status.checked_in);
        assert_eq!(status.credits, 150.0);
    }

    #[tokio::test]
    async fn usage_window_parses_total() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/trae/api/v1/pay/query_user_usage_window"))
            .and(header("authorization", "Cloud-IDE-JWT jwt"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 0, "total_usage_amount": 3587.31
            })))
            .mount(&server)
            .await;
        let api = TraeApi::with_base(server.uri());
        let total = api
            .usage_window("jwt", "1234567890123456", "2026-12-23", "2026-12-28")
            .await
            .unwrap();
        assert!((total - 3587.31).abs() < 0.001);
    }

    #[tokio::test]
    async fn usage_primary_parses_items_and_models() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/trae/api/v1/pay/query_user_usage_primary"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 0,
                "total": 1,
                "has_more": false,
                "items": [
                    {
                        "primary_aggregation_id": "6b2b6bc799eb1914a7f1b366",
                        "primary_aggregation_type": 3,
                        "primary_display_name": "项目A",
                        "source_product": 1,
                        "usage_amount": 12.5,
                        "last_occurred_at": 1798000000000i64,
                        "models": [
                            {"model": "m1", "model_display_name": "Model One"},
                            {"model": "m2", "model_display_name": ""}
                        ]
                    }
                ]
            })))
            .mount(&server)
            .await;
        let api = TraeApi::with_base(server.uri());
        let page = api
            .usage_primary("jwt", "1234567890123456", "2026-12-28", "2026-12-28", None)
            .await
            .unwrap();
        assert_eq!(page.total, 1);
        assert!(!page.has_more);
        assert_eq!(page.items[0].primary_display_name, "项目A");
        assert!((page.items[0].usage_amount - 12.5).abs() < 0.001);
        assert_eq!(page.items[0].models[0].display(), "Model One");
        assert_eq!(page.items[0].models[1].display(), "m2");
    }

    #[tokio::test]
    async fn usage_detail_parses_items() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/trae/api/v1/pay/query_user_usage_detail"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 0,
                "total": 2,
                "has_more": false,
                "items": [
                    {"secondary_aggregation_id": 1, "usage_amount": 3.0, "last_occurred_at": 1798000000000i64},
                    {"secondary_aggregation_id": 2, "usage_amount": 4.5, "last_occurred_at": 1798003600000i64}
                ]
            })))
            .mount(&server)
            .await;
        let api = TraeApi::with_base(server.uri());
        let item = PrimaryUsageItem {
            primary_aggregation_id: "hash".into(),
            primary_aggregation_type: 3,
            source_product: 1,
            ..Default::default()
        };
        let page = api
            .usage_detail("jwt", "1234567890123456", &item, "2026-12-28", "2026-12-28", None)
            .await
            .unwrap();
        assert_eq!(page.total, 2);
        assert_eq!(page.items.len(), 2);
        assert!((page.items[1].usage_amount - 4.5).abs() < 0.001);
    }

    #[tokio::test]
    async fn usage_maps_api_error_code() {
        let server = MockServer::start().await;
        // page_size 超限时官方接口以 http 200 + code=4001 返回
        Mock::given(method("POST"))
            .and(path("/trae/api/v1/pay/query_user_usage_primary"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 4001, "message": "参数错误"
            })))
            .mount(&server)
            .await;
        let api = TraeApi::with_base(server.uri());
        let err = api
            .usage_primary("jwt", "1234567890123456", "2026-12-28", "2026-12-28", None)
            .await
            .unwrap_err();
        assert_eq!(err.code, Some(4001));
        assert_eq!(err.message, "参数错误");
    }

    #[tokio::test]
    async fn user_token_parses_result_token() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/cloudide/api/v3/common/GetUserToken"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "Result": { "Token": "new-jwt" }
            })))
            .mount(&server)
            .await;
        let api = TraeApi::with_base(server.uri());
        let jwt = api.get_user_token("session").await.unwrap();
        assert_eq!(jwt, "new-jwt");
    }
}
