use std::path::PathBuf;

/// Errors surfaced by CodeCursor subsystems.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid input: {0}")]
    InvalidInput(String),

    #[error("repository path does not exist: {0}")]
    PathNotFound(PathBuf),

    #[error("repository path is not a directory: {0}")]
    NotADirectory(PathBuf),

    #[error("path escapes the repository root: {0}")]
    PathTraversal(String),

    #[error("unsupported language for analysis: {0}")]
    UnsupportedLanguage(String),

    #[error("parsing failed for {path}: {message}")]
    Parse { path: String, message: String },

    #[error("indexing was cancelled")]
    Cancelled,

    #[error("storage error: {0}")]
    Storage(String),

    #[error("io error for {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("operation timed out: {0}")]
    Timeout(String),

    #[error("{0}")]
    Other(String),
}

impl Error {
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Error::Io {
            path: path.into(),
            source,
        }
    }

    pub fn parse(path: impl Into<String>, message: impl Into<String>) -> Self {
        Error::Parse {
            path: path.into(),
            message: message.into(),
        }
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
