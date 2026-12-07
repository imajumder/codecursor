//! Raw bindings to winsqlite3.dll.
//!
//! Only the C API surface used by the wrapper is declared. All pointers are
//! handled inside this module and its siblings; the rest of the workspace sees
//! safe types only.

use std::ffi::{c_char, c_int, c_void};

pub const SQLITE_OK: c_int = 0;
pub const SQLITE_ROW: c_int = 100;
pub const SQLITE_DONE: c_int = 101;

pub const SQLITE_INTEGER: c_int = 1;
pub const SQLITE_FLOAT: c_int = 2;
pub const SQLITE_TEXT: c_int = 3;
pub const SQLITE_BLOB: c_int = 4;
pub const SQLITE_NULL: c_int = 5;

pub const SQLITE_OPEN_READWRITE: c_int = 0x0000_0002;
pub const SQLITE_OPEN_CREATE: c_int = 0x0000_0004;
pub const SQLITE_OPEN_FULLMUTEX: c_int = 0x0001_0000;

pub const SQLITE_TRANSIENT: isize = -1;

#[link(name = "winsqlite3")]
extern "C" {
    pub fn sqlite3_open_v2(
        filename: *const c_char,
        db: *mut *mut c_void,
        flags: c_int,
        vfs: *const c_char,
    ) -> c_int;
    pub fn sqlite3_close_v2(db: *mut c_void) -> c_int;
    pub fn sqlite3_errmsg(db: *mut c_void) -> *const c_char;
    #[allow(dead_code)]
    pub fn sqlite3_extended_errcode(db: *mut c_void) -> c_int;
    pub fn sqlite3_libversion() -> *const c_char;

    pub fn sqlite3_exec(
        db: *mut c_void,
        sql: *const c_char,
        callback: *const c_void,
        arg: *mut c_void,
        errmsg: *mut *mut c_char,
    ) -> c_int;

    pub fn sqlite3_prepare_v2(
        db: *mut c_void,
        sql: *const c_char,
        n_byte: c_int,
        stmt: *mut *mut c_void,
        tail: *mut *const c_char,
    ) -> c_int;
    pub fn sqlite3_finalize(stmt: *mut c_void) -> c_int;
    pub fn sqlite3_step(stmt: *mut c_void) -> c_int;
    pub fn sqlite3_reset(stmt: *mut c_void) -> c_int;
    pub fn sqlite3_clear_bindings(stmt: *mut c_void) -> c_int;
    pub fn sqlite3_changes(db: *mut c_void) -> c_int;
    pub fn sqlite3_last_insert_rowid(db: *mut c_void) -> i64;
    pub fn sqlite3_stmt_readonly(stmt: *mut c_void) -> c_int;
    pub fn sqlite3_column_count(stmt: *mut c_void) -> c_int;
    pub fn sqlite3_column_type(stmt: *mut c_void, index: c_int) -> c_int;
    pub fn sqlite3_column_int64(stmt: *mut c_void, index: c_int) -> i64;
    pub fn sqlite3_column_double(stmt: *mut c_void, index: c_int) -> f64;
    pub fn sqlite3_column_text(stmt: *mut c_void, index: c_int) -> *const u8;
    pub fn sqlite3_column_bytes(stmt: *mut c_void, index: c_int) -> c_int;
    pub fn sqlite3_column_blob(stmt: *mut c_void, index: c_int) -> *const c_void;
    #[allow(dead_code)]
    pub fn sqlite3_column_name(stmt: *mut c_void, index: c_int) -> *const c_char;

    pub fn sqlite3_bind_null(stmt: *mut c_void, index: c_int) -> c_int;
    pub fn sqlite3_bind_int64(stmt: *mut c_void, index: c_int, value: i64) -> c_int;
    pub fn sqlite3_bind_double(stmt: *mut c_void, index: c_int, value: f64) -> c_int;
    pub fn sqlite3_bind_text(
        stmt: *mut c_void,
        index: c_int,
        value: *const c_char,
        n_byte: c_int,
        destructor: isize,
    ) -> c_int;
    pub fn sqlite3_bind_blob(
        stmt: *mut c_void,
        index: c_int,
        value: *const c_void,
        n_byte: c_int,
        destructor: isize,
    ) -> c_int;
}

pub fn version() -> String {
    unsafe {
        let ptr = sqlite3_libversion();
        if ptr.is_null() {
            return "unknown".to_string();
        }
        std::ffi::CStr::from_ptr(ptr).to_string_lossy().to_string()
    }
}
