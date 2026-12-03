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
#[derive(Debug, Serialize, Deserialize)]
pub struct CreditPack {
    pub title: String,
    pub expire_time: i64,
    pub total: f64,
    pub used: f64,
}

/// 用量接口的一条记录（按对话分组）。只保留聚合需要的字段，
/// 响应中的 user_input_preview 等隐私内容不进入结构体。
#[derive(Debug, Deserialize)]
pub struct UsageRecord {
    #[serde(default)]
    pub credits_float: f64,
    #[serde(default)]
    pub usage_time: i64,
    #[serde(default)]
    pub model_name: String,
    #[serde(default)]
    pub extra_info: UsageExtra,
}

#[derive(Debug, Default, Deserialize)]
pub struct UsageExtra {
    #[serde(default)]
    pub input_token: i64,
    #[serde(default)]
    pub output_token: i64,
    #[serde(default)]
    pub cache_read_token: i64,
    #[serde(default)]
    pub cache_write_token: i64,
}

#[derive(Debug, Deserialize)]
pub struct UsagePage {
    #[serde(default)]
    pub total: u32,
    #[serde(default, rename = "user_usage_group_by_sessions")]
    pub sessions: Vec<UsageRecord>,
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
        let resp = req.send().await.map_err(|e| ApiError { http_status: None, code: None, message: e.to_string() })?;
        let status = resp.status().as_u16();
        let text = resp.text().await.map_err(|e| ApiError { http_status: Some(status), code: None, message: e.to_string() })?;
        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| {
                log::warn!("签到接口响应解析失败: path={path} http={status} len={} err={e}", text.len());
                ApiError { http_status: Some(status), code: None, message: format!("响应解析失败: {e}") }
            })?;
        log_response("签到接口", path, status, &value, started.elapsed());
        let code = value.get("code").and_then(|v| v.as_i64());
        let parsed: ApiStatus = serde_json::from_value(value).map_err(|e| ApiError {
            http_status: Some(status), code, message: format!("字段解析失败: {e}"),
        })?;
        if status >= 400 {
            return Err(ApiError { http_status: Some(status), code: parsed.code.into(), message: parsed.message.unwrap_or_default() });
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
            .body(body.to_owned())
            .send()
            .await
            .map_err(|e| ApiError { http_status: None, code: None, message: e.to_string() })?;
        let status = resp.status().as_u16();
        let text = resp.text().await.map_err(|e| ApiError { http_status: Some(status), code: None, message: e.to_string() })?;
        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| {
                log::warn!("业务接口响应解析失败: path={path} http={status} len={} err={e}", text.len());
                ApiError { http_status: Some(status), code: None, message: format!("响应解析失败: {e}") }
            })?;
        log_response("业务接口", path, status, &value, started.elapsed());
        if status >= 400 {
            return Err(ApiError {
                http_status: Some(status),
                code: value.get("code").and_then(|v| v.as_i64()),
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

    /// 查询用量记录（按对话分组）。page_size 上限实测为 50。
    pub async fn usage_sessions(
        &self,
        jwt: &str,
        start_time: i64,
        end_time: i64,
        page_num: u32,
    ) -> Result<UsagePage, ApiError> {
        let started = Instant::now();
        let body = serde_json::json!({
            "start_time": start_time,
            "end_time": end_time,
            "page_size": 50,
            "page_num": page_num,
            "usage_type": [7]
        });
        let resp = self
            .client
            .post(format!("{}/trae/api/v1/pay/query_user_usage_group_by_session", self.base))
            .header("Authorization", format!("Cloud-IDE-JWT {jwt}"))
            .header("X-User-Region", "cn")
            .json(&body)
            .send()
            .await
            .map_err(|e| ApiError { http_status: None, code: None, message: e.to_string() })?;
        let status = resp.status().as_u16();
        let text = resp.text().await.map_err(|e| ApiError { http_status: Some(status), code: None, message: e.to_string() })?;
        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| ApiError { http_status: Some(status), code: None, message: format!("响应解析失败: {e}") })?;
        log_response("用量接口", "/trae/api/v1/pay/query_user_usage_group_by_session", status, &value, started.elapsed());
        let code = value.get("code").and_then(|v| v.as_i64());
        if status >= 400 || code.unwrap_or(0) != 0 {
            return Err(ApiError {
                http_status: Some(status),
                code,
                message: value.get("message").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            });
        }
        let page: UsagePage = serde_json::from_value(value).map_err(|e| ApiError {
            http_status: Some(status),
            code,
            message: format!("用量字段解析失败: {e}"),
        })?;
        log::info!("用量接口 分页: page={page_num} total={} records={}", page.total, page.sessions.len());
        Ok(page)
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
            .map_err(|e| ApiError { http_status: None, code: None, message: e.to_string() })?;
        let status = resp.status().as_u16();
        let text = resp.text().await.map_err(|e| ApiError { http_status: Some(status), code: None, message: e.to_string() })?;
        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| ApiError { http_status: Some(status), code: None, message: format!("响应解析失败: {e}") })?;
        log_response("用户资料", "/cloudide/api/v3/trae/GetUserInfo", status, &value, started.elapsed());
        if status >= 400 {
            return Err(ApiError {
                http_status: Some(status),
                code: value.get("code").and_then(|v| v.as_i64()),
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
            .map_err(|e| ApiError { http_status: None, code: None, message: e.to_string() })?;
        let status = resp.status().as_u16();
        let text = resp.text().await.map_err(|e| ApiError { http_status: Some(status), code: None, message: e.to_string() })?;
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
    async fn usage_parses_sessions_and_token_fields() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/trae/api/v1/pay/query_user_usage_group_by_session"))
            .and(header("authorization", "Cloud-IDE-JWT jwt"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "total": 2,
                "user_usage_group_by_sessions": [
                    {
                        "credits_float": 1.5,
                        "usage_time": 100,
                        "model_name": "M",
                        "user_input_preview": "不应进入结构体",
                        "extra_info": {
                            "input_token": 10, "output_token": 2,
                            "cache_read_token": 3, "cache_write_token": 4
                        }
                    },
                    {
                        "credits_float": 2.0,
                        "usage_time": 200,
                        "model_name": "N"
                    }
                ]
            })))
            .mount(&server)
            .await;
        let api = TraeApi::with_base(server.uri());
        let page = api.usage_sessions("jwt", 1, 200, 1).await.unwrap();
        assert_eq!(page.total, 2);
        assert_eq!(page.sessions.len(), 2);
        assert_eq!(page.sessions[0].credits_float, 1.5);
        assert_eq!(page.sessions[0].extra_info.input_token, 10);
        assert_eq!(page.sessions[0].extra_info.cache_write_token, 4);
        assert_eq!(page.sessions[1].model_name, "N");
    }

    #[tokio::test]
    async fn usage_maps_api_error_code() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/trae/api/v1/pay/query_user_usage_group_by_session"))
            .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({
                "code": 9004, "message": "参数错误", "total": 0, "user_usage_group_by_sessions": []
            })))
            .mount(&server)
            .await;
        let api = TraeApi::with_base(server.uri());
        let err = api.usage_sessions("jwt", 1, 2, 1).await.unwrap_err();
        assert_eq!(err.code, Some(9004));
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
