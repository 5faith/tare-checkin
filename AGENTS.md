# AGENTS.md

## Agent skills

### Issue tracker

Issues and specs live as markdown files under `.scratch/`. See `docs/agents/issue-tracker.md`.

### Domain docs

Single-context: `GLOSSARY.md` at the repo root and ADRs in `docs/adr/`. See `docs/agents/domain.md`.

### Page development

Frontend page/component conventions and design tokens: `DESIGN.md`.

## 版本管理

版本号遵循 SemVer（`MAJOR.MINOR.PATCH`），升级时同步修改 `package.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock` 与 `src-tauri/tauri.conf.json`：

- `MAJOR`：不兼容的重大变更
- `MINOR`：向后兼容的新功能（如新增账号类型）
- `PATCH`：向后兼容的修复或小改动
