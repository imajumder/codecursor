//! Structural parsing for the languages CodeCursor analyzes.
//!
//! CodeCursor uses a hand written structural analyzer rather than a full
//! compiler grammar. Every declaration, import, export and call it reports is
//! derived from real tokens in the file; nothing is inferred from file names.
//!
//! Design notes
//! ------------
//! * Analysis is deliberately honest: when syntax is not understood the file is
//!   marked partial and a diagnostic is recorded instead of guessing symbols.
//! * Each language adapter is independent and documents its own coverage in
//!   docs/language-support.
//! * Symbol names, line ranges, exports and imports are the contract consumed by
//!   the resolver, graph and search engines.

pub mod js;
pub mod python;
pub mod rust;
pub mod token;

use codecursor_core::{Language, ParseStatus, SymbolKind};
use serde::{Deserialize, Serialize};

pub use token::{Token, TokenKind};

/// Where an import statement came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportKind {
    /// ES module static import.
    Static,
    /// Dynamic import expression.
    Dynamic,
    /// CommonJS require call.
    Require,
    /// Re-export from another module.
    ExportFrom,
    /// Python from-import or plain import.
    PythonImport,
    /// Rust use declaration or external crate reference.
    RustUse,
}

impl ImportKind {
    /// Stable machine readable label used in stored relationships.
    pub fn as_str(&self) -> &'static str {
        match self {
            ImportKind::Static => "static",
            ImportKind::Dynamic => "dynamic",
            ImportKind::Require => "require",
            ImportKind::ExportFrom => "export_from",
            ImportKind::PythonImport => "python_import",
            ImportKind::RustUse => "rust_use",
        }
    }
}

/// One binding introduced by an import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedName {
    /// Name in the source module ("default" for a default import).
    pub imported: String,
    /// Local binding name.
    pub local: String,
}

/// A parsed import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedImport {
    pub specifier: String,
    pub line: u32,
    pub kind: ImportKind,
    pub names: Vec<ImportedName>,
    pub type_only: bool,
}

/// How an export exposes a symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportKind {
    Named,
    Default,
    ReExport,
    Namespace,
    CommonJs,
}

/// One exported binding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedExport {
    pub exported_name: String,
    pub local_name: Option<String>,
    pub line: u32,
    pub kind: ExportKind,
    pub source: Option<String>,
}

/// A symbol located by the analyzer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedSymbol {
    pub name: String,
    pub qualified_name: String,
    pub kind: SymbolKind,
    pub line_start: u32,
    pub line_end: u32,
    pub exported: bool,
    pub default_export: bool,
    pub signature: Option<String>,
    /// Index into the containing ParsedFile symbol list.
    pub parent: Option<usize>,
}

/// A call or constructor invocation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedCall {
    pub callee: String,
    pub receiver: Option<String>,
    pub line: u32,
    pub is_constructor: bool,
    /// Index of the innermost enclosing symbol, when one was found.
    pub enclosing_symbol: Option<usize>,
}

/// Inheritance or implementation relationship found in a declaration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InheritanceRef {
    /// "extends" or "implements".
    pub relation: String,
    pub target: String,
    pub line: u32,
    pub symbol_index: Option<usize>,
}

/// A recoverable problem found while analyzing a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParseDiagnostic {
    pub line: u32,
    pub message: String,
}

/// Complete analysis result for one file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedFile {
    pub language: Language,
    pub status: ParseStatus,
    pub symbols: Vec<ParsedSymbol>,
    pub imports: Vec<ParsedImport>,
    pub exports: Vec<ParsedExport>,
    pub calls: Vec<ParsedCall>,
    pub inheritance: Vec<InheritanceRef>,
    pub diagnostics: Vec<ParseDiagnostic>,
}

impl ParsedFile {
    pub fn empty(language: Language) -> Self {
        Self {
            language,
            status: ParseStatus::Ok,
            symbols: Vec::new(),
            imports: Vec::new(),
            exports: Vec::new(),
            calls: Vec::new(),
            inheritance: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    /// Find the innermost symbol whose line range contains the given line.
    pub fn enclosing_symbol(&self, line: u32) -> Option<usize> {
        let mut best: Option<(usize, u32)> = None;
        for (index, symbol) in self.symbols.iter().enumerate() {
            if symbol.line_start <= line && line <= symbol.line_end {
                let width = symbol.line_end - symbol.line_start;
                match best {
                    Some((_, current_width)) if current_width <= width => {}
                    _ => best = Some((index, width)),
                }
            }
        }
        best.map(|(index, _)| index)
    }
}

/// Analyze a source file.
///
/// Returns Ok(None) when the language has no analyzer, so callers never receive
/// invented symbols for unsupported languages.
pub fn analyze(path: &str, source: &str, language: Language) -> Option<ParsedFile> {
    match language {
        Language::JavaScript | Language::Jsx | Language::TypeScript | Language::Tsx => {
            Some(js::analyze(path, source, language))
        }
        Language::Python => Some(python::analyze(path, source)),
        Language::Rust => Some(rust::analyze(path, source)),
        _ => None,
    }
}
