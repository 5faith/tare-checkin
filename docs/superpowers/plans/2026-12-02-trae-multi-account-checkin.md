# Trae 多账号签到桌面工具 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 构建一个 Windows 便携桌面小工具，管理最多 N 个 Trae CN 账号，完成每日签到、查看今日状态与历史。

**Architecture:** Tauri 2（Rust）负责窗口、WebView2 登录探针、SQLite、DPAPI、HTTP 与托盘；Vue 3 + TypeScript 负责 360×520 迷你界面。登录通过内嵌 WebView 完成，Rust 调用 WebView2 CookieManager 读取 `X-Cloudide-Session`、通过 ExecuteScript 读取 `Cloud-IDE-Token`；签到通过 `api.trae.cn` 的 status/claim 接口完成，每账号使用独立 16 位数字设备号。

**Tech Stack:** Tauri 2、Vue 3、TypeScript、Vite、Pinia、rusqlite（bundled）、reqwest、tokio、webview2-com、windows-sys（DPAPI）、simplelog、Vitest。

**重要约束（来自 ADR）：**
- 仅支持 Windows 与 trae.cn；不实现定时签到、账号切换、用量统计、云端托管、飞书推送。
- 数据保存在 exe 同目录（便携模式）。
- 提交步骤需用户明确授权后再执行；计划中的 `git commit` 仅在获得授权时运行。

---

## 文件结构

```
tare-checkin/
├── package.json
├── vite.config.ts
├── tsconfig.json
├── index.html
├── src/
│   ├── main.ts
│   ├── App.vue
│   ├── styles.css
│   ├── types.ts
│   ├── api.ts
│   ├── stores/accounts.ts
│   ├── stores/accounts.spec.ts
│   ├── components/TitleBar.vue
│   ├── components/AccountRow.vue
│   ├── components/AddAccountModal.vue
│   └── views/HomeView.vue
│   ├── views/HistoryView.vue
│   └── views/SettingsView.vue
└── src-tauri/
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── capabilities/default.json
    ├── icons/（从 ../toolkit-desktop/src-tauri/icons 复制）
    └── src/
        ├── main.rs
        ├── lib.rs
        ├── paths.rs
        ├── logging.rs
        ├── model.rs
        ├── security.rs
        ├── db.rs
        ├── jwt.rs
        ├── device.rs
        ├── error_map.rs
        ├── trae_api.rs
        ├── webview2_probe.rs
        ├── login.rs
        ├── checkin.rs
        ├── state.rs
        ├── commands.rs
        └── tray.rs
```

---

## Task 1: 初始化 Tauri + Vue 工程

**Files:**
- Create: `package.json`
- Create: `vite.config.ts`
- Create: `tsconfig.json`
- Create: `index.html`
- Create: `src/main.ts`
- Create: `src/App.vue`
- Create: `src/styles.css`
- Create: `src-tauri/Cargo.toml`
- Create: `src-tauri/tauri.conf.json`
- Create: `src-tauri/capabilities/default.json`
- Create: `src-tauri/src/main.rs`
- Create: `src-tauri/src/lib.rs`
- Copy: `src-tauri/icons/` ← `../toolkit-desktop/src-tauri/icons/`

- [ ] **Step 1: 创建前端配置**

`package.json`：

```json
{
  "name": "tare-checkin",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "vue-tsc --noEmit && vite build",
    "preview": "vite preview",
    "test": "vitest run",
    "tauri": "tauri"
  },
  "dependencies": {
    "@tauri-apps/api": "^2.0.0",
    "@tauri-apps/plugin-notification": "^2.0.0",
    "pinia": "^2.2.0",
    "vue": "^3.5.0"
  },
  "devDependencies": {
    "@tauri-apps/cli": "^2.0.0",
    "@vitejs/plugin-vue": "^5.1.0",
    "@vue/test-utils": "^2.4.6",
    "jsdom": "^25.0.0",
    "typescript": "^5.5.0",
    "vite": "^5.4.0",
    "vitest": "^2.1.0",
    "vue-tsc": "^2.1.0"
  }
}
```

`vite.config.ts`：

```ts
import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";

export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  test: {
    environment: "jsdom",
    globals: true,
  },
});
```

`tsconfig.json`：

```json
{
  "compilerOptions": {
    "target": "ES2021",
    "useDefineForClassFields": true,
    "module": "ESNext",
    "moduleResolution": "bundler",
    "strict": true,
    "jsx": "preserve",
    "resolveJsonModule": true,
    "isolatedModules": true,
    "esModuleInterop": true,
    "lib": ["ES2021", "DOM", "DOM.Iterable"],
    "skipLibCheck": true,
    "types": ["vitest/globals"]
  },
  "include": ["src/**/*.ts", "src/**/*.vue"]
}
```

`index.html`：

```html
<!doctype html>
<html lang="zh-CN">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>Trae 签到</title>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/main.ts"></script>
  </body>
</html>
```

- [ ] **Step 2: 创建 Rust 配置**

`src-tauri/Cargo.toml`：

```toml
[package]
name = "tare-checkin"
version = "0.1.0"
edition = "2021"

[lib]
name = "tare_checkin_lib"
crate-type = ["staticlib", "cdylib", "rlib"]

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = ["tray-icon"] }
tauri-plugin-single-instance = "2"
tauri-plugin-notification = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
reqwest = { version = "0.12", features = ["json", "gzip"] }
tokio = { version = "1", features = ["time", "sync", "macros", "rt-multi-thread"] }
rusqlite = { version = "0.32", features = ["bundled"] }
chrono = "0.4"
rand = "0.8"
base64 = "0.22"
regex = "1"
log = "0.4"
simplelog = "0.12"
uuid = { version = "1", features = ["v4"] }
webview2-com = "0.39"
windows-core = "0.62"
windows-sys = { version = "0.59", features = ["Win32_Foundation", "Win32_Security_Cryptography", "Win32_System_Com"] }
windows-strings = "0.5"

[dev-dependencies]
wiremock = "0.6"
tempfile = "3"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

`src-tauri/tauri.conf.json`：

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "TraeCheckin",
  "version": "0.1.0",
  "identifier": "com.fibel.tarecheckin",
  "build": {
    "beforeDevCommand": "npm run dev",
    "devUrl": "http://localhost:1420",
    "beforeBuildCommand": "npm run build",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [
      {
        "label": "main",
        "title": "Trae 签到",
        "width": 360,
        "height": 520,
        "resizable": false,
        "decorations": false,
        "center": true
      }
    ],
    "security": { "csp": null }
  },
  "bundle": {
    "active": true,
    "targets": ["nsis"],
    "icon": ["icons/32x32.png", "icons/128x128.png", "icons/128x128@2x.png", "icons/icon.icns", "icons/icon.ico"]
  }
}
```

`src-tauri/capabilities/default.json`：

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "main window capability",
  "windows": ["main"],
  "permissions": [
    "core:default",
    "core:window:allow-start-dragging",
    "core:window:allow-minimize",
    "core:window:allow-hide",
    "core:window:allow-show",
    "core:window:allow-close",
    "core:window:allow-set-always-on-top",
    "notification:default"
  ]
}
```

- [ ] **Step 3: 创建 Rust 入口与占位前端**

`src-tauri/src/main.rs`：

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    tare_checkin_lib::run()
}
```

`src-tauri/src/lib.rs`：

```rust
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = tauri::Manager::get_webview_window(app, "main") {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_notification::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

`src/main.ts`：

```ts
import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import "./styles.css";

createApp(App).use(createPinia()).mount("#app");
```

`src/App.vue`（占位，Task 10 替换）：

```vue
<template>
  <main class="app-shell">
    <h1>Trae 签到</h1>
  </main>
</template>
```

`src/styles.css`：

```css
* { box-sizing: border-box; }
html, body, #app { height: 100%; margin: 0; }
body {
  font-family: "Segoe UI", "Microsoft YaHei", sans-serif;
  background: #f5f6f8;
  color: #1f2329;
  user-select: none;
}
.app-shell { height: 100%; padding: 16px; }
```

- [ ] **Step 4: 复制图标并安装依赖**

Run:

```powershell
Copy-Item -Recurse -Force ..\toolkit-desktop\src-tauri\icons src-tauri\icons
npm install
```

Expected: `npm install` 成功，生成 `package-lock.json` 与 `node_modules/`。

- [ ] **Step 5: 验证开发模式启动**

Run:

```powershell
npm run tauri dev
```

Expected: 打开一个 360×520 的无边框窗口，显示“Trae 签到”。关闭窗口后进程退出。

---

## Task 2: 便携数据目录与日志

**Files:**
- Create: `src-tauri/src/paths.rs`
- Create: `src-tauri/src/logging.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/main.rs`

- [ ] **Step 1: 写失败测试**

在 `src-tauri/src/paths.rs` 末尾：

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webview_dir_lives_under_exe_data() {
        let dir = webview_dir_for(std::path::Path::new("C:/apps/trae"));
        assert_eq!(dir, std::path::PathBuf::from("C:/apps/trae/data/webview"));
    }
}
```

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml webview_dir_lives_under_exe_data
```

Expected: FAIL，`webview_dir_for` 未定义。

- [ ] **Step 2: 实现路径模块**

`src-tauri/src/paths.rs`：

```rust
use std::path::{Path, PathBuf};

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn data_dir() -> PathBuf { exe_dir().join("data") }
pub fn log_dir() -> PathBuf { exe_dir().join("logs") }

pub fn webview_dir_for(exe: &Path) -> PathBuf {
    exe.join("data").join("webview")
}

pub fn webview_dir() -> PathBuf { webview_dir_for(&exe_dir()) }

pub fn db_path() -> PathBuf { data_dir().join("checkin.db") }

pub fn ensure_dirs() -> std::io::Result<()> {
    std::fs::create_dir_all(data_dir())?;
    std::fs::create_dir_all(log_dir())?;
    std::fs::create_dir_all(webview_dir())?;
    Ok(())
}
```

`src-tauri/src/logging.rs`：

```rust
use simplelog::{ConfigBuilder, LevelFilter, WriteLogger};

pub fn init() {
    let _ = crate::paths::ensure_dirs();
    let path = crate::paths::log_dir().join("app.log");
    let Ok(file) = std::fs::OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    let config = ConfigBuilder::new()
        .set_time_format_rfc3339()
        .build();
    let _ = WriteLogger::init(LevelFilter::Info, config, file);
    log::info!("应用启动，数据目录：{:?}", crate::paths::data_dir());
}
```

- [ ] **Step 3: 启动时初始化日志与 WebView2 数据目录**

修改 `src-tauri/src/main.rs`：

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // WebView2 在所有窗口创建前读取该变量，确保登录缓存也落在便携目录
    let webview_dir = tare_checkin_lib::paths::webview_dir();
    let _ = std::fs::create_dir_all(&webview_dir);
    std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &webview_dir);
    tare_checkin_lib::logging::init();
    tare_checkin_lib::run()
}
```

修改 `src-tauri/src/lib.rs` 顶部：

```rust
pub mod logging;
pub mod paths;
```

- [ ] **Step 4: 运行测试与启动验证**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri dev
```

Expected: 测试 PASS；启动后 exe 同目录出现 `data/`、`logs/app.log`、`data/webview/`。

---

## Task 3: SQLite 与领域模型

**Files:**
- Create: `src-tauri/src/model.rs`
- Create: `src-tauri/src/security.rs`
- Create: `src-tauri/src/db.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: 写失败测试**

`src-tauri/src/db.rs` 末尾：

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn sample_account() -> Account {
        Account {
            id: uuid::Uuid::new_v4().to_string(),
            uid: "1234567890123456".into(),
            remark: "主账号".into(),
            device_id: "1234567890123456".into(),
            enabled: true,
            created_at: 1,
            last_login_at: Some(1),
            last_refresh_at: None,
            last_status: "ready".into(),
            cooldown_until: None,
            last_message: None,
        }
    }

    #[test]
    fn insert_and_find_account_by_uid() {
        let db = Db::open_in_memory().unwrap();
        let acc = sample_account();
        db.insert_account(&acc, "jwt-1", "session-1").unwrap();
        let found = db.find_by_uid("1234567890123456").unwrap().unwrap();
        assert_eq!(found.remark, "主账号");
        let (jwt, session) = db.get_credentials(&acc.id).unwrap().unwrap();
        assert_eq!(jwt, "jwt-1");
        assert_eq!(session, "session-1");
    }

    #[test]
    fn record_upsert_keeps_one_row_per_day() {
        let db = Db::open_in_memory().unwrap();
        let acc = sample_account();
        db.insert_account(&acc, "jwt", "session").unwrap();
        db.upsert_record(&acc.id, "2026-12-02", "failed", 0.0, Some("4017"), Some("风控")).unwrap();
        db.upsert_record(&acc.id, "2026-12-02", "success", 150.0, None, None).unwrap();
        let rows = db.records_for_month(&acc.id, "2026-12").unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "success");
        assert_eq!(rows[0].credits, 150.0);
    }
}
```

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

Expected: FAIL，`Account` / `Db` 未定义。

- [ ] **Step 2: 实现模型与 DPAPI**

`src-tauri/src/model.rs`：

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub uid: String,
    pub remark: String,
    pub device_id: String,
    pub enabled: bool,
    pub created_at: i64,
    pub last_login_at: Option<i64>,
    pub last_refresh_at: Option<i64>,
    pub last_status: String,
    pub cooldown_until: Option<i64>,
    pub last_message: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AccountView {
    pub id: String,
    pub remark: String,
    pub enabled: bool,
    pub last_status: String,
    pub today_status: Option<String>,
    pub today_credits: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct CheckinResult {
    pub account_id: String,
    pub remark: String,
    pub status: String,
    pub credits: f64,
    pub error_code: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RecordView {
    pub date: String,
    pub status: String,
    pub credits: f64,
    pub error_code: Option<String>,
    pub message: Option<String>,
}
```

`src-tauri/src/security.rs`：

```rust
use windows_sys::Win32::Foundation::{LocalFree, HLOCAL};
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
};

fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    }
}

pub fn protect(plain: &[u8]) -> Result<Vec<u8>, String> {
    unsafe {
        let mut input = blob(plain);
        let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        let ok = CryptProtectData(
            &mut input,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            &mut output,
        );
        if ok == 0 {
            return Err("DPAPI 加密失败".into());
        }
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData as HLOCAL);
        Ok(bytes)
    }
}

pub fn unprotect(cipher: &[u8]) -> Result<Vec<u8>, String> {
    unsafe {
        let mut input = blob(cipher);
        let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        let ok = CryptUnprotectData(
            &mut input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            &mut output,
        );
        if ok == 0 {
            return Err("DPAPI 解密失败".into());
        }
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData as HLOCAL);
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_roundtrip() {
        let plain = b"hello-trae";
        let cipher = protect(plain).unwrap();
        assert_ne!(cipher, plain);
        assert_eq!(unprotect(&cipher).unwrap(), plain);
    }
}
```

- [ ] **Step 3: 实现数据库**

`src-tauri/src/db.rs`：核心结构如下（完整实现按下方方法签名落地）。

```rust
use crate::model::{Account, RecordView};
use crate::security;
use rusqlite::{params, Connection, OptionalExtension};
use std::sync::Mutex;

pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    pub fn open(path: &std::path::Path) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| e.to_string())?;
        Self::migrate(&conn)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
        Self::migrate(&conn)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    fn migrate(conn: &Connection) -> Result<(), String> {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS accounts (
              id TEXT PRIMARY KEY,
              uid TEXT NOT NULL UNIQUE,
              remark TEXT NOT NULL,
              jwt_enc BLOB NOT NULL,
              session_enc BLOB NOT NULL,
              device_id TEXT NOT NULL,
              enabled INTEGER NOT NULL DEFAULT 1,
              created_at INTEGER NOT NULL,
              last_login_at INTEGER,
              last_refresh_at INTEGER,
              last_status TEXT NOT NULL DEFAULT 'unknown',
              cooldown_until INTEGER,
              last_message TEXT
            );
            CREATE TABLE IF NOT EXISTS checkin_records (
              id INTEGER PRIMARY KEY AUTOINCREMENT,
              account_id TEXT NOT NULL,
              date TEXT NOT NULL,
              status TEXT NOT NULL,
              credits REAL NOT NULL DEFAULT 0,
              error_code TEXT,
              message TEXT,
              created_at INTEGER NOT NULL,
              UNIQUE(account_id, date)
            );
            CREATE TABLE IF NOT EXISTS settings (
              key TEXT PRIMARY KEY,
              value TEXT NOT NULL
            );
            "#,
        )
        .map_err(|e| e.to_string())
    }

    pub fn list_accounts(&self) -> Result<Vec<Account>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT id,uid,remark,device_id,enabled,created_at,last_login_at,last_refresh_at,last_status,cooldown_until,last_message FROM accounts ORDER BY created_at")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Account {
                    id: r.get(0)?,
                    uid: r.get(1)?,
                    remark: r.get(2)?,
                    device_id: r.get(3)?,
                    enabled: r.get::<_, i64>(4)? != 0,
                    created_at: r.get(5)?,
                    last_login_at: r.get(6)?,
                    last_refresh_at: r.get(7)?,
                    last_status: r.get(8)?,
                    cooldown_until: r.get(9)?,
                    last_message: r.get(10)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn find_by_uid(&self, uid: &str) -> Result<Option<Account>, String> {
        Ok(self.list_accounts()?.into_iter().find(|a| a.uid == uid))
    }

    pub fn get_credentials(&self, id: &str) -> Result<Option<(String, String)>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let row: Option<(Vec<u8>, Vec<u8>)> = conn
            .query_row(
                "SELECT jwt_enc, session_enc FROM accounts WHERE id=?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((jwt_enc, session_enc)) = row else { return Ok(None) };
        let jwt = String::from_utf8(security::unprotect(&jwt_enc)?).map_err(|e| e.to_string())?;
        let session = String::from_utf8(security::unprotect(&session_enc)?).map_err(|e| e.to_string())?;
        Ok(Some((jwt, session)))
    }

    pub fn insert_account(&self, a: &Account, jwt: &str, session: &str) -> Result<(), String> {
        let jwt_enc = security::protect(jwt.as_bytes())?;
        let session_enc = security::protect(session.as_bytes())?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO accounts (id,uid,remark,jwt_enc,session_enc,device_id,enabled,created_at,last_login_at,last_refresh_at,last_status,cooldown_until,last_message) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,NULL,'ready',NULL,NULL)",
            params![a.id, a.uid, a.remark, jwt_enc, session_enc, a.device_id, a.enabled as i64, a.created_at, a.last_login_at],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_credentials(&self, id: &str, jwt: &str, session: Option<&str>) -> Result<(), String> {
        let jwt_enc = security::protect(jwt.as_bytes())?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        if let Some(session) = session {
            let session_enc = security::protect(session.as_bytes())?;
            conn.execute(
                "UPDATE accounts SET jwt_enc=?1, session_enc=?2, last_login_at=strftime('%s','now'), last_status='ready', cooldown_until=NULL, last_message=NULL WHERE id=?3",
                params![jwt_enc, session_enc, id],
            )
            .map_err(|e| e.to_string())?;
        } else {
            conn.execute(
                "UPDATE accounts SET jwt_enc=?1, last_refresh_at=strftime('%s','now') WHERE id=?2",
                params![jwt_enc, id],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn update_remark(&self, id: &str, remark: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("UPDATE accounts SET remark=?1 WHERE id=?2", params![remark, id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("UPDATE accounts SET enabled=?1 WHERE id=?2", params![enabled as i64, id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_account(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM checkin_records WHERE account_id=?1", params![id])
            .map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM accounts WHERE id=?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_device_id(&self, id: &str, device_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("UPDATE accounts SET device_id=?1 WHERE id=?2", params![device_id, id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_status(&self, id: &str, status: &str, cooldown_until: Option<i64>, message: Option<&str>) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE accounts SET last_status=?1, cooldown_until=?2, last_message=?3 WHERE id=?4",
            params![status, cooldown_until, message, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn upsert_record(
        &self,
        account_id: &str,
        date: &str,
        status: &str,
        credits: f64,
        error_code: Option<&str>,
        message: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            r#"INSERT INTO checkin_records (account_id,date,status,credits,error_code,message,created_at)
               VALUES (?1,?2,?3,?4,?5,?6,strftime('%s','now'))
               ON CONFLICT(account_id,date) DO UPDATE SET
                 status=excluded.status, credits=excluded.credits,
                 error_code=excluded.error_code, message=excluded.message,
                 created_at=excluded.created_at"#,
            params![account_id, date, status, credits, error_code, message],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn records_for_month(&self, account_id: &str, month: &str) -> Result<Vec<RecordView>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT date,status,credits,error_code,message FROM checkin_records WHERE account_id=?1 AND date LIKE ?2 ORDER BY date DESC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![account_id, format!("{month}-%")], |r| {
                Ok(RecordView {
                    date: r.get(0)?,
                    status: r.get(1)?,
                    credits: r.get(2)?,
                    error_code: r.get(3)?,
                    message: r.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn today_record(&self, account_id: &str, date: &str) -> Result<Option<RecordView>, String> {
        let rows = self.records_for_month(account_id, &date[0..7])?;
        Ok(rows.into_iter().find(|r| r.date == date))
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.query_row("SELECT value FROM settings WHERE key=?1", params![key], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}
```

- [ ] **Step 4: 运行测试**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

Expected: `dpapi_roundtrip`、`insert_and_find_account_by_uid`、`record_upsert_keeps_one_row_per_day` 全部 PASS。

---

## Task 4: JWT、设备号与错误映射

**Files:**
- Create: `src-tauri/src/jwt.rs`
- Create: `src-tauri/src/device.rs`
- Create: `src-tauri/src/error_map.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: 写失败测试**

`src-tauri/src/jwt.rs`：

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};

    fn make_jwt(payload: serde_json::Value) -> String {
        let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"none"}"#);
        let body = URL_SAFE_NO_PAD.encode(payload.to_string());
        format!("{header}.{body}.sig")
    }

    #[test]
    fn parses_uid_and_expiry() {
        let jwt = make_jwt(serde_json::json!({
            "exp": 1_800_000_000,
            "data": { "id": "1234567890123456" }
        }));
        assert_eq!(parse_uid(&jwt).as_deref(), Some("1234567890123456"));
        assert_eq!(expires_at(&jwt), Some(1_800_000_000));
        assert!(needs_refresh(&jwt, 1_800_000_000 - 3600));
        assert!(!needs_refresh(&jwt, 1_800_000_000 - 10_000));
    }

    #[test]
    fn rejects_bad_jwt() {
        assert_eq!(parse_uid("not-a-jwt"), None);
    }
}
```

`src-tauri/src/device.rs`：

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn generates_16_digit_unique_ids() {
        let mut seen = HashSet::new();
        for _ in 0..1000 {
            let id = generate();
            assert_eq!(id.len(), 16);
            assert!(id.chars().all(|c| c.is_ascii_digit()));
            assert!(seen.insert(id));
        }
    }
}
```

`src-tauri/src/error_map.rs`：

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_errors() {
        assert_eq!(map(Some(1005), 200, ""), ErrorAction::Cooldown(12 * 3600));
        assert_eq!(map(Some(4017), 200, ""), ErrorAction::Cooldown(3600));
        assert_eq!(map(Some(9095), 200, ""), ErrorAction::AlreadySigned);
        assert_eq!(map(Some(20403), 200, ""), ErrorAction::DeviceMismatch);
        assert_eq!(map(Some(20101), 200, ""), ErrorAction::ReLogin);
        assert_eq!(map(None, 401, ""), ErrorAction::ReLogin);
        assert_eq!(map(None, 429, ""), ErrorAction::Cooldown(3600));
        assert_eq!(map(None, 500, ""), ErrorAction::RetryOnce);
        assert_eq!(map(Some(9999), 200, "unknown"), ErrorAction::Fatal);
    }
}
```

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

Expected: FAIL，函数未定义。

- [ ] **Step 2: 实现 JWT 与设备号**

`src-tauri/src/jwt.rs`：

```rust
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::Value;

fn payload(jwt: &str) -> Option<Value> {
    let part = jwt.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD.decode(part).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn parse_uid(jwt: &str) -> Option<String> {
    let value = payload(jwt)?;
    value.get("data")?.get("id")?.as_str().map(str::to_string)
}

pub fn expires_at(jwt: &str) -> Option<i64> {
    let value = payload(jwt)?;
    value
        .get("exp")
        .or_else(|| value.get("data")?.get("exp"))
        .and_then(Value::as_i64)
}

/// JWT 在 2 小时内过期（或无法解析过期时间）时返回 true。
pub fn needs_refresh(jwt: &str, now: i64) -> bool {
    expires_at(jwt).map(|exp| exp - now < 7200).unwrap_or(true)
}
```

`src-tauri/src/device.rs`：

```rust
use rand::Rng;
use std::collections::HashSet;

pub fn generate() -> String {
    let mut rng = rand::thread_rng();
    rng.gen_range(1_000_000_000_000_000u64..10_000_000_000_000_000u64)
        .to_string()
}

pub fn generate_unique(existing: &HashSet<String>) -> String {
    loop {
        let id = generate();
        if !existing.contains(&id) {
            return id;
        }
    }
}
```

- [ ] **Step 3: 实现错误映射**

`src-tauri/src/error_map.rs`：

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorAction {
    RetryOnce,
    ReLogin,
    Cooldown(i64),
    DeviceMismatch,
    AlreadySigned,
    Fatal,
}

pub fn map(code: Option<i64>, http_status: u16, _message: &str) -> ErrorAction {
    match (code, http_status) {
        (Some(1005), _) => ErrorAction::Cooldown(12 * 3600),
        (Some(4017), _) => ErrorAction::Cooldown(3600),
        (Some(9074), _) | (Some(20403), _) | (Some(20405), _) => ErrorAction::DeviceMismatch,
        (Some(9095), _) => ErrorAction::AlreadySigned,
        (Some(20101), _) => ErrorAction::ReLogin,
        (Some(_), _) => ErrorAction::Fatal,
        (None, 401) => ErrorAction::ReLogin,
        (None, 429) => ErrorAction::Cooldown(3600),
        (None, s) if s >= 500 => ErrorAction::RetryOnce,
        (None, _) => ErrorAction::Fatal,
    }
}
```

- [ ] **Step 4: 运行测试**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

Expected: 全部 PASS。

---

## Task 5: Trae API 客户端

**Files:**
- Create: `src-tauri/src/trae_api.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: 写失败测试**

`src-tauri/src/trae_api.rs` 末尾：

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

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
```

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml trae_api
```

Expected: FAIL，`TraeApi` 未定义。

- [ ] **Step 2: 实现客户端**

`src-tauri/src/trae_api.rs`：

```rust
use serde::Deserialize;
use std::time::Duration;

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
            .map_err(|e| ApiError { http_status: Some(status), code: None, message: format!("响应解析失败: {e}") })?;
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
        self.post("/trae/api/v2/ug/checkin_credits/claim", Some(jwt), Some(device_id), "{}").await
    }

    pub async fn get_user_token(&self, session: &str) -> Result<String, ApiError> {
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
        let token = value.get("Result").and_then(|r| r.get("Token")).and_then(|t| t.as_str()).map(str::to_string);
        token.ok_or(ApiError { http_status: Some(status), code: None, message: "响应缺少 Result.Token".into() })
    }
}
```

- [ ] **Step 3: 运行测试**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml trae_api
```

Expected: 两个测试 PASS。

---

## Task 6: WebView2 登录探针（风险最高的先做）

**Files:**
- Create: `src-tauri/src/webview2_probe.rs`
- Modify: `src-tauri/src/lib.rs`（注册临时调试命令）

> 这一步是技术验证。若探测失败，停止后续开发并改走 ADR-0003 的备选方案（OAuth 回调拦截）。

- [ ] **Step 1: 实现 Cookie / ExecuteScript 探针**

`src-tauri/src/webview2_probe.rs`：

```rust
#![cfg(windows)]

use std::sync::mpsc;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2Cookie, ICoreWebView2CookieList, ICoreWebView2_2,
};
use webview2_com::{ExecuteScriptCompletedHandler, GetCookiesCompletedHandler};
use windows_core::{HSTRING, Interface};
use windows_strings::{PCWSTR, PWSTR};
pub fn execute_script(app: &AppHandle, script: &str) -> Result<String, String> {
    let (tx, rx) = mpsc::channel();
    let script = script.to_string();
    let window = app.get_webview_window("login").ok_or("登录窗口不存在")?;
    window
        .with_webview(move |platform| {
            let result = (|| -> Result<(), String> {
                let controller = platform.controller();
                let core = unsafe { controller.CoreWebView2() }.map_err(|e| e.to_string())?;
                let handler = ExecuteScriptCompletedHandler::create(Box::new(move |_hr, result: PCWSTR| {
                    let text = if result.is_null() { String::new() } else { unsafe { result.to_string() }.unwrap_or_default() };
                    let _ = tx.send(text);
                    Ok(())
                }));
                unsafe { core.ExecuteScript(&HSTRING::from(script), &handler) }.map_err(|e| e.to_string())?;
                Ok(())
            })();
            if let Err(e) = result {
                log::error!("ExecuteScript 失败: {e}");
            }
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(3)).map_err(|e| e.to_string())
}

pub fn read_cookie(app: &AppHandle, uri: &str, name: &str) -> Result<Option<String>, String> {
    let (tx, rx) = mpsc::channel();
    let name = name.to_string();
    let uri = uri.to_string();
    let window = app.get_webview_window("login").ok_or("登录窗口不存在")?;
    window
        .with_webview(move |platform| {
            let result = (|| -> Result<(), String> {
                let controller = platform.controller();
                let core = unsafe { controller.CoreWebView2() }.map_err(|e| e.to_string())?;
                let core2: ICoreWebView2_2 = core.cast().map_err(|e| e.to_string())?;
                let manager = unsafe { core2.CookieManager() }.map_err(|e| e.to_string())?;
                let handler = GetCookiesCompletedHandler::create(Box::new(move |_hr, list: Option<ICoreWebView2CookieList>| {
                    let found = list.and_then(|list| find_cookie(&list, &name));
                    let _ = tx.send(found);
                    Ok(())
                }));
                unsafe { manager.GetCookies(&HSTRING::from(uri), &handler) }.map_err(|e| e.to_string())?;
                Ok(())
            })();
            if let Err(e) = result {
                log::error!("读取 Cookie 失败: {e}");
            }
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(3)).map_err(|e| e.to_string())
}

fn find_cookie(list: &ICoreWebView2CookieList, name: &str) -> Option<String> {
    let mut count = 0u32;
    unsafe { list.Count(&mut count) }.ok()?;
    for i in 0..count {
        let mut raw: *mut ICoreWebView2Cookie = std::ptr::null_mut();
        if unsafe { list.GetValueAtIndex(i, &mut raw) }.is_err() || raw.is_null() {
            continue;
        }
        let cookie = unsafe { &*raw };
        let mut n = PWSTR(std::ptr::null_mut());
        let mut v = PWSTR(std::ptr::null_mut());
        if unsafe { cookie.Name(&mut n) }.is_err() || unsafe { cookie.Value(&mut v) }.is_err() {
            continue;
        }
        let name_text = unsafe { n.to_string() }.unwrap_or_default();
        let value_text = unsafe { v.to_string() }.unwrap_or_default();
        unsafe {
            windows_sys::Win32::System::Com::CoTaskMemFree(n.0 as _);
            windows_sys::Win32::System::Com::CoTaskMemFree(v.0 as _);
        }
        if name_text == name {
            return Some(value_text);
        }
    }
    None
}

pub fn delete_all_cookies(app: &AppHandle) -> Result<(), String> {
    let window = app.get_webview_window("login").ok_or("登录窗口不存在")?;
    window
        .with_webview(|platform| {
            let result = (|| -> Result<(), String> {
                let controller = platform.controller();
                let core = unsafe { controller.CoreWebView2() }.map_err(|e| e.to_string())?;
                let core2: ICoreWebView2_2 = core.cast().map_err(|e| e.to_string())?;
                let manager = unsafe { core2.CookieManager() }.map_err(|e| e.to_string())?;
                unsafe { manager.DeleteAllCookies() }.map_err(|e| e.to_string())?;
                Ok(())
            })();
            if let Err(e) = result {
                log::error!("清空 Cookie 失败: {e}");
            }
        })
        .map_err(|e| e.to_string())
}
```

> 说明：`CoTaskMemFree` 来自 `windows-sys` 的 `Win32_System_Com` feature；所有 COM 调用都在 `with_webview` 回调内发起，结果通过 channel 送回，不阻塞主线程消息泵。

- [ ] **Step 2: 修正依赖并编译**

`Cargo.toml` 的 `windows-sys` features 改为：

```toml
windows-sys = { version = "0.59", features = ["Win32_Foundation", "Win32_Security_Cryptography", "Win32_System_Com"] }
```

在 `lib.rs` 增加 `pub mod webview2_probe;`，并临时注册调试命令：

```rust
#[tauri::command]
async fn debug_open_login(app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Manager;
    let _ = app.get_webview_window("login").map(|w| w.close());
    tauri::WebviewWindowBuilder::new(&app, "login", tauri::WebviewUrl::External("https://www.trae.cn/".parse().unwrap()))
        .title("登录 Trae")
        .inner_size(480.0, 720.0)
        .build()
        .map_err(|e| e.to_string())?;
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    let token = webview2_probe::execute_script(&app, "localStorage.getItem('Cloud-IDE-Token')")?;
    let session = webview2_probe::read_cookie(&app, "https://www.trae.cn/", "X-Cloudide-Session")?;
    log::info!("token raw = {token}");
    log::info!("session = {:?}", session);
    Ok(())
}
```

Run:

```powershell
cargo check --manifest-path src-tauri/Cargo.toml
```

Expected: 编译通过（若 `ExecuteScriptCompletedHandler` 的 result 类型不是 `PCWSTR`，按编译器提示改为实际类型；这是本任务唯一允许的 API 适配）。

- [ ] **Step 3: 手动验证**

Run:

```powershell
npm run tauri dev
```

在窗口打开后调用：

```powershell
# 在另一个终端（应用已启动）
# 可通过临时按钮或 devtools 调用 debug_open_login
```

Expected: 登录窗口打开；手动登录 Trae 后，`logs/app.log` 出现 `token raw = "eyJ..."`，`session = Some("...")`。若 token 为空或 session 为 None，记录日志并停止，改走备选方案。

---

## Task 7: 登录服务与本机导入

**Files:**
- Create: `src-tauri/src/login.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: 写失败测试（本机 storage 文本解析）**

`src-tauri/src/login.rs` 末尾：

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_local_storage_text() {
        let jwt = "eyJhbGciOiJub25lIn0.eyJkYXRhIjp7ImlkIjoiMTIzNDU2Nzg5MDEyMzQ1NiJ9fQ.sig";
        let text = format!(
            r#"{{"iCubeAuthInfo://icube-dc:1234567890123456":"x","Cloud-IDE-Token":"{jwt}","X-Cloudide-Session":"abcdefghijklmnop"}}"#
        );
        let parsed = parse_storage_text(&text);
        assert_eq!(parsed.device_id.as_deref(), Some("1234567890123456"));
        assert_eq!(parsed.token.as_deref(), Some(jwt));
        assert_eq!(parsed.session.as_deref(), Some("abcdefghijklmnop"));
    }
}
```

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml parses_local_storage_text
```

Expected: FAIL。

- [ ] **Step 2: 实现登录与本机导入**

`src-tauri/src/login.rs`：

```rust
use crate::db::Db;
use crate::device;
use crate::jwt;
use crate::model::Account;
use crate::paths;
use crate::webview2_probe;
use chrono::Utc;
use std::collections::HashSet;
use std::path::Path;
use tauri::AppHandle;
use uuid::Uuid;

const LOGIN_URL: &str = "https://www.trae.cn/";
const COOKIE_NAME: &str = "X-Cloudide-Session";

pub struct LocalCreds {
    pub token: Option<String>,
    pub session: Option<String>,
    pub device_id: Option<String>,
}

pub fn parse_storage_text(text: &str) -> LocalCreds {
    let jwt_re = regex::Regex::new(r"eyJ[A-Za-z0-9_\-]{6,}\.[A-Za-z0-9_\-]{6,}\.[A-Za-z0-9_\-]{6,}").unwrap();
    let dev_re = regex::Regex::new(r#""iCubeAuthInfo://icube-dc:(\d{8,})""#).unwrap();
    let session_re = regex::Regex::new(r"X-Cloudide-Session["\x00-\x20:=]+([A-Za-z0-9_\-.+:]{16,})").unwrap();
    LocalCreds {
        token: jwt_re.find(text).map(|m| m.as_str().to_string()),
        device_id: dev_re.captures(text).map(|c| c[1].to_string()),
        session: session_re.captures(text).map(|c| c[1].to_string()),
    }
}

pub async fn import_local(app: &AppHandle, db: &Db, remark: String) -> Result<Account, String> {
    let appdata = std::env::var("APPDATA").map_err(|_| "找不到 %APPDATA%".to_string())?;
    let names = ["TRAE", "TRAE CN", "TRAE SOLO CN", "Trae CN", "TRAE SOLO", "Trae"];
    let mut creds = LocalCreds { token: None, session: None, device_id: None };
    for name in names {
        let dir = Path::new(&appdata).join(name);
        if !dir.exists() {
            continue;
        }
        for file in candidate_files(&dir) {
            if let Ok(text) = read_text(&file) {
                let hit = parse_storage_text(&text);
                creds.device_id = creds.device_id.or(hit.device_id);
                creds.session = creds.session.or(hit.session);
                creds.token = creds.token.or(hit.token);
            }
            if creds.token.is_some() {
                break;
            }
        }
        if creds.token.is_some() {
            break;
        }
    }
    let token = match creds.token {
        Some(t) => t,
        None => {
            let session = creds.session.ok_or("未找到本机客户端登录凭据，请改用内嵌登录")?;
            let api = crate::trae_api::TraeApi::new();
            api.get_user_token(&session).await.map_err(|e| e.message)?
        }
    };
    let uid = jwt::parse_uid(&token).ok_or("无法从 JWT 解析账号 ID")?;
    let account = match db.find_by_uid(&uid)? {
        Some(existing) => {
            db.update_credentials(&existing.id, &token, creds.session.as_deref())?;
            existing
        }
        None => {
            let existing_ids: HashSet<String> = db.list_accounts()?.into_iter().map(|a| a.device_id).collect();
            let device_id = creds.device_id.unwrap_or_else(|| device::generate_unique(&existing_ids));
            let account = Account {
                id: Uuid::new_v4().to_string(),
                uid,
                remark,
                device_id,
                enabled: true,
                created_at: Utc::now().timestamp(),
                last_login_at: Some(Utc::now().timestamp()),
                last_refresh_at: None,
                last_status: "ready".into(),
                cooldown_until: None,
                last_message: None,
            };
            db.insert_account(&account, &token, creds.session.as_deref().unwrap_or(""))?;
            account
        }
    };
    let _ = app;
    Ok(account)
}

fn candidate_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = vec![dir.join("User").join("globalStorage").join("storage.json")];
    for root in ["Local Storage", "Session Storage"] {
        if let Ok(entries) = std::fs::read_dir(dir.join(root).join("leveldb")) {
            for e in entries.flatten().take(200) {
                out.push(e.path());
            }
        }
    }
    out.into_iter().filter(|p| p.is_file()).collect()
}

fn read_text(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&bytes).to_string())
}

pub async fn login_with_webview(app: &AppHandle, db: &Db, remark: String) -> Result<Account, String> {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window("login") {
        let _ = w.close();
    }
    let window = tauri::WebviewWindowBuilder::new(app, "login", tauri::WebviewUrl::External(LOGIN_URL.parse().unwrap()))
        .title("登录 Trae")
        .inner_size(480.0, 720.0)
        .build()
        .map_err(|e| e.to_string())?;
    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
    let _ = webview2_probe::delete_all_cookies(app);

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(300);
    loop {
        if app.get_webview_window("login").is_none() {
            return Err("登录已取消".into());
        }
        let token_raw = webview2_probe::execute_script(app, "localStorage.getItem('Cloud-IDE-Token')")?;
        let token = serde_json::from_str::<Option<String>>(&token_raw).ok().flatten();
        let session = webview2_probe::read_cookie(app, LOGIN_URL, COOKIE_NAME)?;
        if let (Some(token), Some(session)) = (token, session) {
            if token.len() >= 40 && !session.is_empty() {
                let uid = jwt::parse_uid(&token).ok_or("无法从 JWT 解析账号 ID")?;
                let existing_ids: HashSet<String> = db.list_accounts()?.into_iter().map(|a| a.device_id).collect();
                let account = match db.find_by_uid(&uid)? {
                    Some(existing) => {
                        db.update_credentials(&existing.id, &token, Some(&session))?;
                        existing
                    }
                    None => {
                        let acc = Account {
                            id: Uuid::new_v4().to_string(),
                            uid,
                            remark,
                            device_id: device::generate_unique(&existing_ids),
                            enabled: true,
                            created_at: Utc::now().timestamp(),
                            last_login_at: Some(Utc::now().timestamp()),
                            last_refresh_at: None,
                            last_status: "ready".into(),
                            cooldown_until: None,
                            last_message: None,
                        };
                        db.insert_account(&acc, &token, &session)?;
                        acc
                    }
                };
                let _ = webview2_probe::delete_all_cookies(app);
                let _ = window.close();
                let _ = paths::ensure_dirs();
                return Ok(account);
            }
        }
        if std::time::Instant::now() > deadline {
            let _ = window.close();
            return Err("登录超时".into());
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
}
```

- [ ] **Step 3: 运行测试**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml parses_local_storage_text
```

Expected: PASS。

---

## Task 8: 签到服务

**Files:**
- Create: `src-tauri/src/checkin.rs`
- Create: `src-tauri/src/state.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: 实现状态与签到流程**

`src-tauri/src/state.rs`：

```rust
use crate::db::Db;
use crate::trae_api::TraeApi;

pub struct AppState {
    pub db: Db,
    pub api: TraeApi,
    pub checkin_lock: tokio::sync::Mutex<()>,
}
```

`src-tauri/src/checkin.rs`：

```rust
use crate::error_map::{map, ErrorAction};
use crate::model::CheckinResult;
use crate::state::AppState;
use chrono::{Local, Utc};
use tokio::time::{sleep, Duration};

pub async fn checkin_one(state: &AppState, account_id: &str, force_refresh: bool) -> CheckinResult {
    let _guard = state.checkin_lock.lock().await;
    let account = match state.db.list_accounts() {
        Ok(list) => match list.into_iter().find(|a| a.id == account_id) {
            Some(a) => a,
            None => return fail(account_id, "账号不存在", None, None),
        },
        Err(e) => return fail(account_id, "读取账号失败", None, Some(e)),
    };
    if !account.enabled {
        return skip(&account, "已停用");
    }
    let now = Utc::now().timestamp();
    if let Some(until) = account.cooldown_until {
        if until > now {
            return CheckinResult {
                account_id: account.id,
                remark: account.remark,
                status: "skipped".into(),
                credits: 0.0,
                error_code: None,
                message: Some(format!("冷却中，{} 后重试", until - now)),
            };
        }
    }
    let Some((mut jwt, session)) = state.db.get_credentials(&account.id).ok().flatten() else {
        return fail(&account.id, "缺少凭据，请重新登录", None, None);
    };
    if force_refresh || crate::jwt::needs_refresh(&jwt, now) {
        match state.api.get_user_token(&session).await {
            Ok(new_jwt) => {
                jwt = new_jwt.clone();
                let _ = state.db.update_credentials(&account.id, &new_jwt, None);
            }
            Err(e) => {
                let _ = state.db.update_status(&account.id, "needs_login", None, Some(&e.message));
                return fail(&account.id, "登录已失效，请重新登录", None, Some(e.message));
            }
        }
    }

    match state.api.status(&jwt, &account.device_id).await {
        Ok(status) if status.checked_in => {
            let _ = state.db.upsert_record(&account.id, &today(), "already", status.credits, None, None);
            let _ = state.db.update_status(&account.id, "ready", None, None);
            return CheckinResult {
                account_id: account.id,
                remark: account.remark,
                status: "already".into(),
                credits: status.credits,
                error_code: None,
                message: Some("今日已签到".into()),
            };
        }
        Ok(_) => {}
        Err(e) => return handle_error(state, &account.id, &account.remark, e).await,
    }

    match state.api.claim(&jwt, &account.device_id).await {
        Ok(status) => {
            let credits = status.credits + status.extra_credits;
            let status_text = if status.code == 0 { "success" } else { "failed" };
            let _ = state.db.upsert_record(&account.id, &today(), status_text, credits, if status.code == 0 { None } else { Some(&status.code.to_string()) }, status.message.as_deref());
            let _ = state.db.update_status(&account.id, if status.code == 0 { "ready" } else { "error" }, None, status.message.as_deref());
            CheckinResult {
                account_id: account.id,
                remark: account.remark,
                status: status_text.into(),
                credits,
                error_code: if status.code == 0 { None } else { Some(status.code.to_string()) },
                message: status.message,
            }
        }
        Err(e) => handle_error(state, &account.id, &account.remark, e).await,
    }
}

async fn handle_error(state: &AppState, account_id: &str, remark: &str, e: crate::trae_api::ApiError) -> CheckinResult {
    let action = map(e.code, e.http_status.unwrap_or(0), &e.message);
    let code = e.code.map(|c| c.to_string());
    let _ = state.db.upsert_record(account_id, &today(), "failed", 0.0, code.as_deref(), Some(&e.message));
    match action {
        ErrorAction::Cooldown(secs) => {
            let until = Utc::now().timestamp() + secs;
            let _ = state.db.update_status(account_id, "cooldown", Some(until), Some(&e.message));
            CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "failed".into(), credits: 0.0, error_code: code, message: Some(format!("冷却中：{}", e.message)) }
        }
        ErrorAction::ReLogin => {
            let _ = state.db.update_status(account_id, "needs_login", None, Some(&e.message));
            CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "failed".into(), credits: 0.0, error_code: code, message: Some("登录已失效，请重新登录".into()) }
        }
        ErrorAction::DeviceMismatch => {
            let _ = state.db.update_status(account_id, "device_mismatch", None, Some(&e.message));
            CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "failed".into(), credits: 0.0, error_code: code, message: Some("设备号被拒绝，可手动重置设备号".into()) }
        }
        ErrorAction::AlreadySigned => CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "already".into(), credits: 0.0, error_code: code, message: Some("该设备今日已签到".into()) },
        ErrorAction::RetryOnce => {
            sleep(Duration::from_secs(2)).await;
            let _ = state.db.update_status(account_id, "error", None, Some(&e.message));
            CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "failed".into(), credits: 0.0, error_code: code, message: Some(format!("网络错误：{}", e.message)) }
        }
        ErrorAction::Fatal => CheckinResult { account_id: account_id.into(), remark: remark.into(), status: "failed".into(), credits: 0.0, error_code: code, message: Some(e.message) },
    }
}

pub async fn checkin_all(state: &AppState) -> Vec<CheckinResult> {
    let accounts: Vec<_> = state.db.list_accounts().unwrap_or_default().into_iter().filter(|a| a.enabled).collect();
    let mut results = Vec::new();
    for (i, account) in accounts.iter().enumerate() {
        if i > 0 {
            let wait = 3 + rand::random::<u64>() % 8;
            sleep(Duration::from_secs(wait)).await;
        }
        results.push(checkin_one(state, &account.id, false).await);
    }
    results
}

fn today() -> String { Local::now().format("%Y-%m-%d").to_string() }

fn fail(account_id: &str, message: &str, code: Option<String>, detail: Option<String>) -> CheckinResult {
    CheckinResult {
        account_id: account_id.into(),
        remark: String::new(),
        status: "failed".into(),
        credits: 0.0,
        error_code: code,
        message: Some(detail.unwrap_or_else(|| message.to_string())),
    }
}

fn skip(account: &crate::model::Account, message: &str) -> CheckinResult {
    CheckinResult {
        account_id: account.id.clone(),
        remark: account.remark.clone(),
        status: "skipped".into(),
        credits: 0.0,
        error_code: None,
        message: Some(message.into()),
    }
}
```

- [ ] **Step 2: 编译与单元测试**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

Expected: 编译通过，已有测试全部 PASS。

---

## Task 9: Tauri 命令、托盘与前端联调

**Files:**
- Create: `src-tauri/src/commands.rs`
- Create: `src-tauri/src/tray.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: 实现命令**

`src-tauri/src/commands.rs`（关键签名）：

```rust
use crate::db::Db;
use crate::model::{AccountView, CheckinResult, RecordView};
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub fn list_accounts(state: State<'_, AppState>) -> Result<Vec<AccountView>, String> {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    state.db.list_accounts()?.into_iter().map(|a| {
        let record = state.db.today_record(&a.id, &today)?;
        Ok(AccountView {
            id: a.id,
            remark: a.remark,
            enabled: a.enabled,
            last_status: a.last_status,
            today_status: record.as_ref().map(|r| r.status.clone()),
            today_credits: record.map(|r| r.credits),
        })
    }).collect()
}

#[tauri::command]
pub async fn login_account(app: tauri::AppHandle, state: State<'_, AppState>, remark: String) -> Result<AccountView, String> {
    let max = max_accounts(&state);
    if state.db.list_accounts()?.len() >= max {
        return Err(format!("已达账号上限 {max}，请先在设置中调整"));
    }
    let account = crate::login::login_with_webview(&app, &state.db, remark).await?;
    Ok(to_view(&state, &account))
}

#[tauri::command]
pub async fn import_local_account(app: tauri::AppHandle, state: State<'_, AppState>, remark: String) -> Result<AccountView, String> {
    let account = crate::login::import_local(&app, &state.db, remark).await?;
    Ok(to_view(&state, &account))
}

#[tauri::command]
pub async fn checkin_account(state: State<'_, AppState>, id: String) -> Result<CheckinResult, String> {
    Ok(crate::checkin::checkin_one(&state, &id, false).await)
}

#[tauri::command]
pub async fn checkin_all(state: State<'_, AppState>) -> Result<Vec<CheckinResult>, String> {
    Ok(crate::checkin::checkin_all(&state).await)
}

#[tauri::command]
pub fn get_history(state: State<'_, AppState>, account_id: String, month: String) -> Result<Vec<RecordView>, String> {
    state.db.records_for_month(&account_id, &month)
}

#[tauri::command]
pub fn set_enabled(state: State<'_, AppState>, id: String, enabled: bool) -> Result<(), String> {
    state.db.set_enabled(&id, enabled)
}

#[tauri::command]
pub fn update_remark(state: State<'_, AppState>, id: String, remark: String) -> Result<(), String> {
    state.db.update_remark(&id, &remark)
}

#[tauri::command]
pub fn delete_account(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.db.delete_account(&id)
}

#[tauri::command]
pub fn renew_device_id(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let accounts = state.db.list_accounts()?;
    let used: std::collections::HashSet<String> = accounts.iter().map(|a| a.device_id.clone()).collect();
    let fresh = crate::device::generate_unique(&used);
    state.db.update_device_id(&id, &fresh)?;
    Ok(fresh)
}

#[tauri::command]
pub fn get_max_accounts(state: State<'_, AppState>) -> Result<i64, String> {
    Ok(max_accounts(&state))
}

#[tauri::command]
pub fn set_max_accounts(state: State<'_, AppState>, value: i64) -> Result<(), String> {
    let value = value.clamp(1, 10);
    state.db.set_setting("max_accounts", &value.to_string())
}

fn max_accounts(state: &State<'_, AppState>) -> i64 {
    state.db.get_setting("max_accounts").ok().flatten().and_then(|v| v.parse().ok()).unwrap_or(3)
}

fn to_view(state: &State<'_, AppState>, account: &crate::model::Account) -> AccountView {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let record = state.db.today_record(&account.id, &today).ok().flatten();
    AccountView {
        id: account.id.clone(),
        remark: account.remark.clone(),
        enabled: account.enabled,
        last_status: account.last_status.clone(),
        today_status: record.as_ref().map(|r| r.status.clone()),
        today_credits: record.map(|r| r.credits),
    }
}
```

- [ ] **Step 2: 实现托盘**

`src-tauri/src/tray.rs`：

```rust
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示 / 隐藏", true, None::<&str>)?;
    let checkin = MenuItem::with_id(app, "checkin", "一键签到", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &checkin, &quit])?;
    TrayIconBuilder::with_id("main-tray")
        .icon(app.default_window_icon().unwrap().clone())
        .tooltip("Trae 签到")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => toggle_window(app),
            "checkin" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let state = app.state::<crate::state::AppState>();
                    let _ = crate::checkin::checkin_all(&state).await;
                });
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: tauri::tray::MouseButton::Left, .. } = event {
                toggle_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn toggle_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            let _ = w.show();
            let _ = w.set_focus();
        }
    }
}
```

- [ ] **Step 3: 在 `lib.rs` 装配状态、命令与托盘**

`src-tauri/src/lib.rs`：

```rust
pub mod checkin;
pub mod commands;
pub mod db;
pub mod device;
pub mod error_map;
pub mod jwt;
pub mod logging;
pub mod login;
pub mod model;
pub mod paths;
pub mod security;
pub mod state;
pub mod trae_api;
pub mod tray;
pub mod webview2_probe;

use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let db = db::Db::open(&paths::db_path())?;
            let state = state::AppState { db, api: trae_api::TraeApi::new(), checkin_lock: tokio::sync::Mutex::new(()) };
            app.manage(state);
            tray::setup(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_accounts,
            commands::login_account,
            commands::import_local_account,
            commands::checkin_account,
            commands::checkin_all,
            commands::get_history,
            commands::set_enabled,
            commands::update_remark,
            commands::delete_account,
            commands::renew_device_id,
            commands::get_max_accounts,
            commands::set_max_accounts
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 4: 编译验证**

Run:

```powershell
cargo check --manifest-path src-tauri/Cargo.toml
```

Expected: 编译通过。若 Tauri 2 的托盘 API 名称与上方略有差异，按编译器提示微调；命令签名与状态结构保持不变。

---

## Task 10: Vue 前端

**Files:**
- Create: `src/types.ts`
- Create: `src/api.ts`
- Create: `src/stores/accounts.ts`
- Create: `src/stores/accounts.spec.ts`
- Create: `src/components/TitleBar.vue`
- Create: `src/components/AccountRow.vue`
- Create: `src/components/AddAccountModal.vue`
- Create: `src/views/HomeView.vue`
- Create: `src/views/HistoryView.vue`
- Create: `src/views/SettingsView.vue`
- Modify: `src/App.vue`
- Modify: `src/styles.css`

- [ ] **Step 1: 写失败的 store 测试**

`src/stores/accounts.spec.ts`：

```ts
import { describe, expect, it, vi, beforeEach } from "vitest";
import { setActivePinia, createPinia } from "pinia";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

import { useAccountsStore } from "./accounts";

describe("accounts store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    invoke.mockReset();
  });

  it("loads accounts", async () => {
    invoke.mockResolvedValueOnce([
      { id: "1", remark: "主账号", enabled: true, last_status: "ready", today_status: null, today_credits: null },
    ]);
    const store = useAccountsStore();
    await store.load();
    expect(store.accounts).toHaveLength(1);
    expect(store.accounts[0].remark).toBe("主账号");
  });

  it("checkin all updates results", async () => {
    invoke.mockResolvedValueOnce([
      { account_id: "1", remark: "主账号", status: "success", credits: 150, error_code: null, message: null },
    ]);
    const store = useAccountsStore();
    const results = await store.checkinAll();
    expect(results[0].status).toBe("success");
    expect(store.lastResults).toHaveLength(1);
  });
});
```

Run:

```powershell
npm test
```

Expected: FAIL，`./accounts` 未定义。

- [ ] **Step 2: 实现类型、API 与 store**

`src/types.ts`：

```ts
export interface AccountView {
  id: string;
  remark: string;
  enabled: boolean;
  last_status: string;
  today_status: string | null;
  today_credits: number | null;
}

export interface CheckinResult {
  account_id: string;
  remark: string;
  status: "success" | "already" | "failed" | "skipped";
  credits: number;
  error_code: string | null;
  message: string | null;
}

export interface RecordView {
  date: string;
  status: string;
  credits: number;
  error_code: string | null;
  message: string | null;
}
```

`src/api.ts`：

```ts
import { invoke } from "@tauri-apps/api/core";
import type { AccountView, CheckinResult, RecordView } from "./types";

export const api = {
  listAccounts: () => invoke<AccountView[]>("list_accounts"),
  loginAccount: (remark: string) => invoke<AccountView>("login_account", { remark }),
  importLocalAccount: (remark: string) => invoke<AccountView>("import_local_account", { remark }),
  checkinAccount: (id: string) => invoke<CheckinResult>("checkin_account", { id }),
  checkinAll: () => invoke<CheckinResult[]>("checkin_all"),
  getHistory: (accountId: string, month: string) => invoke<RecordView[]>("get_history", { accountId, month }),
  setEnabled: (id: string, enabled: boolean) => invoke<void>("set_enabled", { id, enabled }),
  updateRemark: (id: string, remark: string) => invoke<void>("update_remark", { id, remark }),
  deleteAccount: (id: string) => invoke<void>("delete_account", { id }),
  renewDeviceId: (id: string) => invoke<string>("renew_device_id", { id }),
  getMaxAccounts: () => invoke<number>("get_max_accounts"),
  setMaxAccounts: (value: number) => invoke<void>("set_max_accounts", { value }),
};
```

`src/stores/accounts.ts`：

```ts
import { defineStore } from "pinia";
import { ref } from "vue";
import { api } from "../api";
import type { AccountView, CheckinResult } from "../types";

export const useAccountsStore = defineStore("accounts", () => {
  const accounts = ref<AccountView[]>([]);
  const lastResults = ref<CheckinResult[]>([]);
  const loading = ref(false);

  async function load() {
    accounts.value = await api.listAccounts();
  }

  async function checkinAll() {
    loading.value = true;
    try {
      lastResults.value = await api.checkinAll();
      await load();
      return lastResults.value;
    } finally {
      loading.value = false;
    }
  }

  async function checkinOne(id: string) {
    const result = await api.checkinAccount(id);
    lastResults.value = [result];
    await load();
    return result;
  }

  async function addByLogin(remark: string) {
    const account = await api.loginAccount(remark);
    await load();
    return account;
  }

  async function addByImport(remark: string) {
    const account = await api.importLocalAccount(remark);
    await load();
    return account;
  }

  async function toggle(id: string, enabled: boolean) {
    await api.setEnabled(id, enabled);
    await load();
  }

  async function rename(id: string, remark: string) {
    await api.updateRemark(id, remark);
    await load();
  }

  async function remove(id: string) {
    await api.deleteAccount(id);
    await load();
  }

  async function renewDevice(id: string) {
    return api.renewDeviceId(id);
  }

  return { accounts, lastResults, loading, load, checkinAll, checkinOne, addByLogin, addByImport, toggle, rename, remove, renewDevice };
});
```

- [ ] **Step 3: 运行测试**

Run:

```powershell
npm test
```

Expected: 2 个测试 PASS。

- [ ] **Step 4: 实现界面**

`src/App.vue`（完整结构）：

```vue
<script setup lang="ts">
import { ref, onMounted } from "vue";
import TitleBar from "./components/TitleBar.vue";
import HomeView from "./views/HomeView.vue";
import HistoryView from "./views/HistoryView.vue";
import SettingsView from "./views/SettingsView.vue";
import { useAccountsStore } from "./stores/accounts";

type Tab = "home" | "history" | "settings";
const tab = ref<Tab>("home");
const store = useAccountsStore();

onMounted(() => store.load());
</script>

<template>
  <div class="app-shell">
    <TitleBar />
    <nav class="tabs">
      <button :class="{ active: tab === 'home' }" @click="tab = 'home'">账号</button>
      <button :class="{ active: tab === 'history' }" @click="tab = 'history'">历史</button>
      <button :class="{ active: tab === 'settings' }" @click="tab = 'settings'">设置</button>
    </nav>
    <main class="content">
      <HomeView v-if="tab === 'home'" />
      <HistoryView v-else-if="tab === 'history'" />
      <SettingsView v-else />
    </main>
  </div>
</template>
```

`src/components/TitleBar.vue`：

```vue
<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";
const win = getCurrentWindow();
const minimize = () => win.minimize();
const hide = () => win.hide();
</script>

<template>
  <header class="titlebar" data-tauri-drag-region>
    <span class="title">Trae 签到</span>
    <div class="actions">
      <button title="最小化" @click="minimize">—</button>
      <button title="关闭到托盘" @click="hide">×</button>
    </div>
  </header>
</template>
```

`src/views/HomeView.vue`：

```vue
<script setup lang="ts">
import { ref } from "vue";
import { useAccountsStore } from "../stores/accounts";
import AccountRow from "../components/AccountRow.vue";
import AddAccountModal from "../components/AddAccountModal.vue";

const store = useAccountsStore();
const showAdd = ref(false);
const error = ref("");

async function checkinAll() {
  error.value = "";
  try {
    await store.checkinAll();
  } catch (e) {
    error.value = String(e);
  }
}
</script>

<template>
  <section class="home">
    <div class="toolbar">
      <button class="primary" :disabled="store.loading" @click="checkinAll">
        {{ store.loading ? "签到中…" : "一键签到" }}
      </button>
      <button @click="showAdd = true">添加账号</button>
    </div>
    <p v-if="error" class="error">{{ error }}</p>
    <ul class="account-list">
      <AccountRow v-for="a in store.accounts" :key="a.id" :account="a" />
    </ul>
    <p v-if="!store.accounts.length" class="empty">还没有账号，点击“添加账号”开始。</p>
    <AddAccountModal v-if="showAdd" @close="showAdd = false" />
  </section>
</template>
```

`src/components/AccountRow.vue`：

```vue
<script setup lang="ts">
import { ref } from "vue";
import type { AccountView } from "../types";
import { useAccountsStore } from "../stores/accounts";

const props = defineProps<{ account: AccountView }>();
const store = useAccountsStore();
const busy = ref(false);
const message = ref("");

const statusText = () => {
  if (props.account.last_status === "needs_login") return "需重新登录";
  if (props.account.today_status === "success") return `已签 +${props.account.today_credits ?? 0}`;
  if (props.account.today_status === "already") return "今日已签";
  if (props.account.today_status === "failed") return "签到失败";
  return "未签到";
};

async function checkin() {
  busy.value = true;
  try {
    const r = await store.checkinOne(props.account.id);
    message.value = r.message ?? r.status;
  } catch (e) {
    message.value = String(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <li class="account-row">
    <div class="info">
      <strong>{{ account.remark }}</strong>
      <span class="status" :data-status="account.today_status">{{ statusText() }}</span>
      <small v-if="message">{{ message }}</small>
    </div>
    <div class="row-actions">
      <button :disabled="busy || !account.enabled" @click="checkin">签到</button>
      <button @click="store.toggle(account.id, !account.enabled)">{{ account.enabled ? "停用" : "启用" }}</button>
    </div>
  </li>
</template>
```

`src/components/AddAccountModal.vue`：

```vue
<script setup lang="ts">
import { ref } from "vue";
import { useAccountsStore } from "../stores/accounts";

const emit = defineEmits<{ close: [] }>();
const store = useAccountsStore();
const remark = ref("");
const busy = ref(false);
const error = ref("");

async function login() {
  if (!remark.value.trim()) return;
  busy.value = true;
  error.value = "";
  try {
    await store.addByLogin(remark.value.trim());
    emit("close");
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}

async function importLocal() {
  if (!remark.value.trim()) return;
  busy.value = true;
  error.value = "";
  try {
    await store.addByImport(remark.value.trim());
    emit("close");
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="modal-mask">
    <div class="modal">
      <h2>添加账号</h2>
      <label>备注名<input v-model="remark" placeholder="例如：主账号" /></label>
      <p v-if="error" class="error">{{ error }}</p>
      <div class="modal-actions">
        <button class="primary" :disabled="busy" @click="login">内嵌登录</button>
        <button :disabled="busy" @click="importLocal">导入本机客户端</button>
        <button :disabled="busy" @click="emit('close')">取消</button>
      </div>
    </div>
  </div>
</template>
```

`src/views/HistoryView.vue`：

```vue
<script setup lang="ts">
import { computed, ref } from "vue";
import { useAccountsStore } from "../stores/accounts";
import { api } from "../api";
import type { RecordView } from "../types";

const store = useAccountsStore();
const selected = ref(store.accounts[0]?.id ?? "");
const month = ref(new Date().toISOString().slice(0, 7));
const records = ref<RecordView[]>([]);

async function load() {
  if (!selected.value) return;
  records.value = await api.getHistory(selected.value, month.value);
}
const streak = computed(() => {
  let count = 0;
  const set = new Set(records.value.filter(r => r.status === "success" || r.status === "already").map(r => r.date));
  const day = new Date();
  while (set.has(day.toISOString().slice(0, 10))) {
    count++;
    day.setDate(day.getDate() - 1);
  }
  return count;
});
</script>

<template>
  <section class="history">
    <div class="toolbar">
      <select v-model="selected" @change="load">
        <option v-for="a in store.accounts" :key="a.id" :value="a.id">{{ a.remark }}</option>
      </select>
      <input v-model="month" type="month" @change="load" />
    </div>
    <p>连续签到：{{ streak }} 天</p>
    <ul class="record-list">
      <li v-for="r in records" :key="r.date">
        <span>{{ r.date }}</span>
        <span>{{ r.status }}</span>
        <span>{{ r.credits }}</span>
      </li>
    </ul>
  </section>
</template>
```

`src/views/SettingsView.vue`：

```vue
<script setup lang="ts">
import { onMounted, ref } from "vue";
import { api } from "../api";

const maxAccounts = ref(3);
const saved = ref("");

onMounted(async () => { maxAccounts.value = await api.getMaxAccounts(); });

async function save() {
  await api.setMaxAccounts(maxAccounts.value);
  saved.value = "已保存";
  setTimeout(() => (saved.value = ""), 1500);
}
</script>

<template>
  <section class="settings">
    <h2>设置</h2>
    <label>账号上限（1–10）<input v-model.number="maxAccounts" type="number" min="1" max="10" /></label>
    <p class="hint">超过 3 个账号会显著增加风控风险，请谨慎调整。</p>
    <button class="primary" @click="save">保存</button>
    <p v-if="saved">{{ saved }}</p>
    <hr />
    <p>版本 0.1.0 · 仅支持 Trae CN · 数据保存在 exe 同目录</p>
  </section>
</template>
```

`src/styles.css` 补充（替换 Task 1 的基础样式，保留变量与布局）：

```css
:root {
  --bg: #f5f6f8;
  --panel: #ffffff;
  --text: #1f2329;
  --muted: #8a919b;
  --accent: #3b82f6;
  --danger: #e5484d;
  --border: #e5e7eb;
}
.app-shell { display: flex; flex-direction: column; height: 100%; background: var(--bg); }
.titlebar { height: 36px; display: flex; align-items: center; justify-content: space-between; padding: 0 12px; background: var(--panel); border-bottom: 1px solid var(--border); }
.titlebar .title { font-size: 13px; font-weight: 600; }
.titlebar .actions button { width: 28px; height: 24px; border: 0; background: transparent; color: var(--muted); cursor: pointer; }
.titlebar .actions button:hover { background: var(--border); }
.tabs { display: flex; gap: 4px; padding: 8px 12px; background: var(--panel); border-bottom: 1px solid var(--border); }
.tabs button { flex: 1; height: 28px; border: 0; border-radius: 6px; background: transparent; color: var(--muted); cursor: pointer; }
.tabs button.active { background: #e8f0fe; color: var(--accent); font-weight: 600; }
.content { flex: 1; overflow: auto; padding: 12px; }
.toolbar { display: flex; gap: 8px; margin-bottom: 12px; }
button { height: 30px; padding: 0 12px; border: 1px solid var(--border); border-radius: 6px; background: var(--panel); cursor: pointer; }
button.primary { background: var(--accent); border-color: var(--accent); color: #fff; }
button:disabled { opacity: 0.5; cursor: not-allowed; }
.account-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
.account-row { display: flex; align-items: center; justify-content: space-between; padding: 10px; background: var(--panel); border: 1px solid var(--border); border-radius: 8px; }
.account-row .info { display: flex; flex-direction: column; gap: 4px; }
.account-row .status { font-size: 12px; color: var(--muted); }
.account-row .status[data-status="success"] { color: #16a34a; }
.account-row .status[data-status="failed"] { color: var(--danger); }
.row-actions { display: flex; gap: 6px; }
.row-actions button { height: 26px; padding: 0 8px; font-size: 12px; }
.empty { color: var(--muted); text-align: center; margin-top: 40px; }
.error { color: var(--danger); font-size: 12px; }
.modal-mask { position: fixed; inset: 0; background: rgba(0,0,0,.3); display: flex; align-items: center; justify-content: center; }
.modal { width: 300px; background: var(--panel); border-radius: 10px; padding: 16px; display: flex; flex-direction: column; gap: 12px; }
.modal label { display: flex; flex-direction: column; gap: 6px; font-size: 12px; color: var(--muted); }
.modal input, .settings input, select { height: 30px; border: 1px solid var(--border); border-radius: 6px; padding: 0 8px; }
.modal-actions { display: flex; gap: 8px; flex-wrap: wrap; }
.record-list { list-style: none; padding: 0; display: flex; flex-direction: column; gap: 6px; }
.record-list li { display: flex; gap: 12px; font-size: 12px; background: var(--panel); padding: 8px; border-radius: 6px; }
.settings label { display: flex; flex-direction: column; gap: 6px; font-size: 12px; color: var(--muted); margin-bottom: 8px; }
.hint { font-size: 12px; color: var(--muted); }
```

- [ ] **Step 5: 运行前端测试与类型检查**

Run:

```powershell
npm test
npm run build
```

Expected: 测试 PASS；`vue-tsc` 无错误；`dist/` 生成。

---

## Task 11: 打包与端到端验收

**Files:**
- Modify: `src-tauri/tauri.conf.json`（如需调整 bundle 目标）

- [ ] **Step 1: 构建便携包**

Run:

```powershell
npm run tauri build
```

Expected: 生成 `src-tauri/target/release/tare-checkin.exe`（以及 NSIS 安装包，可忽略）。

- [ ] **Step 2: 组装便携目录**

Run:

```powershell
New-Item -ItemType Directory -Force -Path ..\trae-checkin-portable | Out-Null
Copy-Item src-tauri\target\release\tare-checkin.exe ..\trae-checkin-portable\TraeCheckin.exe -Force
```

Expected: 目录中存在 `TraeCheckin.exe`。

- [ ] **Step 3: 手动验收清单**

Run `..\trae-checkin-portable\TraeCheckin.exe`，逐项确认：

- [ ] exe 同目录生成 `data/checkin.db`、`data/webview/`、`logs/app.log`。
- [ ] 托盘图标出现，左键可显示/隐藏窗口，右键菜单有“显示 / 隐藏、一键签到、退出”。
- [ ] 添加账号 → 内嵌登录：登录窗口打开，登录后自动关闭并出现账号。
- [ ] 添加账号 → 导入本机客户端：若本机 Trae 已登录，能导入当前账号；未登录时给出明确错误。
- [ ] 单账号签到：状态变为“已签 +N”或明确失败原因。
- [ ] 一键签到：多个账号顺序执行，间隔 3–10 秒，结果逐条刷新。
- [ ] 重复添加同一账号：更新凭据，不新增行，备注和历史保留。
- [ ] 断网签到：提示网络错误；恢复网络后可重试。
- [ ] 关闭窗口：程序留在托盘；从托盘退出后进程结束。
- [ ] 重启程序：账号、历史、登录态仍在（便携目录未移动）。
- [ ] 把整个便携目录拷到另一台 Windows 机器：凭据因 DPAPI 无法解密，应提示重新登录（这是预期行为）。

- [ ] **Step 4: 运行全部测试**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
npm test
npm run build
```

Expected: 全部 PASS / 无类型错误。

---

## Self-Review

**1. 规格覆盖**
- 账号配置：Task 3、7、9、10。
- 内嵌登录 + 本机导入：Task 6、7、10。
- 单个/一键签到：Task 8、9、10。
- 今日状态与历史：Task 3、9、10。
- 托盘与通知：Task 9（通知在 `checkin_all` 完成后由前端或托盘补充；若需系统通知，在 Task 9 的 `on_menu_event` 与命令完成后调用 `tauri_plugin_notification` 的 `NotificationExt`）。
- 便携数据目录：Task 1、2、11。
- 错误码矩阵：Task 4、8。
- 账号上限默认 3、可配置：Task 9、10。

**2. 占位扫描**
- `db.rs` 的五个 SQL 方法已给出完整 `execute` 实现；`webview2_probe.rs` 的占位函数已移除。
- `webview2-com 0.39` 的部分 COM getter 在不同小版本中可能返回 `HSTRING` 或 `PWSTR`；若编译报类型不匹配，按编译器提示做类型适配，不改变调用链与线程模型。
- 其余任务均给出可执行代码或明确命令。

**3. 类型一致性**
- `Account` / `AccountView` / `CheckinResult` / `RecordView` 在 `model.rs` 与 `types.ts` 字段保持一致（snake_case）。
- Tauri 命令参数前端使用 camelCase（`accountId`），Rust 侧 `account_id`；Tauri 2 会自动转换。
- `checkin_one` 返回 `CheckinResult`；`checkin_all` 返回 `Vec<CheckinResult>`。
- 设备号统一为 16 位数字字符串。

---

## 执行方式

计划完成后有两种执行方式：

1. **Subagent-Driven（推荐）**：按任务派发独立子代理，每完成一个任务做一次审查。
2. **Inline Execution**：在当前会话按任务批量执行，关键节点暂停确认。

在开始执行前，请确认是否需要先调整计划中的任何决策或任务粒度。
