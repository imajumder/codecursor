use serde::{Deserialize, Serialize};

/// Scanning configuration. Defaults deliberately exclude generated output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScanSettings {
    /// Directory names skipped at any depth.
    pub excluded_directories: Vec<String>,
    /// Glob-ish patterns matched against repository-relative paths.
    pub excluded_patterns: Vec<String>,
    /// Files larger than this are recorded but not parsed.
    pub max_file_size_bytes: u64,
    /// Hard cap on files visited in a single scan (0 = unlimited).
    pub max_files: usize,
    /// Follow symbolic links while walking.
    pub follow_symlinks: bool,
    /// Include hidden files and directories.
    pub include_hidden: bool,
    /// Honor .gitignore files found in the repository.
    pub respect_gitignore: bool,
}

impl Default for ScanSettings {
    fn default() -> Self {
        Self {
            excluded_directories: vec![
                "node_modules".into(),
                "bower_components".into(),
                "dist".into(),
                "build".into(),
                "out".into(),
                "target".into(),
                "coverage".into(),
                ".next".into(),
                ".nuxt".into(),
                ".turbo".into(),
                ".parcel-cache".into(),
                ".venv".into(),
                "venv".into(),
                "__pycache__".into(),
                ".mypy_cache".into(),
                ".pytest_cache".into(),
                ".gradle".into(),
                ".idea".into(),
                ".vs".into(),
                "vendor".into(),
                "Pods".into(),
            ],
            excluded_patterns: vec![
                "*.min.js".into(),
                "*.min.css".into(),
                "*.map".into(),
                "*.lock".into(),
                "package-lock.json".into(),
                "pnpm-lock.yaml".into(),
                "yarn.lock".into(),
                "*.svg".into(),
                "*.png".into(),
                "*.jpg".into(),
                "*.jpeg".into(),
                "*.gif".into(),
                "*.ico".into(),
                "*.woff".into(),
                "*.woff2".into(),
                "*.ttf".into(),
                "*.eot".into(),
                "*.pdf".into(),
                "*.zip".into(),
                "*.gz".into(),
            ],
            max_file_size_bytes: 2 * 1024 * 1024,
            max_files: 0,
            follow_symlinks: false,
            include_hidden: false,
            respect_gitignore: true,
        }
    }
}

impl ScanSettings {
    pub fn is_directory_excluded(&self, name: &str) -> bool {
        self.excluded_directories
            .iter()
            .any(|d| d.eq_ignore_ascii_case(name))
    }

    pub fn is_path_excluded(&self, relative_path: &str) -> bool {
        let file_name = relative_path.rsplit('/').next().unwrap_or(relative_path);
        self.excluded_patterns
            .iter()
            .any(|pattern| match_pattern(pattern, file_name, relative_path))
    }
}

/// Small glob matcher supporting star and question-mark wildcards, which is all
/// the default exclusion patterns need. Full gitignore semantics live in the
/// scanner crate.
pub fn match_pattern(pattern: &str, file_name: &str, relative_path: &str) -> bool {
    if let Some(suffix) = pattern.strip_prefix("*.") {
        return file_name
            .to_ascii_lowercase()
            .ends_with(&format!(".{}", suffix.to_ascii_lowercase()));
    }
    if let Some(prefix) = pattern.strip_prefix('*') {
        return relative_path.ends_with(prefix);
    }
    pattern == file_name || pattern == relative_path
}
