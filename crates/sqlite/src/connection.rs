use std::ffi::{c_void, CString};
use std::path::Path;

use crate::ffi;
use crate::statement::{error_message, Row, Statement};
use crate::value::Value;
use crate::SqliteError;

/// A SQLite connection. Not safe to share across threads without external
/// synchronization; CodeCursor keeps one connection per operation.
pub struct Connection {
    db: *mut c_void,
    path: String,
}

impl Connection {
    /// Open (or create) a database file.
    pub fn open(path: &Path) -> Result<Self, SqliteError> {
        let display = path.display().to_string();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|err| SqliteError::Open {
                    path: display.clone(),
                    message: err.to_string(),
                })?;
            }
        }
        let c_path = CString::new(display.clone()).map_err(|_| SqliteError::Open {
            path: display.clone(),
            message: "path contains NUL byte".into(),
        })?;
        let mut db: *mut c_void = std::ptr::null_mut();
        let rc = unsafe {
            ffi::sqlite3_open_v2(
                c_path.as_ptr(),
                &mut db,
                ffi::SQLITE_OPEN_READWRITE | ffi::SQLITE_OPEN_CREATE | ffi::SQLITE_OPEN_FULLMUTEX,
                std::ptr::null(),
            )
        };
        if rc != ffi::SQLITE_OK {
            let message = if db.is_null() {
                "unable to allocate connection".to_string()
            } else {
                let msg = unsafe { error_message(db) };
                unsafe { ffi::sqlite3_close_v2(db) };
                msg
            };
            return Err(SqliteError::Open {
                path: display,
                message,
            });
        }
        let conn = Self { db, path: display };
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 5000;",
        )?;
        Ok(conn)
    }

    pub fn open_in_memory() -> Result<Self, SqliteError> {
        let mut db: *mut c_void = std::ptr::null_mut();
        let name = CString::new(":memory:").unwrap();
        let rc = unsafe {
            ffi::sqlite3_open_v2(
                name.as_ptr(),
                &mut db,
                ffi::SQLITE_OPEN_READWRITE | ffi::SQLITE_OPEN_CREATE,
                std::ptr::null(),
            )
        };
        if rc != ffi::SQLITE_OK {
            let message = if db.is_null() {
                "unable to allocate connection".to_string()
            } else {
                unsafe { error_message(db) }
            };
            return Err(SqliteError::Open {
                path: ":memory:".into(),
                message,
            });
        }
        let conn = Self {
            db,
            path: ":memory:".into(),
        };
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        Ok(conn)
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    /// Run one or more statements without parameters.
    pub fn execute_batch(&self, sql: &str) -> Result<(), SqliteError> {
        let c_sql = CString::new(sql)
            .map_err(|_| SqliteError::Misuse("SQL contained an interior NUL byte".into()))?;
        let rc = unsafe {
            ffi::sqlite3_exec(
                self.db,
                c_sql.as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if rc != ffi::SQLITE_OK {
            return Err(SqliteError::Sqlite(unsafe { error_message(self.db) }));
        }
        Ok(())
    }

    /// Execute a parameterized statement, returning the number of changed rows.
    pub fn execute(&self, sql: &str, params: &[Value]) -> Result<usize, SqliteError> {
        let mut stmt = self.prepare(sql)?;
        stmt.bind(params)?;
        while stmt.step()? {}
        drop(stmt);
        Ok(self.changes())
    }

    pub fn prepare(&self, sql: &str) -> Result<Statement, SqliteError> {
        Statement::prepare(self.db, sql)
    }

    pub fn query_all<F, T>(
        &self,
        sql: &str,
        params: &[Value],
        mut map: F,
    ) -> Result<Vec<T>, SqliteError>
    where
        F: FnMut(&Row) -> Result<T, SqliteError>,
    {
        let mut stmt = self.prepare(sql)?;
        stmt.bind(params)?;
        let mut out = Vec::new();
        while stmt.step()? {
            let row = stmt.current_row()?;
            out.push(map(&row)?);
        }
        Ok(out)
    }

    pub fn query_optional<F, T>(
        &self,
        sql: &str,
        params: &[Value],
        mut map: F,
    ) -> Result<Option<T>, SqliteError>
    where
        F: FnMut(&Row) -> Result<T, SqliteError>,
    {
        let mut stmt = self.prepare(sql)?;
        stmt.bind(params)?;
        if stmt.step()? {
            let row = stmt.current_row()?;
            return Ok(Some(map(&row)?));
        }
        Ok(None)
    }

    pub fn query_scalar_i64(&self, sql: &str, params: &[Value]) -> Result<i64, SqliteError> {
        self.query_optional(sql, params, |row| row.int(0))?
            .ok_or_else(|| SqliteError::Misuse(format!("query returned no rows: {sql}")))
    }

    pub fn changes(&self) -> usize {
        unsafe { ffi::sqlite3_changes(self.db) as usize }
    }

    pub fn last_insert_rowid(&self) -> i64 {
        unsafe { ffi::sqlite3_last_insert_rowid(self.db) }
    }

    /// Start a transaction. The guard rolls back if dropped without commit.
    pub fn transaction(&self) -> Result<Transaction<'_>, SqliteError> {
        self.execute_batch("BEGIN IMMEDIATE")?;
        Ok(Transaction {
            conn: self,
            finished: false,
        })
    }

    pub fn version() -> String {
        ffi::version()
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if !self.db.is_null() {
            unsafe {
                ffi::sqlite3_close_v2(self.db);
            }
            self.db = std::ptr::null_mut();
        }
    }
}

/// RAII transaction guard.
pub struct Transaction<'c> {
    conn: &'c Connection,
    finished: bool,
}

impl<'c> Transaction<'c> {
    pub fn commit(mut self) -> Result<(), SqliteError> {
        self.conn.execute_batch("COMMIT")?;
        self.finished = true;
        Ok(())
    }

    pub fn rollback(mut self) -> Result<(), SqliteError> {
        self.conn.execute_batch("ROLLBACK")?;
        self.finished = true;
        Ok(())
    }

    pub fn execute(&self, sql: &str, params: &[Value]) -> Result<usize, SqliteError> {
        self.conn.execute(sql, params)
    }

    pub fn connection(&self) -> &Connection {
        self.conn
    }
}

impl<'c> Drop for Transaction<'c> {
    fn drop(&mut self) {
        if !self.finished {
            let _ = self.conn.execute_batch("ROLLBACK");
        }
    }
}

/// Read the schema version stored by migrations.
pub fn user_version(conn: &Connection) -> Result<i64, SqliteError> {
    conn.query_scalar_i64("PRAGMA user_version", &[])
}

pub fn set_user_version(conn: &Connection, version: i64) -> Result<(), SqliteError> {
    conn.execute_batch(&format!("PRAGMA user_version = {version}"))
}
