//! Repository scanning.
//!
//! The scanner walks a repository once, applying the same exclusions a
//! developer would expect: .gitignore rules, configured directory exclusions,
//! generated output and binary files. It never executes anything from the
//! repository and never follows symbolic links unless explicitly configured.

pub mod gitignore;
pub mod secrets;
pub mod walk;

pub use secrets::{scan_secrets, SecretMatch};

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use codecursor_core::{Error, Language, Result};
use serde::{Deserialize, Serialize};

pub use walk::{scan_repository, ScanProgress, ScanStats, ScanWarning, ScannedFile};

/// Cooperative cancellation shared with the UI.
#[derive(Debug, Clone, Default)]
pub struct CancellationToken {
    flag: Arc<AtomicBool>,
}

impl CancellationToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    pub fn reset(&self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

/// Result of a complete scan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanOutcome {
    pub root: PathBuf,
    pub is_git_repository: bool,
    pub files: Vec<ScannedFile>,
    pub directories: Vec<String>,
    pub stats: ScanStats,
    pub warnings: Vec<ScanWarning>,
}

impl ScanOutcome {
    pub fn files_by_language(&self) -> Vec<(Language, usize, u64)> {
        let mut by_language: std::collections::BTreeMap<String, (Language, usize, u64)> =
            std::collections::BTreeMap::new();
        for file in &self.files {
            let entry = by_language
                .entry(file.language.as_str().to_string())
                .or_insert((file.language, 0, 0));
            entry.1 += 1;
            entry.2 += file.size_bytes;
        }
        let mut out: Vec<(Language, usize, u64)> = by_language.into_values().collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.as_str().cmp(b.0.as_str())));
        out
    }
}

/// Validate that a path can be opened as a repository.
pub fn validate_repository(path: &Path) -> Result<PathBuf> {
    if !path.exists() {
        return Err(Error::PathNotFound(path.to_path_buf()));
    }
    if !path.is_dir() {
        return Err(Error::NotADirectory(path.to_path_buf()));
    }
    let canonical = path.canonicalize().map_err(|err| Error::io(path, err))?;
    Ok(strip_verbatim(canonical))
}

/// Windows returns verbatim paths (\\?\C:\...) from canonicalize; strip the
/// marker so stored repository roots read like normal paths.
fn strip_verbatim(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{}", rest));
    }
    match text.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => path,
    }
}

/// True when the directory contains a .git marker.
pub fn detect_git_repository(root: &Path) -> bool {
    root.join(".git").exists()
}
