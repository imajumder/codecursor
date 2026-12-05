use serde::{Deserialize, Serialize};

/// A location in a source file. Lines are 1-based, columns are 0-based bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceLocation {
    pub line_start: u32,
    pub line_end: u32,
    pub column_start: u32,
    pub column_end: u32,
}

impl SourceLocation {
    pub fn new(line_start: u32, line_end: u32) -> Self {
        Self {
            line_start,
            line_end,
            column_start: 0,
            column_end: 0,
        }
    }
}

/// Kinds of symbols CodeCursor extracts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolKind {
    Function,
    Method,
    Class,
    Interface,
    TypeAlias,
    Enum,
    Struct,
    Trait,
    Impl,
    Variable,
    Constant,
    Property,
    Module,
    Unknown,
}

impl SymbolKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SymbolKind::Function => "function",
            SymbolKind::Method => "method",
            SymbolKind::Class => "class",
            SymbolKind::Interface => "interface",
            SymbolKind::TypeAlias => "type",
            SymbolKind::Enum => "enum",
            SymbolKind::Struct => "struct",
            SymbolKind::Trait => "trait",
            SymbolKind::Impl => "impl",
            SymbolKind::Variable => "variable",
            SymbolKind::Constant => "constant",
            SymbolKind::Property => "property",
            SymbolKind::Module => "module",
            SymbolKind::Unknown => "unknown",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(value: &str) -> SymbolKind {
        match value {
            "function" => SymbolKind::Function,
            "method" => SymbolKind::Method,
            "class" => SymbolKind::Class,
            "interface" => SymbolKind::Interface,
            "type" => SymbolKind::TypeAlias,
            "enum" => SymbolKind::Enum,
            "struct" => SymbolKind::Struct,
            "trait" => SymbolKind::Trait,
            "impl" => SymbolKind::Impl,
            "variable" => SymbolKind::Variable,
            "constant" => SymbolKind::Constant,
            "property" => SymbolKind::Property,
            "module" => SymbolKind::Module,
            _ => SymbolKind::Unknown,
        }
    }

    pub fn is_container(self) -> bool {
        matches!(
            self,
            SymbolKind::Class
                | SymbolKind::Interface
                | SymbolKind::Enum
                | SymbolKind::Struct
                | SymbolKind::Trait
                | SymbolKind::Impl
                | SymbolKind::Module
        )
    }
}

/// Relations recorded between graph nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    Contains,
    Imports,
    Exports,
    Calls,
    References,
    Inherits,
    Implements,
    DependsOn,
}

impl EdgeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EdgeKind::Contains => "contains",
            EdgeKind::Imports => "imports",
            EdgeKind::Exports => "exports",
            EdgeKind::Calls => "calls",
            EdgeKind::References => "references",
            EdgeKind::Inherits => "inherits",
            EdgeKind::Implements => "implements",
            EdgeKind::DependsOn => "depends_on",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(value: &str) -> EdgeKind {
        match value {
            "imports" => EdgeKind::Imports,
            "exports" => EdgeKind::Exports,
            "calls" => EdgeKind::Calls,
            "references" => EdgeKind::References,
            "inherits" => EdgeKind::Inherits,
            "implements" => EdgeKind::Implements,
            "depends_on" => EdgeKind::DependsOn,
            _ => EdgeKind::Contains,
        }
    }
}

/// How confident the resolver is about a relationship.
///
/// Relationships are never silently fabricated, so every edge carries one of
/// these states and a provenance string describing where it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionStatus {
    Resolved,
    PartiallyResolved,
    Unresolved,
    External,
    Ambiguous,
}

impl ResolutionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            ResolutionStatus::Resolved => "resolved",
            ResolutionStatus::PartiallyResolved => "partially_resolved",
            ResolutionStatus::Unresolved => "unresolved",
            ResolutionStatus::External => "external",
            ResolutionStatus::Ambiguous => "ambiguous",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(value: &str) -> ResolutionStatus {
        match value {
            "resolved" => ResolutionStatus::Resolved,
            "partially_resolved" => ResolutionStatus::PartiallyResolved,
            "external" => ResolutionStatus::External,
            "ambiguous" => ResolutionStatus::Ambiguous,
            _ => ResolutionStatus::Unresolved,
        }
    }

    pub fn is_known(self) -> bool {
        matches!(
            self,
            ResolutionStatus::Resolved | ResolutionStatus::PartiallyResolved
        )
    }
}

/// Result of attempting to resolve a module specifier or reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Resolution {
    pub status: ResolutionStatus,
    /// Repository-relative path (forward slashes) when a target file was found.
    pub target_path: Option<String>,
    pub target_symbol: Option<String>,
    pub detail: Option<String>,
}

impl Resolution {
    pub fn resolved(target_path: impl Into<String>) -> Self {
        Self {
            status: ResolutionStatus::Resolved,
            target_path: Some(target_path.into()),
            target_symbol: None,
            detail: None,
        }
    }

    pub fn unresolved(detail: impl Into<String>) -> Self {
        Self {
            status: ResolutionStatus::Unresolved,
            target_path: None,
            target_symbol: None,
            detail: Some(detail.into()),
        }
    }

    pub fn external(name: impl Into<String>) -> Self {
        let name = name.into();
        Self {
            status: ResolutionStatus::External,
            target_path: None,
            target_symbol: None,
            detail: Some(name),
        }
    }
}

/// A persisted symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Symbol {
    pub id: i64,
    pub repository_id: i64,
    pub file_id: i64,
    /// Repository-relative path (forward slashes).
    pub file_path: String,
    pub name: String,
    pub qualified_name: String,
    pub kind: SymbolKind,
    pub location: SourceLocation,
    pub exported: bool,
    pub parent_symbol_id: Option<i64>,
    pub signature: Option<String>,
}

/// Classification of how completely a file was analyzed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParseStatus {
    Ok,
    Partial,
    SyntaxErrors,
    Unsupported,
    TooLarge,
    Skipped,
}

impl ParseStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            ParseStatus::Ok => "ok",
            ParseStatus::Partial => "partial",
            ParseStatus::SyntaxErrors => "syntax_errors",
            ParseStatus::TooLarge => "too_large",
            ParseStatus::Unsupported => "unsupported",
            ParseStatus::Skipped => "skipped",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(value: &str) -> ParseStatus {
        match value {
            "ok" => ParseStatus::Ok,
            "partial" => ParseStatus::Partial,
            "syntax_errors" => ParseStatus::SyntaxErrors,
            "too_large" => ParseStatus::TooLarge,
            "skipped" => ParseStatus::Skipped,
            _ => ParseStatus::Unsupported,
        }
    }
}

/// Reference to a graph node that has not necessarily been persisted yet.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NodeRef {
    Repository,
    Directory {
        path: String,
    },
    File {
        path: String,
    },
    Symbol {
        file_path: String,
        qualified_name: String,
    },
    Package {
        name: String,
    },
    External {
        name: String,
    },
}

impl NodeRef {
    pub fn file(path: impl Into<String>) -> Self {
        NodeRef::File { path: path.into() }
    }

    pub fn symbol(file_path: impl Into<String>, qualified: impl Into<String>) -> Self {
        NodeRef::Symbol {
            file_path: file_path.into(),
            qualified_name: qualified.into(),
        }
    }

    pub fn stable_key(&self) -> String {
        match self {
            NodeRef::Repository => "repo".to_string(),
            NodeRef::Directory { path } => format!("dir:{path}"),
            NodeRef::File { path } => format!("file:{path}"),
            NodeRef::Symbol {
                file_path,
                qualified_name,
            } => {
                format!("sym:{file_path}#{qualified_name}")
            }
            NodeRef::Package { name } => format!("pkg:{name}"),
            NodeRef::External { name } => format!("ext:{name}"),
        }
    }
}
