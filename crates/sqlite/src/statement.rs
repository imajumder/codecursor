use std::ffi::{c_int, c_void, CString};

use crate::ffi;
use crate::value::{read_column, Value};
use crate::SqliteError;

/// An owned, materialized row. Values are copied out of SQLite immediately so
/// callers never hold borrowed database memory.
#[derive(Debug, Clone, Default)]
pub struct Row {
    values: Vec<Value>,
}

impl Row {
    pub fn new(values: Vec<Value>) -> Self {
        Self { values }
    }

    /// Consume the row into its values.
    pub fn into_values(self) -> Vec<Value> {
        self.values
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn value(&self, index: usize) -> Result<&Value, SqliteError> {
        self.values
            .get(index)
            .ok_or(SqliteError::ColumnOutOfRange { index })
    }

    pub fn get<T: crate::value::FromValue>(&self, index: usize) -> Result<T, SqliteError> {
        T::from_value(self.value(index)?)
    }

    pub fn get_opt<T: crate::value::FromValue>(
        &self,
        index: usize,
    ) -> Result<Option<T>, SqliteError> {
        let value = self.value(index)?;
        if value.is_null() {
            return Ok(None);
        }
        Ok(Some(T::from_value(value)?))
    }

    pub fn text(&self, index: usize) -> Result<String, SqliteError> {
        self.get(index)
    }

    pub fn opt_text(&self, index: usize) -> Result<Option<String>, SqliteError> {
        self.get_opt(index)
    }

    pub fn int(&self, index: usize) -> Result<i64, SqliteError> {
        self.get(index)
    }

    pub fn boolean(&self, index: usize) -> Result<bool, SqliteError> {
        self.get(index)
    }
}

/// A prepared statement. Statements are finalized on drop and may be rebound
/// and re-executed after a reset.
pub struct Statement {
    stmt: *mut c_void,
    db: *mut c_void,
}

impl Statement {
    /// Adopt a statement prepared elsewhere (the read-only query path).
    ///
    /// # Safety
    /// `stmt` must be a valid prepared statement owned by `db`.
    pub(crate) unsafe fn from_raw(db: *mut c_void, stmt: *mut c_void) -> Self {
        Self { stmt, db }
    }

    /// Whether the statement only reads (SQLite's own classification).
    pub fn is_readonly(&self) -> bool {
        unsafe { ffi::sqlite3_stmt_readonly(self.stmt) != 0 }
    }

    /// Column names of the result, in order.
    pub fn column_names(&self) -> Vec<String> {
        let count = self.column_count();
        let mut names = Vec::with_capacity(count);
        for index in 0..count {
            let raw = unsafe { ffi::sqlite3_column_name(self.stmt, index as c_int) };
            if raw.is_null() {
                names.push(format!("column{}", index));
            } else {
                let text = unsafe { std::ffi::CStr::from_ptr(raw) };
                names.push(text.to_string_lossy().to_string());
            }
        }
        names
    }
    pub(crate) fn prepare(db: *mut c_void, sql: &str) -> Result<Self, SqliteError> {
        let c_sql = CString::new(sql)
            .map_err(|_| SqliteError::Misuse("SQL contained an interior NUL byte".into()))?;
        let mut stmt: *mut c_void = std::ptr::null_mut();
        let rc = unsafe {
            ffi::sqlite3_prepare_v2(db, c_sql.as_ptr(), -1, &mut stmt, std::ptr::null_mut())
        };
        if rc != ffi::SQLITE_OK {
            let message = unsafe { error_message(db) };
            return Err(SqliteError::Sqlite(format!("{message} [prepare: {sql}]")));
        }
        if stmt.is_null() {
            return Err(SqliteError::Misuse(format!("empty statement: {sql}")));
        }
        Ok(Self { stmt, db })
    }

    pub fn column_count(&self) -> usize {
        unsafe { ffi::sqlite3_column_count(self.stmt) as usize }
    }

    /// Bind positional parameters. Indexes are 1-based inside SQLite; this
    /// helper binds a slice in order.
    pub fn bind(&mut self, params: &[Value]) -> Result<(), SqliteError> {
        unsafe {
            ffi::sqlite3_clear_bindings(self.stmt);
            for (offset, value) in params.iter().enumerate() {
                let index = (offset + 1) as c_int;
                let rc = match value {
                    Value::Null => ffi::sqlite3_bind_null(self.stmt, index),
                    Value::Integer(v) => ffi::sqlite3_bind_int64(self.stmt, index, *v),
                    Value::Real(v) => ffi::sqlite3_bind_double(self.stmt, index, *v),
                    Value::Text(v) => {
                        let bytes = v.as_bytes();
                        ffi::sqlite3_bind_text(
                            self.stmt,
                            index,
                            bytes.as_ptr() as *const std::ffi::c_char,
                            bytes.len() as c_int,
                            ffi::SQLITE_TRANSIENT,
                        )
                    }
                    Value::Blob(v) => ffi::sqlite3_bind_blob(
                        self.stmt,
                        index,
                        v.as_ptr() as *const c_void,
                        v.len() as c_int,
                        ffi::SQLITE_TRANSIENT,
                    ),
                };
                if rc != ffi::SQLITE_OK {
                    return Err(SqliteError::Sqlite(format!(
                        "bind failed at parameter {}: {}",
                        offset + 1,
                        error_message(self.db)
                    )));
                }
            }
        }
        Ok(())
    }

    /// Advance the statement. Returns true when a row is available.
    pub fn step(&mut self) -> Result<bool, SqliteError> {
        let rc = unsafe { ffi::sqlite3_step(self.stmt) };
        match rc {
            ffi::SQLITE_ROW => Ok(true),
            ffi::SQLITE_DONE => Ok(false),
            other => Err(SqliteError::Sqlite(format!(
                "{} (code {})",
                unsafe { error_message(self.db) },
                other
            ))),
        }
    }

    /// Materialize the current row.
    pub fn current_row(&self) -> Result<Row, SqliteError> {
        let count = self.column_count();
        let mut values = Vec::with_capacity(count);
        for index in 0..count {
            values.push(read_column(self.stmt, index)?);
        }
        Ok(Row::new(values))
    }

    pub fn reset(&mut self) {
        unsafe {
            ffi::sqlite3_reset(self.stmt);
            ffi::sqlite3_clear_bindings(self.stmt);
        }
    }
}

impl Drop for Statement {
    fn drop(&mut self) {
        if !self.stmt.is_null() {
            unsafe {
                ffi::sqlite3_finalize(self.stmt);
            }
            self.stmt = std::ptr::null_mut();
        }
    }
}

pub(crate) unsafe fn error_message(db: *mut c_void) -> String {
    let ptr = ffi::sqlite3_errmsg(db);
    if ptr.is_null() {
        return "unknown sqlite error".to_string();
    }
    std::ffi::CStr::from_ptr(ptr).to_string_lossy().to_string()
}
