//! Error types for agent operations

use thiserror::Error;

/// Errors that can occur during agent execution
#[derive(Error, Debug)]
pub enum AgentError {
    /// Agent binary not found in PATH
    #[error("Agent binary '{0}' not found. Is it installed?")]
    BinaryNotFound(String),

    /// Agent process failed to start
    #[error("Failed to start agent: {0}")]
    ProcessSpawnFailed(#[from] std::io::Error),

    /// Agent returned non-zero exit code
    #[error("Agent exited with code {code}: {stderr}")]
    NonZeroExit { code: i32, stderr: String },

    /// Failed to parse agent output as JSON
    #[error("Failed to parse agent output: {0}")]
    OutputParseFailed(#[from] serde_json::Error),

    /// Agent reported an error in its output
    #[error("Agent error: {0}")]
    AgentReportedError(String),

    /// Operation timed out
    #[error("Agent operation timed out after {0:?}")]
    Timeout(std::time::Duration),

    /// System prompt file not found
    #[error("System prompt file not found: {0}")]
    SystemPromptNotFound(String),

    /// Skill file could not be read
    #[error("Failed to read skill file: {0}")]
    SkillReadFailed(String),
}
