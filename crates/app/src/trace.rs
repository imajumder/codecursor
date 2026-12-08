//! Stack-trace parsing for Incident Mode.
//!
//! Supported frame shapes (a documented subset, never guessed beyond it):
//! Rust panic locations and backtraces, Python `File "...", line N, in f`,
//! V8/JavaScript `at f (path:line:col)`, Java `at pkg.C.m(File.java:N)`,
//! Go tab-indented `path.go:N`, and .NET `at ... in path:line N`.
//! Lines are capped; anything unrecognised stays in `unparsed` instead of
//! being turned into a fake frame.

use serde::Serialize;

/// Longest line kept verbatim from a trace.
pub const MAX_LINE_CHARS: usize = 2000;
/// Frames accepted from one trace.
pub const MAX_FRAMES: usize = 200;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TraceFrame {
    pub raw: String,
    /// Trace dialect: `rust`, `python`, `javascript`, `java`, `go` or `dotnet`.
    pub language: String,
    pub path: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub function: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
pub struct ParsedTrace {
    pub error: Option<String>,
    pub frames: Vec<TraceFrame>,
    /// Frame-looking lines that could not be parsed.
    pub unparsed: Vec<String>,
}

/// Splits `path:line[:column]`, keeping Windows drive letters and scoped
/// package names in the path.
fn split_location(raw: &str) -> Option<(String, u32, Option<u32>)> {
    let value = raw.trim().trim_end_matches(')').trim();
    if let Some((rest, last)) = value.rsplit_once(':') {
        if !last.is_empty() && last.chars().all(|character| character.is_ascii_digit()) {
            if let Some((rest2, second)) = rest.rsplit_once(':') {
                if !second.is_empty()
                    && second.chars().all(|character| character.is_ascii_digit())
                    && rest2.contains(['.', '/', '\\'])
                {
                    return Some((rest2.to_string(), second.parse().ok()?, last.parse().ok()));
                }
            }
        }
    }
    let (path, line) = value.rsplit_once(':')?;
    if path.is_empty()
        || line.is_empty()
        || !line.chars().all(|character| character.is_ascii_digit())
    {
        return None;
    }
    Some((path.to_string(), line.parse().ok()?, None))
}

fn language_for(path: &str) -> &'static str {
    let lower = path.to_lowercase();
    if lower.ends_with(".rs") {
        "rust"
    } else if lower.ends_with(".py") {
        "python"
    } else if lower.ends_with(".java") {
        "java"
    } else if lower.ends_with(".go") {
        "go"
    } else if lower.ends_with(".cs") || lower.ends_with(".fs") || lower.ends_with(".vb") {
        "dotnet"
    } else {
        "javascript"
    }
}

fn frame(
    raw: &str,
    language: &str,
    path: Option<String>,
    line: Option<u32>,
    column: Option<u32>,
    function: Option<String>,
) -> TraceFrame {
    TraceFrame {
        raw: raw.to_string(),
        language: language.to_string(),
        path,
        line,
        column,
        function,
    }
}

/// Python: `File "app/main.py", line 12, in handler`
fn parse_python(line: &str) -> Option<TraceFrame> {
    let rest = line.strip_prefix("File \"")?;
    let (path, tail) = rest.split_once('"')?;
    let tail = tail.trim_start().strip_prefix(", line ")?;
    let digits: String = tail.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    let function = tail
        .split_once(", in ")
        .map(|(_, name)| name.trim().to_string())
        .filter(|name| !name.is_empty());
    Some(frame(
        line,
        "python",
        Some(path.to_string()),
        digits.parse().ok(),
        None,
        function,
    ))
}

/// .NET: `at Namespace.Type.Method() in C:\src\File.cs:line 42`
fn parse_dotnet(line: &str) -> Option<TraceFrame> {
    let rest = line.strip_prefix("at ")?;
    let (head, location) = rest.split_once(" in ")?;
    let (path, line_number) = location.rsplit_once(":line ")?;
    let function = head
        .split_once('(')
        .map(|(name, _)| name.trim())
        .unwrap_or(head);
    Some(frame(
        line,
        "dotnet",
        Some(path.trim().to_string()),
        line_number.trim().parse().ok(),
        None,
        Some(function.to_string()),
    ))
}

/// Java: `at com.example.Service.run(Service.java:42)` (no column).
fn parse_java(line: &str) -> Option<TraceFrame> {
    let rest = line.strip_prefix("at ")?;
    let (function, inside) = rest.split_once('(')?;
    let inside = inside.trim_end_matches(')');
    if inside.matches(':').count() != 1 {
        return None;
    }
    let (path, line_number) = inside.rsplit_once(':')?;
    if path.is_empty()
        || !line_number
            .chars()
            .all(|character| character.is_ascii_digit())
    {
        return None;
    }
    Some(frame(
        line,
        "java",
        Some(path.to_string()),
        line_number.parse().ok(),
        None,
        Some(function.trim().to_string()),
    ))
}

/// V8 / Rust-style `at ...`: `at fn (path:line:col)` or `at path:line:col`.
fn parse_at(line: &str, pending_function: Option<String>) -> Option<TraceFrame> {
    let rest = line.strip_prefix("at ")?;
    let rest = rest.strip_prefix("async ").unwrap_or(rest);
    let (function, location) = match rest.rsplit_once(" (") {
        Some((name, location)) => (Some(name.trim().to_string()), location),
        None => (pending_function, rest),
    };
    let (path, line_number, column) = split_location(location)?;
    let language = language_for(&path);
    Some(frame(
        line,
        language,
        Some(path),
        Some(line_number),
        column,
        function,
    ))
}

/// Go: a tab-indented `/path/main.go:42 +0x1d` line.
fn parse_go(line: &str) -> Option<TraceFrame> {
    if !line.starts_with('\t') && !line.starts_with("    ") {
        return None;
    }
    let trimmed = line.trim();
    let location = trimmed.split_whitespace().next()?;
    if !location.contains(".go:") {
        return None;
    }
    let (path, line_number, column) = split_location(location)?;
    Some(frame(
        line.trim(),
        "go",
        Some(path),
        Some(line_number),
        column,
        None,
    ))
}

/// Rust panic header: `thread 'main' panicked at src/main.rs:12:5:`.
fn parse_panic(line: &str) -> Option<TraceFrame> {
    let (_, location) = line.split_once("panicked at ")?;
    let location = location.trim().trim_end_matches(':');
    let (path, line_number, column) = split_location(location)?;
    Some(frame(
        line,
        "rust",
        Some(path),
        Some(line_number),
        column,
        None,
    ))
}

/// `  12: crate::module::function` - the line before a Rust `at` location.
fn rust_backtrace_function(line: &str) -> Option<String> {
    let (number, name) = line.split_once(':')?;
    if number.trim().is_empty()
        || !number
            .trim()
            .chars()
            .all(|character| character.is_ascii_digit())
    {
        return None;
    }
    let name = name.trim();
    if name.is_empty() || name.starts_with("at ") {
        return None;
    }
    Some(name.to_string())
}

fn looks_like_error(line: &str) -> bool {
    let lower = line.to_lowercase();
    lower.contains("error")
        || lower.contains("exception")
        || lower.contains("panic")
        || lower.contains("traceback")
        || lower.contains("fatal")
}

/// Parses a trace without ever inventing a frame.
pub fn parse_stack_trace(text: &str) -> ParsedTrace {
    let mut parsed = ParsedTrace::default();
    let mut pending_function: Option<String> = None;
    for raw in text.lines() {
        let line: String = raw.trim_end().chars().take(MAX_LINE_CHARS).collect();
        if line.trim().is_empty() {
            continue;
        }
        if let Some(function) = rust_backtrace_function(&line) {
            pending_function = Some(function);
            continue;
        }
        let trimmed = line.trim();
        let candidate = parse_python(trimmed)
            .or_else(|| parse_dotnet(trimmed))
            .or_else(|| parse_java(trimmed))
            .or_else(|| parse_go(&line))
            .or_else(|| parse_panic(trimmed))
            .or_else(|| parse_at(trimmed, pending_function.take()));
        if let Some(candidate) = candidate {
            if parsed.frames.len() < MAX_FRAMES {
                parsed.frames.push(candidate);
            }
            continue;
        }
        if parsed.error.is_none()
            && !line.starts_with(char::is_whitespace)
            && !trimmed.to_lowercase().starts_with("traceback")
            && looks_like_error(trimmed)
        {
            parsed.error = Some(trimmed.to_string());
            continue;
        }
        let frame_like = trimmed.starts_with("at ")
            || trimmed.contains(".go:")
            || trimmed.starts_with("File \"")
            || trimmed.starts_with("in ");
        if frame_like && parsed.unparsed.len() < MAX_FRAMES {
            parsed.unparsed.push(trimmed.to_string());
        }
    }
    parsed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_python_frames() {
        let trace = "Traceback (most recent call last):\n  File \"app/main.py\", line 12, in handler\n    raise ValueError(\"boom\")\nValueError: boom\n";
        let parsed = parse_stack_trace(trace);
        assert_eq!(parsed.frames.len(), 1);
        let frame = &parsed.frames[0];
        assert_eq!(frame.language, "python");
        assert_eq!(frame.path.as_deref(), Some("app/main.py"));
        assert_eq!(frame.line, Some(12));
        assert_eq!(frame.function.as_deref(), Some("handler"));
        assert!(parsed.error.as_deref().unwrap_or("").contains("ValueError"));
    }

    #[test]
    fn parses_v8_frames_with_and_without_function() {
        let trace = "TypeError: x is undefined\n    at render (src/ui/App.tsx:42:7)\n    at src/main.ts:3:1\n    at async load (src/api.ts:10:2)\n";
        let parsed = parse_stack_trace(trace);
        assert_eq!(parsed.frames.len(), 3);
        assert_eq!(parsed.frames[0].path.as_deref(), Some("src/ui/App.tsx"));
        assert_eq!(parsed.frames[0].line, Some(42));
        assert_eq!(parsed.frames[0].column, Some(7));
        assert_eq!(parsed.frames[0].function.as_deref(), Some("render"));
        assert_eq!(parsed.frames[1].function, None);
        assert_eq!(parsed.frames[2].function.as_deref(), Some("load"));
    }

    #[test]
    fn parses_rust_panic_and_backtrace() {
        let trace = "thread 'main' panicked at src/service.rs:12:5:\nboom\nstack backtrace:\n   0: codecursor_app::service::run\n             at ./src/service.rs:12:5\n";
        let parsed = parse_stack_trace(trace);
        assert_eq!(parsed.frames.len(), 2);
        assert_eq!(parsed.frames[0].language, "rust");
        assert_eq!(parsed.frames[0].path.as_deref(), Some("src/service.rs"));
        assert_eq!(
            parsed.frames[1].function.as_deref(),
            Some("codecursor_app::service::run")
        );
    }

    #[test]
    fn parses_java_go_and_dotnet_frames() {
        let java =
            "java.lang.IllegalStateException: bad\n\tat com.example.Service.run(Service.java:42)\n";
        let parsed = parse_stack_trace(java);
        assert_eq!(parsed.frames[0].language, "java");
        assert_eq!(parsed.frames[0].path.as_deref(), Some("Service.java"));
        assert_eq!(parsed.frames[0].line, Some(42));

        let go = "panic: nil map\ngoroutine 1 [running]:\nmain.handler()\n\t/workspace/cmd/app/main.go:17 +0x1d\n";
        let parsed = parse_stack_trace(go);
        assert_eq!(parsed.frames.len(), 1);
        assert_eq!(parsed.frames[0].language, "go");
        assert_eq!(
            parsed.frames[0].path.as_deref(),
            Some("/workspace/cmd/app/main.go")
        );
        assert_eq!(parsed.frames[0].line, Some(17));

        let dotnet = "System.NullReferenceException: oops\n   at Demo.Service.Run() in C:\\src\\Demo\\Service.cs:line 23\n";
        let parsed = parse_stack_trace(dotnet);
        assert_eq!(parsed.frames.len(), 1);
        assert_eq!(parsed.frames[0].language, "dotnet");
        assert_eq!(
            parsed.frames[0].path.as_deref(),
            Some("C:\\src\\Demo\\Service.cs")
        );
        assert_eq!(parsed.frames[0].line, Some(23));
    }

    #[test]
    fn keeps_windows_paths_and_scoped_packages_intact() {
        assert_eq!(
            split_location("C:\\src\\app\\main.ts:10:4"),
            Some(("C:\\src\\app\\main.ts".to_string(), 10, Some(4)))
        );
        assert_eq!(
            split_location("@scope/pkg/index.js:2:1"),
            Some(("@scope/pkg/index.js".to_string(), 2, Some(1)))
        );
        assert_eq!(
            split_location("src/a.ts:7"),
            Some(("src/a.ts".to_string(), 7, None))
        );
    }

    #[test]
    fn does_not_turn_arbitrary_text_into_frames() {
        let parsed = parse_stack_trace("just some notes\nand more notes\n");
        assert!(parsed.frames.is_empty());
        assert!(parsed.error.is_none());

        let parsed = parse_stack_trace("    at (this is not a location)\n");
        assert!(parsed.frames.is_empty());
        assert_eq!(parsed.unparsed.len(), 1);
    }
}
