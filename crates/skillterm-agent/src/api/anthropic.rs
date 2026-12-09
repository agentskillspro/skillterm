//! Anthropic Messages API backend (`POST /v1/messages`).

use async_trait::async_trait;
use serde_json::{Value, json};

use super::{http_client, post_json_with_retry};
use crate::backend::{Backend, BackendKind, Completion, CompletionRequest, Purpose, Usage};
use crate::error::AgentError;

/// Default API base URL.
pub const DEFAULT_BASE_URL: &str = "https://api.anthropic.com";
/// Model used to write skills.
pub const DEFAULT_GENERATE_MODEL: &str = "claude-opus-5-5";
/// Model used for interactive command suggestions.
pub const DEFAULT_ASSIST_MODEL: &str = "claude-haiku-4-5";

const API_VERSION: &str = "2023-06-01";
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
/// A server-side web search loop can pause; resume at most this many times.
const MAX_PAUSE_RESUMES: usize = 4;

/// How the request is authenticated.
#[derive(Debug, Clone)]
pub enum Credential {
    /// `x-api-key` header (`ANTHROPIC_API_KEY`).
    ApiKey(String),
    /// `Authorization: Bearer` (`ANTHROPIC_AUTH_TOKEN`).
    Bearer(String),
}

/// Anthropic API backend.
pub struct Anthropic {
    base_url: String,
    credential: Credential,
    http: reqwest::Client,
}

impl Anthropic {
    /// Create a backend. `base_url` of `None` uses [`DEFAULT_BASE_URL`].
    pub fn new(credential: Credential, base_url: Option<String>) -> Self {
        Self {
            base_url: base_url
                .filter(|u| !u.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_BASE_URL.to_string())
                .trim_end_matches('/')
                .to_string(),
            credential,
            http: http_client(),
        }
    }

    fn is_first_party(&self) -> bool {
        self.base_url == DEFAULT_BASE_URL
    }

    /// Build the request body for `model`. Pure, so it is unit-tested.
    pub(crate) fn request_body(
        &self,
        req: &CompletionRequest,
        model: &str,
        messages: &[Value],
    ) -> Value {
        let mut body = json!({
            "model": model,
            "max_tokens": req.max_tokens,
            "messages": messages,
        });
        if !req.system.trim().is_empty() {
            body["system"] = json!(req.system);
        }
        let current_gen = is_current_generation(model);
        if current_gen {
            // Thinking is adaptive by default on current models. Effort is the
            // cost/quality dial; Opus 5.5 defaults to medium, so set it explicitly.
            let effort = match req.purpose {
                Purpose::Generate => "medium",
                Purpose::Assist => "low",
            };
            body["output_config"] = json!({ "effort": effort });
            if self.is_first_party() {
                // Retry a safety-classifier decline on Anthropic's recommended model.
                body["fallbacks"] = json!("default");
            }
        }
        if req.web_search {
            let tool_type = if current_gen {
                "web_search_20260209"
            } else {
                "web_search_20250305"
            };
            body["tools"] = json!([{ "type": tool_type, "name": "web_search", "max_uses": 8 }]);
        }
        body
    }
}

/// Models that take `output_config.effort` and server-side fallbacks.
fn is_current_generation(model: &str) -> bool {
    [
        "claude-opus-5",
        "claude-sonnet-5",
        "claude-fable-5",
        "claude-opus-4-8",
        "claude-opus-4-7",
    ]
    .iter()
    .any(|prefix| model.starts_with(prefix))
}

fn error_message(body: &Value) -> Option<String> {
    body.pointer("/error/message")
        .and_then(|m| m.as_str())
        .map(String::from)
}

#[async_trait]
impl Backend for Anthropic {
    fn id(&self) -> &'static str {
        "anthropic"
    }

    fn display_name(&self) -> &'static str {
        "Anthropic API"
    }

    fn kind(&self) -> BackendKind {
        BackendKind::Api
    }

    fn default_model(&self, purpose: Purpose) -> Option<String> {
        Some(
            match purpose {
                Purpose::Generate => DEFAULT_GENERATE_MODEL,
                Purpose::Assist => DEFAULT_ASSIST_MODEL,
            }
            .to_string(),
        )
    }

    fn supports_web_search(&self) -> bool {
        true
    }

    async fn complete(&self, req: &CompletionRequest) -> Result<Completion, AgentError> {
        let model = self
            .resolve_model(req)
            .unwrap_or_else(|| DEFAULT_GENERATE_MODEL.to_string());
        let mut messages = vec![json!({ "role": "user", "content": req.prompt })];
        let mut text = String::new();
        let mut usage = Usage::default();
        let mut answered_by = None;

        for _ in 0..=MAX_PAUSE_RESUMES {
            let body = self.request_body(req, &model, &messages);
            let url = format!("{}/v1/messages", self.base_url);
            let uses_fallbacks = body.get("fallbacks").is_some();
            let resp = post_json_with_retry(
                "anthropic",
                || {
                    let mut rb = self
                        .http
                        .post(&url)
                        .header("anthropic-version", API_VERSION)
                        .json(&body);
                    if uses_fallbacks {
                        rb = rb.header("anthropic-beta", FALLBACK_BETA);
                    }
                    match &self.credential {
                        Credential::ApiKey(k) => rb.header("x-api-key", k),
                        Credential::Bearer(t) => rb.bearer_auth(t),
                    }
                },
                req.timeout,
                error_message,
            )
            .await?;

            usage.input_tokens += resp
                .pointer("/usage/input_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            usage.output_tokens += resp
                .pointer("/usage/output_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            answered_by = resp.get("model").and_then(Value::as_str).map(String::from);

            // Always branch on stop_reason before reading content.
            let stop_reason = resp
                .get("stop_reason")
                .and_then(Value::as_str)
                .unwrap_or("");
            match stop_reason {
                "refusal" => {
                    let category = resp
                        .pointer("/stop_details/category")
                        .and_then(Value::as_str)
                        .map(String::from);
                    return Err(AgentError::Refused(category));
                }
                "max_tokens" => return Err(AgentError::Truncated),
                _ => {}
            }

            let content = resp
                .get("content")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for block in &content {
                if block.get("type").and_then(Value::as_str) == Some("text")
                    && let Some(t) = block.get("text").and_then(Value::as_str)
                {
                    text.push_str(t);
                }
            }

            if stop_reason == "pause_turn" {
                // Server tool loop paused: send the assistant turn back to resume.
                messages.push(json!({ "role": "assistant", "content": content }));
                continue;
            }
            break;
        }

        if text.trim().is_empty() {
            return Err(AgentError::BadOutput {
                backend: "anthropic".into(),
                message: "the response contained no text".into(),
            });
        }
        Ok(Completion {
            text,
            model: answered_by.or(Some(model)),
            usage: Some(usage),
            cost_usd: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::CompletionRequest;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn backend(base: &str) -> Anthropic {
        Anthropic::new(Credential::ApiKey("sk-test".into()), Some(base.to_string()))
    }

    #[test]
    fn body_for_current_model_sets_effort_and_fallbacks() {
        let b = Anthropic::new(Credential::ApiKey("k".into()), None);
        let req = CompletionRequest::new(Purpose::Generate, "sys", "hi");
        let body = b.request_body(
            &req,
            "claude-opus-5-5",
            &[json!({"role":"user","content":"hi"})],
        );
        assert_eq!(body["output_config"]["effort"], "medium");
        assert_eq!(body["fallbacks"], "default");
        assert_eq!(body["system"], "sys");
        assert!(body.get("thinking").is_none());
    }

    #[test]
    fn body_for_haiku_has_no_effort() {
        let b = Anthropic::new(Credential::ApiKey("k".into()), None);
        let req = CompletionRequest::new(Purpose::Assist, "", "hi").web_search(true);
        let body = b.request_body(&req, "claude-haiku-4-5", &[]);
        assert!(body.get("output_config").is_none());
        assert!(body.get("system").is_none());
        assert_eq!(body["tools"][0]["type"], "web_search_20250305");
    }

    #[test]
    fn proxies_do_not_get_fallbacks() {
        let b = backend("http://localhost:9");
        let req = CompletionRequest::new(Purpose::Generate, "", "hi");
        let body = b.request_body(&req, "claude-opus-5-5", &[]);
        assert!(body.get("fallbacks").is_none());
    }

    #[tokio::test]
    async fn completes_text() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .and(header("x-api-key", "sk-test"))
            .and(header("anthropic-version", API_VERSION))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "model": "claude-haiku-4-5",
                "stop_reason": "end_turn",
                "content": [{"type": "text", "text": "ls -la"}],
                "usage": {"input_tokens": 10, "output_tokens": 3}
            })))
            .mount(&server)
            .await;
        let out = backend(&server.uri())
            .complete(&CompletionRequest::new(Purpose::Assist, "", "list files"))
            .await
            .unwrap();
        assert_eq!(out.text, "ls -la");
        assert_eq!(out.usage.unwrap().output_tokens, 3);
    }

    #[tokio::test]
    async fn refusal_is_an_error() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "stop_reason": "refusal",
                "stop_details": {"type": "refusal", "category": "cyber"},
                "content": []
            })))
            .mount(&server)
            .await;
        let err = backend(&server.uri())
            .complete(&CompletionRequest::new(Purpose::Assist, "", "x"))
            .await
            .unwrap_err();
        assert!(matches!(err, AgentError::Refused(Some(ref c)) if c == "cyber"));
    }

    #[tokio::test]
    async fn bad_key_is_auth_error() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(401).set_body_json(json!({
                "type": "error",
                "error": {"type": "authentication_error", "message": "invalid x-api-key"}
            })))
            .mount(&server)
            .await;
        let err = backend(&server.uri())
            .complete(&CompletionRequest::new(Purpose::Assist, "", "x"))
            .await
            .unwrap_err();
        assert!(err.is_auth());
        assert!(err.to_string().contains("invalid x-api-key"));
    }

    #[tokio::test]
    async fn retries_overloaded_then_succeeds() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(529).insert_header("retry-after", "0"))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "stop_reason": "end_turn",
                "content": [{"type": "text", "text": "ok"}]
            })))
            .mount(&server)
            .await;
        let out = backend(&server.uri())
            .complete(&CompletionRequest::new(Purpose::Assist, "", "x"))
            .await
            .unwrap();
        assert_eq!(out.text, "ok");
    }

    #[tokio::test]
    async fn resumes_pause_turn() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "stop_reason": "pause_turn",
                "content": [{"type": "text", "text": "part one, "}]
            })))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "stop_reason": "end_turn",
                "content": [{"type": "text", "text": "part two"}]
            })))
            .mount(&server)
            .await;
        let out = backend(&server.uri())
            .complete(&CompletionRequest::new(Purpose::Generate, "", "x").web_search(true))
            .await
            .unwrap();
        assert_eq!(out.text, "part one, part two");
    }
}
