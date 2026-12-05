use codecursor_core::Language;

/// Token categories produced by the shared lexer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Ident,
    Number,
    String,
    Punct,
    Newline,
}

/// A lexical token. Offsets index into the original source, so analyzers can
/// recover exact text and report accurate line/column information.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub start: usize,
    pub end: usize,
    pub line: u32,
    pub col: u32,
}

impl Token {
    pub fn text<'a>(&self, source: &'a str) -> &'a str {
        &source[self.start..self.end]
    }

    pub fn is_punct(&self, source: &str, value: &str) -> bool {
        self.kind == TokenKind::Punct && self.text(source) == value
    }

    pub fn is_ident(&self, source: &str, value: &str) -> bool {
        self.kind == TokenKind::Ident && self.text(source) == value
    }
}

/// Lexer dialect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LexMode {
    JavaScript,
    Python,
    Rust,
}

#[derive(Debug, Clone)]
pub struct LexResult {
    pub tokens: Vec<Token>,
    pub diagnostics: Vec<(u32, String)>,
}

/// Tokenize source text for the given dialect.
///
/// Comments are dropped. Template literals and f-strings are treated as single
/// string tokens: CodeCursor does not analyze interpolated expressions, which is
/// documented as a known limitation rather than silently approximated.
pub fn tokenize(source: &str, mode: LexMode) -> LexResult {
    let chars: Vec<char> = source.chars().collect();
    // Byte offset of each char index.
    let mut byte_offsets: Vec<usize> = Vec::with_capacity(chars.len() + 1);
    let mut offset = 0usize;
    for ch in &chars {
        byte_offsets.push(offset);
        offset += ch.len_utf8();
    }
    byte_offsets.push(offset);

    let mut tokens: Vec<Token> = Vec::new();
    let mut diagnostics: Vec<(u32, String)> = Vec::new();
    let mut i = 0usize;
    let mut line: u32 = 1;
    let mut line_start = 0usize;

    while i < chars.len() {
        let ch = chars[i];
        if ch == '\n' {
            if mode == LexMode::Python {
                tokens.push(Token {
                    kind: TokenKind::Newline,
                    start: byte_offsets[i],
                    end: byte_offsets[i + 1],
                    line,
                    col: (i - line_start) as u32,
                });
            }
            line += 1;
            i += 1;
            line_start = i;
            continue;
        }
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '\r' {
            i += 1;
            continue;
        }

        let col = (i - line_start) as u32;

        // Comments.
        let next = chars.get(i + 1).copied();
        if mode == LexMode::Python && ch == '#' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if mode != LexMode::Python && ch == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if mode != LexMode::Python && ch == '/' && next == Some('*') {
            let start_line = line;
            let mut depth = 1;
            i += 2;
            while i < chars.len() && depth > 0 {
                if chars[i] == '\n' {
                    line += 1;
                    line_start = i + 1;
                }
                if mode == LexMode::Rust && chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                    continue;
                }
                if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                    continue;
                }
                i += 1;
            }
            if depth > 0 {
                diagnostics.push((start_line, "unterminated block comment".to_string()));
            }
            continue;
        }

        let token_start = byte_offsets[i];
        let start_line = line;

        // Strings.
        let is_string_start = match mode {
            LexMode::JavaScript => ch == '\'' || ch == '"' || ch == '`',
            LexMode::Python => {
                ch == '\'' || ch == '"' || (ch == 'f' && matches!(next, Some('\'') | Some('"')))
            }
            LexMode::Rust => {
                ch == '"' || (ch == 'r' && matches!(next, Some('"') | Some('#'))) || (ch == '\'')
            }
        };
        if is_string_start {
            match lex_string(
                &chars,
                &mut i,
                mode,
                &mut line,
                &mut line_start,
                &mut diagnostics,
            ) {
                Some(()) => {
                    tokens.push(Token {
                        kind: TokenKind::String,
                        start: token_start,
                        end: byte_offsets[i],
                        line: start_line,
                        col,
                    });
                    continue;
                }
                None => {
                    // Not a string after all (for example a Rust lifetime).
                    // Emit the character as punctuation and keep going.
                    i += 1;
                    tokens.push(Token {
                        kind: TokenKind::Punct,
                        start: token_start,
                        end: byte_offsets[i],
                        line: start_line,
                        col,
                    });
                    continue;
                }
            }
        }

        // Numbers.
        if ch.is_ascii_digit() || (ch == '.' && matches!(next, Some(c) if c.is_ascii_digit())) {
            let start = i;
            i += 1;
            while i < chars.len() {
                let c = chars[i];
                let exponent_sign =
                    (c == '+' || c == '-') && matches!(chars.get(i - 1), Some('e') | Some('E'));
                if c.is_ascii_alphanumeric() || c == '.' || c == '_' || exponent_sign {
                    i += 1;
                } else {
                    break;
                }
            }
            tokens.push(Token {
                kind: TokenKind::Number,
                start: token_start,
                end: byte_offsets[i],
                line: start_line,
                col,
            });
            let _ = start;
            continue;
        }

        // Identifiers and keywords.
        if is_ident_start(ch) {
            let start = i;
            i += 1;
            while i < chars.len() && is_ident_continue(chars[i]) {
                i += 1;
            }
            let _ = start;
            tokens.push(Token {
                kind: TokenKind::Ident,
                start: token_start,
                end: byte_offsets[i],
                line: start_line,
                col,
            });
            continue;
        }

        // Punctuation: greedy multi-character operators.
        const MULTI: [&str; 24] = [
            ">>>=", "===", "!==", ">>>", "**=", "&&=", "||=", "??=", "...", "=>", "==", "!=", "<=",
            ">=", "&&", "||", "??", "?.", "++", "--", "+=", "-=", "*=", "/=",
        ];
        let mut matched = 0usize;
        for candidate in MULTI {
            let len = candidate.chars().count();
            if i + len <= chars.len() {
                let slice: String = chars[i..i + len].iter().collect();
                if slice == candidate {
                    matched = len;
                    break;
                }
            }
        }
        if mode == LexMode::Rust && matched == 0 && ch == ':' && chars.get(i + 1) == Some(&':') {
            matched = 2;
        }
        if mode == LexMode::Rust && matched == 0 && ch == '-' && chars.get(i + 1) == Some(&'>') {
            matched = 2;
        }
        let len = if matched > 0 { matched } else { 1 };
        i += len;
        tokens.push(Token {
            kind: TokenKind::Punct,
            start: token_start,
            end: byte_offsets[i],
            line: start_line,
            col,
        });
    }

    LexResult {
        tokens,
        diagnostics,
    }
}

fn is_ident_start(ch: char) -> bool {
    ch == '_' || ch == '$' || ch.is_alphabetic()
}

fn is_ident_continue(ch: char) -> bool {
    ch == '_' || ch == '$' || ch.is_alphanumeric()
}

fn lex_string(
    chars: &[char],
    i: &mut usize,
    mode: LexMode,
    line: &mut u32,
    line_start: &mut usize,
    diagnostics: &mut Vec<(u32, String)>,
) -> Option<()> {
    let start_line = *line;
    let mut index = *i;
    let mut prefix_len = 0;

    // Rust raw strings: r"..." or r#"..."#
    if mode == LexMode::Rust && chars[index] == 'r' {
        let mut hashes = 0;
        let mut cursor = index + 1;
        while chars.get(cursor) == Some(&'#') {
            hashes += 1;
            cursor += 1;
        }
        if chars.get(cursor) != Some(&'"') {
            return None;
        }
        cursor += 1;
        while cursor < chars.len() {
            if chars[cursor] == '"' {
                let mut count = 0;
                while count < hashes && chars.get(cursor + 1 + count) == Some(&'#') {
                    count += 1;
                }
                if count == hashes {
                    *i = cursor + 1 + hashes;
                    return Some(());
                }
            }
            if chars[cursor] == '\n' {
                *line += 1;
                *line_start = cursor + 1;
            }
            cursor += 1;
        }
        diagnostics.push((start_line, "unterminated raw string".to_string()));
        *i = chars.len();
        return Some(());
    }

    // Python prefixed strings (f, r, b and combinations).
    if mode == LexMode::Python {
        let mut cursor = index;
        while matches!(
            chars.get(cursor),
            Some('f') | Some('r') | Some('b') | Some('u')
        ) {
            cursor += 1;
            prefix_len += 1;
            if cursor - index > 2 {
                break;
            }
        }
        if !matches!(chars.get(cursor), Some('\'') | Some('"')) {
            return None;
        }
        index = cursor;
    }

    let quote = chars[index];
    if mode == LexMode::Rust && quote == '\'' {
        // Char literal or lifetime marker.
        let mut cursor = index + 1;
        if chars.get(cursor) == Some(&'\\') {
            cursor += 2;
        } else if cursor < chars.len() {
            cursor += 1;
        }
        if chars.get(cursor) != Some(&'\'') {
            return None;
        }
        *i = cursor + 1;
        return Some(());
    }

    // Triple quoted Python strings.
    if mode == LexMode::Python {
        let mut triple = false;
        if chars.get(index) == Some(&quote) && chars.get(index + 1) == Some(&quote) {
            triple = true;
        }
        if triple {
            let mut cursor = index + 3;
            while cursor + 2 < chars.len() {
                if chars[cursor] == '\n' {
                    *line += 1;
                    *line_start = cursor + 1;
                }
                if chars[cursor] == quote
                    && chars.get(cursor + 1) == Some(&quote)
                    && chars.get(cursor + 2) == Some(&quote)
                {
                    *i = cursor + 3;
                    return Some(());
                }
                cursor += 1;
            }
            diagnostics.push((start_line, "unterminated triple quoted string".to_string()));
            *i = chars.len();
            return Some(());
        }
    }

    let mut cursor = index + 1;
    while cursor < chars.len() {
        let ch = chars[cursor];
        if ch == '\\' {
            cursor += 2;
            continue;
        }
        if ch == '\n' {
            if mode != LexMode::JavaScript {
                *line += 1;
                *line_start = cursor + 1;
            }
            // JavaScript single and double quoted strings cannot span lines and
            // neither can Python ones without a continuation. A template literal
            // and a Rust string literal both may span lines.
            let spans_lines = quote == '`' || mode == LexMode::Rust;
            if !spans_lines {
                diagnostics.push((start_line, "unterminated string literal".to_string()));
                *i = cursor;
                return Some(());
            }
        }
        if ch == quote {
            *i = cursor + 1;
            return Some(());
        }
        cursor += 1;
    }
    diagnostics.push((start_line, "unterminated string literal".to_string()));
    *i = chars.len();
    let _ = prefix_len;
    Some(())
}

/// Strip quotes from a raw string token.
pub fn unquote(raw: &str) -> String {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 {
        let first = bytes[0];
        let last = bytes[bytes.len() - 1];
        if (first == b'"' || first == b'\'' || first == b'`') && first == last {
            return trimmed[1..trimmed.len() - 1].to_string();
        }
    }
    // Python/Rust prefixes or raw strings.
    let mut text = trimmed;
    while let Some(rest) = text.strip_prefix(['f', 'r', 'b', 'u', 'R']) {
        text = rest;
        if text.starts_with('"') || text.starts_with('\'') {
            break;
        }
    }
    let text = text.trim_start_matches('#');
    let text = text.trim_start_matches('"');
    let text = text.trim_end_matches('#');
    let text = text.trim_end_matches('"');
    text.to_string()
}

/// Convenience: pick a lexer mode for a language.
pub fn mode_for(language: Language) -> Option<LexMode> {
    match language {
        Language::JavaScript | Language::Jsx | Language::TypeScript | Language::Tsx => {
            Some(LexMode::JavaScript)
        }
        Language::Python => Some(LexMode::Python),
        Language::Rust => Some(LexMode::Rust),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(source: &str, mode: LexMode) -> Vec<String> {
        tokenize(source, mode)
            .tokens
            .into_iter()
            .filter(|t| t.kind != TokenKind::Newline)
            .map(|t| t.text(source).to_string())
            .collect()
    }

    #[test]
    fn skips_comments_and_strings_keep_quotes() {
        let source = "// c\nconst a = 'x'; /* block */ export function f() {}";
        let tokens = texts(source, LexMode::JavaScript);
        assert_eq!(
            tokens,
            vec!["const", "a", "=", "'x'", ";", "export", "function", "f", "(", ")", "{", "}"]
        );
    }

    #[test]
    fn tracks_line_numbers() {
        let source = "a\nb\nc";
        let tokens = tokenize(source, LexMode::JavaScript).tokens;
        assert_eq!(
            tokens.iter().map(|t| t.line).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
    }

    #[test]
    fn rust_string_literals_may_span_lines() {
        let source = "let a = \"one\n\\\"two\\\"\nthree\";\nlet b = 1;";
        let lexed = tokenize(source, LexMode::Rust);
        assert!(lexed.diagnostics.is_empty(), "{:?}", lexed.diagnostics);
        let tokens: Vec<String> = lexed
            .tokens
            .into_iter()
            .filter(|t| t.kind != TokenKind::Newline)
            .map(|t| t.text(source).to_string())
            .collect();
        assert!(tokens.iter().any(|token| token == "let"));
        assert_eq!(tokens.iter().filter(|token| *token == "let").count(), 2);
    }

    #[test]
    fn unterminated_rust_string_is_reported() {
        let source = "let a = \"never closed";
        let lexed = tokenize(source, LexMode::Rust);
        assert_eq!(lexed.diagnostics.len(), 1);
        assert!(lexed.diagnostics[0].1.contains("unterminated"));
    }

    #[test]
    fn handles_template_literals_with_interpolation() {
        let source = "const s = `hello ${name} world`;";
        let tokens = texts(source, LexMode::JavaScript);
        assert_eq!(
            tokens,
            vec!["const", "s", "=", "`hello ${name} world`", ";"]
        );
    }

    #[test]
    fn handles_python_triple_quoted_strings_and_comments() {
        let source = "def f():\n    \"\"\"doc\n    string\"\"\"\n    return 1  # done\n";
        let tokens = texts(source, LexMode::Python);
        assert_eq!(
            tokens,
            vec![
                "def",
                "f",
                "(",
                ")",
                ":",
                "\"\"\"doc\n    string\"\"\"",
                "return",
                "1"
            ]
        );
    }

    #[test]
    fn handles_rust_lifetimes_and_raw_strings() {
        let source = "fn f<'a>(x: &'a str) -> &'a str { r#\"raw \" text\"# }";
        let tokens = texts(source, LexMode::Rust);
        assert!(tokens.contains(&"r#\"raw \" text\"#".to_string()));
        // Lifetimes are lexed as a quote followed by the identifier.
        assert!(tokens.contains(&"'".to_string()));
        assert!(tokens.contains(&"a".to_string()));
        assert_eq!(tokens.iter().filter(|t| *t == "\"raw \" text\"").count(), 0);
    }

    #[test]
    fn reports_unterminated_strings() {
        let result = tokenize("const a = 'oops;\n", LexMode::JavaScript);
        assert_eq!(result.diagnostics.len(), 1);
    }
}
