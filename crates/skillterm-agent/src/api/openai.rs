//! OpenAI-compatible Chat Completions backend.
//!
//! One implementation covers OpenAI, OpenRouter, Google Gemini (OpenAI
//! compatibility endpoint), Groq and a local Ollama server.

use async_trait::async_trait;
use serde_json::{Value, json};

use super::{http_client, post_json_with_retry};
use crate::backend::{Backend, BackendKind, Completion, CompletionRequest, Purpose, Usage};
use crate::error::AgentError;

/// A known OpenAI-compatible service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// api.openai.com
    OpenAi,
    /// openrouter.ai
    OpenRouter,
    /// Google Gemini via its OpenAI-compatible endpoint.
    Gemini,
    /// api.groq.com
    Groq,
    /// A local Ollama server.
    Ollama,
}

impl Preset {
    /// Stable identifier.
    pub fn id(self) -> &'static str {
        match self {
            Preset::OpenAi => "openai",
            Preset::OpenRouter => "openrouter",
            Preset::Gemini => "gemini",
            Preset::Groq => "groq",
            Preset::Ollama => "ollama",
        }
    }

    /// Display name.
    pub fn display_name(self) -> &'static str {
        match self {
            Preset::OpenAi => "OpenAI API",
            Preset::OpenRouter => "OpenRouter",
            Preset::Gemini => "Gemini API",
            Preset::Groq => "Groq",
            Preset::Ollama => "Ollama (local)",
        }
    }

    /// Default base URL (including the `/v1`-style prefix).
    pub fn base_url(self) -> &'static str {
        match self {
            Preset::OpenAi => "https://api.openai.com/v1",
            Preset::OpenRouter => "https://openrouter.ai/api/v1",
            Preset::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
            Preset::Groq => "https://api.groq.com/openai/v1",
            Preset::Ollama => "http://localhost:11434/v1",
        }
    }

    /// Default model for a purpose. `None` means "ask the server" (Ollama).
    pub fn default_model(self, purpose: Purpose) -> Option<&'static str> {
        match (self, purpose) {
            (Preset::OpenAi, Purpose::Generate) => Some("gpt-5"),
            (Preset::OpenAi, Purpose::Assist) => Some("gpt-5-mini"),
            (Preset::OpenRouter, _) => Some("openrouter/auto"),
            (Preset::Gemini, Purpose::Generate) => Some("gemini-pro-latest"),
            (Preset::Gemini, Purpose::Assist) => Some("gemini-flash-latest"),
            (Preset::Groq, Purpose::Generate) => Some("openai/gpt-oss-120b"),
            (Preset::Groq, Purpose::Assist) => Some("openai/gpt-oss-20b"),
            (Preset::Ollama, _) => None,
        }
    }
}

/// An OpenAI-compatible backend.
pub struct OpenAiCompatible {
    preset: Preset,
    base_url: String,
    api_key: Option<String>,
    http: reqwest::Client,
}

impl OpenAiCompatible {
    /// Create a backend for `preset`, optionally overriding its base URL.
    pub fn new(preset: Preset, api_key: Option<String>, base_url: Option<String>) -> Self {
        Self {
            preset,
            base_url: base_url
                .filter(|u| !u.trim().is_empty())
                .unwrap_or_else(|| preset.base_url().to_string())
                .trim_end_matches('/')
                .to_string(),
            api_key: api_key.filter(|k| !k.is_empty()),
            http: http_client(),
        }
    }

    /// Ollama has no universal default model; use the first one installed.
    async fn first_ollama_model(&self) -> Result<String, AgentError> {
        let root = self.base_url.trim_end_matches("/v1");
        let url = format!("{root}/api/tags");
        let resp = self
            .http
            .get(&url)
            .timeout(std::time::Duration::from_secs(5))
            .send()
            .await
            .map_err(|source| AgentError::Network {
                backend: "ollama".into(),
                source,
            })?;
        let tags: Value = resp.json().await.map_err(|source| AgentError::Network {
            backend: "ollama".into(),
            source,
        })?;
        tags.pointer("/models/0/name")
            .and_then(Value::as_str)
            .map(String::from)
            .ok_or_else(|| {
                AgentError::NotConfigured(
                    "Ollama has no models installed. Run `ollama pull <model>` or pass --model."
                        .into(),
                )
            })
    }

    pub(crate) fn request_body(&self, req: &CompletionRequest, model: &str) -> Value {
        let mut messages = Vec::new();
        if !req.system.trim().is_empty() {
            messages.push(json!({ "role": "system", "content": req.system }));
        }
        messages.push(json!({ "role": "user", "content": req.prompt }));
        let mut body = json!({ "model": model, "messages": messages });
        // OpenAI's reasoning models take max_completion_tokens; other services
        // still use max_tokens.
        let key = if self.preset == Preset::OpenAi {
            "max_completion_tokens"
        } else {
            "max_tokens"
        };
        body[key] = json!(req.max_tokens);
        body
    }
}

fn error_message(body: &Value) -> Option<String> {
    body.pointer("/error/message")
        .or_else(|| body.pointer("/0/error/message"))
        .or_else(|| body.get("error"))
        .and_then(|m| m.as_str())
        .map(String::from)
}

#[async_trait]
impl Backend for OpenAiCompatible {
    fn id(&self) -> &'static str {
        self.preset.id()
    }

    fn display_name(&self) -> &'static str {
        self.preset.display_name()
    }

    fn kind(&self) -> BackendKind {
        BackendKind::Api
    }

    fn default_model(&self, purpose: Purpose) -> Option<String> {
        self.preset.default_model(purpose).map(String::from)
    }

    async fn complete(&self, req: &CompletionRequest) -> Result<Completion, AgentError> {
        let model = match self.resolve_model(req) {
            Some(m) => m,
            None => self.first_ollama_model().await?,
        };
        let body = self.request_body(req, &model);
        let url = format!("{}/chat/completions", self.base_url);
        let resp = post_json_with_retry(
            self.preset.id(),
            || {
                let rb = self.http.post(&url).json(&body);
                match &self.api_key {
                    Some(k) => rb.bearer_auth(k),
                    None => rb,
                }
            },
            req.timeout,
            error_message,
        )
        .await?;

        let choice = resp.pointer("/choices/0").cloned().unwrap_or(Value::Null);
        match choice.get("finish_reason").and_then(Value::as_str) {
            Some("length") => return Err(AgentError::Truncated),
            Some("content_filter") => return Err(AgentError::Refused(None)),
            _ => {}
        }
        let text = choice
            .pointer("/message/content")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        if text.trim().is_empty() {
            return Err(AgentError::BadOutput {
                backend: self.preset.id().into(),
                message: "the response contained no text".into(),
            });
        }
        let usage = resp.get("usage").map(|u| Usage {
            input_tokens: u.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0),
            output_tokens: u
                .get("completion_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0),
        });
        Ok(Completion {
            text,
            model: resp
                .get("model")
                .and_then(Value::as_str)
                .map(String::from)
                .or(Some(model)),
            usage,
            cost_usd: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{body_partial_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn openai_uses_max_completion_tokens() {
        let b = OpenAiCompatible::new(Preset::OpenAi, Some("k".into()), None);
        let body = b.request_body(
            &CompletionRequest::new(Purpose::Assist, "s", "p"),
            "gpt-5-mini",
        );
        assert!(body.get("max_completion_tokens").is_some());
        assert_eq!(body["messages"][0]["role"], "system");
        let g = OpenAiCompatible::new(Preset::Groq, Some("k".into()), None);
        let body = g.request_body(&CompletionRequest::new(Purpose::Assist, "", "p"), "m");
        assert!(body.get("max_tokens").is_some());
        assert_eq!(body["messages"].as_array().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn completes_against_compatible_server() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .and(header("authorization", "Bearer sk-or"))
            .and(body_partial_json(json!({"model": "openrouter/auto"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "model": "some/model",
                "choices": [{"finish_reason": "stop", "message": {"role": "assistant", "content": "git status"}}],
                "usage": {"prompt_tokens": 5, "completion_tokens": 2}
            })))
            .mount(&server)
            .await;
        let b = OpenAiCompatible::new(
            Preset::OpenRouter,
            Some("sk-or".into()),
            Some(format!("{}/v1", server.uri())),
        );
        let out = b
            .complete(&CompletionRequest::new(Purpose::Assist, "", "status"))
            .await
            .unwrap();
        assert_eq!(out.text, "git status");
        assert_eq!(out.model.as_deref(), Some("some/model"));
    }

    #[tokio::test]
    async fn ollama_picks_first_installed_model() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/tags"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"models": [{"name": "qwen3:8b"}]})),
            )
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .and(body_partial_json(json!({"model": "qwen3:8b"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "choices": [{"finish_reason": "stop", "message": {"content": "pwd"}}]
            })))
            .mount(&server)
            .await;
        let b = OpenAiCompatible::new(Preset::Ollama, None, Some(format!("{}/v1", server.uri())));
        let out = b
            .complete(&CompletionRequest::new(Purpose::Assist, "", "where am i"))
            .await
            .unwrap();
        assert_eq!(out.text, "pwd");
    }

    #[tokio::test]
    async fn length_finish_is_truncation() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "choices": [{"finish_reason": "length", "message": {"content": "partial"}}]
            })))
            .mount(&server)
            .await;
        let b = OpenAiCompatible::new(Preset::OpenAi, Some("k".into()), Some(server.uri()));
        let err = b
            .complete(&CompletionRequest::new(Purpose::Generate, "", "x"))
            .await
            .unwrap_err();
        assert!(matches!(err, AgentError::Truncated));
    }
}
