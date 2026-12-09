//! The [`Backend`] trait and the request/response types shared by every backend.

use async_trait::async_trait;
use std::time::Duration;

use crate::error::AgentError;

/// What a completion is for. Backends pick different default models per purpose:
/// a strong model for writing skills, a fast one for interactive command help.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Writing a SKILL.md and its references (quality matters more than latency).
    Generate,
    /// Turning plain English into a shell command (latency matters most).
    Assist,
}

/// Whether a backend calls an HTTP API directly or drives an installed agent CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    /// Direct HTTP API call with the user's own key.
    Api,
    /// A headless agent CLI subprocess (Claude Code, Codex, ...).
    Harness,
}

/// A single-turn completion request.
#[derive(Debug, Clone)]
pub struct CompletionRequest {
    /// System instructions.
    pub system: String,
    /// The user prompt.
    pub prompt: String,
    /// Model override. `None` uses the backend default for [`Purpose`].
    pub model: Option<String>,
    /// What the completion is for.
    pub purpose: Purpose,
    /// Output token ceiling (API backends only).
    pub max_tokens: u32,
    /// Wall-clock limit for the whole call, including retries.
    pub timeout: Duration,
    /// Allow the model to search the web, when the backend supports it.
    pub web_search: bool,
}

impl CompletionRequest {
    /// A request with defaults appropriate for `purpose`.
    pub fn new(purpose: Purpose, system: impl Into<String>, prompt: impl Into<String>) -> Self {
        let (max_tokens, timeout) = match purpose {
            Purpose::Generate => (16_000, Duration::from_secs(600)),
            Purpose::Assist => (1_024, Duration::from_secs(45)),
        };
        Self {
            system: system.into(),
            prompt: prompt.into(),
            model: None,
            purpose,
            max_tokens,
            timeout,
            web_search: false,
        }
    }

    /// Set the model override.
    pub fn model(mut self, model: Option<String>) -> Self {
        self.model = model.filter(|m| !m.trim().is_empty());
        self
    }

    /// Enable or disable web search.
    pub fn web_search(mut self, on: bool) -> Self {
        self.web_search = on;
        self
    }

    /// Override the timeout.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// The system prompt and user prompt joined, for backends that take a
    /// single text input.
    pub fn combined_prompt(&self) -> String {
        if self.system.trim().is_empty() {
            self.prompt.clone()
        } else {
            format!(
                "<instructions>\n{}\n</instructions>\n\n{}",
                self.system.trim(),
                self.prompt
            )
        }
    }
}

/// Token usage, when the backend reports it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Usage {
    /// Input tokens.
    pub input_tokens: u64,
    /// Output tokens.
    pub output_tokens: u64,
}

/// The result of a completion.
#[derive(Debug, Clone)]
pub struct Completion {
    /// The model's final text.
    pub text: String,
    /// The model that answered, when known.
    pub model: Option<String>,
    /// Token usage, when reported.
    pub usage: Option<Usage>,
    /// Cost in USD, when the backend reports it (Claude Code does).
    pub cost_usd: Option<f64>,
}

/// An LLM backend.
#[async_trait]
pub trait Backend: Send + Sync {
    /// Stable identifier, e.g. `anthropic` or `claude-code`.
    fn id(&self) -> &'static str;

    /// Human-readable name, e.g. `Anthropic API` or `Claude Code`.
    fn display_name(&self) -> &'static str;

    /// API or harness.
    fn kind(&self) -> BackendKind;

    /// The model used when the request does not name one. `None` means the
    /// harness picks its own default.
    fn default_model(&self, purpose: Purpose) -> Option<String>;

    /// Whether [`CompletionRequest::web_search`] is honoured.
    fn supports_web_search(&self) -> bool {
        false
    }

    /// Run a completion.
    async fn complete(&self, req: &CompletionRequest) -> Result<Completion, AgentError>;

    /// The model that will be used for `req`.
    fn resolve_model(&self, req: &CompletionRequest) -> Option<String> {
        req.model
            .clone()
            .or_else(|| self.default_model(req.purpose))
    }
}
