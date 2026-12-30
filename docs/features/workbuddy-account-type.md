# WorkBuddy 账号类型 · 需求

| 项 | 内容 |
| --- | --- |
| 模块 | 账号类型扩展（WorkBuddy） |
| 状态 | 未实现 |
| 关联页面 | 账号页、添加账号弹窗、历史页、设置页、积分明细弹窗、用量看板弹窗 |
| 相关模块（可选） | Trae 账号登录、签到、定时签到、签到记录、积分、用量看板、系统通知 |
| 最后确认 | 2026-12-30 已确认 |

## 1. 背景与目标

- 谁在用：本工具的 Windows 自用用户，同时持有 Trae CN 与 WorkBuddy 账号。
- 解决什么问题：当前应用只支持 Trae CN 账号；用户希望在同一应用内添加 WorkBuddy 账号，并复用现有的签到、定时签到、历史记录、积分与用量能力。
- 不做会怎样：需要每天打开 WorkBuddy 官方客户端手动签到，无法统一查看历史、积分与定时执行。
- 参考实现：
  - WorkBuddy：`@magpie-community/opencode-workbuddy-auth` v0.2.95 的 browser sign-in、token refresh、billing meter check-in 与 credits 读取流程（国内版 `workbuddy`，域名 `copilot.tencent.com`）。
  - Trae 续期：`@magpie-community/opencode-trae-auth` v0.2.109 的 refresh token 续期与设备绑定 `ExchangeToken` 流程。

## 2. 范围

**范围内**：

- 账号类型扩展：新增 `workbuddy` 类型，与现有 `trae` 类型并存。
- WorkBuddy 内嵌登录、凭据持久化、访问令牌刷新与静默重登。
- WorkBuddy 每日签到（活动状态查询 + 领取）及结果映射。
- WorkBuddy 积分余额、积分明细、用量看板（按可用的 WorkBuddy 计费接口尽力支持）。
- 复用现有账号管理、一键签到、定时签到、补签、失败重试、签到记录与系统通知。
- Trae 登录与静默重登参考 `opencode-trae-auth` 的浏览器授权与 refresh token 续期方式改造。
- 统一移除 Trae 与 WorkBuddy 的"导入本机客户端"功能。
- 前端账号类型展示、列表行品牌 Logo 背景与两类账号的差异化入口。

**范围外**：

- WorkBuddy AI 国际版（`www.workbuddy.ai`）：不支持，不预留类型或配置扩展位。
- WorkBuddy API Key 登录：无法参与签到，且积分未知。
- 本机客户端导入（Trae 与 WorkBuddy 均移除）：不再读取 Trae `storage.json` 或 WorkBuddy 桌面登录文件。
- WorkBuddy 模型列表、聊天代理、语音等插件能力：与本工具无关。
- Trae Global 支持：本工具仍仅支持 Trae CN。

## 3. 术语

| 术语 | 含义 |
| --- | --- |
| 账号类型 (Account Type) | 账号所属服务类型，取值 `trae` / `workbuddy`；旧账号迁移为 `trae` |
| WorkBuddy | 腾讯 WorkBuddy 国内版，接口默认域名 `copilot.tencent.com` |
| 访问令牌 (Access Token) | WorkBuddy 登录或刷新得到的 `accessToken`，随请求以 `Authorization: Bearer` 发送 |
| 刷新令牌 (Refresh Token) | 用于续期访问令牌的 `refreshToken`，WorkBuddy 每次续期后轮换；Trae CN 设备绑定续期不轮换 |
| 企业账号 (Enterprise Account) | 登录时绑定了 `enterpriseId` 的团队/教育等账号；与个人账号可能共享同一 `uid` |
| 内嵌登录 (Embedded Login) | 在应用内 WebView 打开服务授权页并自动换取凭据的方式 |
| 静默重登 (Silent Re-login) | 凭据失效时在隐藏 WebView 中复用持久化登录态自动重新获取凭据，无需用户操作 |
| 需重新登录 (Re-login Required) | 刷新令牌失效且静默重登失败后账号进入的状态 |
| 安全拦截 (Security Block) | WorkBuddy 签到返回含 `blocked for security` 的拒绝，当天自动签到不再重试 |

## 4. 需求清单

| 编号 | 需求 | 验收（可观测） |
| --- | --- | --- |
| FR-WB-01 | 账号表新增 `account_type` 字段，取值 `trae` / `workbuddy`，默认 `trae`；升级后既有账号全部为 `trae`，原有凭据与签到记录不丢失。 | 旧数据库升级后启动，账号列表完整，既有账号类型显示为 `trae`。 |
| FR-WB-02 | 账号唯一性按 `(account_type, uid, enterprise_id)` 判定；同一 `uid` 的 Trae 与 WorkBuddy 账号、同一 WorkBuddy `uid` 的个人与企业账号可并存；同类型同 `uid` 同企业重复登录时更新原账号凭据而不新增。 | 同一 `uid` 的 Trae 与 WorkBuddy 账号分别登录后列表有两条；同一 WorkBuddy 账号重复登录后账号数不增加。 |
| FR-WB-03 | 添加账号弹窗提供"账号类型"选择（Trae / WorkBuddy，默认 Trae）；选择 WorkBuddy 时使用 WorkBuddy 内嵌登录流程；弹窗仅保留"内嵌登录"和"取消"（本机导入移除见 FR-WB-23）。 | 选择 WorkBuddy 后点击内嵌登录打开 WorkBuddy 授权页；选择 Trae 时仍打开 Trae 登录页。 |
| FR-WB-04 | WorkBuddy 内嵌登录先 `POST /v2/plugin/auth/state?platform=workbuddy` 获取 `state` 与 `authUrl`，在应用内 WebView 打开 `authUrl`（附加 `version` 与 `loginSessionId`），每 1 秒轮询 `GET /v2/plugin/auth/token?state=<state>`，最长 5 分钟；令牌就绪后轮询 `GET /v2/plugin/login/account?state=<state>` 获取 `uid` 与账号资料，成功后关闭窗口并保存凭据。 | 完成授权后窗口自动关闭，账号出现在列表且昵称正确；关闭窗口提示"登录已取消"；超时提示"登录超时"。 |
| FR-WB-05 | 登录成功后保存 `uid`、昵称（优先 `nickname`，其次 `phoneNumber`、`uid`）与企业信息；账号非个人且登录接口未返回 `enterpriseId` / `enterpriseName` 时，调用 `GET /v2/plugin/accounts` 解析；展示名按"昵称 · 企业名"或"昵称 · enterprise `<id 后 6 位>`"拼接。 | 企业账号登录后昵称包含企业名；后续请求携带 `X-Enterprise-Id` 与 `X-Tenant-Id`。 |
| FR-WB-06 | WorkBuddy 访问令牌与刷新令牌使用现有 Windows DPAPI 加密存储；同时持久化 `access_expires_at`、`refresh_expires_at`、`domain`、`enterprise_id`、`last_login_at`；日志与错误信息不得输出令牌原文。 | 数据库文件中查不到令牌明文；重启应用后无需重新登录即可签到。 |
| FR-WB-07 | 调用 WorkBuddy 接口前检查访问令牌：到期前 60 秒内刷新；长寿命令牌（总有效期超过 20 天）在剩余不足 10 天或签发超过 1 天时刷新；刷新调用 `POST /v2/plugin/auth/token/refresh`（`X-Refresh-Token`、`X-Auth-Refresh-Source: plugin`、`X-Domain`、企业头），成功后轮换并立即落库；同一账号并发请求只允许一个刷新进行。 | 模拟令牌临近过期时仅发出一次刷新请求，数据库中的刷新令牌更新为新值。 |
| FR-WB-08 | WorkBuddy 接口返回 401 时最多刷新一次并重试原请求一次；刷新令牌被判定失效（`invalid_grant`、`revoked` 且 `code=12153` 或 HTTP 401）时先尝试静默重登（FR-WB-21），静默重登失败才将账号置为 `needs_login` 并保留账号与历史；其他刷新失败保留旧访问令牌继续使用，后续重试。 | 模拟刷新返回 `invalid_grant` 且静默重登失败后账号状态显示"需重新登录"；模拟网络超时后账号仍可继续签到。 |
| FR-WB-09 | WorkBuddy 签到先 `POST /v2/billing/meter/checkin-activity-status`：`active=false` 记为 `failed`（`error_code=inactive`）；`today_checked_in=true` 记为 `already` 并记录 `today_credit` 或 `daily_credit`；否则 `POST /v2/billing/meter/daily-checkin`，成功记为 `success` 并记录 `credit`（无有效数值记 0）；`streak_days` 不持久化。 | 三种场景分别产生 `inactive` 失败、`already`、`success` 记录；`success` 的积分等于接口 `credit`。 |
| FR-WB-10 | 签到接口 `code=1001` 视为 `already`；`1002` 视为 `failed`（`error_code=ineligible`）；`1003` 视为 `failed`（`error_code=inactive`）；刷新重试后仍返回 401 且资源摘要接口可访问时视为 `failed`（`error_code=ineligible`，提示需在 WorkBuddy 官方客户端签到）；HTTP 5xx 或 `code=10000` 且非安全拦截时重试最多 2 次；其余业务错误记录原始 `code` 与 `message`。 | 各模拟响应得到对应的 `status`、`error_code` 与 `message`。 |
| FR-WB-11 | 签到返回含 `blocked for security`（不区分大小写）时记为 `failed`（`error_code=blocked`），并将账号 `cooldown_until` 设为次日北京时间 00:00；定时签到在冷却期内跳过，手动签到不受冷却限制。 | 模拟安全拦截后当天定时签到不再请求该账号；手动点击签到仍会发出请求。 |
| FR-WB-12 | WorkBuddy 账号与 Trae 账号共同参与一键签到、定时签到、补签与失败重试；签到记录仍按 `(account_id, date)` 每日一行并标记 `manual` / `scheduled`；当天已 `success` / `already` 的账号定时签到跳过。 | 同时存在 Trae 与 WorkBuddy 账号时一键签到依次处理两类账号；历史页能查到 WorkBuddy 记录。 |
| FR-WB-13 | WorkBuddy 账号进入 `needs_login` 后，账号行"重新登录"按钮打开 WorkBuddy 内嵌登录而非 Trae 登录；重新登录成功后状态恢复 `ready` 并清除错误信息。 | `needs_login` 的 WorkBuddy 账号点击重登打开 WorkBuddy 授权页，完成后状态变为 `ready`。 |
| FR-WB-14 | 账号行展示账号类型标识；WorkBuddy 账号展示积分余额、积分明细、用量看板入口并调用 WorkBuddy 对应接口，Trae 账号保持现有入口与行为；昵称、备注、今日状态、签到、停用、删除、重登按钮对两类账号均可用。 | WorkBuddy 账号行显示类型标识、积分与用量按钮；点击后打开 WorkBuddy 数据；Trae 账号展示不变。 |
| FR-WB-15 | 签到汇总与需重新登录通知标题改为不绑定 Trae 的通用文案（"签到完成""需要重新登录"）；设置页底部说明更新为同时支持 Trae CN 与 WorkBuddy。 | 签到完成通知标题不含"Trae"；设置页文案已更新。 |
| FR-WB-16 | 账号上限对 Trae 与 WorkBuddy 账号合计生效，默认 3、可配置 1–10；达到上限时新增任一类型账号均被拒绝。 | 两类账号总数达到上限后点击内嵌登录返回"已达账号上限"提示。 |
| FR-WB-17 | 登录开始/成功/失败、令牌刷新成功/失败、静默重登、签到结果记录 info/warn 日志，包含 `remark`、账号 `id`、结果状态与耗时，不包含任何令牌或完整响应体。 | 日志文件可按账号定位一次登录与签到过程，且搜索不到令牌原文。 |
| FR-WB-18 | WorkBuddy 积分余额：账号行"积分"展示剩余积分，通过 `POST /billing/meter/get-user-resource-summary` 读取；个人账号剩余 = 计划积分剩余 + 额外积分剩余 + 预付余额，企业账号在摘要无套餐时改用 `POST /billing/meter/get-enterprise-user-usage` 的 `limitNum - credit`；读取失败显示 `—` 并提示错误，不影响签到。 | 模拟摘要返回计划 500 已用 120、额外 50 已用 10，则余额显示 420；模拟企业账号 `limitNum=1000`、`credit=200`，则余额显示 800；接口失败时显示 `—`。 |
| FR-WB-19 | WorkBuddy 积分明细：调用 `POST /billing/meter/get-user-resource-paid-packages` 与 `POST /billing/meter/get-user-resource-free-packages`（`PageNumber` 1–10、`PageSize=200`、`Status=[0,3]`，携带 `PackageCodes` 与北京时间当日 `SlicePeriodStartTime`/`SlicePeriodEndTime`），映射为现有 `CreditPack`（`title`、`expire_time`、`total`、`used`）展示在积分明细弹窗；无数据时显示空态。 | 模拟套餐列表返回两条记录，弹窗展示两行且 `total`、`used`、到期时间与接口一致；接口失败时显示空态与错误提示。 |
| FR-WB-20 | WorkBuddy 用量看板：复用现有用量看板入口与今日/7天/30天范围；使用 WorkBuddy 可用的计费数据展示当前周期额度消耗（已用/总量、剩余）与各套餐消耗/到期分布；若官方未提供按日/按模型用量明细接口，则展示上述额度概览并明确提示"暂无用量明细"，不得报错或空白。 | 打开 WorkBuddy 账号用量看板无报错，能看到额度消耗概览；无明细数据时显示"暂无用量明细"占位；Trae 用量看板不受影响。 |
| FR-WB-21 | WorkBuddy 静默重登：刷新失败需要重新登录时，先重新调用 `POST /v2/plugin/auth/state?platform=workbuddy` 获取新的 `authUrl`，在隐藏 WebView 中打开（复用持久化 WebView 数据与登录态），轮询 token 与 login/account；校验返回 `uid` 与 `enterprise_id` 与原账号一致后更新凭据、状态置为 `ready` 并继续原操作；超时 25 秒或校验不一致则中止并进入 `needs_login`。 | 模拟刷新失败但 WebView 仍有 WorkBuddy 登录态：无可见窗口，账号恢复 `ready` 且签到继续；模拟无登录态：25 秒后账号为 `needs_login` 并发送通知。 |
| FR-WB-22 | Trae 登录与静默重登参考 `@magpie-community/opencode-trae-auth`：Trae 内嵌登录按插件浏览器授权流程（`www.trae.cn/authorization`，本地回调）获取 Cloud-IDE-JWT、`refreshToken` 与账号信息，并保存设备信息（`device_id`、`machine_id`、设备密钥）；JWT 过期或刷新失败时优先调用 `POST api.trae.cn/trae/api/v3/oauth/ExchangeToken`（携带 refresh token、`DeviceInfo` 与 `DeviceProof`，设备绑定续期不轮换 refresh token；失败回退 `/cloudide/api/v3/trae/oauth/ExchangeToken`，轮换时落库）；刷新令牌被拒绝才进入需重新登录；现有持久化 WebView Cookie 静默重登保留为兜底。 | Trae 内嵌登录后保存 refresh token 与设备信息；模拟 JWT 过期时优先通过 refresh token 恢复且不打开可见窗口；模拟 refresh token 失效时回退 WebView 静默重登；均失败时账号为 `needs_login`。 |
| FR-WB-23 | 统一移除本机客户端导入：删除添加账号弹窗的"导入本机客户端"按钮、后端 `import_local_account` 命令及相关解析逻辑；Trae 与 WorkBuddy 均只能通过内嵌登录添加账号；既有通过本机导入创建的账号保留可用；README 与设置页不再宣传本机导入。 | 添加账号弹窗仅有"内嵌登录"与"取消"；`import_local_account` 不再可用；既有 Trae 账号仍可正常签到。 |
| FR-WB-24 | 账号列表行背景按账号类型展示对应品牌 Logo：Trae 账号使用 Trae Logo，WorkBuddy 账号使用 WorkBuddy Logo；Logo 从官网下载后作为本地静态资源随应用打包，以低透明度背景形式展示，不遮挡备注、昵称、状态与操作按钮。 | Trae 账号行背景显示 Trae Logo，WorkBuddy 账号行背景显示 WorkBuddy Logo；离线状态下 Logo 正常显示；文字与按钮仍清晰可点。 |

## 5. 数据与状态

- 需要持久化的字段（`accounts`）：

| 字段 | 类型 | 默认值 / 可空 | 说明 |
| --- | --- | --- | --- |
| `account_type` | TEXT | `'trae'`，非空 | `trae` / `workbuddy` |
| `uid` | TEXT | 非空 | WorkBuddy 为登录接口返回的 `uid` |
| `enterprise_id` | TEXT | 可空 | WorkBuddy 企业账号 id；个人账号为空 |
| `domain` | TEXT | 可空 | 登录返回的域名，用于 `X-Domain` 与云托管企业路由 |
| `access_expires_at` | INTEGER | 可空 | 访问令牌到期 Unix 秒；Trae 账号为空 |
| `refresh_expires_at` | INTEGER | 可空 | 刷新令牌到期 Unix 秒；Trae 账号可为空 |
| 凭据 | BLOB | 非空 | DPAPI 加密；Trae 存 JWT + 会话 Cookie + refresh token，WorkBuddy 存访问令牌 + 刷新令牌 |
| `machine_id` | TEXT | 可空 | Trae 续期 `DeviceInfo` 使用的机器标识；WorkBuddy 为空 |
| 设备密钥 | BLOB | 可空 | Trae 设备绑定续期 `DeviceProof` 使用的 ECDSA P-256 密钥，DPAPI 加密 |
| `nickname` | TEXT | 可空 | Trae 来自资料接口；WorkBuddy 登录时写入 |
| `last_refresh_at` | INTEGER | 可空 | 最近刷新成功时间 |
| `cooldown_until` | INTEGER | 可空 | 安全拦截时写为次日北京时间 00:00 |

- `checkin_records` 沿用现有字段：`status` 仍为 `success` / `already` / `failed` / `skipped`；`error_code` 对 WorkBuddy 存数字业务码或 `inactive` / `ineligible` / `blocked`；`source` 仍为 `manual` / `scheduled`。
- 积分余额、积分明细、用量看板数据均实时查询，不新增持久化表；查询失败不写入签到记录。
- 删除语义：删除账号物理删除账号行、凭据与全部签到记录（沿用现有）；停用只停止参与签到，保留凭据与历史。
- 空态与边界：没有 WorkBuddy 账号时列表仅展示 Trae 账号；两类账号合计上限默认 3、可配 1–10；同类型同 `uid` 同企业只保留一条。

## 6. 交互约束

- 添加账号默认类型 Trae；备注名必填，空备注提示"请先填写备注名"；弹窗只保留"内嵌登录"与"取消"。
- WorkBuddy 登录窗口标题"登录 WorkBuddy"，超时 5 分钟；关闭窗口视为取消并提示"登录已取消"；超时提示"登录超时"。
- WorkBuddy 静默重登窗口隐藏、超时 25 秒；校验 `uid` 与 `enterprise_id` 与原账号一致，不一致立即中止。
- WorkBuddy 接口基址默认 `https://copilot.tencent.com`；账号 `domain` 为云托管企业域名（`<enterprise>.sso.copilot.tencent.com`、`<enterprise>.copilot.qq.com`、`<enterprise>.sso.codebuddy.cn`）时请求发往 `https://<domain>`；`tencent.sso.copilot.tencent.com` 仍走默认域名。
- 请求头：`Content-Type: application/json`、`Accept: application/json`；普通请求 `User-Agent: WorkBuddy/<app>`；签到两个接口使用 Electron UA（`WorkBuddy/5.13.2 Chrome/138.0.7204.251 Electron/37.10.3`，Windows 平台串）；`Authorization: Bearer <access>`；`X-User-Id: <uid>`；`X-Domain: <domain>`；`X-Product: SaaS`；`X-IDE-Type: WorkBuddy`；企业账号追加 `X-Enterprise-Id` / `X-Tenant-Id`。
- 计费接口路径：`/billing/meter/get-user-resource-summary`、`/billing/meter/get-user-resource-paid-packages`、`/billing/meter/get-user-resource-free-packages`、`/billing/meter/get-enterprise-user-usage`（均无 `/v2` 前缀，POST JSON）；资源摘要与套餐列表使用 `User-Agent: WorkBuddy/5.13.2` 并带 `Accept-Language: zh`；签到两个接口带 `/v2` 前缀并使用 Electron UA。
- 账号列表行 Logo 使用本地静态资源（Trae 与 WorkBuddy 各一份，来源为各自官网），不依赖运行时网络加载；样式需保证浅色背景下可读。
- 版本号 `5.13.2` 集中为常量配置；WorkBuddy 升级导致 `10085` 等拒绝时只调整常量。
- 轮询参数：token 轮询间隔 1000ms、总超时 300000ms、单次请求超时 15000ms、连续 3 次无响应即失败；业务码 `11217`（token）与 `12151`（login/account）、HTTP 408/429 视为未就绪继续轮询。

## 7. 参考实现要点

- WorkBuddy 登录：`POST /v2/plugin/auth/state?platform=workbuddy` → `data { state, authUrl }`；`GET /v2/plugin/auth/token?state=<state>` → `accessToken` / `refreshToken` / `expiresAt|expiresIn` / `refreshExpiresAt|refreshExpiresIn` / `domain` / `tokenType`；`GET /v2/plugin/login/account?state=<state>` → `uid` / `nickname` / `phoneNumber` / `enterpriseId` / `enterpriseName` / `type`；`GET /v2/plugin/accounts` 用于兜底解析企业信息。
- WorkBuddy 刷新：`POST /v2/plugin/auth/token/refresh`，请求头 `X-Refresh-Token`、`X-Auth-Refresh-Source: plugin`、`X-Domain` 与企业头。
- WorkBuddy 签到：`POST /v2/billing/meter/checkin-activity-status` → `data { active, today_checked_in|todayCheckedIn, today_credit, daily_credit }`；`POST /v2/billing/meter/daily-checkin` → `data { credit, streak_days, message }`；响应统一为 `{ code, msg, data }`，`code=0` 为成功。
- WorkBuddy 积分：资源摘要返回 `Packages`、`CreditGroups`（`Kind=plan_base` 为计划积分，其余 `plan_bonus` / `addon` / `benefit` 为额外积分）、`SubscriptionPackageCode`、`IsPaidUser` 等；套餐列表返回 `Accounts`（分页字段 `PageNumber`、`PageSize`、`Status`、`PackageCodes`），条目含 `PackageCode`、`PackageName`、`CycleCapacitySizePrecise`、`CycleCapacityRemainPrecise`、`DeductionEndTime` / `CycleEndTime` 等；企业账号使用 `/billing/meter/get-enterprise-user-usage` 的 `limitNum`、`credit`、`cycleStartTime`、`cycleResetTime`。
- 领取返回 401 时，用 `POST /billing/meter/get-user-resource-summary` 探测令牌是否仍有效：可访问则视为 `ineligible`（需官方客户端签到）。
- Trae 续期（`opencode-trae-auth`）：浏览器登录页 `www.trae.cn/authorization`（client id `ono9krqynydwx5`），回调携带 Cloud-IDE-JWT、refresh token 与账号；Trae CN 续期 `POST api.trae.cn/trae/api/v3/oauth/ExchangeToken`，请求含 refresh token、`DeviceInfo`（15 位 `device_id` + 64-hex `machine_id`）与 `DeviceProof`（ECDSA-SHA256 签名），refresh token 不轮换；回退 `POST api.trae.cn/cloudide/api/v3/trae/oauth/ExchangeToken`，轮换 refresh token；刷新令牌被拒绝或请求返回 401/1001 时标记需重新登录。
- 来源：`@magpie-community/opencode-workbuddy-auth` v0.2.95 与 `@magpie-community/opencode-trae-auth` v0.2.109 的 README 与 `index.mjs`。

## 8. 开放问题

无。已确认结论：

| 问题 | 确认结果 |
| --- | --- |
| WorkBuddy 版本 | 仅支持国内版 `workbuddy`（`copilot.tencent.com`），不预留国际版 |
| 积分余额、积分明细、用量看板 | 尽力支持：余额与积分明细按计费接口实现；用量看板展示可用额度概览，无明细接口时显示占位提示 |
| 登录方式 | 使用内嵌 WebView |
| API Key 登录与本机导入 | 均不支持；Trae 与 WorkBuddy 的"导入本机客户端"统一移除 |
| 静默重登 | WorkBuddy 支持隐藏 WebView 静默重登；Trae 静默重登参考 `opencode-trae-auth` 的 refresh token 续期 |
| 通知文案 | 改为通用文案"签到完成""需要重新登录" |
| 安全拦截冷却 | 冷却至次日北京时间 00:00；手动签到不受冷却限制 |

## 9. 验收清单

- [ ] FR-WB-01：旧数据库升级后账号完整且既有账号类型为 `trae`。
- [ ] FR-WB-02：同 `uid` 不同类型/不同企业账号可并存，重复登录不新增账号。
- [ ] FR-WB-03：添加弹窗可选 Trae / WorkBuddy，选择后分别进入对应内嵌登录流程。
- [ ] FR-WB-04：WorkBuddy 内嵌登录成功、取消、超时三条路径均符合预期。
- [ ] FR-WB-05：企业账号昵称与请求头正确。
- [ ] FR-WB-06：凭据加密落库，重启后可直接签到。
- [ ] FR-WB-07：临近过期自动刷新且并发只刷新一次。
- [ ] FR-WB-08：401 刷新重试一次；刷新令牌失效先静默重登，失败才置为 `needs_login`；临时失败保留旧令牌。
- [ ] FR-WB-09：签到三种结果（inactive / already / success）与积分正确落库。
- [ ] FR-WB-10：1001 / 1002 / 1003 / 401 / 5xx / 10000 等错误映射正确。
- [ ] FR-WB-11：安全拦截当天定时跳过、手动可重试。
- [ ] FR-WB-12：一键签到、定时签到、历史记录同时覆盖两类账号。
- [ ] FR-WB-13：`needs_login` 的 WorkBuddy 账号可重新登录并恢复 `ready`。
- [ ] FR-WB-14：WorkBuddy 账号行展示类型标识、积分与用量入口，Trae 账号不受影响。
- [ ] FR-WB-15：通知与设置文案不再硬编码 Trae。
- [ ] FR-WB-16：账号上限按两类账号合计生效。
- [ ] FR-WB-17：关键流程有日志且无令牌泄露。
- [ ] FR-WB-18：WorkBuddy 个人/企业账号积分余额计算正确，失败时显示 `—`。
- [ ] FR-WB-19：WorkBuddy 积分明细正确映射并展示，空态/失败态明确。
- [ ] FR-WB-20：WorkBuddy 用量看板展示额度概览，无明细时显示"暂无用量明细"。
- [ ] FR-WB-21：WorkBuddy 静默重登成功续签并继续签到；失败 25 秒后置为 `needs_login`。
- [ ] FR-WB-22：Trae 内嵌登录获取 refresh token，优先通过 refresh token 静默续期，失败回退 WebView 静默重登。
- [ ] FR-WB-23：添加弹窗无"导入本机客户端"，`import_local_account` 移除，旧账号仍可用。
- [ ] FR-WB-24：账号列表行背景按类型显示 Trae / WorkBuddy Logo，离线可用且不遮挡内容。
