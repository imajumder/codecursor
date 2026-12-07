//! Minimal, audited SQLite bindings for CodeCursor.
//!
//! CodeCursor targets Windows and links against the SQLite implementation that
//! ships with the operating system (winsqlite3.dll, SQLite 3.53+ with FTS5).
//! Using the system library keeps the installer free of a second bundled
//! database engine and guarantees consistent SQLite semantics for the app.
//!
//! The wrapper only exposes what the storage layer needs: connections,
//! parameterized statements, transactions and typed row access. Every query in
//! CodeCursor goes through bound parameters; string concatenation of user input
//! into SQL is never used.

#![cfg(windows)]

mod ffi;

pub mod connection;
pub mod statement;
pub mod value;

pub use connection::{Connection, Transaction};
pub use statement::{Row, Statement};
pub use value::{FromValue, Value};

/// Result type for storage operations.
pub type Result<T, E = SqliteError> = std::result::Result<T, E>;

/// Materialized result of a read-only query.
#[derive(Debug, Clone, PartialEq)]
pub struct SqlResultSet {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
    pub truncated: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum SqliteError {
    #[error("sqlite: {0}")]
    Sqlite(String),

    #[error("misuse: {0}")]
    Misuse(String),

    #[error("cannot open database {path}: {message}")]
    Open { path: String, message: String },

    #[error("column {index} is not available in this row")]
    ColumnOutOfRange { index: usize },
}
