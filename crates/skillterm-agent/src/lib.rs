//! LLM backends for skillterm.
//!
//! skillterm talks to language models in two ways, behind one [`Backend`] trait:
//!
//! - **Direct APIs** with your own key: Anthropic (`ANTHROPIC_API_KEY`) and any
//!   OpenAI-compatible endpoint (OpenAI, OpenRouter, Gemini, Groq, Ollama).
//! - **Agent harnesses** you already have installed and logged in to, run
//!   headless: Claude Code, Codex, Gemini CLI, opencode and Cursor Agent, plus a
//!   custom command.
//!
//! [`detect`] picks a sensible backend automatically, so most users never
//! configure anything.

mod api;
mod backend;
mod detect;
mod error;
mod harness;

pub use backend::{Backend, BackendKind, Completion, CompletionRequest, Purpose, Usage};
pub use detect::{
    BackendOverrides, BinaryLookup, CustomCommand, Detected, EnvLookup, ProviderId, build, detect,
    detect_all,
};
pub use error::AgentError;
