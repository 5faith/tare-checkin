# AGENTS.md

## Agent skills

### Issue tracker

Issues and specs live as markdown files under `.scratch/`. See `docs/agents/issue-tracker.md`.

### Domain docs

Single-context: `GLOSSARY.md` at the repo root and ADRs in `docs/adr/`. See `docs/agents/domain.md`.

### Page development

Frontend page/component conventions and design tokens: `DESIGN.md`.

## 版本管理

版本号遵循 SemVer（`MAJOR.MINOR.PATCH`），升级时同步修改 `package.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock` 与 `src-tauri/tauri.conf.json`。

### 版本号三段的含义

格式为 `MAJOR.MINOR.PATCH`，例如 `0.2.0`：

| 位置 | 名称 | 含义 | 本项目举例 |
| --- | --- | --- | --- |
| 第 1 位 | `MAJOR` | 不兼容的重大变更，老用户升级后可能损坏 | 本地数据结构或配置格式不再兼容 |
| 第 2 位 | `MINOR` | 向后兼容的新功能 | 新增账号类型、新增用量看板 |
| 第 3 位 | `PATCH` | 向后兼容的修复或小改动 | 修复刷新不更新的缺陷、调整样式 |

`0.x` 阶段表示尚未发布 1.0，行为与接口仍可能变动。

### 升级规则

- 只升级对应的那一位，低位归零：`0.2.3` 发新功能 → `0.3.0`；`0.2.3` 修缺陷 → `0.2.4`。
- 四处版本号必须完全一致，否则打包出的安装包版本与实际内容不符。
- `src-tauri/Cargo.lock` 中本项目自身的 `version` 字段也要一起改。
