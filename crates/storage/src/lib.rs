//! SQLite persistence for CodeCursor.
//!
//! All statements use bound parameters. The storage layer owns the schema, the
//! migrations and every query the application issues; no other crate talks to
//! SQLite directly.

pub mod read;
pub mod runtime;
pub mod runtime_schema;
pub mod schema;
pub mod search;
pub mod settings;
pub mod types;
pub mod write;

use std::path::Path;

use codecursor_sqlite::connection::{set_user_version, user_version};
use codecursor_sqlite::{Connection, Value};

pub use types::*;

/// Result type for storage operations.
pub type Result<T, E = StorageError> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error(transparent)]
    Sqlite(#[from] codecursor_sqlite::SqliteError),

    #[error("serialization failed: {0}")]
    Json(#[from] serde_json::Error),

    #[error("storage invariant violated: {0}")]
    Invalid(String),
}

/// Current UTC timestamp in RFC 3339 form.
pub fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// The CodeCursor database.
pub struct Database {
    connection: Connection,
}

impl Database {
    /// Open (and migrate) a database file.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let connection = Connection::open(path.as_ref())?;
        let database = Self { connection };
        database.configure()?;
        database.migrate()?;
        Ok(database)
    }

    /// Open an in-memory database, used by tests and by ephemeral previews.
    pub fn open_in_memory() -> Result<Self> {
        let connection = Connection::open_in_memory()?;
        let database = Self { connection };
        database.configure()?;
        database.migrate()?;
        Ok(database)
    }

    fn configure(&self) -> Result<()> {
        self.connection
            .execute_batch("PRAGMA foreign_keys = ON; PRAGMA synchronous = NORMAL;")?;
        Ok(())
    }

    /// Apply pending migrations and return the resulting schema version.
    pub fn migrate(&self) -> Result<i64> {
        let mut version = user_version(&self.connection)?;
        for (target, sql) in schema::MIGRATIONS {
            if *target <= version {
                continue;
            }
            let transaction = self.connection.transaction()?;
            transaction.connection().execute_batch(sql)?;
            set_user_version(transaction.connection(), *target)?;
            transaction.commit()?;
            version = *target;
        }
        Ok(version)
    }

    pub fn schema_version(&self) -> Result<i64> {
        Ok(user_version(&self.connection)?)
    }

    pub fn connection(&self) -> &Connection {
        &self.connection
    }

    /// Register a repository or refresh its display name.
    pub fn upsert_repository(&self, root: &str, name: &str) -> Result<RepositoryRecord> {
        let timestamp = now();
        self.connection.execute(
            "INSERT INTO repositories (root, name, created_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(root) DO UPDATE SET name = excluded.name",
            &[
                Value::Text(root.to_string()),
                Value::Text(name.to_string()),
                Value::Text(timestamp),
            ],
        )?;
        self.repository_by_root(root)?
            .ok_or_else(|| StorageError::Invalid("repository vanished after upsert".to_string()))
    }

    pub fn repository_by_root(&self, root: &str) -> Result<Option<RepositoryRecord>> {
        Ok(self.connection.query_optional(
            "SELECT id, root, name, created_at, last_indexed_at, last_index_status
             FROM repositories WHERE root = ?1",
            &[Value::Text(root.to_string())],
            map_repository,
        )?)
    }

    pub fn repository(&self, id: i64) -> Result<Option<RepositoryRecord>> {
        Ok(self.connection.query_optional(
            "SELECT id, root, name, created_at, last_indexed_at, last_index_status
             FROM repositories WHERE id = ?1",
            &[Value::Integer(id)],
            map_repository,
        )?)
    }

    pub fn list_repositories(&self) -> Result<Vec<RepositoryRecord>> {
        Ok(self.connection.query_all(
            "SELECT id, root, name, created_at, last_indexed_at, last_index_status
             FROM repositories ORDER BY name COLLATE NOCASE",
            &[],
            map_repository,
        )?)
    }

    pub fn mark_repository_indexed(&self, id: i64, status: &str) -> Result<()> {
        self.connection.execute(
            "UPDATE repositories SET last_indexed_at = ?1, last_index_status = ?2 WHERE id = ?3",
            &[
                Value::Text(now()),
                Value::Text(status.to_string()),
                Value::Integer(id),
            ],
        )?;
        Ok(())
    }

    pub fn remove_repository(&self, id: i64) -> Result<()> {
        self.connection.execute(
            "DELETE FROM repositories WHERE id = ?1",
            &[Value::Integer(id)],
        )?;
        Ok(())
    }

    /// Read a persisted setting.
    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        let value = self.connection.query_optional(
            "SELECT value FROM app_settings WHERE key = ?1",
            &[Value::Text(key.to_string())],
            |row| row.text(0),
        )?;
        Ok(value)
    }

    /// Persist a setting, replacing any previous value.
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.connection.execute(
            "INSERT INTO app_settings (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            &[
                Value::Text(key.to_string()),
                Value::Text(value.to_string()),
                Value::Text(now()),
            ],
        )?;
        Ok(())
    }
}

fn map_repository(row: &codecursor_sqlite::Row) -> codecursor_sqlite::Result<RepositoryRecord> {
    Ok(RepositoryRecord {
        id: row.int(0)?,
        root: row.text(1)?,
        name: row.text(2)?,
        created_at: row.text(3)?,
        last_indexed_at: row.opt_text(4)?,
        last_index_status: row.opt_text(5)?,
    })
}
