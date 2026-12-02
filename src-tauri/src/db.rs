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
        Ok(())
    }

    pub fn list_accounts(&self) -> Result<Vec<Account>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT id,uid,remark,device_id,enabled,created_at,last_login_at,last_refresh_at,last_status,cooldown_until,last_message,nickname FROM accounts ORDER BY created_at")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Account {
                    id: r.get(0)?,
                    uid: r.get(1)?,
                    remark: r.get(2)?,
                    nickname: r.get(11)?,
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

    fn sample_account() -> Account {
        Account {
            id: uuid::Uuid::new_v4().to_string(),
            uid: "1234567890123456".into(),
            remark: "主账号".into(),
            nickname: None,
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
        db.upsert_record(&acc.id, "2026-12-02", "failed", 0.0, Some("4017"), Some("风控"), "manual").unwrap();
        db.upsert_record(&acc.id, "2026-12-02", "success", 150.0, None, None, "scheduled").unwrap();
        let rows = db.records_for_month(&acc.id, "2026-12").unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "success");
        assert_eq!(rows[0].credits, 150.0);
        assert_eq!(rows[0].source, "scheduled");
    }
}
