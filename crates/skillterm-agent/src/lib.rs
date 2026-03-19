//! skillterm-agent: Headless agent runtime for skill generation
//!
//! This crate provides an abstraction over headless AI agents (Claude Code, Codex)
//! for generating CLI skills from man pages, web documentation, and SaaS APIs.

mod error;
mod output;
mod runtime;

pub use error::AgentError;
pub use output::AgentOutput;
pub use runtime::{AgentRuntime, AgentTask, ClaudeCodeRuntime};
