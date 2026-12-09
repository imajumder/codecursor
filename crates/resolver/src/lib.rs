//! Import resolution.
//!
//! Every resolved relationship carries provenance: the resolution status, the
//! probe that succeeded, and the reason a specifier could not be resolved. The
//! resolver never fabricates an edge when a file cannot be located.

pub mod js;
pub mod path;
pub mod python;
pub mod rust;

use std::collections::{BTreeMap, BTreeSet};

use codecursor_core::{Language, ResolutionStatus};
use codecursor_language::ParsedFile;
use serde::{Deserialize, Serialize};

/// Result of probing the repository index for one specifier.
#[derive(Debug, Clone, Default)]
pub struct Attempt {
    pub status: Option<ResolutionStatus>,
    pub target: Option<String>,
    pub candidates: Vec<String>,
    pub detail: String,
    pub package: Option<String>,
}

impl Attempt {
    pub fn resolved(target: String, detail: impl Into<String>) -> Self {
        Self {
            status: Some(ResolutionStatus::Resolved),
            target: Some(target),
            candidates: Vec::new(),
            detail: detail.into(),
            package: None,
        }
    }

    pub fn ambiguous(candidates: Vec<String>, detail: impl Into<String>) -> Self {
        let target = candidates.first().cloned();
        Self {
            status: Some(ResolutionStatus::Ambiguous),
            target,
            candidates,
            detail: detail.into(),
            package: None,
        }
    }

    pub fn unresolved(detail: impl Into<String>) -> Self {
        Self {
            status: Some(ResolutionStatus::Unresolved),
            target: None,
            candidates: Vec::new(),
            detail: detail.into(),
            package: None,
        }
    }

    pub fn external(package: String, detail: impl Into<String>) -> Self {
        Self {
            status: Some(ResolutionStatus::External),
            target: None,
            candidates: Vec::new(),
            detail: detail.into(),
            package: Some(package),
        }
    }
}

/// Every file path known to the index, plus their parent directories and the
/// workspace crates that Rust imports may name directly.
#[derive(Debug, Clone, Default)]
pub struct ModuleIndex {
    files: BTreeSet<String>,
    directories: BTreeSet<String>,
    /// Underscore crate identifier -> source root (the directory of lib.rs).
    workspace_crates: BTreeMap<String, String>,
}

impl ModuleIndex {
    pub fn build(files: impl IntoIterator<Item = String>) -> Self {
        let mut set: BTreeSet<String> = BTreeSet::new();
        let mut directories: BTreeSet<String> = BTreeSet::new();
        for file in files {
            let mut current = path::parent_dir(&file);
            while !current.is_empty() {
                if !directories.insert(current.clone()) {
                    break;
                }
                current = path::parent_dir(&current);
            }
            set.insert(file);
        }
        Self {
            files: set,
            directories,
            workspace_crates: BTreeMap::new(),
        }
    }

    /// Registers workspace crate identifiers and their source root directory.
    pub fn with_workspace_crates(mut self, crates: BTreeMap<String, String>) -> Self {
        self.workspace_crates = crates;
        self
    }

    /// Source root of a workspace crate, by its underscore identifier.
    pub fn workspace_crate(&self, name: &str) -> Option<&String> {
        self.workspace_crates.get(name)
    }

    pub fn has_file(&self, candidate: &str) -> bool {
        self.files.contains(candidate)
    }

    pub fn has_directory(&self, candidate: &str) -> bool {
        self.directories.contains(candidate)
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    pub fn files(&self) -> impl Iterator<Item = &String> {
        self.files.iter()
    }
}

/// Names declared in one file, used to verify imported bindings.
#[derive(Debug, Clone, Default)]
pub struct FileSymbols {
    pub exported: BTreeSet<String>,
    pub declared: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameLookup {
    Exported,
    Declared,
    Unknown,
}

/// Symbol knowledge for the whole repository.
#[derive(Debug, Clone, Default)]
pub struct SymbolTable {
    by_file: BTreeMap<String, FileSymbols>,
}

impl SymbolTable {
    pub fn from_modules(modules: &[SourceModule<'_>]) -> Self {
        let mut by_file: BTreeMap<String, FileSymbols> = BTreeMap::new();
        for module in modules {
            let entry = by_file.entry(module.path.to_string()).or_default();
            for symbol in &module.parsed.symbols {
                entry.declared.insert(symbol.name.clone());
            }
            for export in &module.parsed.exports {
                entry.exported.insert(export.exported_name.clone());
                if let Some(local) = &export.local_name {
                    entry.exported.insert(local.clone());
                }
            }
            for symbol in &module.parsed.symbols {
                if symbol.exported {
                    entry.exported.insert(symbol.name.clone());
                }
            }
        }
        Self { by_file }
    }

    pub fn lookup(&self, file: &str, name: &str) -> NameLookup {
        match self.by_file.get(file) {
            Some(symbols) => {
                if symbols.exported.contains(name) {
                    NameLookup::Exported
                } else if symbols.declared.contains(name) {
                    NameLookup::Declared
                } else {
                    NameLookup::Unknown
                }
            }
            None => NameLookup::Unknown,
        }
    }

    pub fn known_file(&self, file: &str) -> bool {
        self.by_file.contains_key(file)
    }
}

/// One analyzed module handed to the resolver.
pub struct SourceModule<'a> {
    pub path: &'a str,
    pub language: Language,
    pub parsed: &'a ParsedFile,
}

/// One imported binding and whether the target file provides it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedName {
    pub imported: String,
    pub local: String,
    pub found: bool,
}

/// A resolved (or explicitly unresolved) import relationship.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedImport {
    pub importer: String,
    pub specifier: String,
    pub line: u32,
    pub import_kind: String,
    pub status: ResolutionStatus,
    pub target: Option<String>,
    pub package: Option<String>,
    pub names: Vec<ResolvedName>,
    pub detail: String,
}

impl ResolvedImport {
    pub fn is_edge(&self) -> bool {
        matches!(
            self.status,
            ResolutionStatus::Resolved | ResolutionStatus::PartiallyResolved
        )
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolutionStats {
    pub total: usize,
    pub resolved: usize,
    pub partially_resolved: usize,
    pub unresolved: usize,
    pub external: usize,
    pub ambiguous: usize,
}

/// Resolve every import of every analyzed module.
pub fn resolve_repository(files: &[String], modules: &[SourceModule<'_>]) -> ResolutionReport {
    resolve_repository_with_crates(files, modules, &BTreeMap::new())
}

/// Resolve every import, knowing the workspace crates that Rust code may name.
///
/// `workspace_crates` maps underscore crate identifiers to their source root,
/// so `use codecursor_core::model::X` resolves inside the workspace instead of
/// being classified as an external package.
pub fn resolve_repository_with_crates(
    files: &[String],
    modules: &[SourceModule<'_>],
    workspace_crates: &BTreeMap<String, String>,
) -> ResolutionReport {
    let index =
        ModuleIndex::build(files.iter().cloned()).with_workspace_crates(workspace_crates.clone());
    let symbols = SymbolTable::from_modules(modules);
    let mut imports: Vec<ResolvedImport> = Vec::new();

    for module in modules {
        for import in &module.parsed.imports {
            let attempt = match module.language {
                Language::JavaScript | Language::Jsx | Language::TypeScript | Language::Tsx => {
                    js::resolve(&index, module.path, &import.specifier, module.language)
                }
                Language::Python => python::resolve(&index, module.path, &import.specifier),
                Language::Rust => rust::resolve(&index, module.path, &import.specifier),
                _ => Attempt::unresolved("no resolver for this language"),
            };

            let mut names: Vec<ResolvedName> = Vec::new();
            let mut status = attempt.status.unwrap_or(ResolutionStatus::Unresolved);
            let mut detail = attempt.detail.clone();

            if let Some(target) = &attempt.target {
                if status == ResolutionStatus::Resolved || status == ResolutionStatus::Ambiguous {
                    let mut missing: Vec<String> = Vec::new();
                    for name in &import.names {
                        if name.imported == "*" {
                            continue;
                        }
                        let lookup = symbols.lookup(target, &name.imported);
                        let found = lookup != NameLookup::Unknown;
                        if !found {
                            missing.push(name.imported.clone());
                        }
                        names.push(ResolvedName {
                            imported: name.imported.clone(),
                            local: name.local.clone(),
                            found,
                        });
                    }
                    if !missing.is_empty() {
                        if status == ResolutionStatus::Resolved {
                            status = ResolutionStatus::PartiallyResolved;
                        }
                        detail = format!(
                            "{}; imported name(s) not found in target: {}",
                            detail,
                            missing.join(", ")
                        );
                    }
                }
            }

            imports.push(ResolvedImport {
                importer: module.path.to_string(),
                specifier: import.specifier.clone(),
                line: import.line,
                import_kind: import.kind.as_str().to_string(),
                status,
                target: attempt.target.clone(),
                package: attempt.package.clone(),
                names,
                detail,
            });
        }
    }

    let mut stats = ResolutionStats::default();
    for import in &imports {
        stats.total += 1;
        match import.status {
            ResolutionStatus::Resolved => stats.resolved += 1,
            ResolutionStatus::PartiallyResolved => stats.partially_resolved += 1,
            ResolutionStatus::Unresolved => stats.unresolved += 1,
            ResolutionStatus::External => stats.external += 1,
            ResolutionStatus::Ambiguous => stats.ambiguous += 1,
        }
    }

    ResolutionReport { imports, stats }
}

/// The resolution result for a whole repository.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolutionReport {
    pub imports: Vec<ResolvedImport>,
    pub stats: ResolutionStats,
}
