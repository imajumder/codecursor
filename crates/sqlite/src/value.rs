use crate::ffi;
use crate::SqliteError;

/// A bound SQL parameter or a column value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl Value {
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Integer(v) => Some(*v),
            Value::Real(v) => Some(*v as i64),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Integer(v) => Some(*v as f64),
            Value::Real(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Text(v) => Some(v),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }
}

impl From<i64> for Value {
    fn from(v: i64) -> Self {
        Value::Integer(v)
    }
}

impl From<i32> for Value {
    fn from(v: i32) -> Self {
        Value::Integer(v as i64)
    }
}

impl From<u64> for Value {
    fn from(v: u64) -> Self {
        Value::Integer(v as i64)
    }
}

impl From<u32> for Value {
    fn from(v: u32) -> Self {
        Value::Integer(v as i64)
    }
}

impl From<usize> for Value {
    fn from(v: usize) -> Self {
        Value::Integer(v as i64)
    }
}

impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Value::Integer(if v { 1 } else { 0 })
    }
}

impl From<f64> for Value {
    fn from(v: f64) -> Self {
        Value::Real(v)
    }
}

impl From<String> for Value {
    fn from(v: String) -> Self {
        Value::Text(v)
    }
}

impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Value::Text(v.to_string())
    }
}

impl From<Option<String>> for Value {
    fn from(v: Option<String>) -> Self {
        match v {
            Some(s) => Value::Text(s),
            None => Value::Null,
        }
    }
}

/// Convert a raw column into a Value, copying any borrowed SQLite memory.
pub(crate) fn read_column(
    stmt: *mut std::ffi::c_void,
    index: usize,
) -> std::result::Result<Value, SqliteError> {
    unsafe {
        let idx = index as std::ffi::c_int;
        let kind = ffi::sqlite3_column_type(stmt, idx);
        Ok(match kind {
            ffi::SQLITE_NULL => Value::Null,
            ffi::SQLITE_INTEGER => Value::Integer(ffi::sqlite3_column_int64(stmt, idx)),
            ffi::SQLITE_FLOAT => Value::Real(ffi::sqlite3_column_double(stmt, idx)),
            ffi::SQLITE_TEXT => {
                let len = ffi::sqlite3_column_bytes(stmt, idx);
                let ptr = ffi::sqlite3_column_text(stmt, idx);
                if ptr.is_null() || len < 0 {
                    Value::Null
                } else {
                    let bytes = std::slice::from_raw_parts(ptr, len as usize);
                    Value::Text(String::from_utf8_lossy(bytes).to_string())
                }
            }
            ffi::SQLITE_BLOB => {
                let len = ffi::sqlite3_column_bytes(stmt, idx);
                let ptr = ffi::sqlite3_column_blob(stmt, idx);
                if ptr.is_null() || len < 0 {
                    Value::Blob(Vec::new())
                } else {
                    let bytes = std::slice::from_raw_parts(ptr as *const u8, len as usize);
                    Value::Blob(bytes.to_vec())
                }
            }
            _ => Value::Null,
        })
    }
}

/// Typed extraction helper used by the storage layer.
pub trait FromValue: Sized {
    fn from_value(value: &Value) -> std::result::Result<Self, SqliteError>;
}

impl FromValue for i64 {
    fn from_value(value: &Value) -> std::result::Result<Self, SqliteError> {
        value
            .as_i64()
            .ok_or_else(|| SqliteError::Misuse(format!("expected integer, found {value:?}")))
    }
}

impl FromValue for f64 {
    fn from_value(value: &Value) -> std::result::Result<Self, SqliteError> {
        value
            .as_f64()
            .ok_or_else(|| SqliteError::Misuse(format!("expected real, found {value:?}")))
    }
}

impl FromValue for String {
    fn from_value(value: &Value) -> std::result::Result<Self, SqliteError> {
        Ok(match value {
            Value::Text(v) => v.clone(),
            Value::Integer(v) => v.to_string(),
            Value::Real(v) => v.to_string(),
            Value::Blob(v) => String::from_utf8_lossy(v).to_string(),
            Value::Null => String::new(),
        })
    }
}

impl FromValue for bool {
    fn from_value(value: &Value) -> std::result::Result<Self, SqliteError> {
        Ok(value.as_i64().unwrap_or(0) != 0)
    }
}

impl<T: FromValue> FromValue for Option<T> {
    fn from_value(value: &Value) -> std::result::Result<Self, SqliteError> {
        if value.is_null() {
            Ok(None)
        } else {
            Ok(Some(T::from_value(value)?))
        }
    }
}
