//! Heuristic detection of credentials in source text.
//!
//! Only the kind of credential and the line it sits on are returned. The value
//! itself never leaves this module, so it can never be stored, logged or shown
//! by a finding.

use serde::{Deserialize, Serialize};

/// One detected credential, without its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretMatch {
    pub kind: String,
    pub line: u32,
}

const CREDENTIAL_KEYS: &[&str] = &[
    "api_key",
    "apikey",
    "api-key",
    "secret",
    "client_secret",
    "access_key",
    "private_key",
    "auth_token",
    "access_token",
    "token",
    "password",
    "passwd",
    "pwd",
];

const PLACEHOLDERS: &[&str] = &[
    "changeme",
    "change_me",
    "example",
    "placeholder",
    "your_",
    "your-",
    "redacted",
    "dummy",
    "sample",
    "xxxx",
    "****",
    "none",
    "null",
    "todo",
];

/// Scan text and report every credential-like line.
///
/// At most one match per line is reported: the most specific signal wins
/// (private key, then provider token, then JWT, then a key/value assignment).
pub fn scan_secrets(text: &str) -> Vec<SecretMatch> {
    let mut matches: Vec<SecretMatch> = Vec::new();
    for (offset, line) in text.lines().enumerate() {
        let number = offset as u32 + 1;
        let lower = line.to_ascii_lowercase();
        let kind = if line.contains("PRIVATE KEY-----") {
            Some("private key")
        } else if has_prefixed_token(line, "AKIA", 16, |c| {
            c.is_ascii_uppercase() || c.is_ascii_digit()
        }) {
            Some("AWS access key")
        } else if has_prefixed_token(line, "ghp_", 20, token_char)
            || has_prefixed_token(line, "github_pat_", 20, token_char)
        {
            Some("GitHub token")
        } else if has_prefixed_token(line, "xoxb-", 10, token_char)
            || has_prefixed_token(line, "xoxp-", 10, token_char)
        {
            Some("Slack token")
        } else if has_prefixed_token(line, "sk-", 20, token_char) {
            Some("API key")
        } else if looks_like_jwt(line) {
            Some("JSON web token")
        } else if assigned_credential(&lower, line) {
            Some("hardcoded credential")
        } else {
            None
        };
        if let Some(kind) = kind {
            matches.push(SecretMatch {
                kind: kind.to_string(),
                line: number,
            });
        }
    }
    matches
}

fn token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.'
}

/// True when `prefix` appears followed by at least `min` token characters.
fn has_prefixed_token(line: &str, prefix: &str, min: usize, accept: impl Fn(char) -> bool) -> bool {
    let mut from = 0usize;
    while let Some(index) = line[from..].find(prefix) {
        let start = from + index + prefix.len();
        let count = line[start..].chars().take_while(|c| accept(*c)).count();
        if count >= min {
            return true;
        }
        from = start;
        if from >= line.len() {
            break;
        }
    }
    false
}

/// A JSON web token: three base64url segments, the header starting with eyJ.
fn looks_like_jwt(line: &str) -> bool {
    for candidate in
        line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_'))
    {
        let parts: Vec<&str> = candidate.split('.').collect();
        if parts.len() != 3 {
            continue;
        }
        if !parts[0].starts_with("eyJ") {
            continue;
        }
        if parts.iter().all(|part| {
            part.len() >= 8
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        }) {
            return true;
        }
    }
    false
}

/// Detect `key = value` / `key: value` where the key is credential-like and the
/// value looks like a real secret rather than a type, a reference or a placeholder.
fn assigned_credential(lower: &str, line: &str) -> bool {
    for key in CREDENTIAL_KEYS {
        let Some(index) = word_position(lower, key) else {
            continue;
        };
        let after_key = &line[index + key.len()..];
        let rest = after_key.trim_start();
        let Some(rest) = rest.strip_prefix(['=', ':']) else {
            continue;
        };
        let value = rest.trim_start();
        let (value, quoted) = match value.chars().next() {
            Some(quote @ ('"' | '\'')) => {
                let body = &value[1..];
                match body.find(quote) {
                    Some(end) => (&body[..end], true),
                    None => (body, true),
                }
            }
            _ => {
                let end = value
                    .find(|c: char| c.is_whitespace() || c == ';' || c == ',')
                    .unwrap_or(value.len());
                (&value[..end], false)
            }
        };
        if plausible_secret(value, quoted) {
            return true;
        }
    }
    false
}

/// Find a key as a whole word (so `max_tokens` does not match `token`).
fn word_position(haystack: &str, needle: &str) -> Option<usize> {
    let mut from = 0usize;
    while let Some(index) = haystack[from..].find(needle) {
        let start = from + index;
        let before_ok = start == 0
            || !haystack[..start]
                .chars()
                .last()
                .map(|c| c.is_ascii_alphanumeric() || c == '_')
                .unwrap_or(false);
        let end = start + needle.len();
        let after_ok = end >= haystack.len()
            || !haystack[end..]
                .chars()
                .next()
                .map(|c| c.is_ascii_alphanumeric() || c == '_')
                .unwrap_or(false);
        if before_ok && after_ok {
            return Some(start);
        }
        from = end;
        if from >= haystack.len() {
            break;
        }
    }
    None
}

fn plausible_secret(value: &str, quoted: bool) -> bool {
    if value.len() < 8 {
        return false;
    }
    let lower = value.to_ascii_lowercase();
    if PLACEHOLDERS
        .iter()
        .any(|placeholder| lower.contains(placeholder))
    {
        return false;
    }
    // References and expressions are not secrets.
    if value.starts_with(['$', '{', '%', '<'])
        || value.contains('(')
        || value.contains(')')
        || value.contains('<')
        || value.contains('>')
        || value.contains("::")
        || value.contains('[')
        || value.contains(']')
        || lower.contains("std::")
        || lower.contains("process.env")
        || lower.contains("env.")
        || lower.contains("self.")
        || lower.contains("config.")
    {
        return false;
    }
    if quoted {
        return true;
    }
    // Bare values must look random: long and mixed, or contain a digit and
    // upper/lower case mix. This keeps prose and dotted identifiers out.
    let has_digit = value.chars().any(|c| c.is_ascii_digit());
    let has_upper = value.chars().any(|c| c.is_ascii_uppercase());
    let has_lower = value.chars().any(|c| c.is_ascii_lowercase());
    value.len() >= 16 && has_digit && has_upper
        || value.len() >= 20 && has_digit
        || (has_digit && has_upper && has_lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<String> {
        scan_secrets(text).into_iter().map(|m| m.kind).collect()
    }

    #[test]
    fn detects_provider_tokens_and_private_keys() {
        assert_eq!(
            kinds("const key = \"AKIAIOSFODNN7EXAMPLE\";"),
            vec!["AWS access key"]
        );
        assert_eq!(
            kinds("token: ghp_abcdefghijklmnopqrstuvwxyz0123456789"),
            vec!["GitHub token"]
        );
        assert_eq!(kinds("sk-abcdefghijklmnopqrstuvwxyz"), vec!["API key"]);
        assert_eq!(
            kinds("-----BEGIN RSA PRIVATE KEY-----"),
            vec!["private key"]
        );
        assert_eq!(
            kinds("const jwt = \"eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.signature123\";"),
            vec!["JSON web token"]
        );
    }

    #[test]
    fn detects_assignments_without_reporting_the_value() {
        let matches = scan_secrets("api_key = \"super-secret-value-123\"\n");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].line, 1);
        assert_eq!(matches[0].kind, "hardcoded credential");
        // The struct carries no value at all: its debug form is only the kind and line.
        let rendered = format!("{:?}", matches);
        assert!(!rendered.contains("super-secret-value-123"));
    }

    #[test]
    fn ignores_placeholders_types_and_references() {
        for line in [
            "api_key = \"changeme\"",
            "password: Option<String>",
            "token = process.env.GITHUB_TOKEN",
            "max_tokens: 800",
            "secret: $SECRET",
            "password = \"\"",
        ] {
            assert!(
                scan_secrets(line).is_empty(),
                "unexpected match for {line}: {:?}",
                scan_secrets(line)
            );
        }
    }

    #[test]
    fn reports_the_line_of_each_match() {
        let matches = scan_secrets("let a = 1;\n\nconst password = \"hunter2hunter2\";\n");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].line, 3);
    }
}
