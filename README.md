# Trae / WorkBuddy 签到

Trae CN 与 WorkBuddy 多账号每日签到桌面工具，基于 Tauri 2 + Vue 3，仅支持 Windows。

## 截图

| 账号 | 历史 | 设置 |
| --- | --- | --- |
| ![账号](docs/screenshots/accounts.png) | ![历史](docs/screenshots/history.png) | ![设置](docs/screenshots/settings.png) |

## 功能

- 多账号管理：支持 Trae CN 与 WorkBuddy（国内版），通过内嵌 WebView2 登录
- 一键签到：依次签到全部启用账号，完成后发送系统通知
- 定时签到：每日固定时间自动签到，错过时间会补签，失败最多重试 2 次（间隔 30 分钟）；支持开机静默自启
- 积分查询：查看账号剩余积分与积分包明细
- 用量看板：Trae 展示按日/按模型消耗；WorkBuddy 展示额度概览与套餐分布
- 签到历史：按账号、月份查看签到结果与连续签到天数
- 备注名与昵称：支持修改备注名，并展示账号昵称/展示名
- 独立设备号：Trae 账号使用独立设备号，支持手动重置
- 系统托盘：关闭窗口后驻留托盘，可快速签到
- 便携模式：数据与日志保存在 exe 同目录，删除即清理
- 本地安全：令牌与会话使用 Windows DPAPI 加密存储

## 技术栈

- 前端：Vue 3 + Pinia + TypeScript + Vite
- 后端：Rust + Tauri 2 + rusqlite + reqwest
- 平台：Windows 10/11（依赖 WebView2 Runtime）

## 开发

环境要求：Node.js 20+、pnpm、Rust stable（含 MSVC 工具链）、WebView2 Runtime。

```bash
pnpm install

# 开发模式
pnpm tauri dev

# 测试
pnpm test
cargo test --manifest-path src-tauri/Cargo.toml
```

## 构建便携版

```bash
pnpm install
pnpm tauri build --no-bundle
```

产物为 `src-tauri/target/release/tare-checkin.exe`，直接放到任意目录即可运行；首次启动会在同目录创建 `data/`（数据库与 WebView2 数据）和 `logs/`。

## 发布

推送 `v*` 格式的 tag 会触发 GitHub Actions（`.github/workflows/release.yml`），在 `windows-latest` 上构建便携版并生成：

```
tare-checkin-<tag>-windows-x64-portable.zip
```

该 zip 会自动附加到对应的 GitHub Release。

```bash
git tag v0.1.0
git push origin v0.1.0
```

## 目录结构

- `src/`：Vue 前端
- `src-tauri/`：Rust 后端与 Tauri 配置
- `docs/adr/`：架构决策记录
- `GLOSSARY.md`：领域术语

## 说明

本工具仅用于个人学习与自用，非 Trae / WorkBuddy 官方产品。签到接口可能随官方调整而变化；账号凭据仅保存在本机，不会上传。
