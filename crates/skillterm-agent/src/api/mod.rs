//! Direct HTTP API backends.

pub mod anthropic;
pub mod openai;

use std::time::{Duration, Instant};

use crate::error::AgentError;

/// User-Agent sent on every API request.
pub(crate) const USER_AGENT: &str = concat!("skillterm/", env!("CARGO_PKG_VERSION"));

/// Maximum attempts for retryable failures (429, 5xx, 529, connection errors).
const MAX_ATTEMPTS: u32 = 4;

pub(crate) fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(10))
        .build()
        .expect("reqwest client with static configuration")
}

/// Statuses worth retrying with backoff.
fn is_retryable(status: u16) -> bool {
    matches!(status, 408 | 409 | 429 | 500 | 502 | 503 | 504 | 529)
}

/// POST `body` as JSON, retrying transient failures until `deadline`.
///
/// Returns the parsed JSON body of the first successful response, or a typed
/// error. `error_message` extracts a human-readable message from an error body.
pub(crate) async fn post_json_with_retry(
    backend: &'static str,
    request: impl Fn() -> reqwest::RequestBuilder,
    timeout: Duration,
    error_message: fn(&serde_json::Value) -> Option<String>,
) -> Result<serde_json::Value, AgentError> {
    let deadline = Instant::now() + timeout;
    let mut attempt = 0;
    loop {
        attempt += 1;
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(AgentError::Timeout(timeout));
        }
        let result = request().timeout(remaining).send().await;
        let resp = match result {
            Ok(resp) => resp,
            Err(e) if e.is_timeout() => return Err(AgentError::Timeout(timeout)),
            Err(e) if attempt < MAX_ATTEMPTS && (e.is_connect() || e.is_request()) => {
                sleep_backoff(attempt, None, deadline).await;
                continue;
            }
            Err(source) => {
                return Err(AgentError::Network {
                    backend: backend.to_string(),
                    source,
                });
            }
        };

        let status = resp.status().as_u16();
        let retry_after = resp
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok())
            .map(Duration::from_secs);
        let text = resp.text().await.map_err(|source| AgentError::Network {
            backend: backend.to_string(),
            source,
        })?;
        let json: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(
            |_| serde_json::json!({ "raw": text.chars().take(500).collect::<String>() }),
        );

        if (200..300).contains(&status) {
            return Ok(json);
        }
        if is_retryable(status) && attempt < MAX_ATTEMPTS {
            tracing::debug!(backend, status, attempt, "retrying API request");
            sleep_backoff(attempt, retry_after, deadline).await;
            continue;
        }
        let message = error_message(&json)
            .or_else(|| json.get("raw").and_then(|r| r.as_str()).map(String::from))
            .unwrap_or_else(|| "no error message".to_string());
        return Err(if status == 401 || status == 403 {
            AgentError::Auth {
                backend: backend.to_string(),
                status,
                message,
            }
        } else {
            AgentError::Api {
                backend: backend.to_string(),
                status,
                message,
            }
        });
    }
}

async fn sleep_backoff(attempt: u32, retry_after: Option<Duration>, deadline: Instant) {
    let backoff = retry_after
        .unwrap_or_else(|| Duration::from_millis(500 * 2u64.pow(attempt.saturating_sub(1))))
        .min(Duration::from_secs(30));
    let remaining = deadline.saturating_duration_since(Instant::now());
    tokio::time::sleep(backoff.min(remaining)).await;
}
