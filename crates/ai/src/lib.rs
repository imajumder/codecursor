//! AI assistant plumbing.
//!
//! CodeCursor never sends your source code to a provider. It sends a compact,
//! deterministic summary of the indexed repository (counts, paths, symbol names,
//! resolution statuses and quality findings) plus the question. Without a
//! provider the assistant still answers from the same summary using rules, so the
//! feature works fully offline.

pub mod context;
pub mod http;

use std::time::Instant;

use serde::{Deserialize, Serialize};

pub use context::{
    build_prompt, fallback_answer, ContextBundle, ContextCounts, ContextFile, ContextFinding,
    ContextImport, ContextInvestigation, ContextSymbol,
};
pub use http::{HttpError, HttpResponse};

/// Errors raised by the assistant.
#[derive(Debug, thiserror::Error)]
pub enum AiError {
    #[error("the AI assistant is disabled in settings")]
    Disabled,

    #[error(transparent)]
    Transport(#[from] HttpError),

    #[error("provider returned an unexpected response: {0}")]
    Malformed(String),

    #[error("cannot decode provider JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("{0}")]
    Invalid(String),
}

/// Supported provider kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiProvider {
    Ollama,
    OpenAiCompatible,
    Groq,
}

impl AiProvider {
    pub fn as_str(self) -> &'static str {
        match self {
            AiProvider::Ollama => "ollama",
            AiProvider::OpenAiCompatible => "openai_compatible",
            AiProvider::Groq => "groq",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "ollama" => Some(AiProvider::Ollama),
            "openai_compatible" | "openai" => Some(AiProvider::OpenAiCompatible),
            "groq" => Some(AiProvider::Groq),
            _ => None,
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            AiProvider::Ollama => "http://127.0.0.1:11434",
            AiProvider::OpenAiCompatible => "http://127.0.0.1:1234/v1",
            AiProvider::Groq => "https://api.groq.com/openai/v1",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            AiProvider::Ollama => "llama3.2",
            AiProvider::OpenAiCompatible => "local-model",
            AiProvider::Groq => "llama-3.3-70b-versatile",
        }
    }

    fn request_path(self) -> &'static str {
        match self {
            AiProvider::Ollama => "/api/chat",
            AiProvider::OpenAiCompatible | AiProvider::Groq => "/chat/completions",
        }
    }

    /// Whether the default endpoint is a local plain HTTP server.
    pub fn default_is_local(self) -> bool {
        self != AiProvider::Groq
    }
}

/// Configuration for the assistant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiConfig {
    pub enabled: bool,
    pub provider: AiProvider,
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub temperature: f32,
    pub max_tokens: u32,
    pub timeout_ms: u64,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: AiProvider::Ollama,
            base_url: AiProvider::Ollama.default_base_url().to_string(),
            model: AiProvider::Ollama.default_model().to_string(),
            api_key: None,
            temperature: 0.2,
            max_tokens: 800,
            timeout_ms: 60_000,
        }
    }
}

impl AiConfig {
    /// Local Ollama defaults with the assistant switched on.
    pub fn ollama() -> Self {
        Self {
            enabled: true,
            ..Self::default()
        }
    }

    /// Validate the configuration before it is stored.
    pub fn validate(&self) -> Result<(), AiError> {
        if self.base_url.trim().is_empty() {
            return Err(AiError::Invalid("base_url must not be empty".to_string()));
        }
        if self.model.trim().is_empty() {
            return Err(AiError::Invalid("model must not be empty".to_string()));
        }
        if !(0.0..=2.0).contains(&self.temperature) {
            return Err(AiError::Invalid(
                "temperature must be between 0 and 2".to_string(),
            ));
        }
        if self.max_tokens == 0 {
            return Err(AiError::Invalid("max_tokens must be positive".to_string()));
        }
        Ok(())
    }

    /// Replace the provider and reset the defaults that follow it.
    pub fn with_provider(mut self, provider: AiProvider) -> Self {
        self.provider = provider;
        self.base_url = provider.default_base_url().to_string();
        self.model = provider.default_model().to_string();
        self
    }
}

/// One message in a chat request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".to_string(),
            content: content.into(),
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".to_string(),
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: "assistant".to_string(),
            content: content.into(),
        }
    }
}

/// Result of a completion request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Completion {
    pub text: String,
    pub provider: String,
    pub model: String,
    pub latency_ms: u64,
}

/// Request body for the selected provider.
pub fn request_body(
    provider: AiProvider,
    config: &AiConfig,
    messages: &[ChatMessage],
) -> serde_json::Value {
    let serialized: Vec<serde_json::Value> = messages
        .iter()
        .map(|message| {
            serde_json::json!({
                "role": message.role,
                "content": message.content,
            })
        })
        .collect();
    match provider {
        AiProvider::Ollama => serde_json::json!({
            "model": config.model,
            "messages": serialized,
            "stream": false,
            "options": {
                "temperature": config.temperature,
                "num_predict": config.max_tokens,
            },
        }),
        AiProvider::OpenAiCompatible | AiProvider::Groq => serde_json::json!({
            "model": config.model,
            "messages": serialized,
            "temperature": config.temperature,
            "max_tokens": config.max_tokens,
            "stream": false,
        }),
    }
}

/// Decode the assistant text out of a provider response.
pub fn parse_response(provider: AiProvider, body: &str) -> Result<String, AiError> {
    let value: serde_json::Value = serde_json::from_str(body)?;
    let text = match provider {
        AiProvider::Ollama => value
            .get("message")
            .and_then(|message| message.get("content"))
            .and_then(|content| content.as_str()),
        AiProvider::OpenAiCompatible | AiProvider::Groq => value
            .get("choices")
            .and_then(|choices| choices.get(0))
            .and_then(|choice| choice.get("message"))
            .and_then(|message| message.get("content"))
            .and_then(|content| content.as_str()),
    };
    match text {
        Some(text) if !text.trim().is_empty() => Ok(text.trim().to_string()),
        _ => Err(AiError::Malformed(
            "response did not contain assistant text".to_string(),
        )),
    }
}

/// Client for one configured provider.
#[derive(Debug, Clone)]
pub struct AiClient {
    config: AiConfig,
}

impl AiClient {
    pub fn new(config: AiConfig) -> Result<Self, AiError> {
        config.validate()?;
        Ok(Self { config })
    }

    pub fn config(&self) -> &AiConfig {
        &self.config
    }

    /// Send a chat request. Requires an enabled configuration.
    pub fn complete(&self, messages: &[ChatMessage]) -> Result<Completion, AiError> {
        if !self.config.enabled {
            return Err(AiError::Disabled);
        }
        let url = self.config.base_url.clone();
        let path = self.config.provider.request_path();
        let body = request_body(self.config.provider, &self.config, messages).to_string();
        let mut headers: Vec<(String, String)> =
            vec![("Content-Type".to_string(), "application/json".to_string())];
        if let Some(key) = &self.config.api_key {
            if !key.is_empty() {
                headers.push(("Authorization".to_string(), format!("Bearer {}", key)));
            }
        }
        let started = Instant::now();
        let response = http::post_json(&url, path, &headers, &body, self.config.timeout_ms)?;
        if response.status >= 400 {
            return Err(AiError::Transport(HttpError::Status {
                status: response.status,
                body: truncate(&response.body, 400),
            }));
        }
        let text = parse_response(self.config.provider, &response.body)?;
        Ok(Completion {
            text,
            provider: self.config.provider.as_str().to_string(),
            model: self.config.model.clone(),
            latency_ms: started.elapsed().as_millis() as u64,
        })
    }
}

fn truncate(value: &str, limit: usize) -> String {
    if value.len() <= limit {
        return value.to_string();
    }
    let mut end = limit;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", &value[..end])
}
