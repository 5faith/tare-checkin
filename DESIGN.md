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
# Trae 签到 · Design System

> 本文件是前端页面（Vue 组件 / 视图）开发与视觉取值的唯一来源。
> 页面只引用这里的 token（落地为 `src/styles.css` 中的 CSS 变量），不写裸数值。
> 单位统一为 `px`，运行环境为 Tauri + WebView2 桌面窗口。

## Overview

紧凑型浅色桌面工具：单窗口 + 顶部标签页，信息密度高，靠字重与发丝线建立层级，全站只使用一个蓝色强调色。

- 表面类型：Operate（用户来这里完成一件事——签到、看积分、查用量），因此可预期、可扫读优先于新奇。
- 关键特征 1：单一强调色 `{colors.accent}`，只用于主按钮、激活态与图表柱子。
- 关键特征 2：浅灰页面底 `{colors.background}` + 白色卡片 `{colors.surface}`，用 1px `{colors.border}` 分隔。
- 关键特征 3：小尺寸控件（按钮 30px、图标按钮 22–28px），适配 440×660 窄窗口。
- 关键特征 4：标题栏仿 macOS 交通灯，红（关闭到托盘）+ 黄（最小化）两个圆点，位于右上角。

视觉主张：装饰为零，信息居首。层级只由字号、字重、发丝线与留白建立，绝不引入第二个灰色或第二个蓝色。

## Colors

### 语义色

| Token | 取值 | 用途 | 禁止 |
| --- | --- | --- | --- |
| `{colors.ink}` | #1f2329 | 主文案、标题、金额 | 用于辅助说明 |
| `{colors.sub}` | #8a919b | 副标题、时间戳、占位、未激活标签 | 与 ink 混用表达同一层级 |
| `{colors.accent}` | #3b82f6 | 主按钮、激活态、链接、图表柱 | 大面积文字背景 |
| `{colors.accent-soft}` | #e8f0fe | 激活标签、类型切换、用量分段按钮的底色 | 正文底色 |
| `{colors.positive}` | #16a34a | 签到成功状态 | 用于错误 |
| `{colors.negative}` | #e5484d | 错误、删除、过期 | 用于成功状态 |

### 品牌与背景

| Token | 取值 | 用途 |
| --- | --- | --- |
| `{colors.brand-on}` | #ffffff | 强调色上的文字 |
| `{colors.surface}` | #ffffff | 卡片、弹层、输入框、标题栏、历史记录行 |
| `{colors.surface-subtle}` | #f7f8fa | 积分胶囊、积分明细行、统计块、额度概览块 |
| `{colors.background}` | #f5f6f8 | 页面底色 |
| `{colors.border}` | #e5e7eb | 1px 描边、分隔线、图表虚线网格 |
| `{colors.negative-soft}` | #fdecec | 危险按钮悬停底色 |
| `{colors.negative-border}` | #f0b4b6 | 危险按钮描边 |
| `{colors.mask}` | rgba(0, 0, 0, 0.3) | 弹层遮罩 |
| `{colors.window-close}` | #ff5f57 | 标题栏关闭圆点 |
| `{colors.window-min}` | #febc2e | 标题栏最小化圆点 |

### 用色原则

- 图表系列色：目前仅单系列，固定使用 `{colors.accent}`，柱体透明度 0.85 让柱顶数值仍然可读。
- 渐变：全站不使用装饰性渐变，唯一例外是品牌底纹的遮罩渐隐（见 Components）。
- 一个语义一个取值：状态色只允许 `{colors.positive}` / `{colors.negative}`，不得混用或新增暖灰。
- 颜色不单独承载语义：成功与失败必须同时有文案（「已签」「签到失败」）。

## Typography

### 字体族

- 正文 / 界面：`"Segoe UI", "Microsoft YaHei", sans-serif`
- 数字：使用 `font-variant-numeric: tabular-nums` 保持对齐（新增数字展示区时应用）。

### 层级

| Token | 字号 | 字重 | 行高 | 用途 |
| --- | --- | --- | --- | --- |
| `{typography.display}` | 16px | 600 | 20px | 统计主数值（用量看板的消耗积分 / 项目数 / 日均） |
| `{typography.title}` | 14px | 600 | 20px | 弹层与分区标题（`.settings h3`、用量看板分区） |
| `{typography.body}` | 13px | 400 | 18px | 列表主文案、按钮、输入框、记录行数值 |
| `{typography.small}` | 12px | 400 | 16px | 状态、说明、历史记录、表单标签、昵称 |
| `{typography.caption}` | 11px | 400 | 14px | 来源标签、角标、统计说明、记录时间 |
| `{typography.micro}` | 9px | 400 | 12px | 图表 Y 轴与柱底标签 |

### 排版原则

- 全站只保留以上 6 档字号；需要强调时优先加字重（600），不新增字号。
- 表格、记录列表内的文字不超过 `{typography.body}`，辅助信息降一档。
- 标题与正文的字号差只有 1–3px，靠字重与颜色拉开层级，不用大字号制造对比。
- 现状偏离（8px / 10px / 15px / 未定义的 h2）统一记录在 Known Gaps，改样式前先收敛到本表。

## Layout

- 间距基数 `{spacing.base}`（2px），只允许整数倍，禁止 5 / 7 / 9 / 13 / 15px 这类非基数间距。
- 常用值：`{spacing.xs}` / `{spacing.sm}` / `{spacing.md}` / `{spacing.lg}` / `{spacing.xl}` / `{spacing.xxl}`。
- 内容区边距：`{spacing.lg}`；列表行间距：`{spacing.md}`；卡片内边距：10px（5 × `{spacing.base}`）；控件间距：`{spacing.md}`。
- 标签栏内边距 `{spacing.md}` `{spacing.lg}`，标签之间 `{spacing.xs}`。
- 工具栏 `.toolbar` 位于内容区顶部，按钮间距 `{spacing.md}`，与下方列表间距 `{spacing.lg}`。
- 单列纵向流：标题栏 → 标签栏 → 内容区滚动，内容区是唯一滚动容器（`.content { overflow: auto }`）。
- 留白原则：列表区允许紧凑，空态区域上边距 40px 以上。
- 窗口约束：默认 `{components.window.width}`×`{components.window.height}`，最小 `{components.window.minWidth}`×`{components.window.minHeight}`，弹层宽度不得超过 `calc(100vw - 24px)`。

## Elevation & Depth

| 层级 | 表现 | 用途 |
| --- | --- | --- |
| Flat | 无阴影、无描边 | 页面主体、内容区背景 |
| Hairline | 1px `{colors.border}` | 账号卡片、标题栏与标签栏分隔、记录行、图表虚线网格 |
| Overlay | `{colors.mask}` 全屏遮罩 + 白色弹层 | 所有弹层（历史积分、用量看板、添加账号、删除确认） |
| Popover | 1px `{colors.border}` + 唯一阴影 `0 8px 20px rgba(0, 0, 0, 0.14)` | 用量看板的日历弹层 |

- 阴影原则：全站只有日历弹层使用 `box-shadow`，其余层级一律靠描边与遮罩区分；新增阴影前先更新本文件。
- 弹层叠放：`.modal-mask` 固定 `z-index: 1000`；日历弹层的透明点击遮罩 `z-index: 10`、面板 `z-index: 11`，二者都在弹层内部堆叠，不会盖住弹层本身。
- 模糊与透明度只用于装饰性品牌底纹（见 Components），不参与层级表达。

## Shapes

| Token | 取值 | 用途 |
| --- | --- | --- |
| `{rounded.xs}` | 3px | 柱状图柱顶、额度进度条 |
| `{rounded.sm}` | 4px | 图标按钮悬停底、行内编辑输入框 |
| `{rounded.md}` | 6px | 按钮、输入框、标签页、记录行 |
| `{rounded.lg}` | 8px | 账号卡片、统计块、类型角标、日历面板 |
| `{rounded.xl}` | 10px | 弹层 |
| `{rounded.full}` | 9999px | 积分胶囊（24px 高时等价 12px）、标题栏圆点（`border-radius: 50%`） |

- 圆角与控件尺寸绑定：控件越矮圆角越小，30px 控件配 `{rounded.md}`，24px 胶囊直接取半高。
- 全站不出现方角卡片，也不出现大于 `{rounded.xl}` 的大圆角。

## Components

### 窗口与标题栏

- 窗口：`{components.window}` — 默认 440×660，最小 400×560，支持用户调整大小。
- 标题栏：`{components.titlebar}` — 高 36px，背景 `{colors.surface}`，底部 1px `{colors.border}`，标题居中且 `pointer-events: none`，整条 `data-tauri-drag-region` 可拖动。
- 交通灯：右上角两个 16px 圆形按钮，关闭用 `{colors.window-close}`、最小化用 `{colors.window-min}`，1px `rgba(0, 0, 0, 0.12)` 描边；内部 SVG 图标默认透明，鼠标进入整组时显示；悬停 `brightness(0.95)`、按下 `brightness(0.85)`。
- 关闭的行为是隐藏到托盘，不是退出进程——文案与 `title` 必须写「关闭到托盘」。

### 标签页

- 标签：`{components.tab}` — 高 28px，三等分宽度（账号 / 历史 / 设置），无激活底色时文字 `{colors.sub}`；激活态底色 `{colors.accent-soft}` + 文字 `{colors.accent}` 且字重 600。

### 按钮

- 主按钮：`{components.button-primary}` — 高 30px，背景 `{colors.accent}`，文字 `{colors.brand-on}`，圆角 `{rounded.md}`，左右内边距 `{spacing.lg}`；每个页面只放一个主按钮。
- 次按钮：`{components.button-default}` — 白底 `{colors.border}` 描边，用于取消 / 次要操作。
- 危险按钮：`{components.button-danger}` — 白底、`{colors.negative}` 文字与 `{colors.negative-border}` 描边，悬停底色 `{colors.negative-soft}`，仅用于删除确认。
- 图标按钮：`{components.button-icon}` — 常规 28px、行内小图标 22px，透明底，必须提供 `title` 与 `aria-label`；`.plain` 变体为主题色图标，悬停底色 `{colors.border}` + `{rounded.sm}`。
- 行内紧凑按钮：`.row-actions button` 高 26px、字号 `{typography.small}`，用于卡片右下角操作区。
- 禁用态：`opacity: 0.5` + `cursor: not-allowed`；加载态：按钮禁用并切换为「…中」文案（如「签到中…」「删除中…」「加载中…」）。

### 列表与卡片

- 账号卡片：`{components.account-row}` — 白底、1px `{colors.border}` 描边、圆角 `{rounded.lg}`、内边距 10px；列表项间距 `{spacing.md}`。
- 卡片三段结构：`name-line`（别称 + 类型角标 + 编辑图标）→ `sub-line`（昵称 · 状态）→ `balance`（积分胶囊 + 用量图标 + 刷新链接）。操作区 `.row-actions` 绝对定位在右下角，与 `balance` 同一基线。
- 主文案 `{typography.body}` 加粗；副文案（昵称、状态）用 `{typography.small}` + `{colors.sub}`；超长昵称单行省略（`text-overflow: ellipsis`，上限 150px）。
- 副信息行整行统一 `{typography.small}` 的 12px / 16px，分隔点等子元素不得继承更大字号；否则状态文案出现或消失时行高会跟着跳动。
- 状态色：`data-status="success"` 用 `{colors.positive}`，`data-status="failed"` 用 `{colors.negative}`，其余保持 `{colors.sub}`。
- 状态展示时长：昵称行后的状态文案中，正常结果（已签 +N / 今日已签 / 未签到）停留 5 秒后淡出 220ms 并从行内移除，分隔点一同隐藏；异常态（签到失败、需重新登录、冷却中）常显。状态或积分变化时重新计时。
- 行内提示只承载真实新增信息：签到失败原因、刷新失败、别称校验、重登结果；签到成功与今日已签不再重复输出到此处，避免与昵称右侧状态说同一件事。
- 提示横向排在「积分 / 刷新」行的尾部，不新增行，卡片高度恒定为三行；空间不足时单行省略（`text-overflow: ellipsis`），完整内容通过 `title` 展示。`.info` 右侧为操作区预留 `calc(100% - 140px)`，提示不会压到右下角的图标按钮。
- 删除确认弹层内的错误提示用独立字段渲染，常显到用户处理。
- 类型角标：1px `{colors.border}` 描边、圆角 `{rounded.lg}`、字号 10px（见 Known Gaps），文字 `{colors.sub}`。
- 历史 Tab 记录行（`.record-list li`）：白底 `{colors.surface}`、圆角 `{rounded.md}`、内边距 `{spacing.md}`、行内间距 10px、字号 `{typography.small}`；来源标签用 `{typography.caption}` + 1px 描边。
- 积分明细行（`.history-list li`）：`{colors.surface-subtle}` 底、圆角 `{rounded.md}`、内边距 `{spacing.md}`；标题 `{typography.body}`、时间 `{typography.caption}`，过期标记追加 `{colors.negative}`。
- 品牌底纹：账号卡片右上角锚定品牌图标（宽 116px、上下贴满卡片、右侧出血 12px），`blur(0.6px)` + `opacity: 0.58`，并用 `mask-image: linear-gradient(90deg, transparent 0%, #000 46%)` 向左渐隐，确保图标的硬边化进白卡、文字区不压图；图标资源只用正方形图标（`assets/brands/*.png`），不含品牌字标，经 `--brand-logo` 内联变量注入。
- 空态：`.empty` 居中、`{colors.sub}`、上边距 40px；弹层内空态用 `.hint`。

### 输入与表单

- 输入框：`{components.input}` — 高 30px、圆角 `{rounded.md}`、1px `{colors.border}` 描边、左右内边距 `{spacing.md}`；占位文案用 `{colors.sub}`。
- 行内编辑输入框：高 24px、宽 110px、圆角 `{rounded.sm}`，获得焦点时描边换成 `{colors.accent}`，用边框而不是阴影提示焦点。
- 表单标签：纵向排列，标签文字 `{typography.small}` + `{colors.sub}`，标签与控件间距 `{spacing.sm}`；复选行改为横向，间距 `{spacing.md}`。
- 校验：提交时触发，错误文案使用 `.error`（`{typography.small}` + `{colors.negative}`）就地展示；保存成功提示放在按钮右侧（`.save-row`），避免页面高度跳动。
- 下拉选择与月份 / 时间输入沿用输入框尺寸（高 30px、`{rounded.md}`）。

### 弹层与菜单

- 弹层：`{components.modal}` — 白底、圆角 `{rounded.xl}`、内边距 `{spacing.xl}`、纵向间距 `{spacing.lg}`；宽 300px，历史积分 340px，用量看板 `min(420px, calc(100vw - 24px))`。
- 遮罩：`{colors.mask}`，点击遮罩关闭（`@click.self`）；删除确认弹层不响应遮罩关闭，避免误关。
- 弹层标题：`{typography.title}`（当前仅 `.history-modal h2` 符合，其余见 Known Gaps）；操作区 `.modal-actions` 按钮间距 `{spacing.md}`，允许换行。
- 分段切换：`.usage-tabs` / `.type-select` 用等高按钮组，激活态底色 `{colors.accent-soft}` + 文字与描边 `{colors.accent}` + 字重 600。
- 日历弹层：宽 188px、内边距 `{spacing.sm}`、`{rounded.lg}`、投影见 Elevation & Depth；7 列网格、格间距 `{spacing.base}`、格子高 22px；选中格背景 `{colors.accent}` + 白色文字，不可选日期降为浅灰且不加底色。
- 积分胶囊：`{components.balance-pill}` — 高 24px、`{rounded.full}`、`{colors.surface-subtle}` 底 + `{colors.border}` 描边，悬停换成 `{colors.accent}` 描边与文字。

### 图表与数据展示

- 柱状图：柱高按数据动态计算，最高占绘图区 85%；柱子与横轴标签分离布局，标签不换行。
- 柱体：`{components.chart-bar}` — 宽继承槽位、`{colors.accent}`、`{rounded.xs} {rounded.xs} 0 0`、`opacity: 0.85`，高度使用 `:style` 绑定。
- 绘图区：高 `{components.chart-bar.plotHeight}`，标签行高 `{components.chart-bar.labelHeight}`；网格为 3 条 `{colors.border}` 虚线，不参与交互。
- Y 轴与柱顶数值使用 `{typography.micro}`；Y 轴固定宽 32px，数值做压缩（≥1000 取整、≥10 取一位、其余一位小数）避免窄柱溢出。
- 统计块：`.usage-stat` 三等分，`{colors.surface-subtle}` 底 + `{rounded.lg}`，主数值 `{typography.display}`、说明 `{typography.caption}`。
- 额度概览块：同类底与圆角，进度条高 6px、轨道 `{colors.border}`、填充 `{colors.accent}`。

## Do's and Don'ts

### Do

- 页面代码只引用 token，不写裸 `#RRGGBB`、裸字号、裸间距。
- 同一语义只保留一个取值，出现「相似但不同」先合并。
- 新页面优先复用 `src/components/` 现有组件与 `src/styles.css` 现有类。
- 关键操作补充带模块前缀的 `console.info` / `console.warn`。
- 异步操作补齐加载 / 成功 / 失败三态与空态文案。
- 新增 token 先改本文件 frontmatter，再改 `src/styles.css`，最后在页面中使用。

### Don't

- 禁止出现「差不多」的第二个灰色或第二个蓝色。
- 禁止用颜色单独承载语义（红 / 绿之外必须有文案）。
- 禁止在组件内新增 `<style>` 块或内联静态样式。
- 禁止引入新的 UI 组件库 / CSS 框架。
- 禁止在页面中使用 `new Date()` 的 UTC 方法做日期分组（统一本地时区）。
- 禁止给普通卡片、按钮、弹层加阴影，阴影只属于日历弹层。
- 禁止把主按钮放成两个，同屏只有一个 `{components.button-primary}`。

## 页面开发约定

### 文件与结构

- 页面放 `src/views/`，可复用组件放 `src/components/`，状态放 `src/stores/`，后端调用统一走 `src/api.ts`。
- 一律使用 `<script setup lang="ts">` 单文件组件；组件只通过 `props` 接收数据、`defineEmits<{ close: [] }>()` 向父级回传事件。
- 不引入新的 UI 组件库或 CSS 框架，优先复用 `AccountRow` / `AddAccountModal` / `CreditsHistoryModal` / `UsageDashboardModal` / `TitleBar`。
- 样式统一写在 `src/styles.css` 的全局类中，组件内不新增 `<style>` 块；仅动态尺寸（如柱状图高度）与动态资源（`--brand-logo`）允许 `:style` 绑定。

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
- 中文输入法组合输入期间（`e.isComposing`）不触发 Enter 保存 / Esc 取消。

### 日志

- 关键交互（登录、签到、别称修改、刷新）补充 `console.info`，异常分支补充 `console.warn`，统一带模块前缀，如 `console.info("[account] 别称已更新", id, value)`。

## Motion 动效

- 只做状态过渡（展开 / 收起 / 切换），时长 150–250ms，避免装饰性动画。
- 交互反馈只依赖已有的 `:hover` / `:active` 亮度与背景变化，不新增位移或缩放。
- 列表增删使用默认渲染，不自定义位移曲线。
- 不做循环动画、视差、入场动画。

## Responsive Behavior 响应式与适配

- 桌面固定窗口：宽度在 400–440px 之间变化时，内容区单列布局不变，弹层宽度按 `calc(100vw - 24px)` 收缩。
- 图表区域横向溢出时使用 `.usage-plot` 横向滚动，不压缩柱子宽度。
- 系统字号缩放上限：1.3；超过后截断说明文字而不是撑破布局。
- 最小点击区：桌面端当前为 22–28px（见 Known Gaps）；新增图标按钮不得小于 `{components.button-icon.smallSize}`。
- 纵向空间紧张时优先压缩列表间距，不压缩控件高度。

## Dark Mode 暗色

- 暂不支持暗色模式；如后续引入，先在 `src/styles.css` 定义 `@media (prefers-color-scheme: dark)` 下的 token 映射，再改页面。
- 深色下禁止纯黑底 + 纯白字；对比度 ≥ 4.5:1。

## Accessibility 可访问性

- 所有图标按钮提供 `aria-label` 与 `title`。
- 文本与背景对比度 ≥ 4.5:1（大字号 ≥ 3:1）。
- 动态内容变化（签到结果、保存提示）需要可被读屏感知。
- 分组选择（账号类型、用量区间）使用 `role="radiogroup"` / `role="radio"` + `aria-checked`。
- 中文输入法组合输入期间（`e.isComposing`）不触发 Enter 保存 / Esc 取消。

## Iteration Guide 迭代指南

1. 一次只改一个组件，直接引用它的 token 名（如 `{components.button-primary}`）。
2. 组件变体（按下 / 禁用 / 加载）单独写状态说明，不用内联 hex。
3. 新增 token 先改本文件 frontmatter，再改 `src/styles.css`；一次提交只引入一组新 token。
4. 只写能从现有页面观察到的状态；观察不到的写入 Known Gaps。
5. 改完对照 Checklist 逐条过一遍，不达标项要么修代码，要么进 Known Gaps。

## Known Gaps 已知缺口

- `:root` 只定义了 7 个变量（`--bg` / `--panel` / `--text` / `--muted` / `--accent` / `--danger` / `--border`），`src/styles.css` 正文中仍有未收敛的裸色值：`#e8f0fe`、`#16a34a`、`#f0b4b6`、`#fdecec`、`#f7f8fa`、`#eef2f7`、`#c9ced6`、`#ff5f57`、`#febc2e`，以及 `rgba(0, 0, 0, 0.12)` / `rgba(0, 0, 0, 0.55)` / `rgba(0, 0, 0, 0.14)`。
- 裸字号未进 6 档：8px（`.usage-value`）、10px（`.type-badge`、日历星期行）、15px（`.history-modal h2`）。
- 弹层与设置页的 `h2` 没有写样式，实际渲染为浏览器默认 24px，与 `{typography.title}`（14px）不一致；仅 `.history-modal h2` 被覆写为 15px。
- 标题栏标题实际为 13px / 600，与 `{components.titlebar.typography}` 声明的 `{typography.title}`（14px）不一致。
- 行内紧凑按钮统一使用 26px（`.row-actions button`、`.usage-tabs button`、`.usage-date-btn`、`.usage-today-btn`），该尺寸尚未收敛为 token。
- 图标按钮点击区 22–28px，低于 44px 无障碍建议值；桌面紧凑布局下的取舍尚未确认。
- 暗色模式未设计。
- 悬停（hover）态无统一 token：`.icon-btn.plain:hover` 用 `{colors.border}` 作底，`.balance-pill:hover` 换描边与文字色，`.usage-calendar-grid button:hover` 用 `#eef2f7`。
- 表单校验只覆盖「添加账号空备注」与「定时时间格式」两种场景，其余表单未设计。
- 历史 Tab 记录行（`.record-list li`）是白底，积分明细弹层行（`.history-list li`）是 `{colors.surface-subtle}` 底，两种行样式尚未统一。
- 设置页底部版本号硬编码为 `0.1.0`，与 `package.json` 实际版本不一致。

## Checklist 检查清单

- [ ] 页面内没有裸色值 / 裸字号 / 裸间距
- [ ] 所有间距是 `{spacing.base}` 的整数倍
- [ ] 图标按钮提供 `title` 与 `aria-label`
- [ ] 数字展示区使用等宽数字字体
- [ ] 空态 / 错误态 / 加载态都有文案，且颜色取自语义 token
- [ ] 正文中引用的 token 都在 frontmatter 中定义
- [ ] 全文件单位统一为 px
- [ ] 关键操作有带模块前缀的日志
- [ ] 除日历弹层外没有新增 `box-shadow`
- [ ] 同屏只有一个主按钮
