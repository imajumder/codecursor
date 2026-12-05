//! Structural analyzer for Rust source files.
//!
//! Coverage:
//! * function, struct, enum, trait, union, module, type alias, const and static items
//! * impl blocks with trait implementations and inherent methods
//! * use declarations including grouped and aliased imports
//! * pub visibility driven export marking
//! * call expressions and constructor calls attributed to enclosing symbols
//!
//! Known gaps: macro generated items are not expanded, generic bounds are not
//! resolved, and fields inside structs are not emitted as symbols.

use codecursor_core::{Language, ParseStatus, SymbolKind};

use crate::token::{tokenize, LexMode, Token, TokenKind};
use crate::{
    ExportKind, ImportKind, ImportedName, InheritanceRef, ParseDiagnostic, ParsedCall,
    ParsedExport, ParsedFile, ParsedImport, ParsedSymbol,
};

const RUST_KEYWORDS: &[&str] = &[
    "if", "else", "for", "while", "loop", "match", "fn", "let", "mut", "return", "struct", "enum",
    "impl", "trait", "use", "mod", "pub", "crate", "super", "self", "Self", "where", "as", "in",
    "ref", "move", "unsafe", "async", "await", "dyn", "type", "const", "static", "Some", "None",
    "Ok", "Err", "vec", "println", "panic", "assert", "format", "write", "drop", "clone",
];

/// Analyze a Rust source file.
pub fn analyze(path: &str, source: &str) -> ParsedFile {
    let lexed = tokenize(source, LexMode::Rust);
    let mut analyzer = Analyzer {
        source,
        tokens: &lexed.tokens,
        file: ParsedFile::empty(Language::Rust),
    };
    analyzer.parse_items(0, lexed.tokens.len(), None);
    analyzer.collect_calls();

    for (line, message) in &lexed.diagnostics {
        analyzer.file.diagnostics.push(ParseDiagnostic {
            line: *line,
            message: message.clone(),
        });
    }
    analyzer.file.status = if analyzer.file.diagnostics.is_empty() {
        ParseStatus::Ok
    } else {
        ParseStatus::SyntaxErrors
    };
    let _ = path;
    analyzer.file
}

struct Analyzer<'a> {
    source: &'a str,
    tokens: &'a [Token],
    file: ParsedFile,
}

impl<'a> Analyzer<'a> {
    fn text(&self, index: usize) -> &'a str {
        match self.tokens.get(index) {
            Some(token) => token.text(self.source),
            None => "",
        }
    }

    fn is_punct(&self, index: usize, value: &str) -> bool {
        self.tokens
            .get(index)
            .map(|token| token.kind == TokenKind::Punct && token.text(self.source) == value)
            .unwrap_or(false)
    }

    fn is_ident(&self, index: usize, value: &str) -> bool {
        self.tokens
            .get(index)
            .map(|token| token.kind == TokenKind::Ident && token.text(self.source) == value)
            .unwrap_or(false)
    }

    fn line(&self, index: usize) -> u32 {
        self.tokens.get(index).map(|token| token.line).unwrap_or(0)
    }

    fn find_matching(
        &self,
        open: usize,
        open_text: &str,
        close_text: &str,
        limit: usize,
    ) -> Option<usize> {
        let mut depth = 0i32;
        let mut index = open;
        while index < limit.min(self.tokens.len()) {
            let text = self.text(index);
            if text == open_text {
                depth += 1;
            } else if text == close_text {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            index += 1;
        }
        None
    }

    fn skip_angles(&self, index: usize, limit: usize) -> usize {
        if !self.is_punct(index, "<") {
            return index;
        }
        let mut depth = 0i32;
        let mut cursor = index;
        while cursor < limit {
            if self.is_punct(cursor, "<") {
                depth += 1;
            } else if self.is_punct(cursor, ">") {
                depth -= 1;
                if depth == 0 {
                    return cursor + 1;
                }
            }
            cursor += 1;
        }
        index
    }

    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        name: &str,
        kind: SymbolKind,
        line_start: u32,
        line_end: u32,
        exported: bool,
        signature: Option<String>,
        parent: Option<usize>,
    ) -> usize {
        let qualified = match parent {
            Some(parent_index) => {
                format!(
                    "{}::{}",
                    self.file.symbols[parent_index].qualified_name, name
                )
            }
            None => name.to_string(),
        };
        self.file.symbols.push(ParsedSymbol {
            name: name.to_string(),
            qualified_name: qualified,
            kind,
            line_start,
            line_end,
            exported,
            default_export: false,
            signature,
            parent,
        });
        if exported {
            let exported_name = name.to_string();
            self.file.exports.push(ParsedExport {
                exported_name: exported_name.clone(),
                local_name: Some(exported_name),
                line: line_start,
                kind: ExportKind::Named,
                source: None,
            });
        }
        self.file.symbols.len() - 1
    }

    fn join(&self, from: usize, to_exclusive: usize) -> String {
        let mut out = String::new();
        for index in from..to_exclusive.min(self.tokens.len()) {
            let text = self.text(index);
            if out.is_empty() {
                out.push_str(text);
                continue;
            }
            let needs_space = !matches!(text, ")" | "]" | "}" | "," | ";" | "." | "::" | ":")
                && !out.ends_with(['(', '[', '{', '.', ' '])
                && !out.ends_with("::");
            if needs_space {
                out.push(' ');
            }
            out.push_str(text);
        }
        out.trim().to_string()
    }

    fn parse_items(&mut self, start: usize, end: usize, parent: Option<usize>) {
        let mut index = start;
        let mut exported = false;
        while index < end {
            let text = self.text(index);
            if text == "#" {
                if self.is_punct(index + 1, "[") {
                    if let Some(close) = self.find_matching(index + 1, "[", "]", end) {
                        index = close + 1;
                        continue;
                    }
                }
                index += 1;
                continue;
            }
            if text == "pub" {
                exported = true;
                index += 1;
                if self.is_punct(index, "(") {
                    if let Some(close) = self.find_matching(index, "(", ")", end) {
                        index = close + 1;
                    }
                }
                continue;
            }
            let next = match text {
                "fn" => Some(self.parse_fn(index, exported, parent, end)),
                "struct" | "enum" | "trait" | "union" => {
                    Some(self.parse_named_item(index, exported, parent, end))
                }
                "impl" => Some(self.parse_impl(index, end)),
                "mod" => Some(self.parse_mod(index, exported, parent, end)),
                "use" => Some(self.parse_use(index, end)),
                "type" => Some(self.parse_type_alias(index, exported, parent, end)),
                "const" | "static" => Some(self.parse_const(index, exported, parent, end)),
                "extern" | "unsafe" | "async" | "default" => {
                    index += 1;
                    continue;
                }
                "macro_rules" => {
                    index += 1;
                    if self.is_punct(index, "!") {
                        index += 1;
                    }
                    while index < end && !self.is_punct(index, "{") && !self.is_punct(index, ";") {
                        index += 1;
                    }
                    if self.is_punct(index, "{") {
                        if let Some(close) = self.find_matching(index, "{", "}", end) {
                            index = close + 1;
                        }
                    }
                    continue;
                }
                _ => None,
            };
            exported = false;
            match next {
                Some(next_index) => index = next_index.max(index + 1),
                None => index += 1,
            }
        }
    }

    fn item_kind(&self, parent: Option<usize>) -> SymbolKind {
        match parent {
            Some(parent_index) => match self.file.symbols[parent_index].kind {
                SymbolKind::Impl => SymbolKind::Method,
                SymbolKind::Trait => SymbolKind::Method,
                _ => SymbolKind::Function,
            },
            None => SymbolKind::Function,
        }
    }

    fn parse_fn(
        &mut self,
        index: usize,
        exported: bool,
        parent: Option<usize>,
        end: usize,
    ) -> usize {
        let line_start = self.line(index);
        let name = if self.tokens.get(index + 1).map(|t| t.kind) == Some(TokenKind::Ident) {
            self.text(index + 1).to_string()
        } else {
            return index + 1;
        };
        let cursor = self.skip_angles(index + 2, end);
        if !self.is_punct(cursor, "(") {
            return cursor;
        }
        let params_close = match self.find_matching(cursor, "(", ")", end) {
            Some(close) => close,
            None => return end,
        };
        let signature = format!("fn {}({})", name, self.join(cursor + 1, params_close));

        let mut body = params_close + 1;
        while body < end && !self.is_punct(body, "{") && !self.is_punct(body, ";") {
            if self.is_punct(body, "(") {
                if let Some(close) = self.find_matching(body, "(", ")", end) {
                    body = close;
                }
            }
            body += 1;
        }
        let kind = self.item_kind(parent);
        if self.is_punct(body, "{") {
            let close = self.find_matching(body, "{", "}", end).unwrap_or(body);
            let end_line = self.line(close);
            self.push(
                &name,
                kind,
                line_start,
                end_line,
                exported,
                Some(signature),
                parent,
            );
            return close + 1;
        }
        let end_line = self.line(body.min(end.saturating_sub(1))).max(line_start);
        self.push(
            &name,
            kind,
            line_start,
            end_line,
            exported,
            Some(signature),
            parent,
        );
        body + 1
    }

    fn parse_named_item(
        &mut self,
        index: usize,
        exported: bool,
        parent: Option<usize>,
        end: usize,
    ) -> usize {
        let kind = match self.text(index) {
            "enum" => SymbolKind::Enum,
            "trait" => SymbolKind::Trait,
            _ => SymbolKind::Struct,
        };
        let name = if self.tokens.get(index + 1).map(|t| t.kind) == Some(TokenKind::Ident) {
            self.text(index + 1).to_string()
        } else {
            return index + 1;
        };
        let line_start = self.line(index);
        let mut probe = self.skip_angles(index + 2, end);
        while probe < end && !self.is_punct(probe, "{") && !self.is_punct(probe, ";") {
            if self.is_punct(probe, "(") {
                if let Some(close) = self.find_matching(probe, "(", ")", end) {
                    probe = close;
                }
            }
            probe += 1;
        }
        if self.is_punct(probe, "{") {
            if let Some(close) = self.find_matching(probe, "{", "}", end) {
                let end_line = self.line(close);
                let symbol = self.push(&name, kind, line_start, end_line, exported, None, parent);
                if kind == SymbolKind::Trait {
                    self.parse_items(probe + 1, close, Some(symbol));
                }
                return close + 1;
            }
        }
        let end_line = self.line(probe.min(end.saturating_sub(1))).max(line_start);
        self.push(&name, kind, line_start, end_line, exported, None, parent);
        probe + 1
    }

    fn parse_impl(&mut self, index: usize, end: usize) -> usize {
        let line_start = self.line(index);
        let mut probe = self.skip_angles(index + 1, end);
        let mut before_for: Option<String> = None;
        let mut after_for: Option<String> = None;
        let mut seen_for = false;
        while probe < end && !self.is_punct(probe, "{") && !self.is_punct(probe, ";") {
            if self.is_ident(probe, "for") {
                seen_for = true;
            } else if self.tokens[probe].kind == TokenKind::Ident
                && !matches!(self.text(probe), "where" | "dyn" | "impl" | "const" | "mut")
            {
                let name = self.text(probe).to_string();
                if seen_for {
                    if after_for.is_none() {
                        after_for = Some(name);
                    }
                } else if before_for.is_none() {
                    before_for = Some(name);
                }
            }
            probe += 1;
        }
        let (target, trait_name) = if seen_for {
            (after_for, before_for)
        } else {
            (before_for, None)
        };
        let Some(target) = target else {
            return probe;
        };
        if !self.is_punct(probe, "{") {
            return probe + 1;
        }
        let body_open = probe;
        let body_close = match self.find_matching(body_open, "{", "}", end) {
            Some(close) => close,
            None => {
                self.file.diagnostics.push(ParseDiagnostic {
                    line: line_start,
                    message: "unbalanced impl block".into(),
                });
                return end;
            }
        };
        let signature = match &trait_name {
            Some(trait_name) => format!("impl {} for {}", trait_name, target),
            None => format!("impl {}", target),
        };
        let impl_symbol = self.push(
            &target,
            SymbolKind::Impl,
            line_start,
            self.line(body_close),
            true,
            Some(signature),
            None,
        );
        if let Some(trait_name) = trait_name {
            self.file.inheritance.push(InheritanceRef {
                relation: "implements".into(),
                target: trait_name,
                line: line_start,
                symbol_index: Some(impl_symbol),
            });
        }
        self.parse_items(body_open + 1, body_close, Some(impl_symbol));
        body_close + 1
    }

    fn parse_mod(
        &mut self,
        index: usize,
        exported: bool,
        parent: Option<usize>,
        end: usize,
    ) -> usize {
        let name = if self.tokens.get(index + 1).map(|t| t.kind) == Some(TokenKind::Ident) {
            self.text(index + 1).to_string()
        } else {
            return index + 1;
        };
        let line_start = self.line(index);
        let cursor = index + 2;
        if self.is_punct(cursor, ";") {
            self.file.imports.push(ParsedImport {
                specifier: format!("self::{}", name),
                line: line_start,
                kind: ImportKind::RustUse,
                names: Vec::new(),
                type_only: false,
            });
            return cursor + 1;
        }
        if self.is_punct(cursor, "{") {
            if let Some(close) = self.find_matching(cursor, "{", "}", end) {
                let end_line = self.line(close);
                let module = self.push(
                    &name,
                    SymbolKind::Module,
                    line_start,
                    end_line,
                    exported,
                    None,
                    parent,
                );
                self.parse_items(cursor + 1, close, Some(module));
                return close + 1;
            }
        }
        cursor + 1
    }

    fn parse_use(&mut self, index: usize, end: usize) -> usize {
        let line = self.line(index);
        let mut cursor = index + 1;
        let mut path = String::new();
        let mut names: Vec<ImportedName> = Vec::new();
        let mut last_segment: Option<String> = None;
        while cursor < end && !self.is_punct(cursor, ";") {
            let text = self.text(cursor);
            if text == "{" {
                if let Some(close) = self.find_matching(cursor, "{", "}", end) {
                    let mut inner = cursor + 1;
                    while inner < close {
                        let inner_text = self.text(inner);
                        if inner_text == "as" {
                            if let Some(token) = self.tokens.get(inner + 1) {
                                let alias = token.text(self.source).to_string();
                                if let Some(last) = names.last_mut() {
                                    last.local = alias;
                                }
                            }
                            inner += 2;
                            continue;
                        }
                        if self.tokens[inner].kind == TokenKind::Ident {
                            let name = self.text(inner).to_string();
                            names.push(ImportedName {
                                imported: name.clone(),
                                local: name,
                            });
                        }
                        inner += 1;
                    }
                    cursor = close + 1;
                    continue;
                }
            }
            if text == "as" {
                if let Some(token) = self.tokens.get(cursor + 1) {
                    let alias = token.text(self.source).to_string();
                    if let Some(last) = names.last_mut() {
                        last.local = alias;
                    } else if let Some(segment) = last_segment.clone() {
                        names.push(ImportedName {
                            imported: segment,
                            local: alias,
                        });
                    }
                }
                cursor += 2;
                continue;
            }
            if text == "::" {
                path.push_str("::");
            } else if self.tokens[cursor].kind == TokenKind::Ident {
                path.push_str(text);
                last_segment = Some(text.to_string());
            }
            cursor += 1;
        }
        if path.is_empty() {
            return cursor + 1;
        }
        if names.is_empty() {
            if let Some(segment) = last_segment {
                names.push(ImportedName {
                    imported: segment.clone(),
                    local: segment,
                });
            }
        }
        let specifier = path.trim_end_matches("::").to_string();
        self.file.imports.push(ParsedImport {
            specifier,
            line,
            kind: ImportKind::RustUse,
            names,
            type_only: false,
        });
        cursor + 1
    }

    fn parse_type_alias(
        &mut self,
        index: usize,
        exported: bool,
        parent: Option<usize>,
        end: usize,
    ) -> usize {
        let name = if self.tokens.get(index + 1).map(|t| t.kind) == Some(TokenKind::Ident) {
            self.text(index + 1).to_string()
        } else {
            return index + 1;
        };
        let line_start = self.line(index);
        let mut cursor = index + 2;
        while cursor < end && !self.is_punct(cursor, ";") {
            cursor += 1;
        }
        let signature = format!("type {} = ...", name);
        let end_line = self.line(cursor.min(end.saturating_sub(1))).max(line_start);
        self.push(
            &name,
            SymbolKind::TypeAlias,
            line_start,
            end_line,
            exported,
            Some(signature),
            parent,
        );
        cursor + 1
    }

    fn parse_const(
        &mut self,
        index: usize,
        exported: bool,
        parent: Option<usize>,
        end: usize,
    ) -> usize {
        let name = if self.tokens.get(index + 1).map(|t| t.kind) == Some(TokenKind::Ident) {
            self.text(index + 1).to_string()
        } else {
            return index + 1;
        };
        let line_start = self.line(index);
        let mut cursor = index + 2;
        while cursor < end && !self.is_punct(cursor, ";") {
            cursor += 1;
        }
        let signature = format!("{} {} = ...", self.text(index), name);
        let end_line = self.line(cursor.min(end.saturating_sub(1))).max(line_start);
        self.push(
            &name,
            SymbolKind::Constant,
            line_start,
            end_line,
            exported,
            Some(signature),
            parent,
        );
        cursor + 1
    }

    fn collect_calls(&mut self) {
        let mut found: Vec<ParsedCall> = Vec::new();
        for index in 0..self.tokens.len() {
            if self.tokens[index].kind != TokenKind::Ident {
                continue;
            }
            let name = self.text(index);
            if RUST_KEYWORDS.contains(&name) {
                continue;
            }
            if !self.is_punct(index + 1, "(") {
                continue;
            }
            let prev = if index > 0 { self.text(index - 1) } else { "" };
            if prev == "fn" {
                continue;
            }
            let receiver = if index >= 2
                && (prev == "." || prev == "::")
                && self.tokens[index - 2].kind == TokenKind::Ident
            {
                Some(self.text(index - 2).to_string())
            } else {
                None
            };
            let line = self.tokens[index].line;
            let enclosing = self.file.enclosing_symbol(line);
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
        self.file.calls = found;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r###"use std::collections::HashMap;
use crate::core::{Node, Edge as Renamed};
use self::inner::helper;

pub struct Graph {
    nodes: HashMap<String, Node>,
}

pub enum Status {
    Ok,
    Failed(String),
}

pub trait Render {
    fn render(&self) -> String;
}

impl Render for Graph {
    fn render(&self) -> String {
        format!("nodes: {}", self.nodes.len())
    }
}

impl Graph {
    pub fn new() -> Self {
        Graph { nodes: HashMap::new() }
    }

    fn add(&mut self, node: Node) {
        self.nodes.insert(node.id.clone(), node);
    }
}

pub fn build() -> Graph {
    let mut graph = Graph::new();
    graph.add(Node::default());
    helper();
    graph
}

const LIMIT: usize = 10;
type NodeId = String;

mod inner {
    pub fn helper() {
        println!("helper");
    }
}
"###;

    fn fixture_file() -> ParsedFile {
        analyze("src/graph.rs", FIXTURE)
    }

    #[test]
    fn extracts_items() {
        let file = fixture_file();
        let names: Vec<&str> = file
            .symbols
            .iter()
            .map(|s| s.qualified_name.as_str())
            .collect();
        for expected in [
            "Graph",
            "Status",
            "Render",
            "Render::render",
            "Graph::new",
            "Graph::add",
            "build",
            "LIMIT",
            "NodeId",
            "inner",
            "inner::helper",
        ] {
            assert!(
                names.contains(&expected),
                "missing {} in {:?}",
                expected,
                names
            );
        }
        let graph = file.symbols.iter().find(|s| s.name == "Graph").unwrap();
        assert_eq!(graph.kind, SymbolKind::Struct);
        let status = file.symbols.iter().find(|s| s.name == "Status").unwrap();
        assert_eq!(status.kind, SymbolKind::Enum);
        let limit = file.symbols.iter().find(|s| s.name == "LIMIT").unwrap();
        assert_eq!(limit.kind, SymbolKind::Constant);
        assert!(!limit.exported);
    }

    #[test]
    fn extracts_use_declarations() {
        let file = fixture_file();
        let std_import = file
            .imports
            .iter()
            .find(|i| i.specifier == "std::collections::HashMap")
            .unwrap();
        assert_eq!(std_import.kind, ImportKind::RustUse);
        assert_eq!(std_import.names[0].imported, "HashMap");

        let grouped = file
            .imports
            .iter()
            .find(|i| i.specifier == "crate::core")
            .unwrap();
        assert!(grouped.names.iter().any(|n| n.imported == "Node"));
        assert!(grouped
            .names
            .iter()
            .any(|n| n.imported == "Edge" && n.local == "Renamed"));
    }

    #[test]
    fn records_trait_implementation() {
        let file = fixture_file();
        let relation = file
            .inheritance
            .iter()
            .find(|i| i.relation == "implements")
            .expect("implements relation");
        assert_eq!(relation.target, "Render");
    }

    #[test]
    fn marks_pub_items_as_exported() {
        let file = fixture_file();
        let exported: Vec<&str> = file
            .exports
            .iter()
            .map(|e| e.exported_name.as_str())
            .collect();
        assert!(exported.contains(&"Graph"));
        assert!(exported.contains(&"build"));
        assert!(exported.contains(&"Status"));
        assert!(!exported.contains(&"LIMIT"));
        assert!(exported.contains(&"helper"));
    }

    #[test]
    fn attributes_calls_to_methods() {
        let file = fixture_file();
        let build = file.symbols.iter().find(|s| s.name == "build").unwrap();
        let call = file
            .calls
            .iter()
            .find(|c| c.callee == "new" && c.receiver.as_deref() == Some("Graph"))
            .expect("Graph::new call");
        assert_eq!(
            file.symbols[call.enclosing_symbol.expect("enclosing")].qualified_name,
            build.qualified_name
        );
        assert!(file.calls.iter().any(|c| c.callee == "insert"));
        assert!(file.calls.iter().any(|c| c.callee == "helper"));
    }

    #[test]
    fn method_line_ranges_cover_bodies() {
        let file = fixture_file();
        let add = file
            .symbols
            .iter()
            .find(|s| s.qualified_name == "Graph::add")
            .unwrap();
        assert_eq!(add.kind, SymbolKind::Method);
        assert_eq!(add.line_end - add.line_start, 2);
    }
}
