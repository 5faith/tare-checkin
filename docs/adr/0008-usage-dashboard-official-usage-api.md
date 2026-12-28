# 用量看板改用官方网页同源的用量接口

网页版用量看板已切换到新接口组：`query_user_usage_window`（区间积分汇总）、`query_user_usage_primary`（首层聚合，含项目名与模型列表）、`query_user_usage_detail`（首层聚合下的明细）。旧的 `query_user_usage_group_by_session` 在 2026-12-22 之后不再返回新数据，且不提供区间汇总。我们统一改为新接口：总量按区间调用 window；7 天/30 天的每日柱逐日调用 window（含节流）；项目数与模型占比取自 primary；今日的小时分布取自 detail 的 `last_occurred_at`。新接口无 token 字段，Token 区块从前端下线；“用量记录”改为“项目数”。不再展示或存储提问预览，也不持久化用量数据。

**Status**: accepted

## Considered Options

- **保留旧会话接口做兜底**：旧接口已停止返回新数据，双通道只会让“某些天没数据”这类问题更难排查，删除。
- **7 天/30 天只调一次 window，再按比例拆分到每日**：少 30 次请求，但每日柱会成为估算值，无法与网页看板对账，拒绝。
- **模型占比逐项目调 detail 精确拆分**：30 天内项目数可达上百，请求量与风控风险过高；改为在 primary 的模型列表间均摊该项目的消耗，合计仍与总消耗一致。

## Consequences

- 30 天视图首次加载约 1 + 30 + N（primary 分页）次请求，请求之间保留 150ms 间隔。
- 首层聚合与明细接口的 `page_size` 上限为 20，翻页必须带响应里的 `next_cursor`（`page_num > 1` 会被判为参数错误）。
- 今日小时分布依赖 detail 的最近发生时间；detail 查询失败时退回 primary 的最近发生时间，仅粗略分布。
- 一个项目涉及多个模型时，消耗按模型数均摊，模型占比是近似值。
- 只能查看最近 30 天，无法回看更早的用量。

Supersedes: ADR-0007
