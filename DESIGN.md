---
version: alpha
name: tare-checkin-design
description: 紧凑型浅色桌面工具，信息密度高、单一蓝色强调色、以发丝线分隔层级

# 唯一取值源：正文只引用 {colors.x} / {typography.x} / {rounded.x} / {spacing.x} / {components.x}，不写裸数值。
# 平台为 Tauri + WebView2 桌面 Web，全文件统一使用 px。
colors:
  ink: "#1f2329"
  sub: "#8a919b"
  accent: "#3b82f6"
  accent-soft: "#e8f0fe"
  positive: "#16a34a"
  negative: "#e5484d"
  negative-soft: "#fdecec"
  negative-border: "#f0b4b6"
  brand-on: "#ffffff"
  surface: "#ffffff"
  surface-subtle: "#f7f8fa"
  background: "#f5f6f8"
  border: "#e5e7eb"
  mask: "rgba(0, 0, 0, 0.3)"
  window-close: "#ff5f57"
  window-min: "#febc2e"

typography:
  display:
    fontFamily: '"Segoe UI", "Microsoft YaHei", sans-serif'
    fontSize: "16px"
    fontWeight: 600
    lineHeight: "20px"
  title:
    fontFamily: '"Segoe UI", "Microsoft YaHei", sans-serif'
    fontSize: "14px"
    fontWeight: 600
    lineHeight: "20px"
  body:
    fontFamily: '"Segoe UI", "Microsoft YaHei", sans-serif'
    fontSize: "13px"
    fontWeight: 400
    lineHeight: "18px"
  small:
    fontFamily: '"Segoe UI", "Microsoft YaHei", sans-serif'
    fontSize: "12px"
    fontWeight: 400
    lineHeight: "16px"
  caption:
    fontFamily: '"Segoe UI", "Microsoft YaHei", sans-serif'
    fontSize: "11px"
    fontWeight: 400
    lineHeight: "14px"
  micro:
    fontFamily: '"Segoe UI", "Microsoft YaHei", sans-serif'
    fontSize: "9px"
    fontWeight: 400
    lineHeight: "12px"

rounded:
  xs: "3px"
  sm: "4px"
  md: "6px"
  lg: "8px"
  xl: "10px"
  full: "9999px"

spacing:
  base: "2px"
  xxs: "2px"
  xs: "4px"
  sm: "6px"
  md: "8px"
  lg: "12px"
  xl: "16px"
  xxl: "24px"
  none: "0px"

components:
  window:
    width: "440px"
    height: "660px"
    minWidth: "400px"
    minHeight: "560px"
  titlebar:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    typography: "{typography.title}"
    height: "36px"
  tab:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.sub}"
    activeBackgroundColor: "{colors.accent-soft}"
    activeTextColor: "{colors.accent}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    height: "28px"
  button-primary:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.brand-on}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    height: "30px"
    paddingX: "{spacing.lg}"
  button-default:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    borderColor: "{colors.border}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    height: "30px"
    paddingX: "{spacing.lg}"
  button-danger:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.negative}"
    borderColor: "{colors.negative-border}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    height: "30px"
    paddingX: "{spacing.lg}"
  button-icon:
    backgroundColor: "transparent"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
    size: "28px"
    smallSize: "22px"
  input:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    borderColor: "{colors.border}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    height: "30px"
    paddingX: "{spacing.md}"
  account-row:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    borderColor: "{colors.border}"
    typography: "{typography.body}"
    rounded: "{rounded.lg}"
    padding: "10px"
  modal:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.xl}"
    padding: "{spacing.xl}"
    width: "300px"
    historyWidth: "340px"
    usageWidth: "min(420px, calc(100vw - 24px))"
  balance-pill:
    backgroundColor: "{colors.surface-subtle}"
    textColor: "{colors.ink}"
    borderColor: "{colors.border}"
    typography: "{typography.small}"
    rounded: "{rounded.full}"
    height: "24px"
    paddingX: "{spacing.md}"
  chart-bar:
    backgroundColor: "{colors.accent}"
    rounded: "{rounded.xs} {rounded.xs} 0 0"
    plotHeight: "120px"
    labelHeight: "16px"
---
# Trae 签到 · Design System（页面开发规范）

> 本文件是前端页面（Vue 组件 / 视图）开发与视觉取值的唯一来源。
> 页面只引用这里的 token（落地为 `src/styles.css` 中的 CSS 变量），不写裸数值。
> 单位统一为 `px`，运行环境为 Tauri + WebView2 桌面窗口。
> 结构参考 https://github.com/VoltAgent/awesome-design-md （YAML token + 分类说明 + Do/Don't + 已知缺口）。

## Overview 概览

紧凑型浅色桌面工具：单窗口 + 顶部标签页，信息密度高，靠字重与发丝线建立层级，全站只使用一个蓝色强调色。

- 关键特征 1：单一强调色 `{colors.accent}`，只用于主按钮、激活态与图表柱子。
- 关键特征 2：浅灰页面底 `{colors.background}` + 白色卡片 `{colors.surface}`，用 1px `{colors.border}` 分隔。
- 关键特征 3：小尺寸控件（按钮 30px、图标按钮 22–28px），适配 440×660 窄窗口。
- 关键特征 4：标题栏为 macOS 风格红黄绿圆点，放在右上角。

## 页面开发约定

### 文件与结构
- 页面放 `src/views/`，可复用组件放 `src/components/`，状态放 `src/stores/`，后端调用统一走 `src/api.ts`。
- 一律使用 `<script setup lang="ts">` 单文件组件；组件只通过 `props` 接收数据、`defineEmits<{ close: [] }>()` 向父级回传事件。
- 不引入新的 UI 组件库或 CSS 框架，优先复用 `AccountRow` / `AddAccountModal` / `CreditsHistoryModal` / `UsageDashboardModal` / `TitleBar`。
- 样式统一写在 `src/styles.css` 的全局类中，组件内不新增 `<style>` 块；仅动态尺寸（如柱状图高度）允许 `:style` 绑定。

### 取值与样式
- 颜色、字号、圆角、间距必须取自本文件 token；`src/styles.css` 的 `:root` 是唯一允许出现 `#RRGGBB` 的位置。
- 新增 token 先改本文件 frontmatter，再改 `src/styles.css`，最后在页面中使用。
- 状态不只靠颜色表达：成功/失败需同时有文案（如「已签」「签到失败」）。
- 布局变化遵循窗口约束：默认 `{components.window.width}`×`{components.window.height}`，最小 `{components.window.minWidth}`×`{components.window.minHeight}`，弹层宽度不得超过 `calc(100vw - 24px)`。

### 交互与状态
- 异步操作必须覆盖加载中 / 成功 / 失败三态，加载中禁用按钮并显示「…」后缀文案（如「签到中…」）。
- 空态、错误态必须有文案：空态用 `.empty` 或 `.hint`，错误用 `.error` 与 `{colors.negative}`。
- 图标按钮必须同时提供 `title` 与 `aria-label`，点击区最小 `{components.button-icon.smallSize}`。
- 表单校验在提交时触发，错误文案就地展示，不弹系统弹窗。
- 日期计算必须使用本地时区（参考 `HistoryView.vue` 的 `localMonth` / `localDate`）。

### 日志
- 关键交互（登录、签到、别称修改、刷新）补充 `console.info`，异常分支补充 `console.warn`，统一带模块前缀，如 `console.info("[account] 别称已更新", id, value)`。

## 1. 色彩 Colors

### 语义色
| Token | 取值 | 用途 | 禁止 |
| --- | --- | --- | --- |
| `{colors.ink}` | #1f2329 | 主文案、标题、金额 | 用于辅助说明 |
| `{colors.sub}` | #8a919b | 副标题、时间戳、占位、未激活标签 | 与 ink 混用表达同一层级 |
| `{colors.accent}` | #3b82f6 | 主按钮、激活态、链接、图表柱 | 大面积文字背景 |
| `{colors.accent-soft}` | #e8f0fe | 激活标签底色 | 正文底色 |
| `{colors.positive}` | #16a34a | 签到成功状态 | 用于错误 |
| `{colors.negative}` | #e5484d | 错误、删除、过期 | 用于成功状态 |

### 品牌与背景
| Token | 取值 | 用途 |
| --- | --- | --- |
| `{colors.brand-on}` | #ffffff | 强调色上的文字 |
| `{colors.surface}` | #ffffff | 卡片、弹层、输入框、标题栏 |
| `{colors.surface-subtle}` | #f7f8fa | 积分胶囊、历史记录行、统计块 |
| `{colors.background}` | #f5f6f8 | 页面底色 |
| `{colors.border}` | #e5e7eb | 1px 描边、分隔线 |
| `{colors.negative-soft}` | #fdecec | 危险按钮悬停底色 |
| `{colors.negative-border}` | #f0b4b6 | 危险按钮描边 |
| `{colors.mask}` | rgba(0,0,0,0.3) | 弹层遮罩 |
| `{colors.window-close}` | #ff5f57 | 标题栏关闭圆点 |
| `{colors.window-min}` | #febc2e | 标题栏最小化圆点 |

- 图表系列色：目前仅单系列，固定使用 `{colors.accent}`。
- 渐变与阴影：不使用装饰性渐变；当前全站无阴影，仅用 1px `{colors.border}` 表达层级。

## 2. 字体 Typography

### 字体族
- 正文 / 界面：`"Segoe UI", "Microsoft YaHei", sans-serif`
- 数字：使用 `font-variant-numeric: tabular-nums` 保持对齐（新增数字展示区时应用）。

### 层级
| Token | 字号 | 字重 | 行高 | 用途 |
| --- | --- | --- | --- | --- |
| `{typography.display}` | 16px | 600 | 20px | 统计主数值（用量看板） |
| `{typography.title}` | 14px | 600 | 20px | 弹层/页面标题、分区标题、标题栏标题 |
| `{typography.body}` | 13px | 400 | 18px | 列表主文案、按钮、输入框 |
| `{typography.small}` | 12px | 400 | 16px | 状态、说明、历史记录、表单标签 |
| `{typography.caption}` | 11px | 400 | 14px | 来源标签、角标、统计说明 |
| `{typography.micro}` | 9px | 400 | 12px | 图表坐标轴与柱顶数值 |

### 排版原则
- 全站只保留以上 6 档字号；需要强调时优先加字重（600），不新增字号。
- 表格、记录列表内的文字不超过 `{typography.body}`，辅助信息降一档。

## 3. 布局 Layout

- 间距基数 `{spacing.base}`（2px），只允许整数倍，禁止 5 / 7 / 9 / 13 / 15px 这类非基数间距。
- 常用值：`{spacing.xs}` / `{spacing.sm}` / `{spacing.md}` / `{spacing.lg}` / `{spacing.xl}` / `{spacing.xxl}`。
- 内容区边距：`{spacing.lg}`；列表行间距：`{spacing.md}`；卡片内边距：10px；控件间距：`{spacing.md}`。
- 工具栏 `.toolbar` 位于内容区顶部，按钮间距 `{spacing.md}`，与下方列表间距 `{spacing.lg}`。
- 留白原则：列表区允许紧凑，空态区域上下留白 `{spacing.xxl}` 以上。

## 4. 层次与阴影 Elevation & Depth

| 层级 | 表现 | 用途 |
| --- | --- | --- |
| Flat | 无阴影、无描边 | 页面主体 |
| Hairline | 1px `{colors.border}` | 卡片、标题栏、标签栏分隔 |
| Overlay | `{colors.mask}` 遮罩 + 白色弹层 | 所有弹层（历史积分、用量看板、添加账号、删除确认） |

- 阴影原则：当前不使用 box-shadow，层级靠描边与遮罩区分；新增层级前先更新本文件。

## 5. 形状 Shapes

| Token | 取值 | 用途 |
| --- | --- | --- |
| `{rounded.xs}` | 3px | 柱状图柱顶 |
| `{rounded.sm}` | 4px | 图标按钮悬停底、行内编辑输入框 |
| `{rounded.md}` | 6px | 按钮、输入框、标签页、记录行 |
| `{rounded.lg}` | 8px | 账号卡片、统计块 |
| `{rounded.xl}` | 10px | 弹层 |
| `{rounded.full}` | 9999px | 积分胶囊、标题栏圆点 |

## 6. 组件 Components

每个组件写清「用哪些 token + 尺寸 + 状态」，状态只写默认 / 按下 / 禁用 / 加载。

### 窗口与标题栏
- 窗口：`{components.window}` — 默认 440×660，最小 400×560，支持用户调整大小。
- 标题栏：`{components.titlebar}` — 高 36px，背景 `{colors.surface}`，底部 1px `{colors.border}`，标题居中 `{typography.title}`；右上角红黄绿圆点 16px，圆点使用 SVG 绘制并通过 flex 居中，悬停显示操作符号。

### 标签页
- 标签：`{components.tab}` — 高 28px，等分宽度，未激活文字 `{colors.sub}`，激活底色 `{colors.accent-soft}` + 文字 `{colors.accent}` 且字重 600。

### 按钮
- 主按钮：`{components.button-primary}` — 高 30px，背景 `{colors.accent}`，文字 `{colors.brand-on}`，圆角 `{rounded.md}`。
- 次按钮：`{components.button-default}` — 白底 `{colors.border}` 描边，用于取消/次要操作。
- 危险按钮：`{components.button-danger}` — 白底、`{colors.negative}` 文字与 `{colors.negative-border}` 描边，仅用于删除确认。
- 图标按钮：`{components.button-icon}` — 常规 28px、行内小图标 22px，透明底，必须提供 `title` 与 `aria-label`。
- 禁用态：`opacity: 0.5` + `cursor: not-allowed`；加载态：按钮禁用并切换为「…中」文案。

### 列表与卡片
- 账号卡片：`{components.account-row}` — 白底、1px `{colors.border}` 描边、圆角 `{rounded.lg}`、内边距 10px；列表项间距 `{spacing.md}`。
- 主文案 `{typography.body}` 加粗，副文案（昵称、状态、积分）用 `{typography.small}` + `{colors.sub}`；超长昵称单行省略（`text-overflow: ellipsis`）。
- 历史记录行：`{colors.surface-subtle}` 底、圆角 `{rounded.md}`、内边距 `{spacing.md}`、字号 `{typography.small}`；来源标签用 `{typography.caption}` 加 1px 描边。
- 品牌底纹：账号卡片右上角锚定品牌图标（宽 116px、上下贴满卡片、右侧出血 12px），`blur(0.6px)` + `opacity: 0.58`，并用 `mask-image: linear-gradient(90deg, transparent 0%, #000 46%)` 向左渐隐，确保图标的硬边化进白卡、文字区不压图；图标资源只用正方形图标，不含品牌字标。
- 空态：`.empty` 居中、`{colors.sub}`、上边距 40px；弹层内空态用 `.hint`。

### 输入与表单
- 输入框：`{components.input}` — 高 30px、圆角 `{rounded.md}`、1px `{colors.border}` 描边、左右内边距 `{spacing.md}`；占位文案用 `{colors.sub}`。
- 表单标签：纵向排列，标签文字 `{typography.small}` + `{colors.sub}`，标签与控件间距 `{spacing.sm}`。
- 校验：提交时触发，错误文案使用 `.error`（`{typography.small}` + `{colors.negative}`）；保存成功提示放在按钮右侧（`.save-row`），避免页面高度跳动。

### 弹层与菜单
- 弹层：`{components.modal}` — 白底、圆角 `{rounded.xl}`、内边距 `{spacing.xl}`、纵向间距 `{spacing.lg}`；宽 300px，历史积分 340px，用量看板 `min(420px, calc(100vw - 24px))`。
- 遮罩：`{colors.mask}`，点击遮罩关闭（`@click.self`）；危险操作确认弹层不响应遮罩关闭。
- 弹层标题：`{typography.title}`；操作区 `.modal-actions` 按钮间距 `{spacing.md}`。
- 积分胶囊：`{components.balance-pill}` — 高 24px、`{rounded.full}`、`{colors.surface-subtle}` 底。
- 图表：柱高按数据动态计算，最高占绘图区 85%；柱子与横轴标签分离布局，标签不换行；Y 轴与柱顶数值使用 `{typography.micro}`。

## 7. 动效 Motion

- 只做状态过渡（展开 / 收起 / 切换），时长 150–250ms，避免装饰性动画。
- 列表增删使用默认渲染，不自定义位移曲线。

## 8. Do's and Don'ts

### Do
- 页面代码只引用 token，不写裸 `#RRGGBB`、裸字号、裸间距。
- 同一语义只保留一个取值，出现「相似但不同」先合并。
- 新页面优先复用 `src/components/` 现有组件与 `src/styles.css` 现有类。
- 关键操作补充带模块前缀的 `console.info` / `console.warn`。
- 异步操作补齐加载 / 成功 / 失败三态与空态文案。

### Don't
- 禁止出现「差不多」的第二个灰色或第二个蓝色。
- 禁止用颜色单独承载语义（红 / 绿之外必须有符号或文案）。
- 禁止在组件内新增 `<style>` 块或内联静态样式。
- 禁止引入新的 UI 组件库 / CSS 框架。
- 禁止在页面中使用 `new Date()` 的 UTC 方法做日期分组（统一本地时区）。

## 9. 响应式与适配 Responsive Behavior

- 桌面固定窗口：宽度在 400–440px 之间变化时，内容区单列布局不变，弹层宽度按 `calc(100vw - 24px)` 收缩。
- 图表区域横向溢出时使用 `.usage-plot` 横向滚动，不压缩柱子宽度。
- 系统字号缩放上限：1.3；超过后截断说明文字而不是撑破布局。
- 最小点击区：桌面端当前为 22–28px（见 Known Gaps）；新增图标按钮不得小于 `{components.button-icon.smallSize}`。

## 10. 暗色 Dark Mode

- 暂不支持暗色模式；如后续引入，先在 `src/styles.css` 定义 `@media (prefers-color-scheme: dark)` 下的 token 映射，再改页面。
- 深色下禁止纯黑底 + 纯白字；对比度 ≥ 4.5:1。

## 11. 可访问性 Accessibility

- 所有图标按钮提供 `aria-label` 与 `title`。
- 文本与背景对比度 ≥ 4.5:1（大字号 ≥ 3:1）。
- 动态内容变化（签到结果、保存提示）需要可被读屏感知。
- 中文输入法组合输入期间（`e.isComposing`）不触发 Enter 保存 / Esc 取消。

## 12. 迭代指南 Iteration Guide

1. 一次只改一个组件，直接引用它的 token 名（如 `{components.button-primary}`）。
2. 组件变体（按下 / 禁用 / 加载）单独写状态说明，不用内联 hex。
3. 新增 token 先改本文件 frontmatter，再改 `src/styles.css`；一次提交只引入一组新 token。
4. 只写能从现有页面观察到的状态；观察不到的写入 Known Gaps。

## 13. 已知缺口 Known Gaps

- `src/styles.css` 中仍存在未收敛为 CSS 变量的裸色值（如 `#f7f8fa`、`#e8f0fe`、`#16a34a`、`#f0b4b6`、`#fdecec`）与裸字号（8px / 15px / 16px），尚未完成 token 迁移。
- 图标按钮点击区 22–28px，低于 44px 无障碍建议值；桌面紧凑布局下的取舍尚未确认。
- 暗色模式未设计。
- 悬浮（hover）态尚无统一 token，仅按组件逐个定义。
- 表单校验错误态只覆盖添加账号弹层的空备注场景，其余表单未设计。

## 14. 检查清单

- [ ] 页面内没有裸色值 / 裸字号 / 裸间距
- [ ] 所有间距是 `{spacing.base}` 的整数倍
- [ ] 图标按钮提供 `title` 与 `aria-label`
- [ ] 数字展示区使用等宽数字字体
- [ ] 空态 / 错误态 / 加载态都有文案，且颜色取自语义 token
- [ ] 正文中引用的 token 都在 frontmatter 中定义
- [ ] 全文件单位统一为 px
- [ ] 关键操作有带模块前缀的日志
