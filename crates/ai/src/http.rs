//! Minimal HTTP/1.1 client used to reach local model servers.
//!
//! CodeCursor talks to Ollama, LM Studio, llama.cpp and any other OpenAI
//! compatible server that listens on plain HTTP. Only plain HTTP is supported:
//! TLS termination requires a TLS stack that is not available in this build, so
//! https base URLs are rejected with an explicit error instead of silently
//! failing.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// Errors raised by the transport.
#[derive(Debug, thiserror::Error)]
pub enum HttpError {
    #[error("base URL is not a valid http:// URL: {0}")]
    InvalidUrl(String),

    #[error("https is not supported by this build; point base_url at a local http server: {0}")]
    TlsUnsupported(String),

    #[error("cannot connect to {address}: {message}")]
    Connect { address: String, message: String },

    #[error("request failed: {0}")]
    Io(String),

    #[error("malformed HTTP response: {0}")]
    Malformed(String),

    #[error("server returned status {status}: {body}")]
    Status { status: u16, body: String },
}

/// A parsed HTTP response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

pub(crate) struct Endpoint {
    pub host: String,
    pub port: u16,
    pub path: String,
}

/// Split a base URL of the form http://host:port/prefix into connect details.
pub(crate) fn parse_base_url(base_url: &str) -> Result<Endpoint, HttpError> {
    let trimmed = base_url.trim();
    let rest = match trimmed.strip_prefix("http://") {
        Some(rest) => rest,
        None => {
            if trimmed.starts_with("https://") {
                return Err(HttpError::TlsUnsupported(trimmed.to_string()));
            }
            return Err(HttpError::InvalidUrl(trimmed.to_string()));
        }
    };
    let (authority, path) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, ""),
    };
    if authority.is_empty() {
        return Err(HttpError::InvalidUrl(trimmed.to_string()));
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => {
            let port = port
                .parse::<u16>()
                .map_err(|_| HttpError::InvalidUrl(trimmed.to_string()))?;
            (host.to_string(), port)
        }
        None => (authority.to_string(), 80),
    };
    if host.is_empty() {
        return Err(HttpError::InvalidUrl(trimmed.to_string()));
    }
    let path = path.trim_end_matches('/').to_string();
    Ok(Endpoint { host, port, path })
}

fn address_for(host: &str, port: u16) -> String {
    if host.contains(':') && !host.starts_with('[') {
        format!("[{}]:{}", host, port)
    } else {
        format!("{}:{}", host, port)
    }
}

/// Perform a POST with a JSON body and return the decoded response body.
pub fn post_json(
    base_url: &str,
    request_path: &str,
    headers: &[(String, String)],
    body: &str,
    timeout_ms: u64,
) -> Result<HttpResponse, HttpError> {
    let endpoint = parse_base_url(base_url)?;
    let path = format!("{}{}", endpoint.path, request_path);
    let address = address_for(&endpoint.host, endpoint.port);
    let timeout = Duration::from_millis(timeout_ms.clamp(500, 600_000));

    let mut stream = TcpStream::connect(&address).map_err(|error| HttpError::Connect {
        address: address.clone(),
        message: error.to_string(),
    })?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|error| HttpError::Io(error.to_string()))?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|error| HttpError::Io(error.to_string()))?;

    let mut request = String::new();
    request.push_str(&format!("POST {} HTTP/1.1\r\n", path));
    request.push_str(&format!("Host: {}\r\n", address));
    request.push_str("Connection: close\r\n");
    request.push_str("Accept: application/json\r\n");
    request.push_str(&format!("Content-Length: {}\r\n", body.len()));
    for (name, value) in headers {
        request.push_str(&format!("{}: {}\r\n", name, value));
    }
    request.push_str("\r\n");
    request.push_str(body);

    stream
        .write_all(request.as_bytes())
        .map_err(|error| HttpError::Io(error.to_string()))?;
    stream
        .flush()
        .map_err(|error| HttpError::Io(error.to_string()))?;

    read_response(stream)
}

fn read_response(stream: TcpStream) -> Result<HttpResponse, HttpError> {
    let mut reader = BufReader::new(stream);
    let mut status_line = String::new();
    reader
        .read_line(&mut status_line)
        .map_err(|error| HttpError::Io(error.to_string()))?;
    let status = parse_status(&status_line)?;

    let mut content_length: Option<usize> = None;
    let mut chunked = false;
    loop {
        let mut line = String::new();
        let read = reader
            .read_line(&mut line)
            .map_err(|error| HttpError::Io(error.to_string()))?;
        if read == 0 {
            return Err(HttpError::Malformed(
                "response ended inside headers".to_string(),
            ));
        }
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, value)) = trimmed.split_once(':') {
            let name = name.trim().to_ascii_lowercase();
            let value = value.trim();
            if name == "content-length" {
                content_length = value.parse::<usize>().ok();
            } else if name == "transfer-encoding" && value.to_ascii_lowercase().contains("chunked")
            {
                chunked = true;
            }
        }
    }

    let body = if chunked {
        read_chunked(&mut reader)?
    } else {
        let mut buffer = Vec::new();
        match content_length {
            Some(length) => {
                buffer.resize(length, 0);
                reader
                    .read_exact(&mut buffer)
                    .map_err(|error| HttpError::Io(error.to_string()))?;
            }
            None => {
                reader
                    .read_to_end(&mut buffer)
                    .map_err(|error| HttpError::Io(error.to_string()))?;
            }
        }
        String::from_utf8_lossy(&buffer).into_owned()
    };

    Ok(HttpResponse { status, body })
}

fn parse_status(line: &str) -> Result<u16, HttpError> {
    let mut parts = line.split_whitespace();
    let version = parts.next().unwrap_or("");
    if !version.starts_with("HTTP/") {
        return Err(HttpError::Malformed(format!(
            "bad status line: {}",
            line.trim()
        )));
    }
    parts
        .next()
        .and_then(|value| value.parse::<u16>().ok())
        .ok_or_else(|| HttpError::Malformed(format!("bad status line: {}", line.trim())))
}

fn read_chunked(reader: &mut BufReader<TcpStream>) -> Result<String, HttpError> {
    let mut body = Vec::new();
    loop {
        let mut size_line = String::new();
        reader
            .read_line(&mut size_line)
            .map_err(|error| HttpError::Io(error.to_string()))?;
        let size_text = size_line.trim();
        let size = usize::from_str_radix(size_text.split(';').next().unwrap_or("0"), 16)
            .map_err(|_| HttpError::Malformed(format!("bad chunk size: {}", size_text)))?;
        if size == 0 {
            let mut trailer = String::new();
            let _ = reader.read_line(&mut trailer);
            break;
        }
        let mut chunk = vec![0u8; size];
        reader
            .read_exact(&mut chunk)
            .map_err(|error| HttpError::Io(error.to_string()))?;
        body.extend_from_slice(&chunk);
        let mut crlf = String::new();
        let _ = reader.read_line(&mut crlf);
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_and_prefixed_urls() {
        let endpoint = parse_base_url("http://127.0.0.1:11434").expect("endpoint");
        assert_eq!(endpoint.host, "127.0.0.1");
        assert_eq!(endpoint.port, 11434);
        assert_eq!(endpoint.path, "");

        let endpoint = parse_base_url("http://localhost:8080/v1/").expect("endpoint");
        assert_eq!(endpoint.host, "localhost");
        assert_eq!(endpoint.port, 8080);
        assert_eq!(endpoint.path, "/v1");

        let endpoint = parse_base_url("http://localhost").expect("endpoint");
        assert_eq!(endpoint.port, 80);
    }

    #[test]
    fn rejects_https_and_garbage() {
        assert!(matches!(
            parse_base_url("https://api.groq.com/openai/v1"),
            Err(HttpError::TlsUnsupported(_))
        ));
        assert!(matches!(
            parse_base_url("localhost:11434"),
            Err(HttpError::InvalidUrl(_))
        ));
        assert!(matches!(
            parse_base_url("http://"),
            Err(HttpError::InvalidUrl(_))
        ));
    }

    #[test]
    fn parses_status_lines() {
        assert_eq!(parse_status("HTTP/1.1 200 OK\r\n").expect("status"), 200);
        assert_eq!(parse_status("HTTP/1.0 404 Not Found").expect("status"), 404);
        assert!(parse_status("garbage").is_err());
    }
}
