use std::path::{Component, Path, PathBuf};

use crate::{Error, Result};

/// Normalize a repository-relative path to forward slashes without "." segments.
pub fn normalize_relative(path: &Path) -> String {
    let mut parts: Vec<String> = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => parts.push(part.to_string_lossy().to_string()),
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop();
            }
            _ => {}
        }
    }
    parts.join("/")
}

/// Convert a forward-slash relative path to a native path below the root.
///
/// Rejects absolute paths and any path that escapes the repository root; this is
/// the single choke point used before touching the filesystem with user input.
pub fn resolve_within(root: &Path, relative: &str) -> Result<PathBuf> {
    if relative.trim().is_empty() {
        return Err(Error::InvalidInput("empty relative path".into()));
    }
    let candidate = Path::new(relative);
    for component in candidate.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            _ => {
                return Err(Error::PathTraversal(relative.to_string()));
            }
        }
    }
    let mut out = root.to_path_buf();
    for component in candidate.components() {
        if let Component::Normal(part) = component {
            out.push(part);
        }
    }
    if !out.starts_with(root) {
        return Err(Error::PathTraversal(relative.to_string()));
    }
    Ok(out)
}

/// Join a repository root with a relative path, for display purposes.
pub fn display_path(root: &Path, relative: &str) -> String {
    resolve_within(root, relative)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| relative.to_string())
}

pub fn extension_lower(path: &str) -> Option<String> {
    Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
}
