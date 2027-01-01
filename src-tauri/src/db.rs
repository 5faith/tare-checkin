use crate::model::{Account, AccountType, Credentials, NewAccount, NewCredentials, RecordView};
use crate::security;
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::sync::Mutex;

pub struct Db {
    conn: Mutex<Connection>,
}

const ACCOUNT_COLUMNS: &str = "id,uid,remark,device_id,enabled,created_at,last_login_at,last_refresh_at,last_status,cooldown_until,last_message,nickname,account_type,enterprise_id,domain,access_expires_at,refresh_expires_at";

fn row_to_account(r: &Row<'_>) -> rusqlite::Result<Account> {
    let account_type: String = r.get(12)?;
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
        nickname: r.get(11)?,
        account_type: AccountType::parse(&account_type),
        enterprise_id: r.get(13)?,
        domain: r.get(14)?,
        access_expires_at: r.get(15)?,
        refresh_expires_at: r.get(16)?,
    })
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
        .map_err(|e| e.to_string())?;
        // 旧版本数据库没有 nickname 列；SQLite 的 ALTER TABLE ADD COLUMN 不支持 IF NOT EXISTS，先查后加
        let mut stmt = conn.prepare("PRAGMA table_info(accounts)").map_err(|e| e.to_string())?;
        let columns = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(stmt);
        if !columns.iter().any(|c| c == "nickname") {
            conn.execute("ALTER TABLE accounts ADD COLUMN nickname TEXT", [])
                .map_err(|e| e.to_string())?;
        }
        // 旧记录的来源统一视为手动签到
        let mut stmt = conn.prepare("PRAGMA table_info(checkin_records)").map_err(|e| e.to_string())?;
        let record_columns = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(stmt);
        if !record_columns.iter().any(|c| c == "source") {
            conn.execute("ALTER TABLE checkin_records ADD COLUMN source TEXT NOT NULL DEFAULT 'manual'", [])
                .map_err(|e| e.to_string())?;
        }
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if version < 2 {
            Self::migrate_v2(conn)?;
        }
        Ok(())
    }

    /// v2：引入账号类型、企业信息与续期字段；旧账号统一回填为 trae。
    fn migrate_v2(conn: &Connection) -> Result<(), String> {
        let result = conn.execute_batch(
            r#"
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
            "#,
        );
        if let Err(e) = result {
            let _ = conn.execute_batch("ROLLBACK;");
            log::error!("数据库 v2 迁移失败: {e}");
            return Err(format!("数据库迁移失败: {e}"));
        }
        log::info!("数据库已迁移到 v2");
        Ok(())
    }

    pub fn list_accounts(&self) -> Result<Vec<Account>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(&format!("SELECT {ACCOUNT_COLUMNS} FROM accounts ORDER BY created_at"))
            .map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], row_to_account).map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    /// 按账号类型 + uid + 企业 id 查重；个人账号 enterprise_id 为空。
    pub fn find_by_identity(
        &self,
        ty: AccountType,
        uid: &str,
        enterprise_id: Option<&str>,
    ) -> Result<Option<Account>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.query_row(
            &format!(
                "SELECT {ACCOUNT_COLUMNS} FROM accounts WHERE account_type=?1 AND uid=?2 AND COALESCE(enterprise_id,'')=?3 LIMIT 1"
            ),
            params![ty.as_str(), uid, enterprise_id.unwrap_or("")],
            row_to_account,
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    /// 单事务保存登录结果：同身份更新凭据与状态，否则新增；返回 (账号, 是否新增)。
    pub fn save_login(
        &self,
        draft: &NewAccount,
        cred: &NewCredentials,
    ) -> Result<(Account, bool), String> {
        let jwt_enc = security::protect(cred.access.as_bytes())?;
        let session_enc = security::protect(cred.session.as_bytes())?;
        let refresh_enc = match cred.refresh.as_deref() {
            Some(v) => Some(security::protect(v.as_bytes())?),
            None => None,
        };
        let device_key_enc = match cred.device_key.as_deref() {
            Some(v) => Some(security::protect(v.as_bytes())?),
            None => None,
        };
        let now = chrono::Utc::now().timestamp();
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        let existing: Option<(String, String, String)> = tx
            .query_row(
                "SELECT id, device_id, account_type FROM accounts WHERE account_type=?1 AND uid=?2 AND COALESCE(enterprise_id,'')=?3 LIMIT 1",
                params![
                    draft.account_type.as_str(),
                    draft.uid,
                    draft.enterprise_id.as_deref().unwrap_or("")
                ],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let (account_id, created) = match existing {
            Some((id, existing_device, existing_type)) => {
                if let Some(planned) = draft.id.as_deref().filter(|planned| *planned != id) {
                    // 登录窗口已按预分配 ID 建了 WebView 目录，这里沿用既有账号，
                    // 该目录会成为孤儿；下次重新登录会落到既有账号的目录。
                    log::warn!("登录预分配 ID 与既有账号不一致，沿用既有账号: planned={planned} actual={id}");
                }
                // WorkBuddy 设备号仅本地展示，重复登录保留原值；Trae 新登录会绑定新设备
                let device_id = if AccountType::parse(&existing_type) == AccountType::Workbuddy {
                    existing_device
                } else {
                    draft.device_id.clone()
                };
                tx.execute(
                    r#"UPDATE accounts SET
                         jwt_enc=?1, session_enc=?2,
                         refresh_token_enc=COALESCE(?3, refresh_token_enc),
                         device_id=?4,
                         machine_id=COALESCE(?5, machine_id),
                         device_key_enc=COALESCE(?6, device_key_enc),
                         nickname=COALESCE(?7, nickname),
                         domain=COALESCE(?8, domain),
                         enterprise_id=?9,
                         access_expires_at=?10, refresh_expires_at=?11,
                         last_login_at=?12, last_status='ready', cooldown_until=NULL, last_message=NULL
                       WHERE id=?13"#,
                    params![
                        jwt_enc,
                        session_enc,
                        refresh_enc,
                        device_id,
                        draft.machine_id,
                        device_key_enc,
                        draft.nickname,
                        draft.domain,
                        draft.enterprise_id,
                        cred.access_expires_at,
                        cred.refresh_expires_at,
                        now,
                        id
                    ],
                )
                .map_err(|e| e.to_string())?;
                (id, false)
            }
            None => {
                let id = draft
                    .id
                    .clone()
                    .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
                tx.execute(
                    r#"INSERT INTO accounts (
                         id, uid, remark, jwt_enc, session_enc, refresh_token_enc,
                         device_id, machine_id, device_key_enc, enabled, created_at,
                         last_login_at, last_refresh_at, last_status, cooldown_until, last_message,
                         nickname, account_type, enterprise_id, domain, access_expires_at, refresh_expires_at
                       ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,NULL,'ready',NULL,NULL,?13,?14,?15,?16,?17,?18)"#,
                    params![
                        id,
                        draft.uid,
                        draft.remark,
                        jwt_enc,
                        session_enc,
                        refresh_enc,
                        draft.device_id,
                        draft.machine_id,
                        device_key_enc,
                        draft.enabled as i64,
                        now,
                        now,
                        draft.nickname,
                        draft.account_type.as_str(),
                        draft.enterprise_id,
                        draft.domain,
                        cred.access_expires_at,
                        cred.refresh_expires_at
                    ],
                )
                .map_err(|e| e.to_string())?;
                (id, true)
            }
        };
        let account = tx
            .query_row(
                &format!("SELECT {ACCOUNT_COLUMNS} FROM accounts WHERE id=?1"),
                params![account_id],
                row_to_account,
            )
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok((account, created))
    }

    pub fn get_credentials(&self, id: &str) -> Result<Option<Credentials>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let row = conn
            .query_row(
                "SELECT jwt_enc, session_enc, refresh_token_enc, access_expires_at, refresh_expires_at, domain, enterprise_id, machine_id, device_key_enc FROM accounts WHERE id=?1",
                params![id],
                |r| {
                    Ok((
                        r.get::<_, Vec<u8>>(0)?,
                        r.get::<_, Vec<u8>>(1)?,
                        r.get::<_, Option<Vec<u8>>>(2)?,
                        r.get::<_, Option<i64>>(3)?,
                        r.get::<_, Option<i64>>(4)?,
                        r.get::<_, Option<String>>(5)?,
                        r.get::<_, Option<String>>(6)?,
                        r.get::<_, Option<String>>(7)?,
                        r.get::<_, Option<Vec<u8>>>(8)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((jwt_enc, session_enc, refresh_enc, access_exp, refresh_exp, domain, enterprise_id, machine_id, key_enc)) = row else {
            return Ok(None);
        };
        let decrypt = |bytes: Vec<u8>| -> Result<String, String> {
            let plain = security::unprotect(&bytes)?;
            String::from_utf8(plain).map_err(|e| e.to_string())
        };
        let access = decrypt(jwt_enc)?;
        let session = decrypt(session_enc)?;
        let refresh = match refresh_enc {
            Some(v) => Some(decrypt(v)?),
            None => None,
        };
        let device_key = match key_enc {
            Some(v) => Some(decrypt(v)?),
            None => None,
        };
        Ok(Some(Credentials {
            access,
            session,
            refresh,
            access_expires_at: access_exp,
            refresh_expires_at: refresh_exp,
            domain,
            enterprise_id,
            machine_id,
            device_key,
        }))
    }

    /// 写入 WorkBuddy 访问/刷新令牌与到期时间；login=true 更新登录时间并清除错误状态。
    pub fn update_workbuddy_tokens(
        &self,
        id: &str,
        access: &str,
        refresh: &str,
        access_exp: i64,
        refresh_exp: Option<i64>,
        login: bool,
    ) -> Result<(), String> {
        let access_enc = security::protect(access.as_bytes())?;
        let refresh_enc = security::protect(refresh.as_bytes())?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            r#"UPDATE accounts SET
                 jwt_enc=?1, refresh_token_enc=?2,
                 access_expires_at=?3, refresh_expires_at=?4,
                 last_login_at=CASE WHEN ?5=1 THEN strftime('%s','now') ELSE last_login_at END,
                 last_refresh_at=CASE WHEN ?5=1 THEN last_refresh_at ELSE strftime('%s','now') END,
                 last_status='ready',
                 cooldown_until=CASE WHEN ?5=1 THEN NULL ELSE cooldown_until END,
                 last_message=CASE WHEN ?5=1 THEN NULL ELSE last_message END
               WHERE id=?6"#,
            params![access_enc, refresh_enc, access_exp, refresh_exp, login as i64, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// 写入 Trae JWT（以及可选 refresh/session 与到期时间）；login=true 视为登录并清除错误状态。
    pub fn update_trae_tokens(
        &self,
        id: &str,
        jwt: &str,
        refresh: Option<&str>,
        session: Option<&str>,
        access_exp: Option<i64>,
        refresh_exp: Option<i64>,
        login: bool,
    ) -> Result<(), String> {
        let jwt_enc = security::protect(jwt.as_bytes())?;
        let refresh_enc = match refresh {
            Some(v) => Some(security::protect(v.as_bytes())?),
            None => None,
        };
        let session_enc = match session {
            Some(v) => Some(security::protect(v.as_bytes())?),
            None => None,
        };
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            r#"UPDATE accounts SET
                 jwt_enc=?1,
                 refresh_token_enc=COALESCE(?2, refresh_token_enc),
                 session_enc=COALESCE(?3, session_enc),
                 access_expires_at=COALESCE(?4, access_expires_at),
                 refresh_expires_at=COALESCE(?5, refresh_expires_at),
                 last_login_at=CASE WHEN ?6=1 THEN strftime('%s','now') ELSE last_login_at END,
                 last_refresh_at=CASE WHEN ?6=1 THEN last_refresh_at ELSE strftime('%s','now') END,
                 last_status='ready',
                 cooldown_until=CASE WHEN ?6=1 THEN NULL ELSE cooldown_until END,
                 last_message=CASE WHEN ?6=1 THEN NULL ELSE last_message END
               WHERE id=?7"#,
            params![jwt_enc, refresh_enc, session_enc, access_exp, refresh_exp, login as i64, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// 写入 Trae 设备绑定信息（device_key_enc 为已加密的 PKCS8 PEM）。
    pub fn update_trae_device(
        &self,
        id: &str,
        device_id: &str,
        machine_id: &str,
        device_key_enc: &[u8],
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE accounts SET device_id=?1, machine_id=?2, device_key_enc=?3 WHERE id=?4",
            params![device_id, machine_id, device_key_enc, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_remark(&self, id: &str, remark: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("UPDATE accounts SET remark=?1 WHERE id=?2", params![remark, id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_nickname(&self, id: &str, nickname: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("UPDATE accounts SET nickname=?1 WHERE id=?2", params![nickname, id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("UPDATE accounts SET enabled=?1 WHERE id=?2", params![enabled as i64, id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// 事务内删除账号及其全部签到记录。
    pub fn delete_account(&self, id: &str) -> Result<(), String> {
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM checkin_records WHERE account_id=?1", params![id])
            .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM accounts WHERE id=?1", params![id])
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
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
        source: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            r#"INSERT INTO checkin_records (account_id,date,status,credits,error_code,message,source,created_at)
               VALUES (?1,?2,?3,?4,?5,?6,?7,strftime('%s','now'))
               ON CONFLICT(account_id,date) DO UPDATE SET
                 status=excluded.status, credits=excluded.credits,
                 error_code=excluded.error_code, message=excluded.message,
                 source=excluded.source, created_at=excluded.created_at"#,
            params![account_id, date, status, credits, error_code, message, source],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn records_for_month(&self, account_id: &str, month: &str) -> Result<Vec<RecordView>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT date,status,credits,error_code,message,source FROM checkin_records WHERE account_id=?1 AND date LIKE ?2 ORDER BY date DESC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![account_id, format!("{month}-%")], |r| {
                Ok(RecordView {
                    date: r.get(0)?,
                    status: r.get(1)?,
                    credits: r.get(2)?,
                    error_code: r.get(3)?,
                    message: r.get(4)?,
                    source: r.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn today_record(&self, account_id: &str, date: &str) -> Result<Option<RecordView>, String> {
        let rows = self.records_for_month(account_id, &date[0..7])?;
        Ok(rows.into_iter().find(|r| r.date == date))
    }

    /// 截至 today 的连续签到天数。今天还没签但昨天起是连续的，仍算当前连续。
    /// 跨月从数据库整体取数，不能只看某个月的记录。
    pub fn streak(&self, account_id: &str, today: &str) -> Result<i64, String> {
        use chrono::NaiveDate;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT date FROM checkin_records WHERE account_id=?1 AND status IN ('success','already') ORDER BY date DESC LIMIT 1000",
            )
            .map_err(|e| e.to_string())?;
        let dates = stmt
            .query_map(params![account_id], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?
            .collect::<Result<std::collections::HashSet<_>, _>>()
            .map_err(|e| e.to_string())?;
        let Ok(today) = NaiveDate::parse_from_str(today, "%Y-%m-%d") else {
            return Ok(0);
        };
        let mut cursor = if dates.contains(&today.format("%Y-%m-%d").to_string()) {
            today
        } else {
            today - chrono::Duration::days(1)
        };
        let mut count = 0;
        while dates.contains(&cursor.format("%Y-%m-%d").to_string()) {
            count += 1;
            cursor -= chrono::Duration::days(1);
        }
        Ok(count)
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.query_row("SELECT value FROM settings WHERE key=?1", params![key], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn remove_setting(&self, key: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM settings WHERE key=?1", params![key])
            .map_err(|e| e.to_string())?;
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_new(account_type: AccountType, uid: &str, enterprise_id: Option<&str>) -> NewAccount {
        NewAccount {
            account_type,
            uid: uid.into(),
            remark: "主账号".into(),
            nickname: Some("小主".into()),
            enterprise_id: enterprise_id.map(str::to_string),
            domain: Some("copilot.tencent.com".into()),
            device_id: "1234567890123456".into(),
            machine_id: None,
            enabled: true,
            id: None,
        }
    }

    fn sample_cred(access: &str) -> NewCredentials {
        NewCredentials {
            access: access.into(),
            session: "session-1".into(),
            refresh: Some("refresh-1".into()),
            access_expires_at: Some(100),
            refresh_expires_at: Some(200),
            device_key: None,
        }
    }

    #[test]
    fn save_login_inserts_and_updates_by_identity() {
        let db = Db::open_in_memory().unwrap();
        let (acc, created) = db
            .save_login(&sample_new(AccountType::Trae, "u1", None), &sample_cred("jwt-1"))
            .unwrap();
        assert!(created);
        let (again, created) = db
            .save_login(&sample_new(AccountType::Trae, "u1", None), &sample_cred("jwt-2"))
            .unwrap();
        assert!(!created);
        assert_eq!(acc.id, again.id);
        assert_eq!(again.account_type, AccountType::Trae);
        assert_eq!(db.list_accounts().unwrap().len(), 1);
        let cred = db.get_credentials(&acc.id).unwrap().unwrap();
        assert_eq!(cred.access, "jwt-2");
        assert_eq!(cred.session, "session-1");
        assert_eq!(cred.refresh.as_deref(), Some("refresh-1"));

        // 同一 uid 的不同类型、不同企业可并存
        let (wb, created) = db
            .save_login(&sample_new(AccountType::Workbuddy, "u1", None), &sample_cred("wb-1"))
            .unwrap();
        assert!(created);
        let (wb_ent, created) = db
            .save_login(&sample_new(AccountType::Workbuddy, "u1", Some("ent-1")), &sample_cred("wb-2"))
            .unwrap();
        assert!(created);
        assert_ne!(wb.id, wb_ent.id);
        assert_eq!(db.list_accounts().unwrap().len(), 3);
        let found = db
            .find_by_identity(AccountType::Workbuddy, "u1", Some("ent-1"))
            .unwrap()
            .unwrap();
        assert_eq!(found.id, wb_ent.id);
    }

    #[test]
    fn record_upsert_keeps_one_row_per_day() {
        let db = Db::open_in_memory().unwrap();
        let (acc, _) = db
            .save_login(&sample_new(AccountType::Trae, "u1", None), &sample_cred("jwt"))
            .unwrap();
        db.upsert_record(&acc.id, "2026-12-02", "failed", 0.0, Some("4017"), Some("风控"), "manual").unwrap();
        db.upsert_record(&acc.id, "2026-12-02", "success", 150.0, None, None, "scheduled").unwrap();
        let rows = db.records_for_month(&acc.id, "2026-12").unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "success");
        assert_eq!(rows[0].credits, 150.0);
        assert_eq!(rows[0].source, "scheduled");
        db.delete_account(&acc.id).unwrap();
        assert!(db.list_accounts().unwrap().is_empty());
        assert!(db.records_for_month(&acc.id, "2026-12").unwrap().is_empty());
    }

    #[test]
    fn streak_counts_across_months() {
        let db = Db::open_in_memory().unwrap();
        let (acc, _) = db
            .save_login(&sample_new(AccountType::Trae, "u1", None), &sample_cred("jwt"))
            .unwrap();
        for date in ["2026-11-29", "2026-11-30", "2026-12-01"] {
            db.upsert_record(&acc.id, date, "success", 100.0, None, None, "manual").unwrap();
        }
        // 今日 12-02 尚未签到，连续天数仍应从昨天往前算
        assert_eq!(db.streak(&acc.id, "2026-12-02").unwrap(), 3);
        // 中间断一天后只剩断点之后的连续
        db.upsert_record(&acc.id, "2026-12-02", "failed", 0.0, Some("4017"), Some("风控"), "manual").unwrap();
        assert_eq!(db.streak(&acc.id, "2026-12-02").unwrap(), 3);
        assert_eq!(db.streak(&acc.id, "2026-12-03").unwrap(), 0);
    }

    #[test]
    fn migrates_v1_database_to_v2() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("checkin.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                r#"
                CREATE TABLE accounts (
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
                CREATE TABLE checkin_records (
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
                CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                PRAGMA user_version = 1;
                "#,
            )
            .unwrap();
            let jwt_enc = security::protect(b"old-jwt").unwrap();
            let session_enc = security::protect(b"old-session").unwrap();
            conn.execute(
                "INSERT INTO accounts (id,uid,remark,jwt_enc,session_enc,device_id,enabled,created_at,last_status) VALUES ('a1','1234567890123456','旧账号',?1,?2,'dev',1,1,'ready')",
                params![jwt_enc, session_enc],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO checkin_records (account_id,date,status,credits,created_at) VALUES ('a1','2026-12-01','success',100,1)",
                [],
            )
            .unwrap();
        }
        let db = Db::open(&path).unwrap();
        let accounts = db.list_accounts().unwrap();
        assert_eq!(accounts.len(), 1);
        assert_eq!(accounts[0].account_type, AccountType::Trae);
        assert_eq!(accounts[0].remark, "旧账号");
        let cred = db.get_credentials("a1").unwrap().unwrap();
        assert_eq!(cred.access, "old-jwt");
        assert_eq!(cred.session, "old-session");
        assert_eq!(db.records_for_month("a1", "2026-12").unwrap().len(), 1);
        let conn = Connection::open(&path).unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, 2);
    }
}
