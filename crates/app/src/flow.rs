//! Data Flow Explorer: explicit framework adapters over indexed source files.
//!
//! Only syntax that can be identified literally is recognised:
//!
//! * JavaScript/TypeScript - `app|router|server|fastify.<method>("/path", handler)`
//!   (Express and Fastify share this shape), `fetch("/path")` and
//!   `axios.<method>("/path")` client references;
//! * Python - `@app.<method>("/path")` / `@router.<method>("/path")` decorators
//!   and `@app.route("/path", ...)`, labelled FastAPI or Flask from the file's
//!   own imports.
//!
//! This is static syntax recognition, not proof of runtime execution. A route
//! handler association is inferred from the declaration that follows the
//! decorator; client references are linked to endpoints only when their path
//! matches literally. Anything else is left out and reported as a limitation.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{AppError, AppService, Result};

/// Files scanned by an unscoped flow request.
pub const MAX_FILES: usize = 2000;
/// Lines read per file (the source command truncates beyond this).
pub const MAX_LINES: usize = 50_000;
/// Endpoints and client references kept per response.
pub const MAX_ENTRIES: usize = 500;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DetectedFlow {
    /// `endpoint` or `client`.
    pub kind: String,
    pub method: String,
    pub path: String,
    pub line: u32,
    pub framework: String,
    pub handler: Option<String>,
    /// `DIRECT` for literal syntax, `INFERRED` when a framework or handler had
    /// to be guessed from context.
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FlowEndpoint {
    pub path: String,
    pub method: String,
    pub route: String,
    pub line: u32,
    pub framework: String,
    pub handler: Option<String>,
    pub confidence: String,
    /// Resolved files imported by the file that declares the endpoint.
    pub dependencies: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ClientReference {
    pub path: String,
    pub method: String,
    pub target: String,
    pub line: u32,
    /// Route of the endpoint whose path matches literally.
    pub matched_endpoint: Option<String>,
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FlowView {
    pub repository: String,
    pub files_scanned: usize,
    pub endpoints: Vec<FlowEndpoint>,
    pub clients: Vec<ClientReference>,
    pub limitations: Vec<String>,
}

/// Reads the first quoted string at or after `from`.
fn first_string(text: &str, from: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    let mut index = from;
    while index < bytes.len() && !matches!(bytes[index], b'"' | b'\'' | b'`') {
        index += 1;
    }
    if index >= bytes.len() {
        return None;
    }
    let mark = bytes[index];
    let start = index + 1;
    index = start;
    while index < bytes.len() {
        if bytes[index] == b'\\' {
            index += 2;
            continue;
        }
        if bytes[index] == mark {
            return Some((text[start..index].to_string(), index + 1));
        }
        index += 1;
    }
    None
}

/// A bare handler reference such as `listUsers`; arrow functions and inline
/// closures are not named handlers.
fn handler_name(text: &str) -> Option<String> {
    let rest = text.trim_start();
    if rest.starts_with('(') || rest.starts_with("async") || rest.starts_with("function") {
        return None;
    }
    let name: String = rest
        .chars()
        .take_while(|character| character.is_alphanumeric() || matches!(character, '_' | '.' | '$'))
        .collect();
    if name.is_empty() {
        return None;
    }
    let after = rest[name.len()..].trim_start();
    if after.is_empty() || after.starts_with(')') || after.starts_with(',') {
        Some(name)
    } else {
        None
    }
}

fn route_methods() -> &'static [&'static str] {
    &[
        "get", "post", "put", "patch", "delete", "options", "head", "all", "trace", "route",
    ]
}

/// Express/Fastify: `app.get("/x", handler)`.
fn detect_express(_path: &str, lines: &[&str]) -> Vec<DetectedFlow> {
    let mut found = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let Some((receiver, rest)) = trimmed.split_once('.') else {
            continue;
        };
        if !matches!(receiver, "app" | "router" | "server" | "fastify") {
            continue;
        }
        let Some((method, rest)) = rest.split_once('(') else {
            continue;
        };
        if !route_methods().contains(&method) {
            continue;
        }
        let Some((route, after)) = first_string(rest, 0) else {
            continue;
        };
        if !route.starts_with('/') {
            continue;
        }
        let handler = handler_name(rest[after..].trim_start_matches(','));
        found.push(DetectedFlow {
            kind: "endpoint".to_string(),
            method: if method == "all" || method == "route" {
                "ANY".to_string()
            } else {
                method.to_uppercase()
            },
            path: route,
            line: index as u32 + 1,
            framework: if receiver == "fastify" {
                "fastify"
            } else {
                "express"
            }
            .to_string(),
            handler,
            confidence: "DIRECT".to_string(),
        });
    }
    found
}

/// Python decorators: `@app.get("/x")`, `@router.post("/x")`,
/// `@app.route("/x", methods=["GET"])`. The framework comes from the imports.
fn detect_python(_path: &str, lines: &[&str]) -> Vec<DetectedFlow> {
    let text = lines.join("\n").to_lowercase();
    let framework = if text.contains("fastapi") {
        "fastapi"
    } else if text.contains("flask") {
        "flask"
    } else {
        "python"
    };
    let confidence = if framework == "python" {
        "INFERRED"
    } else {
        "DIRECT"
    };
    let mut found = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix('@') else {
            continue;
        };
        let Some((receiver, rest)) = rest.split_once('.') else {
            continue;
        };
        if !matches!(receiver, "app" | "router" | "bp" | "blueprint" | "api") {
            continue;
        }
        let Some((method, rest)) = rest.split_once('(') else {
            continue;
        };
        if !route_methods().contains(&method) {
            continue;
        }
        let Some((route, _)) = first_string(rest, 0) else {
            continue;
        };
        if !route.starts_with('/') {
            continue;
        }
        let handler = lines[index + 1..].iter().take(6).find_map(|following| {
            let following = following.trim_start();
            let definition = following
                .strip_prefix("async def ")
                .or_else(|| following.strip_prefix("def "))?;
            let name: String = definition
                .chars()
                .take_while(|character| character.is_alphanumeric() || *character == '_')
                .collect();
            if name.is_empty() {
                None
            } else {
                Some(name)
            }
        });
        let method = if method == "route" {
            "ANY".to_string()
        } else {
            method.to_uppercase()
        };
        found.push(DetectedFlow {
            kind: "endpoint".to_string(),
            method,
            path: route,
            line: index as u32 + 1,
            framework: framework.to_string(),
            handler,
            confidence: confidence.to_string(),
        });
    }
    found
}

/// Byte offset of `token` when it starts a call, not part of a longer name.
fn find_call(line: &str, token: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(offset) = line[from..].find(token) {
        let at = from + offset;
        let before = line.as_bytes().get(at.wrapping_sub(1)).copied();
        let boundary = at == 0
            || !matches!(before, Some(byte) if byte.is_ascii_alphanumeric() || byte == b'_');
        if boundary {
            return Some(at);
        }
        from = at + token.len();
    }
    None
}

/// Client references: `fetch("/api/x")`, `axios.post("/api/x")`.
fn detect_clients(lines: &[&str]) -> Vec<DetectedFlow> {
    let mut found = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let fetch_at = find_call(line, "fetch(");
        let axios_at = find_call(line, "axios.");
        let (method, rest) = match (fetch_at, axios_at) {
            (Some(at), None) => ("CALL", &line[at + "fetch(".len()..]),
            (Some(at), Some(ax)) if at < ax => ("CALL", &line[at + "fetch(".len()..]),
            (_, Some(ax)) => {
                let rest = &line[ax + "axios.".len()..];
                let Some((method, rest)) = rest.split_once('(') else {
                    continue;
                };
                if !route_methods().contains(&method) {
                    continue;
                }
                (method, rest)
            }
            (None, None) => continue,
        };
        let Some((target, _)) = first_string(rest, 0) else {
            continue;
        };
        if !target.starts_with('/') && !target.starts_with("http") {
            continue;
        }
        found.push(DetectedFlow {
            kind: "client".to_string(),
            method: if method == "CALL" {
                "CALL".to_string()
            } else {
                method.to_uppercase()
            },
            path: target,
            line: index as u32 + 1,
            framework: "javascript".to_string(),
            handler: None,
            confidence: "DIRECT".to_string(),
        });
    }
    found
}

/// The path component of a client URL, so `http://host/api/users` matches
/// the endpoint `/api/users`.
fn url_path(target: &str) -> &str {
    if let Some(rest) = target.strip_prefix("http") {
        if let Some(scheme_end) = rest.find("://") {
            let after_host = &rest[scheme_end + 3..];
            if let Some(slash) = after_host.find('/') {
                return &after_host[slash..];
            }
            return "/";
        }
    }
    target
}

fn is_javascript(language: &str) -> bool {
    matches!(language, "typescript" | "javascript" | "tsx" | "jsx")
}

fn is_python(language: &str) -> bool {
    language == "python"
}

impl AppService {
    /// Detects supported endpoints and client references, optionally for one
    /// file. Only indexed files are read, and only the supported languages.
    pub fn flow(&self, repository_id: i64, scope: Option<&str>) -> Result<FlowView> {
        let repository = self
            .database()
            .repository(repository_id)?
            .ok_or_else(|| AppError::RepositoryNotFound(repository_id.to_string()))?;
        let files = self.database().all_files(repository_id)?;
        let edges = self.database().all_edges(repository_id)?;
        let mut outgoing: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for edge in &edges {
            outgoing
                .entry(edge.source.as_str())
                .or_default()
                .push(edge.target.clone());
        }

        let selected: Vec<&crate::FileRecord> = match scope {
            Some(path) => files.iter().filter(|file| file.path == path).collect(),
            None => files
                .iter()
                .filter(|file| is_javascript(&file.language) || is_python(&file.language))
                .take(MAX_FILES)
                .collect(),
        };

        let mut endpoints = Vec::new();
        let mut clients = Vec::new();
        let mut scanned = 0usize;
        for file in selected {
            if !is_javascript(&file.language) && !is_python(&file.language) {
                continue;
            }
            let Ok(source) = self.file_source(repository_id, &file.path, MAX_LINES) else {
                continue;
            };
            scanned += 1;
            let lines: Vec<&str> = source.lines.iter().map(String::as_str).collect();
            let mut detected = if is_python(&file.language) {
                detect_python(&file.path, &lines)
            } else {
                detect_express(&file.path, &lines)
            };
            if is_javascript(&file.language) {
                detected.extend(detect_clients(&lines));
            }
            for entry in detected {
                if entry.kind == "endpoint" {
                    if endpoints.len() < MAX_ENTRIES {
                        endpoints.push(FlowEndpoint {
                            path: file.path.clone(),
                            method: entry.method,
                            route: entry.path,
                            line: entry.line,
                            framework: entry.framework,
                            handler: entry.handler,
                            confidence: entry.confidence,
                            dependencies: outgoing
                                .get(file.path.as_str())
                                .cloned()
                                .unwrap_or_default(),
                        });
                    }
                } else if clients.len() < MAX_ENTRIES {
                    clients.push(ClientReference {
                        path: file.path.clone(),
                        method: entry.method,
                        target: entry.path,
                        line: entry.line,
                        matched_endpoint: None,
                        confidence: "UNKNOWN".to_string(),
                    });
                }
            }
        }
        endpoints
            .sort_by(|left, right| left.path.cmp(&right.path).then(left.line.cmp(&right.line)));
        // Link after every file was scanned, so file order cannot hide a match.
        for client in &mut clients {
            let target = url_path(&client.target).to_string();
            if let Some(endpoint) = endpoints.iter().find(|endpoint| endpoint.route == target) {
                client.matched_endpoint = Some(endpoint.route.clone());
                client.confidence = "DIRECT".to_string();
            }
        }
        clients.sort_by(|left, right| left.path.cmp(&right.path).then(left.line.cmp(&right.line)));

        Ok(FlowView {
            repository: repository.name,
            files_scanned: scanned,
            endpoints,
            clients,
            limitations: vec![
                "Static syntax recognition only: a detected route or fetch does not prove runtime execution.".to_string(),
                "Supported now: Express/Fastify route calls, FastAPI/Flask decorators, fetch and axios client references.".to_string(),
                "Handler names are inferred from the declaration that follows a decorator or the second argument of a route call.".to_string(),
                "Client references are linked to endpoints only when the path matches literally; imported routers, prefixes and dynamic URLs stay unlinked.".to_string(),
                "Middleware chains, object-form route definitions and GraphQL are not recognised yet.".to_string(),
            ],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn express_routes_with_handlers() {
        let lines = [
            "const app = express();",
            "app.get(\"/api/users\", listUsers);",
            "router.post('/api/users', createUser);",
            "app.listen(3000);",
        ];
        let found = detect_express("server.ts", &lines);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].method, "GET");
        assert_eq!(found[0].path, "/api/users");
        assert_eq!(found[0].handler.as_deref(), Some("listUsers"));
        assert_eq!(found[1].method, "POST");
        assert_eq!(found[0].line, 2);
    }

    #[test]
    fn python_decorators_are_labelled_from_imports() {
        let fastapi = [
            "from fastapi import FastAPI",
            "app = FastAPI()",
            "@app.get(\"/items\")",
            "async def read_items():",
            "    return []",
        ];
        let found = detect_python("api.py", &fastapi);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].framework, "fastapi");
        assert_eq!(found[0].handler.as_deref(), Some("read_items"));
        assert_eq!(found[0].confidence, "DIRECT");

        let flask = [
            "from flask import Flask",
            "@app.route(\"/home\", methods=[\"GET\"])",
            "def home():",
            "    return \"ok\"",
        ];
        let found = detect_python("web.py", &flask);
        assert_eq!(found[0].framework, "flask");
        assert_eq!(found[0].method, "ANY");

        let unknown = ["@app.get(\"/x\")", "def x():", "    pass"];
        let found = detect_python("mystery.py", &unknown);
        assert_eq!(found[0].framework, "python");
        assert_eq!(found[0].confidence, "INFERRED");
    }

    #[test]
    fn client_references_and_url_matching() {
        let lines = [
            "const users = await fetch(\"/api/users\");",
            "await axios.post(\"/api/users\", body);",
            "const health = await fetch(\"http://localhost:3000/health\");",
            "const other = fetch(imageUrl);",
        ];
        let found = detect_clients(&lines);
        assert_eq!(found.len(), 3, "only literal URLs are references");
        assert_eq!(found[0].method, "CALL");
        assert_eq!(found[1].method, "POST");
        assert_eq!(url_path(&found[2].path), "/health");
    }

    #[test]
    fn non_route_text_is_ignored() {
        let lines = [
            "const app = express();",
            "app.use(express.json());",
            "console.log(\"app.get('/fake')\");",
        ];
        assert!(detect_express("server.ts", &lines).is_empty());
    }
}
