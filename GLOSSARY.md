# Trae 多账号签到桌面工具

一个 Windows 自用桌面小工具：管理多个 Trae CN 账号，完成每日签到并查看结果。

## Language

**Trae CN**：
字节跳动的 AI IDE 国内版（trae.cn），也是本工具唯一支持的服务端；国际版没有签到入口。
_Avoid_: Trae、trae.ai

**账号 (Account)**：
应用中配置的一个 Trae CN 用户身份，由 JWT 中的 userId 唯一标识，持有一组凭据和一个设备号。
_Avoid_: 用户、用户名称

**备注名 (Remark)**：
用户为账号设置的可读名称，仅保存在本地，不来自 Trae 的资料接口。
_Avoid_: 昵称、用户名、手机号

**凭据 (Credential)**：
账号调用 Trae 接口所需的认证材料，即会话 Cookie 与 Cloud-IDE JWT 的组合。
_Avoid_: Token、密码

**会话 (Session)**：
登录 Trae 后下发的长效 Cookie（`X-Cloudide-Session`），约 14 天有效，可换取有效期约 8 小时的 JWT。
_Avoid_: 登录态、Cookie

**签到 (Check-in)**：
通过 Trae 每日签到接口领取积分的动作；每个账号每个自然日至多一次。
_Avoid_: 打卡、登录

**签到记录 (Check-in Record)**：
某个账号在某一天执行签到的结果，包含状态、所得积分与错误信息。
_Avoid_: 日志、历史

**设备号 (Device ID)**：
随签到请求发送的账号级设备标识；Trae 按设备号计算签到名额，因此每个账号使用独立设备号。
_Avoid_: 机器码、设备指纹

**停用 (Disabled)**：
账号的一种状态；停用后不参与“一键签到”，但保留配置与历史。
_Avoid_: 删除、禁用

**一键签到 (Check-in All)**：
按顺序对全部启用账号执行签到的操作。
_Avoid_: 批量签到

**内嵌登录 (Embedded Login)**：
在应用内的 WebView 窗口完成 Trae 登录，并自动读取凭据的方式。
_Avoid_: 自动登录、网页登录

**本机导入 (Local Import)**：
从本机 Trae CN 客户端的 `storage.json` 读取当前已登录账号的凭据。
_Avoid_: 客户端登录、扫码登录

**需重新登录 (Re-login Required)**：
会话或 JWT 刷新失败后账号进入的状态，需要重新完成内嵌登录或本机导入。
_Avoid_: 过期、失效

**冷却 (Cooldown)**：
接口返回限流或风控错误后，一段时间内不再重试该账号的状态。
_Avoid_: 重试、等待

**积分 (Credits)**：
Trae 的奖励点数；每日签到获得 100（免费用户）或 200（会员），有效期 31 天。
_Avoid_: 额度、余额

**便携模式 (Portable Mode)**：
程序数据（数据库、日志、WebView 数据）保存在可执行文件所在目录，而非 `%APPDATA%`。
_Avoid_: 绿色版、免安装
