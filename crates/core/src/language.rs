use serde::{Deserialize, Serialize};

/// A language CodeCursor can classify a file as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    JavaScript,
    Jsx,
    TypeScript,
    Tsx,
    Python,
    Rust,
    Json,
    Css,
    Scss,
    Html,
    Markdown,
    Shell,
    Toml,
    Yaml,
    Sql,
    Other,
}

/// Coarse grouping used for statistics and UI filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LanguageFamily {
    JavaScriptLike,
    Python,
    Rust,
    Markup,
    Data,
    Styles,
    Other,
}

impl Language {
    /// Detect a language from a file path (not just the extension).
    pub fn from_path(path: &str) -> Language {
        let file_name = path.rsplit(['/', '\\']).next().unwrap_or(path);
        let lower = file_name.to_ascii_lowercase();

        match lower.as_str() {
            "dockerfile" => return Language::Shell,
            "makefile" => return Language::Shell,
            "cmakelists.txt" => return Language::Other,
            _ => {}
        }

        let ext = match lower.rsplit_once('.') {
            Some((_, ext)) => ext,
            None => return Language::Other,
        };

        match ext {
            "js" | "mjs" | "cjs" => Language::JavaScript,
            "jsx" => Language::Jsx,
            "ts" | "mts" | "cts" => Language::TypeScript,
            "tsx" => Language::Tsx,
            "py" | "pyi" | "pyw" => Language::Python,
            "rs" => Language::Rust,
            "json" | "jsonc" | "json5" => Language::Json,
            "css" => Language::Css,
            "scss" | "sass" | "less" => Language::Scss,
            "html" | "htm" | "xhtml" => Language::Html,
            "md" | "mdx" | "markdown" => Language::Markdown,
            "sh" | "bash" | "zsh" | "fish" | "ps1" | "bat" | "cmd" => Language::Shell,
            "toml" => Language::Toml,
            "yml" | "yaml" => Language::Yaml,
            "sql" => Language::Sql,
            _ => Language::Other,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Language::JavaScript => "javascript",
            Language::Jsx => "jsx",
            Language::TypeScript => "typescript",
            Language::Tsx => "tsx",
            Language::Python => "python",
            Language::Rust => "rust",
            Language::Json => "json",
            Language::Css => "css",
            Language::Scss => "scss",
            Language::Html => "html",
            Language::Markdown => "markdown",
            Language::Shell => "shell",
            Language::Toml => "toml",
            Language::Yaml => "yaml",
            Language::Sql => "sql",
            Language::Other => "other",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Language::JavaScript => "JavaScript",
            Language::Jsx => "JSX",
            Language::TypeScript => "TypeScript",
            Language::Tsx => "TSX",
            Language::Python => "Python",
            Language::Rust => "Rust",
            Language::Json => "JSON",
            Language::Css => "CSS",
            Language::Scss => "SCSS",
            Language::Html => "HTML",
            Language::Markdown => "Markdown",
            Language::Shell => "Shell",
            Language::Toml => "TOML",
            Language::Yaml => "YAML",
            Language::Sql => "SQL",
            Language::Other => "Other",
        }
    }

    pub fn family(self) -> LanguageFamily {
        match self {
            Language::JavaScript | Language::Jsx | Language::TypeScript | Language::Tsx => {
                LanguageFamily::JavaScriptLike
            }
            Language::Python => LanguageFamily::Python,
            Language::Rust => LanguageFamily::Rust,
            Language::Json | Language::Toml | Language::Yaml | Language::Sql => {
                LanguageFamily::Data
            }
            Language::Css | Language::Scss => LanguageFamily::Styles,
            Language::Html | Language::Markdown => LanguageFamily::Markup,
            Language::Shell | Language::Other => LanguageFamily::Other,
        }
    }

    /// Whether CodeCursor runs structural analysis on this language today.
    ///
    /// This is intentionally explicit: unsupported languages are still listed,
    /// counted and searchable, but no symbols are invented for them.
    pub fn is_analyzed(self) -> bool {
        matches!(
            self,
            Language::JavaScript
                | Language::Jsx
                | Language::TypeScript
                | Language::Tsx
                | Language::Python
                | Language::Rust
        )
    }

    /// Languages for which import/reference resolution is implemented.
    pub fn has_import_resolution(self) -> bool {
        matches!(
            self,
            Language::JavaScript
                | Language::Jsx
                | Language::TypeScript
                | Language::Tsx
                | Language::Python
                | Language::Rust
        )
    }
}
