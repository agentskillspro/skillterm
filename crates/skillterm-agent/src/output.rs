//! Agent output parsing and types

use serde::Deserialize;

/// Parsed output from a headless agent invocation
#[derive(Debug, Deserialize)]
pub struct AgentOutput {
    /// Type of output (always "result" for completed operations)
    #[serde(rename = "type")]
    pub output_type: String,

    /// Subtype indicating success or error
    pub subtype: String,

    /// Whether the operation resulted in an error
    pub is_error: bool,

    /// Human-readable summary of what the agent did
    pub result: String,

    /// Session ID for potential continuation
    pub session_id: String,

    /// Total cost of this invocation in USD
    #[serde(default)]
    pub total_cost_usd: f64,

    /// Wall-clock duration in milliseconds
    #[serde(default)]
    pub duration_ms: u64,

    /// API processing time in milliseconds
    #[serde(default)]
    pub duration_api_ms: u64,

    /// Number of conversation turns
    #[serde(default)]
    pub num_turns: u32,

    /// Token usage information
    #[serde(default)]
    pub usage: Option<UsageInfo>,
}

/// Token and tool usage information
#[derive(Debug, Deserialize, Default)]
pub struct UsageInfo {
    /// Input tokens consumed
    #[serde(default)]
    pub input_tokens: u64,

    /// Output tokens generated
    #[serde(default)]
    pub output_tokens: u64,

    /// Server-side tool usage counts
    #[serde(default)]
    pub server_tool_use: Option<ServerToolUse>,
}

/// Server-side tool usage counts
#[derive(Debug, Deserialize, Default)]
pub struct ServerToolUse {
    /// Number of web search requests made
    #[serde(default)]
    pub web_search_requests: u32,

    /// Number of web fetch requests made
    #[serde(default)]
    pub web_fetch_requests: u32,
}

impl AgentOutput {
    /// Check if the operation was successful
    pub fn is_success(&self) -> bool {
        !self.is_error && self.subtype == "success"
    }

    /// Get a formatted cost string
    pub fn cost_display(&self) -> String {
        format!("${:.4}", self.total_cost_usd)
    }

    /// Get a formatted duration string
    pub fn duration_display(&self) -> String {
        let seconds = self.duration_ms as f64 / 1000.0;
        format!("{:.1}s", seconds)
    }
}
