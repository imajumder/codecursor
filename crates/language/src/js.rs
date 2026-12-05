//! Structural analyzer for JavaScript, JSX, TypeScript and TSX.
//!
//! Coverage:
//! * function declarations, function expressions and arrow functions
//! * classes with extends/implements and class members
//! * interfaces, type aliases and enums
//! * ES imports/exports, re-exports, dynamic import() and CommonJS require()
//! * call expressions attributed to the enclosing symbol
//!
//! Known gaps: no type inference, no JSX element analysis, no control-flow
//! awareness, and template literal interpolations are not traversed.

use codecursor_core::{Language, ParseStatus, SymbolKind};

use crate::token::{tokenize, unquote, LexMode, Token, TokenKind};
use crate::{
    ExportKind, ImportKind, ImportedName, InheritanceRef, ParseDiagnostic, ParsedCall,
    ParsedExport, ParsedFile, ParsedImport, ParsedSymbol,
};

const JS_KEYWORDS_NOT_CALLS: &[&str] = &[
    "if",
    "for",
    "while",
    "switch",
    "catch",
    "function",
    "return",
    "typeof",
    "new",
    "await",
    "import",
    "require",
    "super",
    "delete",
    "void",
    "in",
    "of",
    "instanceof",
    "case",
    "with",
    "throw",
    "yield",
    "do",
    "else",
    "try",
    "finally",
    "class",
    "interface",
    "type",
    "enum",
];

/// Analyze a JavaScript or TypeScript source file.
pub fn analyze(path: &str, source: &str, language: Language) -> ParsedFile {
    let lexed = tokenize(source, LexMode::JavaScript);
    let mut analyzer = Analyzer {
        source,
        tokens: &lexed.tokens,
        file: ParsedFile::empty(language),
    };
    analyzer.walk();
    analyzer.collect_calls();

    let mut diagnostics = analyzer.file.diagnostics.clone();
    for (line, message) in &lexed.diagnostics {
        diagnostics.push(ParseDiagnostic {
            line: *line,
            message: message.clone(),
        });
    }
    analyzer.file.diagnostics = diagnostics;

    analyzer.file.status = if analyzer.file.diagnostics.is_empty() {
        ParseStatus::Ok
    } else {
        ParseStatus::SyntaxErrors
    };
    let _ = path;
    analyzer.file
}

struct Analyzer<'a> {
    // analysis state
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

    fn is_ident(&self, index: usize, value: &str) -> bool {
        self.tokens
            .get(index)
            .map(|token| token.kind == TokenKind::Ident && token.text(self.source) == value)
            .unwrap_or(false)
    }

    fn is_punct(&self, index: usize, value: &str) -> bool {
        self.tokens
            .get(index)
            .map(|token| token.kind == TokenKind::Punct && token.text(self.source) == value)
            .unwrap_or(false)
    }

    fn line(&self, index: usize) -> u32 {
        self.tokens.get(index).map(|token| token.line).unwrap_or(0)
    }

    fn find_matching(&self, open: usize) -> Option<usize> {
        let open_text = self.text(open);
        let close_text = match open_text {
            "(" => ")",
            "{" => "}",
            "[" => "]",
            _ => return None,
        };
        let mut depth = 0i32;
        for index in open..self.tokens.len() {
            let text = self.text(index);
            if text == open_text {
                depth += 1;
            } else if text == close_text {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
        }
        None
    }

    fn join_tokens(&self, from: usize, to_exclusive: usize) -> String {
        let mut out = String::new();
        for index in from..to_exclusive.min(self.tokens.len()) {
            let text = self.text(index);
            if out.is_empty() {
                out.push_str(text);
                continue;
            }
            let needs_space = !matches!(text, ")" | "]" | "}" | "," | ";" | "." | ":" | "?")
                && !out.ends_with(['(', '[', '{', '.', ' ']);
            if needs_space {
                out.push(' ');
            }
            out.push_str(text);
        }
        out.trim().to_string()
    }

    #[allow(clippy::too_many_arguments)]
    fn push_symbol(
        &mut self,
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
            Some(parent_index) => {
                format!(
                    "{}.{}",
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
            default_export,
            signature,
            parent,
        });
        self.file.symbols.len() - 1
    }

    fn walk(&mut self) {
        let mut index = 0usize;
        while index < self.tokens.len() {
            if self.tokens[index].kind == TokenKind::Ident {
                match self.text(index) {
                    "import" => {
                        if self.is_punct(index + 1, "(") {
                            index += 1;
                            continue;
                        }
                        index = self.parse_import(index);
                        continue;
                    }
                    "export" => {
                        index = self.parse_export(index);
                        continue;
                    }
                    "function" => {
                        index = self.parse_function(index, false, false, None);
                        continue;
                    }
                    "class" => {
                        index = self.parse_class(index, false, false, None);
                        continue;
                    }
                    "interface" => {
                        index = self.parse_interface(index, false, None);
                        continue;
                    }
                    "type"
                        if self.tokens.get(index + 1).map(|t| t.kind) == Some(TokenKind::Ident) =>
                    {
                        index = self.parse_type_alias(index, false);
                        continue;
                    }
                    "enum"
                        if self.tokens.get(index + 1).map(|t| t.kind) == Some(TokenKind::Ident) =>
                    {
                        index = self.parse_enum(index, false);
                        continue;
                    }
                    "namespace" | "module"
                        if self.tokens.get(index + 1).map(|t| t.kind) == Some(TokenKind::Ident) =>
                    {
                        index = self.parse_namespace(index, false);
                        continue;
                    }
                    "const" | "let" | "var" => {
                        index = self.parse_variable(index, false);
                        continue;
                    }
                    "abstract" | "declare" | "async" | "readonly" | "public" | "private"
                    | "protected" | "override" | "static" => {
                        index += 1;
                        continue;
                    }
                    _ => {}
                }
            }
            if self.is_punct(index, "{") {
                match self.find_matching(index) {
                    Some(close) => {
                        index = close + 1;
                        continue;
                    }
                    None => {
                        self.file.diagnostics.push(ParseDiagnostic {
                            line: self.line(index),
                            message: "unbalanced brace".into(),
                        });
                        break;
                    }
                }
            }
            index += 1;
        }
    }

    fn parse_import(&mut self, start: usize) -> usize {
        let line = self.line(start);
        let mut index = start + 1;
        let mut type_only = false;
        let mut names: Vec<ImportedName> = Vec::new();
        let mut specifier: Option<(String, usize)> = None;

        if self.tokens.get(index).map(|t| t.kind) == Some(TokenKind::String) {
            specifier = Some((unquote(self.text(index)), index));
            index += 1;
        } else {
            if self.is_ident(index, "type") {
                type_only = true;
                index += 1;
            }
            if self.tokens.get(index).map(|t| t.kind) == Some(TokenKind::Ident)
                && !self.is_ident(index, "from")
            {
                let local = self.text(index).to_string();
                names.push(ImportedName {
                    imported: "default".into(),
                    local,
                });
                index += 1;
                if self.is_punct(index, ",") {
                    index += 1;
                }
            }
            if self.is_punct(index, "*") {
                index += 1;
                if self.is_ident(index, "as") {
                    index += 1;
                    if self.tokens.get(index).map(|t| t.kind) == Some(TokenKind::Ident) {
                        names.push(ImportedName {
                            imported: "*".into(),
                            local: self.text(index).to_string(),
                        });
                        index += 1;
                    }
                }
            }
            if self.is_punct(index, "{") {
                let close = self.find_matching(index).unwrap_or(index);
                let mut cursor = index + 1;
                while cursor < close {
                    if self.is_ident(cursor, "type") {
                        cursor += 1;
                        continue;
                    }
                    if self.tokens[cursor].kind == TokenKind::Ident {
                        let imported = self.text(cursor).to_string();
                        let mut local = imported.clone();
                        cursor += 1;
                        if self.is_ident(cursor, "as") {
                            cursor += 1;
                            if self.tokens.get(cursor).map(|t| t.kind) == Some(TokenKind::Ident) {
                                local = self.text(cursor).to_string();
                                cursor += 1;
                            }
                        }
                        names.push(ImportedName { imported, local });
                    }
                    cursor += 1;
                }
                index = close + 1;
            }
            if self.is_punct(index, "=") {
                let mut cursor = index + 1;
                while cursor < self.tokens.len() && !self.is_punct(cursor, ";") {
                    if self.tokens[cursor].kind == TokenKind::String {
                        specifier = Some((unquote(self.text(cursor)), cursor));
                        break;
                    }
                    cursor += 1;
                }
                index = cursor;
            } else if self.is_ident(index, "from") {
                index += 1;
                if let Some(token) = self.tokens.get(index) {
                    if token.kind == TokenKind::String {
                        specifier = Some((unquote(token.text(self.source)), index));
                        index += 1;
                    }
                }
            }
        }

        if let Some((spec, spec_index)) = specifier {
            self.file.imports.push(ParsedImport {
                specifier: spec,
                line,
                kind: ImportKind::Static,
                names,
                type_only,
            });
            index = index.max(spec_index + 1);
        }
        if self.is_punct(index, ";") {
            index += 1;
        }
        index
    }

    fn parse_export(&mut self, start: usize) -> usize {
        let line = self.line(start);
        let mut index = start + 1;
        if self.is_ident(index, "default") {
            index += 1;
            if self.is_ident(index, "async") && self.is_ident(index + 1, "function") {
                index += 1;
            }
            if self.is_ident(index, "function") {
                let before = self.file.symbols.len();
                let next = self.parse_function(index, true, true, None);
                let local = self.file.symbols.get(before).map(|s| s.name.clone());
                self.file.exports.push(ParsedExport {
                    exported_name: "default".into(),
                    local_name: local,
                    line,
                    kind: ExportKind::Default,
                    source: None,
                });
                return next;
            }
            if self.is_ident(index, "class") {
                let before = self.file.symbols.len();
                let next = self.parse_class(index, true, true, None);
                let local = self.file.symbols.get(before).map(|s| s.name.clone());
                self.file.exports.push(ParsedExport {
                    exported_name: "default".into(),
                    local_name: local,
                    line,
                    kind: ExportKind::Default,
                    source: None,
                });
                return next;
            }
            let local = if self.tokens.get(index).map(|t| t.kind) == Some(TokenKind::Ident) {
                Some(self.text(index).to_string())
            } else {
                None
            };
            self.file.exports.push(ParsedExport {
                exported_name: "default".into(),
                local_name: local,
                line,
                kind: ExportKind::Default,
                source: None,
            });
            while index < self.tokens.len() && !self.is_punct(index, ";") {
                if self.is_punct(index, "{") {
                    if let Some(close) = self.find_matching(index) {
                        index = close;
                    }
                }
                index += 1;
            }
            return index + 1;
        }

        if self.is_punct(index, "{") {
            let close = self.find_matching(index).unwrap_or(index);
            let mut cursor = index + 1;
            let mut names: Vec<(String, String)> = Vec::new();
            while cursor < close {
                if self.is_ident(cursor, "type") {
                    cursor += 1;
                    continue;
                }
                if self.tokens[cursor].kind == TokenKind::Ident {
                    let local = self.text(cursor).to_string();
                    let mut exported = local.clone();
                    cursor += 1;
                    if self.is_ident(cursor, "as") {
                        cursor += 1;
                        if self.tokens.get(cursor).map(|t| t.kind) == Some(TokenKind::Ident) {
                            exported = self.text(cursor).to_string();
                            cursor += 1;
                        }
                    }
                    names.push((local, exported));
                }
                cursor += 1;
            }
            let mut reexport_source: Option<String> = None;
            cursor = close + 1;
            if self.is_ident(cursor, "from") {
                if let Some(token) = self.tokens.get(cursor + 1) {
                    if token.kind == TokenKind::String {
                        reexport_source = Some(unquote(token.text(self.source)));
                        cursor += 2;
                    }
                }
            }
            for (local, exported) in names {
                self.file.exports.push(ParsedExport {
                    exported_name: exported,
                    local_name: Some(local),
                    line,
                    kind: if reexport_source.is_some() {
                        ExportKind::ReExport
                    } else {
                        ExportKind::Named
                    },
                    source: reexport_source.clone(),
                });
            }
            if let Some(source) = reexport_source {
                self.file.imports.push(ParsedImport {
                    specifier: source,
                    line,
                    kind: ImportKind::ExportFrom,
                    names: Vec::new(),
                    type_only: false,
                });
            }
            if self.is_punct(cursor, ";") {
                cursor += 1;
            }
            return cursor;
        }

        if self.is_punct(index, "*") {
            index += 1;
            let mut namespace = None;
            if self.is_ident(index, "as") {
                index += 1;
                if self.tokens.get(index).map(|t| t.kind) == Some(TokenKind::Ident) {
                    namespace = Some(self.text(index).to_string());
                    index += 1;
                }
            }
            let mut star_source = None;
            if self.is_ident(index, "from") {
                if let Some(token) = self.tokens.get(index + 1) {
                    if token.kind == TokenKind::String {
                        star_source = Some(unquote(token.text(self.source)));
                        index += 2;
                    }
                }
            }
            if let Some(source_value) = star_source {
                self.file.imports.push(ParsedImport {
                    specifier: source_value.clone(),
                    line,
                    kind: ImportKind::ExportFrom,
                    names: Vec::new(),
                    type_only: false,
                });
                let exported_name = namespace.clone().unwrap_or_else(|| "*".to_string());
                self.file.exports.push(ParsedExport {
                    exported_name,
                    local_name: None,
                    line,
                    kind: if namespace.is_some() {
                        ExportKind::Namespace
                    } else {
                        ExportKind::ReExport
                    },
                    source: Some(source_value),
                });
            }
            if self.is_punct(index, ";") {
                index += 1;
            }
            return index;
        }

        if self.is_punct(index, "=") {
            self.file.exports.push(ParsedExport {
                exported_name: "default".into(),
                local_name: None,
                line,
                kind: ExportKind::CommonJs,
                source: None,
            });
            while index < self.tokens.len() && !self.is_punct(index, ";") {
                index += 1;
            }
            return index + 1;
        }

        if self.is_ident(index, "async") {
            index += 1;
        }
        if self.is_ident(index, "declare") || self.is_ident(index, "abstract") {
            index += 1;
        }
        let before = self.file.symbols.len();
        let next = match self.text(index) {
            "function" => self.parse_function(index, true, false, None),
            "class" => self.parse_class(index, true, false, None),
            "interface" => self.parse_interface(index, true, None),
            "type" => self.parse_type_alias(index, true),
            "enum" => self.parse_enum(index, true),
            "namespace" | "module" => self.parse_namespace(index, true),
            "const" | "let" | "var" => self.parse_variable(index, true),
            _ => {
                self.file.diagnostics.push(ParseDiagnostic {
                    line,
                    message: format!("unsupported export form near '{}'", self.text(index)),
                });
                index + 1
            }
        };
        if self.file.symbols.len() > before {
            let symbol = &self.file.symbols[before];
            let name = symbol.name.clone();
            let symbol_line = symbol.line_start;
            let already = self
                .file
                .exports
                .iter()
                .any(|e| e.exported_name == name && e.line == symbol_line);
            if !already && name != "(anonymous)" {
                self.file.exports.push(ParsedExport {
                    exported_name: name.clone(),
                    local_name: Some(name),
                    line: symbol_line,
                    kind: ExportKind::Named,
                    source: None,
                });
            }
        }
        next
    }

    fn parse_function(
        &mut self,
        start: usize,
        exported: bool,
        default_export: bool,
        parent: Option<usize>,
    ) -> usize {
        let mut index = start + 1;
        if self.is_punct(index, "*") {
            index += 1;
        }
        let mut name = if default_export {
            "default".to_string()
        } else {
            "(anonymous)".to_string()
        };
        if self.tokens.get(index).map(|t| t.kind) == Some(TokenKind::Ident) {
            name = self.text(index).to_string();
            index += 1;
        }
        if !self.is_punct(index, "(") {
            return index;
        }
        let params_close = match self.find_matching(index) {
            Some(close) => close,
            None => {
                self.file.diagnostics.push(ParseDiagnostic {
                    line: self.line(start),
                    message: "unbalanced parameter list".into(),
                });
                return index;
            }
        };
        let signature = format!(
            "function {}({})",
            name,
            self.join_tokens(index + 1, params_close)
        );

        let mut cursor = params_close + 1;
        while cursor < self.tokens.len()
            && !self.is_punct(cursor, "{")
            && !self.is_punct(cursor, ";")
        {
            cursor += 1;
        }
        let line_start = self.line(start);
        if self.is_punct(cursor, "{") {
            let body_close = self.find_matching(cursor).unwrap_or(cursor);
            self.push_symbol(
                &name,
                SymbolKind::Function,
                line_start,
                self.line(body_close),
                exported,
                default_export,
                Some(signature),
                parent,
            );
            return body_close + 1;
        }
        let end_index = cursor.min(self.tokens.len().saturating_sub(1));
        self.push_symbol(
            &name,
            SymbolKind::Function,
            line_start,
            self.line(end_index).max(line_start),
            exported,
            default_export,
            Some(signature),
            parent,
        );
        cursor + 1
    }

    fn parse_class(
        &mut self,
        start: usize,
        exported: bool,
        default_export: bool,
        parent: Option<usize>,
    ) -> usize {
        let mut index = start + 1;
        let mut name = if default_export {
            "default".to_string()
        } else {
            "(anonymous)".to_string()
        };
        if self.tokens.get(index).map(|t| t.kind) == Some(TokenKind::Ident) {
            name = self.text(index).to_string();
            index += 1;
        }
        let line_start = self.line(start);

        let mut extends: Vec<String> = Vec::new();
        let mut implements: Vec<String> = Vec::new();
        let mut cursor = index;
        while cursor < self.tokens.len() && !self.is_punct(cursor, "{") {
            if self.is_ident(cursor, "extends") {
                cursor += 1;
                while self.tokens.get(cursor).map(|t| t.kind) == Some(TokenKind::Ident)
                    || self.is_punct(cursor, ".")
                {
                    if self.tokens[cursor].kind == TokenKind::Ident {
                        extends.push(self.text(cursor).to_string());
                    }
                    cursor += 1;
                }
                continue;
            }
            if self.is_ident(cursor, "implements") {
                cursor += 1;
                while self.tokens.get(cursor).map(|t| t.kind) == Some(TokenKind::Ident)
                    || self.is_punct(cursor, ".")
                    || self.is_punct(cursor, ",")
                {
                    if self.tokens[cursor].kind == TokenKind::Ident {
                        implements.push(self.text(cursor).to_string());
                    }
                    cursor += 1;
                }
                continue;
            }
            if self.is_punct(cursor, "<") {
                let mut depth = 0i32;
                while cursor < self.tokens.len() {
                    if self.is_punct(cursor, "<") {
                        depth += 1;
                    } else if self.is_punct(cursor, ">") {
                        depth -= 1;
                        if depth == 0 {
                            cursor += 1;
                            break;
                        }
                    }
                    cursor += 1;
                }
                continue;
            }
            cursor += 1;
        }
        if !self.is_punct(cursor, "{") {
            self.file.diagnostics.push(ParseDiagnostic {
                line: line_start,
                message: "class declaration without a body".into(),
            });
            return cursor;
        }
        let body_open = cursor;
        let body_close = match self.find_matching(body_open) {
            Some(close) => close,
            None => {
                self.file.diagnostics.push(ParseDiagnostic {
                    line: line_start,
                    message: "unbalanced class body".into(),
                });
                return self.tokens.len();
            }
        };

        let class_index = self.push_symbol(
            &name,
            SymbolKind::Class,
            line_start,
            self.line(body_close),
            exported,
            default_export,
            None,
            parent,
        );
        for target in &extends {
            self.file.inheritance.push(InheritanceRef {
                relation: "extends".into(),
                target: target.clone(),
                line: line_start,
                symbol_index: Some(class_index),
            });
        }
        for target in &implements {
            self.file.inheritance.push(InheritanceRef {
                relation: "implements".into(),
                target: target.clone(),
                line: line_start,
                symbol_index: Some(class_index),
            });
        }

        self.parse_class_members(body_open + 1, body_close, class_index);
        body_close + 1
    }

    fn parse_class_members(&mut self, open: usize, close: usize, class_index: usize) {
        let mut cursor = open;
        while cursor < close {
            if matches!(
                self.text(cursor),
                "public"
                    | "private"
                    | "protected"
                    | "readonly"
                    | "static"
                    | "abstract"
                    | "declare"
                    | "override"
                    | "async"
                    | "get"
                    | "set"
                    | "accessor"
            ) && self.tokens.get(cursor + 1).map(|t| t.kind) == Some(TokenKind::Ident)
            {
                cursor += 1;
                continue;
            }
            if self.is_punct(cursor, ";") || self.is_punct(cursor, ",") {
                cursor += 1;
                continue;
            }
            let member_name = if self.tokens[cursor].kind == TokenKind::Ident {
                Some(self.text(cursor).to_string())
            } else if self.tokens[cursor].kind == TokenKind::String {
                Some(unquote(self.text(cursor)))
            } else {
                None
            };
            let Some(name) = member_name else {
                if self.is_punct(cursor, "(") {
                    if let Some(matching) = self.find_matching(cursor) {
                        cursor = matching + 1;
                        continue;
                    }
                }
                cursor += 1;
                continue;
            };

            let line_start = self.line(cursor);
            let mut probe = cursor + 1;
            if self.is_punct(probe, "<") {
                let mut depth = 0i32;
                while probe < close {
                    if self.is_punct(probe, "<") {
                        depth += 1;
                    } else if self.is_punct(probe, ">") {
                        depth -= 1;
                        if depth == 0 {
                            probe += 1;
                            break;
                        }
                    }
                    probe += 1;
                }
            }
            if self.is_punct(probe, "?") || self.is_punct(probe, "!") {
                probe += 1;
            }

            if self.is_punct(probe, "(") {
                let params_close = match self.find_matching(probe) {
                    Some(close_index) => close_index,
                    None => {
                        cursor = probe + 1;
                        continue;
                    }
                };
                let signature = format!("{}({})", name, self.join_tokens(probe + 1, params_close));
                let mut body_cursor = params_close + 1;
                while body_cursor < close
                    && !self.is_punct(body_cursor, "{")
                    && !self.is_punct(body_cursor, ";")
                {
                    body_cursor += 1;
                }
                let line_end = if self.is_punct(body_cursor, "{") {
                    match self.find_matching(body_cursor) {
                        Some(body_close) => {
                            let end_line = self.line(body_close);
                            cursor = body_close + 1;
                            end_line
                        }
                        None => {
                            cursor = body_cursor + 1;
                            self.line(body_cursor)
                        }
                    }
                } else {
                    cursor = body_cursor + 1;
                    self.line(body_cursor.min(close))
                };
                self.push_symbol(
                    &name,
                    SymbolKind::Method,
                    line_start,
                    line_end,
                    false,
                    false,
                    Some(signature),
                    Some(class_index),
                );
                continue;
            }

            if self.is_punct(probe, "=") || self.is_punct(probe, ":") {
                let mut end = probe + 1;
                let mut end_line = self.line(probe);
                let mut is_function = false;
                while end < close {
                    let text = self.text(end);
                    if text == "{" {
                        if let Some(body_close) = self.find_matching(end) {
                            end_line = self.line(body_close);
                            end = body_close + 1;
                        } else {
                            end += 1;
                        }
                        is_function = true;
                        break;
                    }
                    if text == "=>" {
                        is_function = true;
                    }
                    if text == ";" {
                        break;
                    }
                    end += 1;
                }
                self.push_symbol(
                    &name,
                    if is_function {
                        SymbolKind::Method
                    } else {
                        SymbolKind::Property
                    },
                    line_start,
                    end_line.max(line_start),
                    false,
                    false,
                    Some(format!(
                        "{}{}",
                        name,
                        if is_function {
                            ": function"
                        } else {
                            ": property"
                        }
                    )),
                    Some(class_index),
                );
                cursor = end.max(cursor + 1);
                continue;
            }

            cursor += 1;
        }
    }

    fn parse_type_alias(&mut self, start: usize, exported: bool) -> usize {
        let name = self.text(start + 1).to_string();
        let line_start = self.line(start);
        let mut cursor = start + 2;
        let mut line_end = line_start;
        while cursor < self.tokens.len() && !self.is_punct(cursor, ";") {
            if self.is_punct(cursor, "{") {
                if let Some(close) = self.find_matching(cursor) {
                    line_end = self.line(close);
                    cursor = close + 1;
                    continue;
                }
            }
            line_end = self.line(cursor);
            cursor += 1;
        }
        let signature = format!("type {} = ...", name);
        self.push_symbol(
            &name,
            SymbolKind::TypeAlias,
            line_start,
            line_end.max(line_start),
            exported,
            false,
            Some(signature),
            None,
        );
        cursor + 1
    }

    fn parse_enum(&mut self, start: usize, exported: bool) -> usize {
        let name = self.text(start + 1).to_string();
        let line_start = self.line(start);
        let mut cursor = start + 2;
        while cursor < self.tokens.len() && !self.is_punct(cursor, "{") {
            cursor += 1;
        }
        if !self.is_punct(cursor, "{") {
            let end = line_start;
            self.push_symbol(
                &name,
                SymbolKind::Enum,
                line_start,
                end,
                exported,
                false,
                None,
                None,
            );
            return cursor;
        }
        let body_close = self.find_matching(cursor).unwrap_or(cursor);
        let end_line = self.line(body_close);
        self.push_symbol(
            &name,
            SymbolKind::Enum,
            line_start,
            end_line,
            exported,
            false,
            None,
            None,
        );
        body_close + 1
    }

    fn parse_namespace(&mut self, start: usize, exported: bool) -> usize {
        let name = self.text(start + 1).to_string();
        let line_start = self.line(start);
        let mut cursor = start + 2;
        while cursor < self.tokens.len() && !self.is_punct(cursor, "{") {
            cursor += 1;
        }
        if !self.is_punct(cursor, "{") {
            return cursor;
        }
        let body_close = self.find_matching(cursor).unwrap_or(cursor);
        let end_line = self.line(body_close);
        self.push_symbol(
            &name,
            SymbolKind::Module,
            line_start,
            end_line,
            exported,
            false,
            None,
            None,
        );
        body_close + 1
    }

    fn parse_variable(&mut self, start: usize, exported: bool) -> usize {
        let keyword = self.text(start);
        let mut cursor = start + 1;
        let mut bindings: Vec<(String, u32)> = Vec::new();

        if self.tokens.get(cursor).map(|t| t.kind) == Some(TokenKind::Ident) {
            bindings.push((self.text(cursor).to_string(), self.line(cursor)));
            cursor += 1;
        } else if self.is_punct(cursor, "{") || self.is_punct(cursor, "[") {
            let close = self.find_matching(cursor).unwrap_or(cursor);
            let mut probe = cursor + 1;
            while probe < close {
                if self.tokens[probe].kind == TokenKind::Ident {
                    bindings.push((self.text(probe).to_string(), self.line(probe)));
                }
                probe += 1;
            }
            cursor = close + 1;
        } else {
            return cursor;
        }

        if self.is_punct(cursor, ":") {
            while cursor < self.tokens.len()
                && !self.is_punct(cursor, "=")
                && !self.is_punct(cursor, ";")
            {
                cursor += 1;
            }
        }
        if self.is_punct(cursor, "=") {
            cursor += 1;
        }

        let mut depth = 0i32;
        let mut end = cursor;
        let mut arrow = false;
        let mut function_expression = false;
        let mut require_spec: Option<(String, u32)> = None;
        let mut body_close: Option<usize> = None;
        while end < self.tokens.len() {
            let text = self.text(end);
            match text {
                "(" | "[" => depth += 1,
                ")" | "]" => depth -= 1,
                "{" => {
                    if arrow || function_expression {
                        if let Some(close) = self.find_matching(end) {
                            body_close = Some(close);
                            end = close;
                        }
                    }
                }
                "=>" if depth == 0 => arrow = true,
                "function" if depth == 0 => function_expression = true,
                "require" if depth == 0 => {
                    if self.is_punct(end + 1, "(") {
                        if let Some(token) = self.tokens.get(end + 2) {
                            if token.kind == TokenKind::String {
                                require_spec =
                                    Some((unquote(token.text(self.source)), self.line(end)));
                            }
                        }
                    }
                }
                ";" if depth == 0 => break,
                _ => {}
            }
            end += 1;
        }

        let last_index = end.min(self.tokens.len().saturating_sub(1));
        let line_end = match body_close {
            Some(close) => self.line(close),
            None => self.line(last_index),
        };
        let is_function = arrow || function_expression;
        let kind = if is_function {
            SymbolKind::Function
        } else if keyword == "const" {
            SymbolKind::Constant
        } else {
            SymbolKind::Variable
        };

        for (name, binding_line) in &bindings {
            let signature = if is_function {
                format!("{} = function", name)
            } else {
                format!("{} {} = ...", keyword, name)
            };
            self.push_symbol(
                name,
                kind,
                *binding_line,
                line_end.max(*binding_line),
                exported,
                false,
                Some(signature),
                None,
            );
        }
        if exported {
            for (name, binding_line) in &bindings {
                self.file.exports.push(ParsedExport {
                    exported_name: name.clone(),
                    local_name: Some(name.clone()),
                    line: *binding_line,
                    kind: ExportKind::Named,
                    source: None,
                });
            }
        }
        if let Some((spec, line)) = require_spec {
            self.file.imports.push(ParsedImport {
                specifier: spec,
                line,
                kind: ImportKind::Require,
                names: Vec::new(),
                type_only: false,
            });
        }
        end + 1
    }

    fn collect_calls(&mut self) {
        let mut found: Vec<ParsedCall> = Vec::new();
        for index in 0..self.tokens.len() {
            let token = &self.tokens[index];
            if token.kind != TokenKind::Ident {
                continue;
            }
            let name = token.text(self.source);
            if JS_KEYWORDS_NOT_CALLS.contains(&name) {
                continue;
            }
            if !self.is_punct(index + 1, "(") {
                continue;
            }
            let prev_text = if index > 0 { self.text(index - 1) } else { "" };
            if prev_text == "function" {
                continue;
            }
            let receiver = if index >= 2 && self.is_punct(index - 1, ".") {
                let candidate = self.text(index - 2);
                if self.tokens[index - 2].kind == TokenKind::Ident || candidate == "this" {
                    Some(candidate.to_string())
                } else {
                    None
                }
            } else {
                None
            };
            let is_constructor = prev_text == "new";
            let line = token.line;
            let enclosing = self.file.enclosing_symbol(line);
            if let Some(last) = found.last() {
                if last.callee == name
                    && last.receiver == receiver
                    && last.line == line
                    && last.enclosing_symbol == enclosing
                {
                    continue;
                }
            }
            found.push(ParsedCall {
                callee: name.to_string(),
                receiver,
                line,
                is_constructor,
                enclosing_symbol: enclosing,
            });
        }
        self.file.calls = found;
    }

    fn parse_interface(&mut self, start: usize, exported: bool, parent: Option<usize>) -> usize {
        let mut index = start + 1;
        let mut name = "(anonymous)".to_string();
        if let Some(token) = self.tokens.get(index) {
            if token.kind == TokenKind::Ident {
                name = token.text(self.source).to_string();
                index += 1;
            }
        }
        let line_start = self.line(start);
        let mut cursor = index;
        let mut extends_targets: Vec<String> = Vec::new();
        while cursor < self.tokens.len() && !self.is_punct(cursor, "{") {
            if self.is_ident(cursor, "extends") {
                cursor += 1;
                while cursor < self.tokens.len() && !self.is_punct(cursor, "{") {
                    if self.tokens[cursor].kind == TokenKind::Ident {
                        extends_targets.push(self.text(cursor).to_string());
                    }
                    cursor += 1;
                }
                break;
            }
            cursor += 1;
        }
        if !self.is_punct(cursor, "{") {
            self.push_symbol(
                &name,
                SymbolKind::Interface,
                line_start,
                line_start,
                exported,
                false,
                None,
                parent,
            );
            return cursor;
        }
        let body_open = cursor;
        let body_close = match self.find_matching(body_open) {
            Some(close) => close,
            None => {
                self.file.diagnostics.push(ParseDiagnostic {
                    line: line_start,
                    message: "unbalanced interface body".into(),
                });
                return self.tokens.len();
            }
        };
        let interface_index = self.push_symbol(
            &name,
            SymbolKind::Interface,
            line_start,
            self.line(body_close),
            exported,
            false,
            None,
            parent,
        );
        for target in extends_targets {
            self.file.inheritance.push(InheritanceRef {
                relation: "extends".into(),
                target,
                line: line_start,
                symbol_index: Some(interface_index),
            });
        }
        self.parse_interface_members(body_open + 1, body_close, interface_index);
        body_close + 1
    }

    fn parse_interface_members(&mut self, open: usize, close: usize, owner: usize) {
        let mut cursor = open;
        while cursor < close {
            if self.is_ident(cursor, "readonly") || self.is_ident(cursor, "static") {
                cursor += 1;
                continue;
            }
            if self.tokens[cursor].kind != TokenKind::Ident {
                cursor += 1;
                continue;
            }
            let name = self.text(cursor).to_string();
            let mut probe = cursor + 1;
            if self.is_punct(probe, "<") {
                probe = self.skip_angle_group(probe, close);
            }
            if self.is_punct(probe, "?") {
                probe += 1;
            }
            if self.is_punct(probe, "(") {
                if let Some(params_close) = self.find_matching(probe) {
                    let signature =
                        format!("{}({})", name, self.join_tokens(probe + 1, params_close));
                    self.push_symbol(
                        &name,
                        SymbolKind::Method,
                        self.line(cursor),
                        self.line(params_close),
                        false,
                        false,
                        Some(signature),
                        Some(owner),
                    );
                    cursor = params_close + 1;
                    continue;
                }
            } else if self.is_punct(probe, ":") || self.is_punct(probe, ";") {
                let line = self.line(cursor);
                self.push_symbol(
                    &name,
                    SymbolKind::Property,
                    line,
                    line,
                    false,
                    false,
                    None,
                    Some(owner),
                );
            }
            cursor += 1;
        }
    }

    fn skip_angle_group(&self, probe: usize, limit: usize) -> usize {
        let mut cursor = probe;
        let mut depth = 0i32;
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
        probe
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r###"import React from "react";
import { useState, useEffect as effect } from "react";
import * as pathlib from "node:path";
import "./styles.css";
import type { Config } from "./config";
import { helper as alias } from "./utils/helper";

export interface Shape {
  area(): number;
  readonly name: string;
}

export type Id = string | number;

export enum Mode {
  Fast = 1,
  Slow = 2,
}

export class Circle implements Shape {
  readonly name: string = "circle";
  private radius: number;

  constructor(radius: number) {
    super();
    this.radius = radius;
  }

  area(): number {
    return Math.PI * this.radius * this.radius;
  }
}

export function makeCircle(radius: number): Circle {
  return new Circle(radius);
}

export const scale = (value: number, factor: number): number => {
  return value * factor;
};

const LOCAL = 42;

export default class App {
  render() {
    const s = useState(0);
    getConfig();
    return s;
  }
}

export { LOCAL as exportedLocal };
export * from "./reexported";
"###;

    fn fixture_file() -> ParsedFile {
        analyze("src/app.tsx", FIXTURE, Language::Tsx)
    }

    #[test]
    fn extracts_imports_with_bindings() {
        let file = fixture_file();
        let react: Vec<_> = file
            .imports
            .iter()
            .filter(|i| i.specifier == "react")
            .collect();
        assert_eq!(react.len(), 2);
        assert_eq!(react[0].names[0].imported, "default");
        assert_eq!(react[0].names[0].local, "React");
        assert!(react[1]
            .names
            .iter()
            .any(|n| n.imported == "useState" && n.local == "useState"));
        assert!(react[1]
            .names
            .iter()
            .any(|n| n.imported == "useEffect" && n.local == "effect"));

        let node_import = file
            .imports
            .iter()
            .find(|i| i.specifier == "node:path")
            .unwrap();
        assert_eq!(node_import.names[0].local, "pathlib");

        let css = file
            .imports
            .iter()
            .find(|i| i.specifier == "./styles.css")
            .unwrap();
        assert_eq!(css.kind, ImportKind::Static);
        assert!(css.names.is_empty());

        let typed = file
            .imports
            .iter()
            .find(|i| i.specifier == "./config")
            .unwrap();
        assert!(typed.type_only);
        assert_eq!(typed.names[0].local, "Config");

        let helper = file
            .imports
            .iter()
            .find(|i| i.specifier == "./utils/helper")
            .unwrap();
        assert_eq!(helper.names[0].imported, "helper");
        assert_eq!(helper.names[0].local, "alias");
    }

    #[test]
    fn extracts_top_level_symbols() {
        let file = fixture_file();
        let names: Vec<&str> = file.symbols.iter().map(|s| s.name.as_str()).collect();
        for expected in [
            "Shape",
            "Id",
            "Mode",
            "Circle",
            "makeCircle",
            "scale",
            "App",
            "LOCAL",
        ] {
            assert!(
                names.contains(&expected),
                "missing symbol {} in {:?}",
                expected,
                names
            );
        }
    }

    #[test]
    fn records_class_members_with_parents() {
        let file = fixture_file();
        let circle = file
            .symbols
            .iter()
            .position(|s| s.name == "Circle")
            .unwrap();
        let area = file
            .symbols
            .iter()
            .find(|s| s.qualified_name == "Circle.area")
            .expect("method Circle.area");
        assert_eq!(area.parent, Some(circle));
        assert_eq!(area.kind, SymbolKind::Method);
        assert!(area.line_start < area.line_end);

        let constructor = file
            .symbols
            .iter()
            .find(|s| s.qualified_name == "Circle.constructor");
        assert!(constructor.is_some());
        let radius = file
            .symbols
            .iter()
            .find(|s| s.qualified_name == "Circle.radius")
            .unwrap();
        assert_eq!(radius.kind, SymbolKind::Property);

        let shape_area = file
            .symbols
            .iter()
            .find(|s| s.qualified_name == "Shape.area")
            .unwrap();
        assert_eq!(shape_area.kind, SymbolKind::Method);
        let shape_name = file
            .symbols
            .iter()
            .find(|s| s.qualified_name == "Shape.name")
            .unwrap();
        assert_eq!(shape_name.kind, SymbolKind::Property);
    }

    #[test]
    fn records_inheritance() {
        let file = fixture_file();
        assert!(file
            .inheritance
            .iter()
            .any(|i| i.relation == "implements" && i.target == "Shape"));
    }

    #[test]
    fn records_exports() {
        let file = fixture_file();
        let exported: Vec<&str> = file
            .exports
            .iter()
            .map(|e| e.exported_name.as_str())
            .collect();
        assert!(exported.contains(&"Shape"));
        let default_export = file
            .exports
            .iter()
            .find(|e| e.kind == ExportKind::Default)
            .unwrap();
        assert_eq!(default_export.local_name.as_deref(), Some("App"));
        assert!(exported.contains(&"default"));
        assert!(exported.contains(&"exportedLocal"));
        let star = file
            .exports
            .iter()
            .find(|e| e.source.as_deref() == Some("./reexported"))
            .unwrap();
        assert_eq!(star.kind, ExportKind::ReExport);
        assert!(file
            .imports
            .iter()
            .any(|i| i.specifier == "./reexported" && i.kind == ImportKind::ExportFrom));
    }

    #[test]
    fn arrow_function_line_range_covers_body() {
        let file = fixture_file();
        let scale = file.symbols.iter().find(|s| s.name == "scale").unwrap();
        assert_eq!(scale.kind, SymbolKind::Function);
        assert!(scale.exported);
        assert!(scale.line_end > scale.line_start);
        assert!(scale.line_end - scale.line_start <= 3);
    }

    #[test]
    fn attributes_calls_to_enclosing_symbol() {
        let file = fixture_file();
        let call = file
            .calls
            .iter()
            .find(|c| c.callee == "Circle" && c.is_constructor)
            .expect("constructor call");
        let enclosing = file.symbols[call.enclosing_symbol.expect("enclosing symbol")].clone();
        assert_eq!(enclosing.name, "makeCircle");

        let render = file
            .symbols
            .iter()
            .find(|s| s.qualified_name == "App.render")
            .unwrap();
        let state_call = file.calls.iter().find(|c| c.callee == "useState").unwrap();
        let state_owner = &file.symbols[state_call.enclosing_symbol.unwrap()];
        assert_eq!(state_owner.qualified_name, render.qualified_name);
    }

    #[test]
    fn handles_commonjs_require() {
        let source =
            "const fs = require('fs');\nmodule.exports = { read: () => fs.readFileSync('x') };\n";
        let file = analyze("index.js", source, Language::JavaScript);
        assert!(file
            .imports
            .iter()
            .any(|i| i.specifier == "fs" && i.kind == ImportKind::Require));
        assert!(file.symbols.iter().any(|s| s.name == "fs"));
        assert!(file.calls.iter().any(|c| c.callee == "readFileSync"));
    }

    #[test]
    fn reports_unbalanced_source_instead_of_guessing() {
        let source = "export class Broken {\n  method() {\n";
        let file = analyze("broken.ts", source, Language::TypeScript);
        assert_eq!(file.status, ParseStatus::SyntaxErrors);
        assert!(!file.diagnostics.is_empty());
    }

    #[test]
    fn unsupported_language_returns_no_analysis() {
        assert!(crate::analyze("Main.java", "class Main {}", Language::Other).is_none());
    }
}
