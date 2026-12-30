# WorkBuddy 账号类型 · 详细设计

| 项 | 内容 |
| --- | --- |
| 参考材料（可选） | `docs/features/workbuddy-account-type.md`；`src-tauri/src/{db,login,checkin,commands,trae_api,usage,schedule,model}.rs`；`src/{api,types,stores/accounts,components/AccountRow,components/AddAccountModal,components/UsageDashboardModal}.vue/ts` |
| 影响层 | UI / 领域 / 数据 / 平台 |
| 迁移版本 | `PRAGMA user_version` 0/1 → 2（首次引入版本号；现有表结构视为 v1） |

## 1. 分层与职责

| 层 | 职责 | 允许依赖 | 本模块新增/变更 |
| --- | --- | --- | --- |
| UI | 渲染、收集输入、消费 Tauri 命令结果；不直接读写 SQLite | 领域命令（`api.ts`） | `types.ts`、`api.ts`、`stores/accounts.ts`、`AddAccountModal.vue`、`AccountRow.vue`、`UsageDashboardModal.vue`、`SettingsView.vue`、Logo 静态资源 |
| 领域 | 账号类型分发、登录/刷新/静默重登编排、签到规则、积分与用量聚合 | 数据层、平台 HTTP/WebView | `login.rs`、`trae_auth.rs`（新）、`workbuddy_auth.rs`（新）、`workbuddy_api.rs`（新）、`workbuddy_usage.rs`（新）、`checkin.rs`、`usage.rs`、`schedule.rs`、`error_map.rs`、`model.rs` |
| 数据 | SQLite 访问、迁移、凭据加解密调用、签到记录读写 | 平台 `security.rs` | `db.rs` |
| 平台 | Tauri 命令注册、WebView2 探针、DPAPI、HTTP 客户端、通知 | 无（被领域调用） | `commands.rs`、`lib.rs`、`state.rs`、`webview2_probe.rs`（新增按 URI 清 Cookie）、`Cargo.toml` |

依赖方向：UI → 领域命令 → 领域服务 → 数据/平台，禁止 UI 直接依赖 `db.rs` 或 HTTP 客户端。`checkin.rs` / `commands.rs` 只做编排与分发，不直接解析第三方响应。

## 2. 数据模型

### 2.1 `accounts` 表（v2）

| 字段 | 类型 | 默认值 | 可空 | 说明 |
| --- | --- | --- | --- | --- |
| `id` | TEXT PRIMARY KEY | 无 | 否 | UUID |
| `uid` | TEXT | 无 | 否 | Trae：JWT 的 `data.id`；WorkBuddy：`/v2/plugin/login/account` 的 `uid` |
| `remark` | TEXT | 无 | 否 | 本地备注名 |
| `jwt_enc` | BLOB | 无 | 否 | Trae：Cloud-IDE-JWT；WorkBuddy：access token（DPAPI） |
| `session_enc` | BLOB | 无 | 否 | Trae：`X-Cloudide-Session` Cookie；WorkBuddy 写空字节串（DPAPI） |
| `refresh_token_enc` | BLOB | NULL | 是 | Trae：refresh token；WorkBuddy：refresh token（DPAPI） |
| `device_id` | TEXT | 无 | 否 | Trae：15 位设备号；WorkBuddy：随机生成的本地设备号（仅展示/兼容，不参与请求） |
| `machine_id` | TEXT | NULL | 是 | Trae 设备绑定续期使用的 64-hex 机器标识 |
| `device_key_enc` | BLOB | NULL | 是 | Trae 设备绑定续期使用的 ECDSA P-256 私钥（PKCS8 PEM，DPAPI） |
| `enabled` | INTEGER | 1 | 否 | 0/1 |
| `created_at` | INTEGER | 无 | 否 | Unix 秒 |
| `last_login_at` | INTEGER | NULL | 是 | 最近登录成功时间 |
| `last_refresh_at` | INTEGER | NULL | 是 | 最近令牌刷新成功时间 |
| `last_status` | TEXT | `'unknown'` | 否 | `unknown/ready/needs_login/cooldown/error/device_mismatch` |
| `cooldown_until` | INTEGER | NULL | 是 | 冷却截止 Unix 秒；WorkBuddy 安全拦截写次日北京时间 00:00 |
| `last_message` | TEXT | NULL | 是 | 最近错误/提示 |
| `nickname` | TEXT | NULL | 是 | Trae 资料昵称；WorkBuddy 登录时写入展示名 |
| `account_type` | TEXT | `'trae'` | 否 | `trae` / `workbuddy` |
| `enterprise_id` | TEXT | NULL | 是 | WorkBuddy 企业账号 id；个人账号为空 |
| `domain` | TEXT | NULL | 是 | WorkBuddy 登录返回的域名；用于 `X-Domain` 与云托管企业路由 |
| `access_expires_at` | INTEGER | NULL | 是 | 访问令牌到期 Unix 秒 |
| `refresh_expires_at` | INTEGER | NULL | 是 | 刷新令牌到期 Unix 秒 |

- 唯一约束：`CREATE UNIQUE INDEX ux_accounts_identity ON accounts(account_type, uid, COALESCE(enterprise_id, ''));`
- 普通索引：`CREATE INDEX ix_accounts_type ON accounts(account_type);`
- 外键与删除策略：`checkin_records.account_id` 逻辑关联 `accounts.id`（不建物理外键），删除账号时在同一事务内先删 `checkin_records` 再删 `accounts`（沿用现有语义）。

### 2.2 `checkin_records`（沿用，仅补迁移版本）

字段不变：`id, account_id, date, status, credits, error_code, message, source, created_at`，唯一约束 `UNIQUE(account_id, date)`。WorkBuddy 的 `error_code` 存数字业务码或 `inactive` / `ineligible` / `blocked`。

### 2.3 迁移步骤（`db.rs::migrate`）

1. 先执行现有兼容检查：缺 `accounts.nickname` 则 `ALTER TABLE accounts ADD COLUMN nickname TEXT`；缺 `checkin_records.source` 则加列（默认 `'manual'`）。
2. 读取 `PRAGMA user_version`；若 `< 2` 执行 v2 迁移：
   ```sql
   BEGIN IMMEDIATE;
   ALTER TABLE accounts RENAME TO accounts_v1;
   CREATE TABLE accounts (
     id TEXT PRIMARY KEY,
     uid TEXT NOT NULL,
     remark TEXT NOT NULL,
     jwt_enc BLOB NOT NULL,
     session_enc BLOB NOT NULL,
     refresh_token_enc BLOB,
     device_id TEXT NOT NULL,
     machine_id TEXT,
     device_key_enc BLOB,
     enabled INTEGER NOT NULL DEFAULT 1,
     created_at INTEGER NOT NULL,
     last_login_at INTEGER,
     last_refresh_at INTEGER,
     last_status TEXT NOT NULL DEFAULT 'unknown',
     cooldown_until INTEGER,
     last_message TEXT,
     nickname TEXT,
     account_type TEXT NOT NULL DEFAULT 'trae',
     enterprise_id TEXT,
     domain TEXT,
     access_expires_at INTEGER,
     refresh_expires_at INTEGER
   );
   INSERT INTO accounts (
     id, uid, remark, jwt_enc, session_enc, device_id, enabled, created_at,
     last_login_at, last_refresh_at, last_status, cooldown_until, last_message,
     nickname, account_type
   )
   SELECT
     id, uid, remark, jwt_enc, session_enc, device_id, enabled, created_at,
     last_login_at, last_refresh_at, last_status, cooldown_until, last_message,
     nickname, 'trae'
   FROM accounts_v1;
   DROP TABLE accounts_v1;
   CREATE UNIQUE INDEX ux_accounts_identity ON accounts(account_type, uid, COALESCE(enterprise_id, ''));
   CREATE INDEX ix_accounts_type ON accounts(account_type);
   PRAGMA user_version = 2;
   COMMIT;
   ```
3. 失败时 `ROLLBACK` 并返回错误，应用不启动；迁移不删 `checkin_records`。
4. 旧数据兼容：`account_type` 全部回填 `trae`；旧账号的 `refresh_token_enc/machine_id/device_key_enc` 为空，继续走现有 `X-Cloudide-Session` / WebView 静默重登路径，下次重新登录后补齐 refresh token 与设备信息。读取到未知 `account_type` 时按 `trae` 处理并记录 warn。

### 2.4 数据访问接口（`db.rs`）

| 方法 | 签名 | 说明 |
| --- | --- | --- |
| `list_accounts` | `fn list_accounts(&self) -> Result<Vec<Account>, String>` | 查询全部账号，含 `account_type/enterprise_id/domain/expires` |
| `find_by_identity` | `fn find_by_identity(&self, ty: AccountType, uid: &str, enterprise_id: Option<&str>) -> Result<Option<Account>, String>` | 用 `account_type + uid + COALESCE(enterprise_id,'')` 查重 |
| `save_login` | `fn save_login(&self, draft: NewAccount, cred: &NewCredentials) -> Result<(Account, bool), String>` | 单事务：存在则更新凭据/昵称/状态，不存在则插入；返回 `(账号, 是否新增)`；幂等 |
| `get_credentials` | `fn get_credentials(&self, id: &str) -> Result<Option<Credentials>, String>` | 解密返回 access/session/refresh/expires/domain/enterprise/machine_id/device_key |
| `update_workbuddy_tokens` | `fn update_workbuddy_tokens(&self, id: &str, access: &str, refresh: &str, access_exp: i64, refresh_exp: Option<i64>, login: bool) -> Result<(), String>` | 加密写入并更新 `last_login_at` 或 `last_refresh_at`、`last_status='ready'` |
| `update_trae_tokens` | `fn update_trae_tokens(&self, id: &str, jwt: &str, refresh: Option<&str>, session: Option<&str>, access_exp: Option<i64>, refresh_exp: Option<i64>, login: bool) -> Result<(), String>` | 加密写入并更新登录/刷新时间与状态 |
| `update_trae_device` | `fn update_trae_device(&self, id: &str, device_id: &str, machine_id: &str, device_key_enc: &[u8]) -> Result<(), String>` | 写入 Trae 设备信息（已加密私钥） |
| `delete_account` | 事务内删 `checkin_records` + `accounts` | 沿用现有语义，补事务包裹 |

`NewCredentials` / `Credentials` 定义在 `model.rs`，字段与上表对应；`NewAccount` 包含 `account_type, uid, remark, nickname, enterprise_id, domain, device_id, machine_id, enabled`。

## 3. 接口清单

### 3.1 读接口

| 接口 | 签名 | 数据来源 | 线程 / 缓存 |
| --- | --- | --- | --- |
| `list_accounts`（命令） | `fn list_accounts(state) -> Result<Vec<AccountView>, String>` | SQLite `accounts` + 当天 `checkin_records` | Tauri 同步命令线程；无缓存；`AccountView` 新增 `account_type` |
| `get_balance`（命令） | `async fn get_balance(state, id) -> Result<f64, String>` | Trae：`/trae/api/v2/pay/web_user_ent_usage`；WorkBuddy：`workbuddy_usage::balance` | tokio 异步；先 `ensure_fresh`；不缓存 |
| `get_credits_history`（命令） | `async fn get_credits_history(state, id) -> Result<Vec<CreditPack>, String>` | Trae：现有两接口；WorkBuddy：`workbuddy_usage::credits_history`（paid/free packages） | tokio 异步；不缓存 |
| `get_usage`（命令） | `async fn get_usage(state, id, range) -> Result<UsageSummary, String>` | Trae：现有分页聚合；WorkBuddy：`workbuddy_usage::usage_summary`（摘要 + 套餐列表） | tokio 异步；不缓存；`UsageSummary` 新增 `detail_available/notice/quota/quota_packages` |
| `get_history`（命令） | 现有签名不变 | SQLite `checkin_records` | 同步命令线程；无缓存 |
| `get_schedule` / `get_max_accounts` | 现有签名不变 | SQLite `settings` / 自启状态 | 同步命令线程 |
| `refresh_nickname`（命令） | `async fn refresh_nickname(state, id) -> Result<Option<String>, String>` | Trae：`GetUserInfo`；WorkBuddy：返回库中已保存 `nickname`（不请求 Trae） | tokio 异步；无缓存 |

`UsageSummary` 新增结构（`model.rs`）：

```rust
pub struct QuotaOverview { pub plan: Option<String>, pub used: f64, pub total: f64, pub remaining: f64 }
pub struct UsageSummary {
  // 现有字段保持不变
  pub detail_available: bool,
  pub notice: Option<String>,
  pub quota: Option<QuotaOverview>,
  pub quota_packages: Vec<CreditPack>, // 仅 WorkBuddy 概览使用
}
```

### 3.2 写接口

| 接口 | 签名 | 事务范围 | 失败返回 | 幂等性 |
| --- | --- | --- | --- | --- |
| `login_account`（命令，签名变更） | `async fn login_account(app, state, remark: String, account_type: String, relogin_id: Option<String>) -> Result<AccountView, String>` | 登录完成后 `db.save_login` 单事务；超限补偿删除新账号 | `Err(String)`：上限、登录取消/超时、授权失败、保存失败 | 同 `(type,uid,enterprise)` 重复登录更新原账号，不新增 |
| `checkin_account`（命令） | 现有签名不变 | 单条 `upsert_record` + `update_status`；无跨表事务 | `CheckinResult`（业务失败不返回 `Err`） | 同账号同日 upsert 覆盖；重复签到返回 `already` |
| `checkin_all`（命令） | 现有签名不变 | 逐账号调用 `checkin_one`；完成后发通知 | 返回 `Vec<CheckinResult>` | 同上；逐账号独立 |
| `set_enabled` / `update_remark` / `delete_account` | 现有签名不变 | `delete_account` 事务删除账号与记录 | `Err(String)` | 删除幂等；其余按主键更新 |
| `renew_device_id` | 现有签名不变 | 仅 Trae 更新 `device_id` | WorkBuddy 返回 `Err("WorkBuddy 账号不支持重置设备号")` | 生成新值，非幂等 |
| `set_max_accounts` / `set_schedule` / `set_auto_start` | 现有签名不变 | 单条 settings/系统调用 | `Err(String)` | 覆盖写，幂等 |
| `import_local_account`（移除） | 从 `commands.rs`、`lib.rs` 与前端 `api.ts` 删除 | 无 | 命令不存在 | 无 |

### 3.3 领域服务接口

| 模块 | 接口 | 签名 | 线程 / IO | 失败返回 |
| --- | --- | --- | --- | --- |
| `workbuddy_api.rs` | `WorkBuddyApi::new` | `fn new() -> Self` | 构造 reqwest client，30s 超时 | — |
| | `auth_state` | `async fn auth_state(&self) -> Result<AuthState, WbError>` | tokio HTTP POST `/v2/plugin/auth/state?platform=workbuddy` | `WbError{http,code,message,invalid_token}` |
| | `auth_token` | `async fn auth_token(&self, state: &str) -> Result<TokenBundle, WbError>` | GET `/v2/plugin/auth/token?state=` | 业务码 11217/408/429 返回 `WbError.code` 供轮询判定 |
| | `login_account` | `async fn login_account(&self, state: &str, access: &str, domain: &str) -> Result<LoginAccount, WbError>` | GET `/v2/plugin/login/account?state=` | 同上；12151 视为未就绪 |
| | `accounts` | `async fn accounts(&self, access: &str, domain: &str, enterprise_id: Option<&str>) -> Result<Vec<AccountEntry>, WbError>` | GET `/v2/plugin/accounts` | 失败返回错误，调用方降级保留已有 enterprise 信息 |
| | `refresh` | `async fn refresh(&self, refresh: &str, domain: &str, enterprise_id: Option<&str>) -> Result<TokenBundle, WbError>` | POST `/v2/plugin/auth/token/refresh` | 401/invalid_grant 标记 `invalid_token` |
| | `meter` | `async fn meter(&self, ctx: &WbCtx, path: &str, body: serde_json::Value) -> Result<serde_json::Value, WbError>` | POST 计费/签到路径，按路径选 UA、Accept-Language、endpoint | 统一解析 `{code,msg,data}`，HTTP 非 2xx 带 `http_status` |
| | `checkin_status` | `async fn checkin_status(&self, ctx: &WbCtx) -> Result<CheckinStatus, WbError>` | `POST /v2/billing/meter/checkin-activity-status` | `WbError` |
| | `daily_checkin` | `async fn daily_checkin(&self, ctx: &WbCtx) -> Result<CheckinClaim, WbError>` | `POST /v2/billing/meter/daily-checkin` | `WbError` |
| | `resource_summary` | `async fn resource_summary(&self, ctx: &WbCtx) -> Result<ResourceSummary, WbError>` | `POST /billing/meter/get-user-resource-summary` | `WbError` |
| | `resource_packages` | `async fn resource_packages(&self, ctx: &WbCtx, kind: PackageKind) -> Result<Vec<WbPackage>, WbError>` | paid/free packages 分页（1..=10，PageSize 200） | 单页失败返回错误 |
| | `enterprise_usage` | `async fn enterprise_usage(&self, ctx: &WbCtx) -> Result<EnterpriseUsage, WbError>` | `POST /billing/meter/get-enterprise-user-usage` | `WbError` |
| `workbuddy_auth.rs` | `login_embedded` | `async fn login_embedded(app: &AppHandle, db: &Db, remark: String) -> Result<Account, String>` | 主线程建 WebView；tokio 轮询 HTTP；隐藏/可见窗口 | `Err("登录已取消"/"登录超时"/...)` |
| | `relogin_silent` | `async fn relogin_silent(app: &AppHandle, db: &Db, account: &Account) -> Result<(), String>` | 隐藏 WebView + 轮询；全局互斥串行 | 超时/身份不一致/无登录态 |
| | `ensure_fresh` | `async fn ensure_fresh(state: &AppState, account: &Account, now: i64) -> Result<WbCtx, String>` | 按账号锁内刷新；DB 写；必要时触发 `relogin_silent` | `Err("needs_login:...")` 等 |
| | `with_fresh_auth` | `async fn with_fresh_auth<T, F, Fut>(state, account, call: F) -> Result<T, WbError>` | 先 `ensure_fresh`，执行 `call`；401 刷新一次并重试一次 | `WbError`；刷新令牌失效时内部先静默重登 |
| `trae_auth.rs` | `generate_device` | `fn generate_device() -> TraeDevice` | CPU（ECDSA 生成）；返回 `device_id`(15 位)、`machine_id`(64-hex)、私钥 PEM | — |
| | `refresh_if_needed` | `async fn refresh_if_needed(state: &AppState, account: &Account, force: bool) -> Result<String, TraeAuthError>` | 按账号锁；优先 refresh token ExchangeToken；回退 cloudide；再回退 session `GetUserToken` / WebView 静默重登 | `ReLogin(String)` / `Retry(String)` |
| `workbuddy_usage.rs` | `balance` | `async fn balance(state: &AppState, account: &Account) -> Result<f64, String>` | `ensure_fresh` + summary/enterprise usage；不落库 | `Err(String)` 给前端显示 `—` |
| | `credits_history` | `async fn credits_history(state, account) -> Result<Vec<CreditPack>, String>` | 两次分页列表并映射；不落库 | `Err(String)` |
| | `usage_summary` | `async fn usage_summary(state, account, range: &str) -> Result<UsageSummary, String>` | 摘要 + 套餐列表；生成概览与 `notice` | `Err(String)` |
| `checkin.rs` | `checkin_one` | 现有签名不变；内部按 `account.account_type` 分发 `checkin_trae_one` / `checkin_workbuddy_one` | 逐账号串行（现有 `checkin_lock`） | 业务结果走 `CheckinResult` |

`WbError` 定义：

```rust
pub struct WbError {
  pub http_status: Option<u16>,
  pub code: Option<i64>,
  pub message: String,
  pub invalid_token: bool, // 401 且 WWW-Authenticate 含 error="invalid_token"，或业务码判定登录失效
}
```

## 4. 页面 → 接口映射

| 页面 / 状态 | 依赖接口 | 派生方式 | 刷新时机 |
| --- | --- | --- | --- |
| 账号页 `HomeView` | `list_accounts`、`checkin_all` | `store.accounts` 直接渲染；`loading` 控制按钮 | 挂载、签到后、增删改后 |
| 添加账号弹窗 `AddAccountModal` | `login_account(remark, accountType, reloginId?)` | 本地 `accountType` 默认 `trae`；仅保留"内嵌登录/取消" | 提交成功后 `store.load()` 并关闭 |
| 账号行 `AccountRow` | `get_balance`、`refresh_nickname`、`checkin_account`、`set_enabled`、`update_remark`、`delete_account`、`get_credits_history`、`get_usage` | `account.account_type` 决定类型标识、背景 Logo、重登调用参数；余额 `number|null`；昵称优先 `account.nickname` | 挂载、点击刷新、签到后、重登后 |
| 积分明细弹窗 `CreditsHistoryModal` | `get_credits_history` | `CreditPack[]` 按 `expire_time` 倒序，剩余 = `total-used` | 打开弹窗、重试 |
| 用量看板 `UsageDashboardModal` | `get_usage(id, range)`（经 `stores/usage.ts` 内存缓存） | `quota` 展示额度概览；`quota_packages` 展示套餐分布；`detail_available=false` 时隐藏图表/模型并展示 `notice` | 打开、切换范围、点击刷新/重试 |
| 历史页 `HistoryView` | `list_accounts`（store）、`get_history(accountId, month)` | 账号下拉来自 store；记录直接渲染 | 切换账号/月份 |
| 设置页 `SettingsView` | `get_max_accounts/set_max_accounts`、`get_schedule/set_schedule`、`set_auto_start` | 现有逻辑；底部文案改为"支持 Trae CN 与 WorkBuddy" | 挂载、保存 |
| 通知/托盘 | `checkin_all`、`schedule.rs` | 汇总标题改为"签到完成""需要重新登录" | 签到完成/登录失效 |

## 5. 关键时序

### 5.1 WorkBuddy 内嵌登录

1. `AddAccountModal` 选择 `workbuddy`，调用 `login_account(remark, "workbuddy", null)`。
2. `commands::login_account`：`relogin_id` 为空时先检查账号上限；分发 `workbuddy_auth::login_embedded`。
3. 领域层调用 `wb_api.auth_state()` 获取 `state/authUrl`；打开 WebView 窗口 `login-wb`（标题"登录 WorkBuddy"，480×720），URL 追加 `version=5.13.2` 与随机 `loginSessionId`，并注册 `install_same_window_handler_in(app, "login-wb")`；不清空全部 Cookie。
4. 轮询：每 1s 调 `auth_token(state)`，业务码 `11217`/HTTP 408/429 继续，连续 3 次无响应失败，总超时 300s；拿到 `accessToken` 后轮询 `login_account(state, access, domain)`（`12151` 继续），得到 `uid/nickname/phoneNumber/enterpriseId/enterpriseName/type`。
5. 若 `enterpriseId` 为空且 `type != personal`，调 `accounts(access, domain, None)` 兜底解析企业 id/name；展示名按 `昵称 · 企业名` 或 `昵称 · enterprise <id 后 6 位>` 拼接。
6. 关闭 `login-wb`；调用 `db.save_login` 单事务：按 `(workbuddy, uid, enterprise_id)` 查重，存在则更新加密凭据/昵称/状态，不存在则插入；返回 `Account`。
7. 若 `relogin_id` 非空且解析出的账号 id 不同且总数超过上限，删除刚插入的新账号并返回错误；UI 收到结果后 `store.load()`。

失败分支：用户关闭窗口 → `Err("登录已取消")`；5 分钟超时 → `Err("登录超时")`；`auth/state` 或 token 接口报错 → 返回 `WbError.message`；保存失败 → `Err("保存凭据失败: ...")`。

### 5.2 WorkBuddy 签到（含刷新、401、静默重登、安全拦截）

1. UI 点击签到或调度器触发 → `checkin_one` 加全局 `checkin_lock`，读取账号并做通用前置检查（停用跳过；定时来源且 `cooldown_until > now` 跳过；手动来源忽略冷却）。
2. 分发 `checkin_workbuddy_one`：
   - `workbuddy_auth::ensure_fresh`：在账号级锁内读取凭据；若 `access_expires_at` 距现在 ≤60s，或长寿命令牌（总有效期 >20 天）剩余 ≤10 天 / 已签发 >1 天，则调用 `wb_api.refresh`；成功后 `update_workbuddy_tokens` 立即落库（轮换 refresh token）；刷新令牌失效（`invalid_grant`、`revoked` 且 code 12153 或 HTTP 401）则转步骤 3；其他失败保留旧访问令牌继续使用并记录 warn。
   - `with_fresh_auth` 包装签到调用：若签到接口返回 401，强制刷新一次并重试原请求一次；仍 401 则返回 `WbError{http_status:401}`。
3. 静默重登（仅刷新令牌失效或 401 后）：`relogin_silent` 在全局静默锁内执行，若可见登录窗口已打开则中止；打开隐藏窗口 `login-wb-silent`（`visible(false)`，25s 超时），重新 `auth_state` 获取新 `authUrl` 并打开，轮询 token/login_account；校验 `uid` 与 `enterprise_id` 与原账号一致后调用 `update_workbuddy_tokens(..., login=false)` 并置 `last_status='ready'`，返回成功；超时/不一致/无登录态则返回失败，调用方置 `needs_login`、发送"需要重新登录"通知并返回 `failed`。
4. 签到状态：`checkin_status(ctx)`；`active=false` → 记录 `failed/inactive`；`today_checked_in=true` → 记录 `already`，积分取 `today_credit ?? daily_credit`；否则 `daily_checkin(ctx)`。
5. 领取结果映射：`code=0` → `success`，`credits=credit`（非有限或 ≤0 记 0）；`1001` → `already`；`1002` → `failed/ineligible`；`1003` → `failed/inactive`；领取 401 且 `resource_summary` 可访问 → `failed/ineligible`（提示需在 WorkBuddy 官方客户端签到）；HTTP 5xx 或 `code=10000` 且非安全拦截 → 间隔 2s、4s 重试最多 2 次；含 `blocked for security`（忽略大小写）→ `failed/blocked`，`cooldown_until` 设为次日北京时间 00:00，`last_status='cooldown'`，不重试。
6. 每次结果调用 `db.upsert_record(account_id, 本地日期, status, credits, error_code, message, source)`（`(account_id,date)` 唯一，覆盖写）；成功/已签置 `ready`，失败按映射写 `cooldown`/`error`/`needs_login`；返回 `CheckinResult`，UI `store.load()` 刷新。

### 5.3 Trae 登录与静默续期（参考 `opencode-trae-auth`）

1. 添加 Trae 账号：`login_account(remark, "trae", ...)` → `login::login_trae_with_webview`。启动本地 `127.0.0.1:0` 回调监听，生成 15 位 `device_id`、64-hex `machine_id` 与 ECDSA P-256 密钥对；打开 WebView `login` 到 `https://www.trae.cn/authorization?...`（`client_id=ono9krqynydwx5`、`auth_callback_url=http://127.0.0.1:<port>/authorize`、`auth_from=solo`、`login_channel=native_ide`、设备参数等，参数表参考插件 `authorizeUrl`）。回调 `userJwt/token`、`refreshToken`、`userInfo` 经 `oneshot` 返回；解析 uid；`db.save_login` 写入 JWT、session（若可读）、refresh token、设备信息。
2. 续期：`trae_auth::refresh_if_needed` 在账号级锁内执行；JWT 距到期 <2 小时或 `force` 时：
   - 若有 `refresh_token` 与设备密钥，先调 `exchange_device_bound`（依次尝试 `SOLO_PC/en1oxy7wnw8j9n/0.1.64` 与 `IDE_PC/ono9krqynydwx5/3.3.99`；`DeviceProof` 为 `POST\n/trae/api/v3/oauth/ExchangeToken\n{clientId}\n{refresh}\n{timestamp}\n{nonce}` 的 ECDSA-SHA256 DER Base64 签名；refresh token 不轮换）。
   - 设备绑定失败且非登录失效，回退 `POST /cloudide/api/v3/trae/oauth/ExchangeToken`（`ClientID/RefreshToken/ClientSecret:"-"/UserID:""`，可能轮换 refresh token）。
   - 仍失败且存在 `session`，回退现有 `TraeApi::get_user_token(session)`。
   - 以上均失败时调用现有 `login::relogin_trae_silent`（隐藏 WebView 持久化 Cookie 轮询，25s）；成功写库；仍失败置 `needs_login` 并通知。
3. 现有旧账号无 refresh token/设备密钥时直接走 session → WebView 静默重登兜底，不阻塞签到。

### 5.4 WorkBuddy 积分余额、明细与用量看板

1. `get_balance` → `workbuddy_usage::balance`：`ensure_fresh` → `resource_summary`；按 `CreditGroups`（`Kind=plan_base` 为计划，其余为额外）或 `Packages` + `PackageCodes` 分组计算 `remaining = Σ(total-used) + Σ(CycleRemainCapacity)`；无套餐时调 `enterprise_usage` 计算 `limitNum - credit`；无有效数据返回错误，UI 显示 `—`。
2. `get_credits_history` → 分页调 paid/free packages（`PageNumber=1..=10`、`PageSize=200`、`Status=[0,3]`，带 `PackageCodes` 与北京时间当日切片时间）→ 映射 `CreditPack`：`title=PackageName/PackageCode`、`expire_time=解析 DeductionEndTime/CycleEndTime(UTC+8)`、`total=CycleCapacitySizePrecise/CycleCapacitySize`、`used=total-remain`（clamp 0..total），过滤 `total<=0`，按到期倒序。
3. `get_usage` → `workbuddy_usage::usage_summary`：调 `resource_summary`（及套餐列表）；返回 `UsageSummary { detail_available: false, notice: Some("WorkBuddy 暂未提供用量明细"), quota: Some(QuotaOverview{plan, used, total, remaining}), quota_packages, buckets: [], models: [], ... }`；企业账号用 `enterprise_usage` 生成 `quota`。前端有 `quota` 时显示额度概览与套餐分布，`detail_available=false` 时隐藏图表/模型并显示 `notice`。

## 6. 异常与降级

| 场景 | 表现 | 处理 |
| --- | --- | --- |
| 网络超时/5xx（登录、刷新、积分、用量） | 对应操作返回错误文案 | 不标记 `needs_login`；积分/用量 UI 显示错误或 `—`；签到按 FR-WB-10 重试 2 次 |
| refresh token 重复消费/并发刷新 | 可能触发 WorkBuddy 12153 撤销 | 账号级异步锁 + 单进程串行；刷新成功后立即写库；写库失败重试 3 次，仍失败置 `needs_login` 并提示重新登录 |
| 静默重登窗口与可见登录窗口冲突 | 可能争用同一 WebView 会话 | 全局静默锁；发现 `login-wb`/`login` 可见窗口已打开则直接中止静默重登；隐藏窗口标签固定为 `login-wb-silent`/`login-silent`，退出时关闭 |
| Trae 登录清 Cookie 影响 WorkBuddy 静默重登 | WorkBuddy 登录态被清 | 将 `delete_all_cookies` 改为按 URI 清理 `https://www.trae.cn` 的 Cookie；WorkBuddy 登录窗口不调用清 Cookie |
| 重复提交/并发签到 | 重复请求或重复记录 | 现有 `checkin_lock` 全局串行；`checkin_records` 以 `(account_id,date)` upsert；已 `success/already` 的账号定时签到跳过 |
| 定时签到遇到安全拦截冷却 | 调度器可能每 30s 重试 | `schedule.rs::has_pending` 与 `checkin_scheduled` 过滤 `cooldown_until > now` 的账号；手动签到仍绕过冷却 |
| 迁移失败/旧库缺列 | 启动失败或字段缺失 | 先跑旧列兼容检查再跑 v2 迁移；事务失败回滚并阻止启动；读取未知 `account_type` 按 `trae` 并记 warn |
| 账号达到上限时重新登录 | 可能误拒绝或新增超限 | `login_account` 支持 `relogin_id` 跳过预检查；登录后若解析为新账号且超限，删除新账号并返回上限错误 |
| WorkBuddy 用量明细接口缺失 | 看板无按日/模型数据 | 返回额度概览与 `notice="WorkBuddy 暂未提供用量明细"`，不报错、不空白；后续接口可用时只改 `workbuddy_usage.rs` |
| 本机导入移除后的旧账号 | 旧账号无 `refresh_token_enc` | 保留账号与历史，走 session/WebView 静默重登兜底；下次重新登录后补齐字段 |
| Logo 资源缺失/加载失败 | 背景空白 | 资源随应用打包；CSS `background-image` 失效时仅无背景，不影响文字与按钮；构建前检查资源存在 |

## 7. 实施顺序与验证

1. **数据层**：`model.rs` 新增 `AccountType`、扩展 `Account/AccountView/UsageSummary`、`Credentials/NewAccount`；`db.rs` 迁移 v2、`find_by_identity/save_login/update_*_tokens/update_trae_device`；补迁移与 CRUD 单元测试。验证：`cargo test --manifest-path src-tauri/Cargo.toml db::`，并用旧版数据库副本启动确认账号/记录完整。
2. **WorkBuddy API 与领域服务**：新增 `workbuddy_api.rs`（HTTP、UA、endpoint、错误解析）、`workbuddy_auth.rs`（登录/静默重登/刷新锁）、`workbuddy_usage.rs`（余额/明细/概览）；用 `wiremock` 覆盖 auth state/token/login、refresh 轮换、签到 1001/1002/1003/401/5xx/blocked、summary/packages 映射。验证：`cargo test --manifest-path src-tauri/Cargo.toml workbuddy`。
3. **Trae 认证改造**：新增 `trae_auth.rs`（设备生成、DeviceProof、ExchangeToken、回退链）；改造 `login.rs` 浏览器授权回调；`Cargo.toml` 增加 `p256`（`ecdsa`/`pkcs8`）与 `url`；`webview2_probe.rs` 增加按 URI 清 Cookie。验证：单元测试签名串/响应解析；手工验证 Trae 登录与续期、旧账号兜底。
4. **签到与调度**：`checkin.rs` 按类型分发、`checkin_workbuddy_one`、错误映射；`error_map.rs` 增加 WorkBuddy 动作；`schedule.rs` 过滤冷却账号；`commands.rs` 调整 `login_account`、按类型分发 `get_balance/get_credits_history/get_usage/refresh_nickname/renew_device_id`，删除 `import_local_account`；`lib.rs` 注册新模块并移除导入命令。验证：`cargo test --manifest-path src-tauri/Cargo.toml checkin schedule`。
5. **前端**：`types.ts`/`api.ts`/`stores/accounts.ts` 增加 `account_type`、移除 `importLocalAccount`；`AddAccountModal.vue` 类型选择与单按钮；`AccountRow.vue` 类型标识、Logo 背景、按类型重登/刷新；`UsageDashboardModal.vue` 额度概览与 `notice` 占位；`SettingsView.vue`/`README.md` 文案；新增 `src/assets/brands/{trae,workbuddy}.{svg,png}`（官网下载）。验证：`pnpm test`、`pnpm build`。
6. **联调回归**：`pnpm tauri dev` 手工验证 FR-WB-01~24：旧库升级、两类账号登录、WorkBuddy 签到/安全拦截/静默重登、积分余额/明细/看板、Trae refresh token 续期与回退、本机导入入口消失、Logo 离线显示、通知文案；最后 `cargo test --manifest-path src-tauri/Cargo.toml` 与 `pnpm test` 全绿。
