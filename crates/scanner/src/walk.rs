use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use codecursor_core::{Error, Language, Result, ScanSettings};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::gitignore::RuleSet;
use crate::{CancellationToken, ScanOutcome};

/// A file discovered by the scanner.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScannedFile {
    /// Repository-relative path with forward slashes.
    pub path: String,
    pub size_bytes: u64,
    pub modified_ms: i64,
    pub language: Language,
    pub content_hash: Option<String>,
    pub line_count: u32,
    pub is_binary: bool,
    pub too_large: bool,
    pub is_symlink: bool,
    pub depth: u32,
    /// Credential-like lines found in a text file, without their values.
    pub secret_hits: Vec<crate::secrets::SecretMatch>,
}

/// Progress tick emitted during a scan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanProgress {
    pub files_seen: usize,
    pub directories_seen: usize,
    pub current_path: String,
}

/// Aggregate scan statistics.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScanStats {
    pub files: usize,
    pub directories: usize,
    pub total_bytes: u64,
    pub binary_files: usize,
    pub large_files: usize,
    pub ignored_entries: usize,
    pub duration_ms: u64,
}

/// Non-fatal problems detected during a scan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanWarning {
    pub path: String,
    pub message: String,
}

/// Scan a repository directory.
///
/// The walk is deterministic: directory entries are sorted by name so repeated
/// scans of an unchanged repository produce identical output.
pub fn scan_repository(
    root: &Path,
    settings: &ScanSettings,
    cancel: &CancellationToken,
    mut progress: impl FnMut(&ScanProgress),
) -> Result<ScanOutcome> {
    let canonical = crate::validate_repository(root)?;
    let started = Instant::now();
    let mut state = WalkState {
        files: Vec::new(),
        directories: Vec::new(),
        warnings: Vec::new(),
        stats: ScanStats::default(),
        settings,
        cancel,
        progress: &mut progress,
        visited_dirs: HashSet::new(),
        file_limit_hit: false,
    };

    let mut rules = RuleSet::new();
    state.visited_dirs.insert(canonical.clone());
    state.walk_dir(&canonical, "", &mut rules, 0)?;

    let mut stats = state.stats;
    stats.files = state.files.len();
    stats.directories = state.directories.len();
    stats.duration_ms = started.elapsed().as_millis() as u64;

    Ok(ScanOutcome {
        root: canonical,
        is_git_repository: crate::detect_git_repository(root),
        files: state.files,
        directories: state.directories,
        stats,
        warnings: state.warnings,
    })
}

struct WalkState<'a> {
    files: Vec<ScannedFile>,
    directories: Vec<String>,
    warnings: Vec<ScanWarning>,
    stats: ScanStats,
    settings: &'a ScanSettings,
    cancel: &'a CancellationToken,
    progress: &'a mut dyn FnMut(&ScanProgress),
    visited_dirs: HashSet<PathBuf>,
    file_limit_hit: bool,
}

impl<'a> WalkState<'a> {
    fn walk_dir(
        &mut self,
        dir: &Path,
        relative: &str,
        rules: &mut RuleSet,
        depth: u32,
    ) -> Result<()> {
        if self.cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        if self.file_limit_hit {
            return Ok(());
        }

        let rule_mark = rules.rules_len();
        if self.settings.respect_gitignore {
            let gitignore = dir.join(".gitignore");
            if gitignore.is_file() {
                match fs::read_to_string(&gitignore) {
                    Ok(contents) => rules.add_file(relative, &contents),
                    Err(err) => self.warn(&format!("{relative}/.gitignore"), err.to_string()),
                }
            }
        }

        let read_dir = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(err) => {
                self.warn(
                    if relative.is_empty() { "." } else { relative },
                    format!("cannot read directory: {err}"),
                );
                rules.truncate(rule_mark);
                return Ok(());
            }
        };

        let mut entries: Vec<fs::DirEntry> = Vec::new();
        for entry in read_dir {
            match entry {
                Ok(entry) => entries.push(entry),
                Err(err) => self.warn(relative, format!("directory entry error: {err}")),
            }
        }
        entries.sort_by_key(|entry| entry.file_name());

        let mut subdirectories: Vec<(PathBuf, String)> = Vec::new();

        for entry in entries {
            if self.cancel.is_cancelled() {
                rules.truncate(rule_mark);
                return Err(Error::Cancelled);
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if name == ".git" || name == ".codecursor" {
                continue;
            }
            let is_hidden = name.starts_with('.');
            if is_hidden && !self.settings.include_hidden {
                self.stats.ignored_entries += 1;
                continue;
            }

            let file_type = match entry.file_type() {
                Ok(ft) => ft,
                Err(err) => {
                    self.warn(&name, format!("cannot stat entry: {err}"));
                    continue;
                }
            };
            let child_relative = if relative.is_empty() {
                name.clone()
            } else {
                format!("{relative}/{name}")
            };
            let path = entry.path();

            if file_type.is_dir() {
                if self.settings.is_directory_excluded(&name) {
                    self.stats.ignored_entries += 1;
                    continue;
                }
                if rules.decide(&child_relative, true) == Some(true) {
                    self.stats.ignored_entries += 1;
                    continue;
                }
                self.directories.push(child_relative.clone());
                subdirectories.push((path, child_relative));
                continue;
            }

            if file_type.is_symlink() {
                let metadata = match fs::metadata(&path) {
                    Ok(meta) => meta,
                    Err(err) => {
                        self.warn(&child_relative, format!("broken symlink: {err}"));
                        continue;
                    }
                };
                if metadata.is_dir() {
                    if !self.settings.follow_symlinks {
                        self.stats.ignored_entries += 1;
                        continue;
                    }
                    match path.canonicalize() {
                        Ok(target) => {
                            if !self.visited_dirs.insert(target.clone()) {
                                self.stats.ignored_entries += 1;
                                continue;
                            }
                        }
                        Err(err) => {
                            self.warn(&child_relative, format!("cannot resolve symlink: {err}"));
                            continue;
                        }
                    }
                }
            }

            if self.settings.is_path_excluded(&child_relative) {
                self.stats.ignored_entries += 1;
                continue;
            }
            if rules.decide(&child_relative, false) == Some(true) {
                self.stats.ignored_entries += 1;
                continue;
            }

            if self.settings.max_files > 0 && self.files.len() >= self.settings.max_files {
                self.file_limit_hit = true;
                continue;
            }

            match self.read_file(&path, &child_relative, file_type.is_symlink(), depth) {
                Ok(file) => {
                    self.stats.total_bytes += file.size_bytes;
                    if file.is_binary {
                        self.stats.binary_files += 1;
                    }
                    if file.too_large {
                        self.stats.large_files += 1;
                    }
                    self.files.push(file);
                }
                Err(err) => self.warn(&child_relative, err.to_string()),
            }

            if self.files.len().is_multiple_of(100) {
                (self.progress)(&ScanProgress {
                    files_seen: self.files.len(),
                    directories_seen: self.directories.len(),
                    current_path: child_relative.clone(),
                });
            }
        }

        for (path, child_relative) in subdirectories {
            if self.cancel.is_cancelled() {
                break;
            }
            self.walk_dir(&path, &child_relative, rules, depth + 1)?;
        }

        rules.truncate(rule_mark);
        Ok(())
    }

    fn read_file(
        &mut self,
        path: &Path,
        relative: &str,
        is_symlink: bool,
        depth: u32,
    ) -> Result<ScannedFile> {
        let metadata = fs::metadata(path).map_err(|err| Error::io(path, err))?;
        let size = metadata.len();
        let modified_ms = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_millis() as i64)
            .unwrap_or_else(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0)
            });
        let language = Language::from_path(relative);
        let too_large = size > self.settings.max_file_size_bytes;

        if too_large {
            return Ok(ScannedFile {
                path: relative.to_string(),
                size_bytes: size,
                modified_ms,
                language,
                content_hash: None,
                line_count: 0,
                is_binary: false,
                too_large: true,
                is_symlink,
                depth,
                secret_hits: Vec::new(),
            });
        }

        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(err) => {
                if err.kind() == std::io::ErrorKind::PermissionDenied {
                    self.warn(relative, "permission denied".to_string());
                    return Err(Error::io(path, err));
                }
                return Err(Error::io(path, err));
            }
        };
        let is_binary = looks_binary(&bytes);
        let content_hash = if is_binary {
            None
        } else {
            Some(sha256_hex(&bytes))
        };
        let line_count = if is_binary { 0 } else { count_lines(&bytes) };
        let secret_hits = if is_binary {
            Vec::new()
        } else {
            crate::secrets::scan_secrets(&String::from_utf8_lossy(&bytes))
        };

        Ok(ScannedFile {
            path: relative.to_string(),
            size_bytes: size,
            modified_ms,
            language,
            content_hash,
            line_count,
            is_binary,
            too_large: false,
            is_symlink,
            depth,
            secret_hits,
        })
    }

    fn warn(&mut self, path: &str, message: String) {
        if self.warnings.len() < 200 {
            self.warnings.push(ScanWarning {
                path: path.to_string(),
                message,
            });
        }
    }
}

/// Heuristic binary detection: a NUL byte in the first 8 KiB.
pub fn looks_binary(bytes: &[u8]) -> bool {
    let sample = &bytes[..bytes.len().min(8192)];
    sample.contains(&0)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

pub fn count_lines(bytes: &[u8]) -> u32 {
    if bytes.is_empty() {
        return 0;
    }
    let newlines = bytes.iter().filter(|byte| **byte == b'\n').count() as u32;
    if bytes.ends_with(b"\n") {
        newlines
    } else {
        newlines + 1
    }
}
