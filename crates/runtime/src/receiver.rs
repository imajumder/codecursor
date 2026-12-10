//! Pure pieces of the optional local OTLP receiver.
//!
//! The socket loop lives in the desktop shell; request parsing, authentication,
//! limits, status and exporter configuration live here so they can be tested
//! without opening a port. The receiver only ever accepts loopback traffic and
//! is never started without an explicit user action.

use serde::Serialize;

/// The only accepted path.
pub const TRACES_PATH: &str = "/v1/traces";
/// Largest accepted request body.
pub const MAX_REQUEST_BYTES: u64 = 50 * 1024 * 1024;
/// Requests accepted per minute by one session.
pub const MAX_REQUESTS_PER_MINUTE: u32 = 60;

/// The parts of an HTTP request the receiver needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiverRequest {
    pub method: String,
    pub path: String,
    pub bearer: Option<String>,
    pub content_type: Option<String>,
    pub content_length: Option<u64>,
}

/// Why a request is not accepted.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ReceiverError {
    #[error("malformed request: {0}")]
    Malformed(String),
    #[error("missing or invalid access token")]
    Unauthorized,
    #[error("unsupported content type: {0}")]
    UnsupportedContentType(String),
    #[error("request too large: {0} bytes")]
    TooLarge(u64),
    #[error("unknown path: {0}")]
    NotFound(String),
    #[error("unsupported method: {0}")]
    Method(String),
    #[error("rate limit reached; retry later")]
    RateLimited,
}

impl ReceiverError {
    /// HTTP status answering this error.
    pub fn status(&self) -> u16 {
        match self {
            ReceiverError::Malformed(_) => 400,
            ReceiverError::Unauthorized => 401,
            ReceiverError::NotFound(_) => 404,
            ReceiverError::Method(_) => 405,
            ReceiverError::TooLarge(_) => 413,
            ReceiverError::UnsupportedContentType(_) => 415,
            ReceiverError::RateLimited => 429,
        }
    }
}

/// Parses the request line and the headers the receiver cares about.
pub fn parse_request(head: &str) -> Result<ReceiverRequest, ReceiverError> {
    let mut lines = head.lines();
    let request_line = lines
        .next()
        .ok_or_else(|| ReceiverError::Malformed("empty request".to_string()))?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_string();
    let path = parts.next().unwrap_or_default().to_string();
    if method.is_empty() || path.is_empty() {
        return Err(ReceiverError::Malformed("bad request line".to_string()));
    }
    let mut bearer = None;
    let mut content_type = None;
    let mut content_length = None;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim();
        match name.as_str() {
            "authorization" => {
                bearer = value
                    .strip_prefix("Bearer ")
                    .or_else(|| value.strip_prefix("bearer "))
                    .map(str::to_string);
            }
            "content-type" => {
                content_type = Some(
                    value
                        .split(';')
                        .next()
                        .unwrap_or(value)
                        .trim()
                        .to_ascii_lowercase(),
                );
            }
            "content-length" => content_length = value.parse().ok(),
            _ => {}
        }
    }
    Ok(ReceiverRequest {
        method,
        path,
        bearer,
        content_type,
        content_length,
    })
}

/// Checks method, path, token, content type and size.
pub fn validate(request: &ReceiverRequest, token: &str) -> Result<(), ReceiverError> {
    if request.method != "POST" {
        return Err(ReceiverError::Method(request.method.clone()));
    }
    if request.path != TRACES_PATH {
        return Err(ReceiverError::NotFound(request.path.clone()));
    }
    if request.bearer.as_deref() != Some(token) {
        return Err(ReceiverError::Unauthorized);
    }
    match request.content_type.as_deref() {
        Some("application/json") => {}
        Some(other) => return Err(ReceiverError::UnsupportedContentType(other.to_string())),
        None => return Err(ReceiverError::UnsupportedContentType("missing".to_string())),
    }
    if let Some(length) = request.content_length {
        if length > MAX_REQUEST_BYTES {
            return Err(ReceiverError::TooLarge(length));
        }
    }
    Ok(())
}

/// A fresh per-session token from the OS-seeded hasher, the clock and the pid.
pub fn generate_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut out = String::new();
    for round in 0..2u64 {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u64(round);
        if let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            hasher.write_u128(now.as_nanos());
        }
        hasher.write_u32(std::process::id());
        out.push_str(&format!("{:016x}", hasher.finish()));
    }
    out
}

/// What the interface shows about the receiver.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct ReceiverStatus {
    pub running: bool,
    pub address: Option<String>,
    pub port: Option<u16>,
    /// Shown so the developer can configure an exporter; never persisted.
    pub token: Option<String>,
    pub requests: u64,
    pub accepted: u64,
    pub rejected: u64,
    pub spans: u64,
    pub last_status: Option<String>,
    /// Exporter environment variables, built in Rust from the live endpoint
    /// and token so the interface never invents them.
    pub exporter: Vec<(String, String)>,
}

impl ReceiverStatus {
    pub fn stopped() -> Self {
        Self::default()
    }

    /// Environment variables for an instrumented application, built from the
    /// live endpoint and token (never a fixed value).
    pub fn exporter_environment(&self) -> Option<Vec<(String, String)>> {
        let address = self.address.as_ref()?;
        let token = self.token.as_ref()?;
        Some(vec![
            (
                "OTEL_EXPORTER_OTLP_ENDPOINT".to_string(),
                format!("http://{address}"),
            ),
            (
                "OTEL_EXPORTER_OTLP_PROTOCOL".to_string(),
                "http/json".to_string(),
            ),
            (
                "OTEL_EXPORTER_OTLP_HEADERS".to_string(),
                format!("Authorization=Bearer {token}"),
            ),
            (
                "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT".to_string(),
                format!("http://{address}{TRACES_PATH}"),
            ),
        ])
    }
}

/// A complete HTTP/1.1 response with a JSON body.
pub fn response(status: u16, message: &str) -> String {
    let reason = match status {
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        429 => "Too Many Requests",
        _ => "OK",
    };
    let body = format!("{{\"status\":{status},\"message\":{message:?}}}");
    format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// Whether a request may start now, given the window.
pub fn within_rate_limit(window_start: std::time::Instant, count: u32) -> bool {
    if window_start.elapsed() >= std::time::Duration::from_secs(60) {
        return true;
    }
    count < MAX_REQUESTS_PER_MINUTE
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "abc123";

    fn request(
        method: &str,
        path: &str,
        auth: Option<&str>,
        content: Option<&str>,
        length: Option<u64>,
    ) -> ReceiverRequest {
        ReceiverRequest {
            method: method.to_string(),
            path: path.to_string(),
            bearer: auth.map(str::to_string),
            content_type: content.map(str::to_string),
            content_length: length,
        }
    }

    #[test]
    fn parses_the_request_line_and_headers() {
        let head = "POST /v1/traces HTTP/1.1\r\nHost: 127.0.0.1:4318\r\nAuthorization: Bearer abc123\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: 42\r\n";
        let parsed = parse_request(head).expect("parsed");
        assert_eq!(parsed.method, "POST");
        assert_eq!(parsed.path, TRACES_PATH);
        assert_eq!(parsed.bearer.as_deref(), Some(TOKEN));
        assert_eq!(parsed.content_type.as_deref(), Some("application/json"));
        assert_eq!(parsed.content_length, Some(42));
        assert!(parse_request("").is_err());
        assert!(parse_request("POST").is_err());
    }

    #[test]
    fn validates_auth_type_size_and_path() {
        assert!(validate(
            &request(
                "POST",
                TRACES_PATH,
                Some(TOKEN),
                Some("application/json"),
                Some(10)
            ),
            TOKEN
        )
        .is_ok());
        assert_eq!(
            validate(
                &request(
                    "POST",
                    TRACES_PATH,
                    Some("wrong"),
                    Some("application/json"),
                    None
                ),
                TOKEN
            ),
            Err(ReceiverError::Unauthorized)
        );
        assert_eq!(
            validate(
                &request("POST", TRACES_PATH, None, Some("application/json"), None),
                TOKEN
            ),
            Err(ReceiverError::Unauthorized)
        );
        assert_eq!(
            validate(
                &request(
                    "POST",
                    TRACES_PATH,
                    Some(TOKEN),
                    Some("application/x-protobuf"),
                    None
                ),
                TOKEN
            ),
            Err(ReceiverError::UnsupportedContentType(
                "application/x-protobuf".to_string()
            ))
        );
        assert_eq!(
            validate(
                &request(
                    "POST",
                    TRACES_PATH,
                    Some(TOKEN),
                    Some("application/json"),
                    Some(MAX_REQUEST_BYTES + 1)
                ),
                TOKEN
            ),
            Err(ReceiverError::TooLarge(MAX_REQUEST_BYTES + 1))
        );
        assert_eq!(
            validate(&request("GET", TRACES_PATH, Some(TOKEN), None, None), TOKEN),
            Err(ReceiverError::Method("GET".to_string()))
        );
        assert_eq!(
            validate(
                &request(
                    "POST",
                    "/v1/metrics",
                    Some(TOKEN),
                    Some("application/json"),
                    None
                ),
                TOKEN
            ),
            Err(ReceiverError::NotFound("/v1/metrics".to_string()))
        );
    }

    #[test]
    fn tokens_are_fresh_and_config_uses_live_values() {
        assert_ne!(generate_token(), generate_token());
        assert_eq!(generate_token().len(), 32);
        let status = ReceiverStatus {
            running: true,
            address: Some("127.0.0.1:5555".to_string()),
            port: Some(5555),
            token: Some(TOKEN.to_string()),
            ..ReceiverStatus::default()
        };
        let environment = status.exporter_environment().expect("environment");
        assert!(environment
            .iter()
            .any(|(key, value)| key == "OTEL_EXPORTER_OTLP_ENDPOINT"
                && value == "http://127.0.0.1:5555"));
        assert!(environment
            .iter()
            .any(|(key, value)| key == "OTEL_EXPORTER_OTLP_HEADERS" && value.contains(TOKEN)));
        assert!(ReceiverStatus::stopped().exporter_environment().is_none());
    }

    #[test]
    fn responses_have_a_status_line_and_length() {
        let text = response(401, "missing token");
        assert!(text.starts_with("HTTP/1.1 401 Unauthorized\r\n"));
        assert!(text.contains("\"status\":401"));
        assert!(text.contains("Content-Length:"));
    }

    #[test]
    fn rate_limit_window_resets() {
        assert!(within_rate_limit(std::time::Instant::now(), 0));
        assert!(!within_rate_limit(
            std::time::Instant::now(),
            MAX_REQUESTS_PER_MINUTE
        ));
        let old = std::time::Instant::now() - std::time::Duration::from_secs(61);
        assert!(within_rate_limit(old, MAX_REQUESTS_PER_MINUTE));
    }
}
