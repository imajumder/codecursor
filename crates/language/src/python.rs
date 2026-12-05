//! Structural analyzer for Python.
//!
//! Coverage:
//! * class and function definitions with decorators ignored
//! * methods linked to their class through indentation scopes
//! * import and from-import statements including aliases and wildcards
//! * module level assignments as variables or constants
//! * call expressions attributed to the enclosing definition
//!
//! Known gaps: dynamic definitions created with exec/metaclasses, comprehensions
//! and conditional definitions inside if blocks are treated as nested scopes of
//! the enclosing definition rather than separate symbols.

use codecursor_core::{Language, ParseStatus, SymbolKind};

use crate::token::{tokenize, LexMode, TokenKind};
use crate::{
    ExportKind, ImportKind, ImportedName, InheritanceRef, ParsedCall, ParsedExport, ParsedFile,
    ParsedImport, ParsedSymbol,
};

const PYTHON_KEYWORDS: &[&str] = &[
    "if",
    "elif",
    "else",
    "for",
    "while",
    "def",
    "class",
    "return",
    "import",
    "from",
    "with",
    "as",
    "try",
    "except",
    "finally",
    "raise",
    "yield",
    "lambda",
    "assert",
    "del",
    "global",
    "nonlocal",
    "pass",
    "break",
    "continue",
    "and",
    "or",
    "not",
    "in",
    "is",
    "print",
    "super",
    "range",
    "len",
    "str",
    "int",
    "float",
    "list",
    "dict",
    "set",
    "tuple",
    "type",
    "isinstance",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScopeKind {
    Class,
    Function,
}

struct Scope {
    indent: usize,
    symbol: usize,
    kind: ScopeKind,
}

/// Analyze a Python source file.
pub fn analyze(path: &str, source: &str) -> ParsedFile {
    let mut file = ParsedFile::empty(Language::Python);
    let mut scopes: Vec<Scope> = Vec::new();
    let mut last_body_line: u32 = 1;

    for (offset, raw) in source.lines().enumerate() {
        let line_no = (offset as u32) + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = raw.len() - raw.trim_start().len();

        while let Some(scope) = scopes.last() {
            if scope.indent >= indent {
                let finished = scopes.pop().expect("scope");
                file.symbols[finished.symbol].line_end =
                    last_body_line.max(file.symbols[finished.symbol].line_start);
            } else {
                break;
            }
        }
        last_body_line = line_no;

        if trimmed.starts_with('@') || trimmed.starts_with("async @") {
            continue;
        }

        let parent = enclosing_definition(&scopes);
        let in_class_body = scopes
            .last()
            .map(|s| s.kind == ScopeKind::Class)
            .unwrap_or(false);

        if let Some(rest) = strip_definition(trimmed) {
            let (name, params) = split_name_and_params(rest);
            if name.is_empty() {
                continue;
            }
            let kind = if in_class_body && !parent_is_function(&scopes) {
                SymbolKind::Method
            } else {
                SymbolKind::Function
            };
            let signature = format!("def {}({})", name, params);
            let index = push(
                &mut file,
                &name,
                kind,
                line_no,
                line_no,
                false,
                false,
                Some(signature),
                parent,
            );
            scopes.push(Scope {
                indent,
                symbol: index,
                kind: ScopeKind::Function,
            });
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("class ") {
            let (name, bases) = split_name_and_params(rest.trim_end_matches(':'));
            if name.is_empty() {
                continue;
            }
            let index = push(
                &mut file,
                &name,
                SymbolKind::Class,
                line_no,
                line_no,
                false,
                false,
                None,
                parent,
            );
            for base in bases.split(',') {
                let base = base.trim();
                if !base.is_empty() {
                    file.inheritance.push(InheritanceRef {
                        relation: "extends".into(),
                        target: base.to_string(),
                        line: line_no,
                        symbol_index: Some(index),
                    });
                }
            }
            scopes.push(Scope {
                indent,
                symbol: index,
                kind: ScopeKind::Class,
            });
            continue;
        }

        if trimmed.starts_with("import ") || trimmed.starts_with("from ") {
            if let Some(import) = parse_import(trimmed, line_no) {
                file.imports.push(import);
            }
            continue;
        }

        // Only module level assignments and class attributes become symbols;
        // local variables inside functions are not part of the module API.
        if scopes.is_empty() || in_class_body {
            if let Some((name, value)) = trimmed.split_once('=') {
                let name = name.trim();
                if is_identifier(name) && !name.is_empty() {
                    let is_constant = name.chars().all(|c| c.is_ascii_uppercase() || c == '_');
                    let value_trimmed = value.trim();
                    let kind = if is_constant {
                        SymbolKind::Constant
                    } else if value_trimmed.starts_with("lambda") {
                        SymbolKind::Function
                    } else {
                        SymbolKind::Variable
                    };
                    let signature = format!("{} = ...", name);
                    push(
                        &mut file,
                        name,
                        kind,
                        line_no,
                        line_no,
                        false,
                        false,
                        Some(signature),
                        parent,
                    );
                }
            }
        }
    }

    while let Some(scope) = scopes.pop() {
        file.symbols[scope.symbol].line_end =
            last_body_line.max(file.symbols[scope.symbol].line_start);
    }

    mark_public_symbols(&mut file);
    collect_calls(&mut file, source);

    file.status = ParseStatus::Ok;
    let _ = path;
    file
}

fn enclosing_definition(scopes: &[Scope]) -> Option<usize> {
    scopes.first().map(|scope| scope.symbol)
}

fn parent_is_function(scopes: &[Scope]) -> bool {
    scopes.iter().any(|scope| scope.kind == ScopeKind::Function)
}

fn strip_definition(trimmed: &str) -> Option<&str> {
    if let Some(rest) = trimmed.strip_prefix("def ") {
        return Some(rest);
    }
    if let Some(rest) = trimmed.strip_prefix("async def ") {
        return Some(rest);
    }
    None
}

fn split_name_and_params(rest: &str) -> (String, String) {
    let rest = rest.trim();
    match rest.find('(') {
        Some(open) => {
            let name = rest[..open].trim().to_string();
            let mut depth = 0i32;
            let mut params = String::new();
            for ch in rest[open..].chars() {
                if ch == '(' {
                    depth += 1;
                    if depth == 1 {
                        continue;
                    }
                }
                if ch == ')' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                if depth >= 1 {
                    params.push(ch);
                }
            }
            (name, params)
        }
        None => (rest.trim_end_matches(':').trim().to_string(), String::new()),
    }
}

fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if first.is_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_alphanumeric() || c == '_')
}

#[allow(clippy::too_many_arguments)]
fn push(
    file: &mut ParsedFile,
    name: &str,
    kind: SymbolKind,
    line_start: u32,
    line_end: u32,
    exported: bool,
    default_export: bool,
    signature: Option<String>,
    parent: Option<usize>,
) -> usize {
    let qualified = match parent {
        Some(parent_index) => format!("{}.{}", file.symbols[parent_index].qualified_name, name),
        None => name.to_string(),
    };
    file.symbols.push(ParsedSymbol {
        name: name.to_string(),
        qualified_name: qualified,
        kind,
        line_start,
        line_end,
        exported,
        default_export,
        signature,
        parent,
    });
    file.symbols.len() - 1
}

fn parse_import(trimmed: &str, line: u32) -> Option<ParsedImport> {
    let text = trimmed.trim_end_matches(';').trim();
    if let Some(rest) = text.strip_prefix("from ") {
        let (module, names_part) = match rest.split_once(" import ") {
            Some((module, names)) => (module.trim(), names.trim()),
            None => return None,
        };
        let mut names: Vec<ImportedName> = Vec::new();
        if names_part.trim() == "*" {
            names.push(ImportedName {
                imported: "*".into(),
                local: "*".into(),
            });
        } else {
            for part in names_part.trim_matches(['(', ')']).split(',') {
                let part = part.trim();
                if part.is_empty() {
                    continue;
                }
                let (imported, local) = match part.split_once(" as ") {
                    Some((original, alias)) => (original.trim(), alias.trim()),
                    None => (part, part),
                };
                names.push(ImportedName {
                    imported: imported.to_string(),
                    local: local.to_string(),
                });
            }
        }
        return Some(ParsedImport {
            specifier: module.to_string(),
            line,
            kind: ImportKind::PythonImport,
            names,
            type_only: false,
        });
    }
    if let Some(rest) = text.strip_prefix("import ") {
        let first = rest.split(',').next().unwrap_or(rest).trim();
        let (module, local) = match first.split_once(" as ") {
            Some((module, alias)) => (module.trim(), alias.trim()),
            None => (first, first.rsplit('.').next().unwrap_or(first)),
        };
        return Some(ParsedImport {
            specifier: module.to_string(),
            line,
            kind: ImportKind::PythonImport,
            names: vec![ImportedName {
                imported: module.to_string(),
                local: local.to_string(),
            }],
            type_only: false,
        });
    }
    None
}

fn mark_public_symbols(file: &mut ParsedFile) {
    for index in 0..file.symbols.len() {
        if file.symbols[index].parent.is_some() || file.symbols[index].name.starts_with('_') {
            continue;
        }
        if matches!(
            file.symbols[index].kind,
            SymbolKind::Variable | SymbolKind::Constant
        ) && file.symbols[index]
            .name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c == '_')
        {
            // Constants are public API by convention and stay visible below.
        }
        file.symbols[index].exported = true;
        let name = file.symbols[index].name.clone();
        let line = file.symbols[index].line_start;
        file.exports.push(ParsedExport {
            exported_name: name.clone(),
            local_name: Some(name),
            line,
            kind: ExportKind::Named,
            source: None,
        });
    }
}

fn collect_calls(file: &mut ParsedFile, source: &str) {
    let tokens = tokenize(source, LexMode::Python).tokens;
    let mut found: Vec<ParsedCall> = Vec::new();
    for index in 0..tokens.len() {
        if tokens[index].kind != TokenKind::Ident {
            continue;
        }
        let name = tokens[index].text(source);
        if PYTHON_KEYWORDS.contains(&name) {
            continue;
        }
        let next_is_call = tokens
            .get(index + 1)
            .map(|token| token.kind == TokenKind::Punct && token.text(source) == "(")
            .unwrap_or(false);
        if !next_is_call {
            continue;
        }
        let receiver = if index >= 2
            && tokens[index - 1].kind == TokenKind::Punct
            && tokens[index - 1].text(source) == "."
            && tokens[index - 2].kind == TokenKind::Ident
        {
            Some(tokens[index - 2].text(source).to_string())
        } else {
            None
        };
        let line = tokens[index].line;
        let enclosing = file.enclosing_symbol(line);
        if let Some(last) = found.last() {
            if last.callee == name && last.line == line && last.receiver == receiver {
                continue;
            }
        }
        found.push(ParsedCall {
            callee: name.to_string(),
            receiver,
            line,
            is_constructor: false,
            enclosing_symbol: enclosing,
        });
    }
    file.calls = found;
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r###"import os
import sys as system
from typing import List, Optional as Opt
from .utils import helper as help_me, *

TIMEOUT = 30
config = {"a": 1}


class Repository:
    def __init__(self, root):
        self.root = root
        os.path.join(root, "x")

    def find(self, name):
        return help_me(name)


def build(root="."):
    repo = Repository(root)
    return repo.find("x")


async def fetch(url):
    return None


def _private_helper():
    return 1
"###;

    fn fixture_file() -> ParsedFile {
        analyze("app/repository.py", FIXTURE)
    }

    #[test]
    fn extracts_definitions_and_methods() {
        let file = fixture_file();
        let names: Vec<&str> = file
            .symbols
            .iter()
            .map(|s| s.qualified_name.as_str())
            .collect();
        for expected in [
            "Repository",
            "Repository.__init__",
            "Repository.find",
            "build",
            "fetch",
            "TIMEOUT",
            "config",
            "_private_helper",
        ] {
            assert!(
                names.contains(&expected),
                "missing {} in {:?}",
                expected,
                names
            );
        }
        let init = file
            .symbols
            .iter()
            .find(|s| s.qualified_name == "Repository.__init__")
            .unwrap();
        assert_eq!(init.kind, SymbolKind::Method);
        assert!(init.line_start < init.line_end);
    }

    #[test]
    fn extracts_imports() {
        let file = fixture_file();
        let os_import = file.imports.iter().find(|i| i.specifier == "os").unwrap();
        assert_eq!(os_import.names[0].local, "os");
        let sys_import = file.imports.iter().find(|i| i.specifier == "sys").unwrap();
        assert_eq!(sys_import.names[0].local, "system");
        let typing = file
            .imports
            .iter()
            .find(|i| i.specifier == "typing")
            .unwrap();
        assert!(typing
            .names
            .iter()
            .any(|n| n.imported == "Optional" && n.local == "Opt"));
        let relative = file
            .imports
            .iter()
            .find(|i| i.specifier == ".utils")
            .unwrap();
        assert!(relative.names.iter().any(|n| n.imported == "*"));
        assert!(relative
            .names
            .iter()
            .any(|n| n.imported == "helper" && n.local == "help_me"));
    }

    #[test]
    fn marks_public_symbols_as_exported() {
        let file = fixture_file();
        let exported: Vec<&str> = file
            .exports
            .iter()
            .map(|e| e.exported_name.as_str())
            .collect();
        assert!(exported.contains(&"build"));
        assert!(exported.contains(&"Repository"));
        assert!(!exported.contains(&"_private_helper"));
    }

    #[test]
    fn records_class_constants() {
        let file = fixture_file();
        let timeout = file.symbols.iter().find(|s| s.name == "TIMEOUT").unwrap();
        assert_eq!(timeout.kind, SymbolKind::Constant);
        let config = file.symbols.iter().find(|s| s.name == "config").unwrap();
        assert_eq!(config.kind, SymbolKind::Variable);
    }

    #[test]
    fn attributes_calls_to_functions() {
        let file = fixture_file();
        let call = file
            .calls
            .iter()
            .find(|c| c.callee == "Repository")
            .expect("Repository call");
        let owner = &file.symbols[call.enclosing_symbol.expect("owner")];
        assert_eq!(owner.qualified_name, "build");
        assert!(file.calls.iter().any(|c| c.callee == "help_me"));
    }

    #[test]
    fn line_ranges_follow_indentation() {
        let file = fixture_file();
        let find = file
            .symbols
            .iter()
            .find(|s| s.qualified_name == "Repository.find")
            .unwrap();
        assert_eq!(find.line_end - find.line_start, 1);
    }
}
