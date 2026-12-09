//! Error types for LLM backends.

use std::time::Duration;
use thiserror::Error;

/// Errors from any backend.
#[derive(Error, Debug)]
pub enum AgentError {
    /// No backend could be found or built.
    #[error("{0}")]
    NotConfigured(String),

    /// The harness binary is not on PATH.
    #[error("'{0}' was not found on your PATH")]
    BinaryNotFound(String),

    /// Spawning or talking to a subprocess failed.
    #[error("failed to run {program}: {source}")]
    Process {
        /// The program that failed.
        program: String,
        /// The underlying IO error.
        source: std::io::Error,
    },

    /// A harness exited unsuccessfully.
    #[error("{program} exited with code {code}: {message}")]
    NonZeroExit {
        /// The program that failed.
        program: String,
        /// Exit code (-1 when killed by a signal).
        code: i32,
        /// Best available error text (stderr, or the error in its JSON output).
        message: String,
    },

    /// The backend produced output we could not understand.
    #[error("unexpected output from {backend}: {message}")]
    BadOutput {
        /// Backend id.
        backend: String,
        /// What was wrong.
        message: String,
    },

    /// The API rejected the credentials.
    #[error("{backend} rejected the API key (HTTP {status}): {message}")]
    Auth {
        /// Backend id.
        backend: String,
        /// HTTP status.
        status: u16,
        /// Error message from the API.
        message: String,
    },

    /// The API returned an error status.
    #[error("{backend} API error (HTTP {status}): {message}")]
    Api {
        /// Backend id.
        backend: String,
        /// HTTP status.
        status: u16,
        /// Error message from the API.
        message: String,
    },

    /// The HTTP request could not be completed.
    #[error("could not reach {backend}: {source}")]
    Network {
        /// Backend id.
        backend: String,
        /// The transport error.
        source: reqwest::Error,
    },

    /// The model declined the request.
    #[error("the model declined this request{}", .0.as_deref().map(|c| format!(" ({c})")).unwrap_or_default())]
    Refused(Option<String>),

    /// The model ran out of output tokens before finishing.
    #[error(
        "the response was cut off at the output token limit; try a smaller scope or a larger model"
    )]
    Truncated,

    /// The whole operation exceeded its time limit.
    #[error("timed out after {0:?}")]
    Timeout(Duration),
}

impl AgentError {
    /// True for errors caused by the network or the remote service being unavailable.
    pub fn is_network(&self) -> bool {
        matches!(self, AgentError::Network { .. } | AgentError::Timeout(_))
    }

    /// True for credential problems.
    pub fn is_auth(&self) -> bool {
        matches!(self, AgentError::Auth { .. })
    }
}
