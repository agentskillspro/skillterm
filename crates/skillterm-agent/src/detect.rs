//! Provider identifiers, auto-detection and construction.
//!
//! Detection order (first available wins):
//! 1. API keys in the environment: Anthropic, OpenAI, Gemini, OpenRouter, Groq.
//! 2. Agent CLIs on PATH: Claude Code, Codex, Gemini CLI, Cursor Agent, opencode.
//! 3. A local Ollama server, when `OLLAMA_HOST` is set.
//!
//! API keys come first because a direct API call is the fastest option for the
//! interactive Ctrl+G flow; users who prefer their agent subscription can pin a
//! provider in config or with `--provider`.

use std::collections::HashMap;
use std::fmt;
use std::str::FromStr;

use crate::api::anthropic::{Anthropic, Credential};
use crate::api::openai::{OpenAiCompatible, Preset};
use crate::backend::Backend;
use crate::error::AgentError;
use crate::harness::{Custom, Harness, HarnessKind};

/// Every backend skillterm can use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProviderId {
    /// Anthropic API.
    Anthropic,
    /// OpenAI API.
    OpenAi,
    /// Gemini API.
    Gemini,
    /// OpenRouter.
    OpenRouter,
    /// Groq.
    Groq,
    /// Local Ollama.
    Ollama,
    /// Claude Code CLI.
    ClaudeCode,
    /// Codex CLI.
    Codex,
    /// Gemini CLI.
    GeminiCli,
    /// Cursor Agent CLI.
    CursorAgent,
    /// opencode CLI.
    OpenCode,
    /// A user-defined command.
    Custom,
}

impl ProviderId {
    /// All providers in detection order.
    pub const ALL: [ProviderId; 12] = [
        ProviderId::Anthropic,
        ProviderId::OpenAi,
        ProviderId::Gemini,
        ProviderId::OpenRouter,
        ProviderId::Groq,
        ProviderId::ClaudeCode,
        ProviderId::Codex,
        ProviderId::GeminiCli,
        ProviderId::CursorAgent,
        ProviderId::OpenCode,
        ProviderId::Ollama,
        ProviderId::Custom,
    ];

    /// Canonical name used in config and `--provider`.
    pub fn as_str(self) -> &'static str {
        match self {
            ProviderId::Anthropic => "anthropic",
            ProviderId::OpenAi => "openai",
            ProviderId::Gemini => "gemini",
            ProviderId::OpenRouter => "openrouter",
            ProviderId::Groq => "groq",
            ProviderId::Ollama => "ollama",
            ProviderId::ClaudeCode => "claude-code",
            ProviderId::Codex => "codex",
            ProviderId::GeminiCli => "gemini-cli",
            ProviderId::CursorAgent => "cursor-agent",
            ProviderId::OpenCode => "opencode",
            ProviderId::Custom => "custom",
        }
    }

    /// Human-readable name.
    pub fn display_name(self) -> &'static str {
        match self {
            ProviderId::ClaudeCode => HarnessKind::ClaudeCode.display_name(),
            ProviderId::Codex => HarnessKind::Codex.display_name(),
            ProviderId::GeminiCli => HarnessKind::GeminiCli.display_name(),
            ProviderId::CursorAgent => HarnessKind::CursorAgent.display_name(),
            ProviderId::OpenCode => HarnessKind::OpenCode.display_name(),
            ProviderId::Custom => "Custom command",
            ProviderId::Anthropic => "Anthropic API",
            other => other
                .preset()
                .map(Preset::display_name)
                .unwrap_or("unknown"),
        }
    }

    /// True for direct-API providers.
    pub fn is_api(self) -> bool {
        matches!(
            self,
            ProviderId::Anthropic
                | ProviderId::OpenAi
                | ProviderId::Gemini
                | ProviderId::OpenRouter
                | ProviderId::Groq
                | ProviderId::Ollama
        )
    }

    /// How to enable this provider, shown when nothing is configured.
    pub fn setup_hint(self) -> String {
        match self {
            ProviderId::Anthropic => "export ANTHROPIC_API_KEY=...".into(),
            ProviderId::OpenAi => "export OPENAI_API_KEY=...".into(),
            ProviderId::Gemini => "export GEMINI_API_KEY=...".into(),
            ProviderId::OpenRouter => "export OPENROUTER_API_KEY=...".into(),
            ProviderId::Groq => "export GROQ_API_KEY=...".into(),
            ProviderId::Ollama => {
                "run `ollama serve` and export OLLAMA_HOST=127.0.0.1:11434".into()
            }
            ProviderId::Custom => "set [providers.custom] command = [...] in config.toml".into(),
            other => other
                .harness()
                .map(|h| h.install_hint().to_string())
                .unwrap_or_default(),
        }
    }

    fn preset(self) -> Option<Preset> {
        match self {
            ProviderId::OpenAi => Some(Preset::OpenAi),
            ProviderId::Gemini => Some(Preset::Gemini),
            ProviderId::OpenRouter => Some(Preset::OpenRouter),
            ProviderId::Groq => Some(Preset::Groq),
            ProviderId::Ollama => Some(Preset::Ollama),
            _ => None,
        }
    }

    fn harness(self) -> Option<HarnessKind> {
        match self {
            ProviderId::ClaudeCode => Some(HarnessKind::ClaudeCode),
            ProviderId::Codex => Some(HarnessKind::Codex),
            ProviderId::GeminiCli => Some(HarnessKind::GeminiCli),
            ProviderId::CursorAgent => Some(HarnessKind::CursorAgent),
            ProviderId::OpenCode => Some(HarnessKind::OpenCode),
            _ => None,
        }
    }

    /// Environment variables holding this provider's API key, in priority order.
    fn key_vars(self) -> &'static [&'static str] {
        match self {
            ProviderId::Anthropic => &["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"],
            ProviderId::OpenAi => &["OPENAI_API_KEY"],
            ProviderId::Gemini => &["GEMINI_API_KEY", "GOOGLE_API_KEY"],
            ProviderId::OpenRouter => &["OPENROUTER_API_KEY"],
            ProviderId::Groq => &["GROQ_API_KEY"],
            _ => &[],
        }
    }

    fn base_url_var(self) -> Option<&'static str> {
        match self {
            ProviderId::Anthropic => Some("ANTHROPIC_BASE_URL"),
            ProviderId::OpenAi => Some("OPENAI_BASE_URL"),
            _ => None,
        }
    }
}

impl fmt::Display for ProviderId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ProviderId {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let id = match s.trim().to_ascii_lowercase().as_str() {
            "anthropic" | "claude-api" => ProviderId::Anthropic,
            "openai" => ProviderId::OpenAi,
            "gemini" | "google" => ProviderId::Gemini,
            "openrouter" => ProviderId::OpenRouter,
            "groq" => ProviderId::Groq,
            "ollama" => ProviderId::Ollama,
            "claude" | "claude-code" | "claudecode" => ProviderId::ClaudeCode,
            "codex" => ProviderId::Codex,
            "gemini-cli" => ProviderId::GeminiCli,
            "cursor" | "cursor-agent" => ProviderId::CursorAgent,
            "opencode" => ProviderId::OpenCode,
            "custom" => ProviderId::Custom,
            other => {
                let names: Vec<_> = ProviderId::ALL.iter().map(|p| p.as_str()).collect();
                return Err(format!(
                    "unknown provider '{other}'. Choose one of: {}",
                    names.join(", ")
                ));
            }
        };
        Ok(id)
    }
}

/// A user-defined command provider: `[program, args...]`, prompt on stdin.
#[derive(Debug, Clone, Default)]
pub struct CustomCommand(pub Vec<String>);

/// Environment variable lookup.
pub type EnvLookup = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;
/// Executable lookup on PATH.
pub type BinaryLookup = Box<dyn Fn(&str) -> Option<std::path::PathBuf> + Send + Sync>;

/// Settings that override environment-based defaults, usually from config.toml.
#[derive(Default)]
pub struct BackendOverrides {
    /// API base URL per provider.
    pub base_urls: HashMap<ProviderId, String>,
    /// API key per provider (prefer env vars; this exists for config files).
    pub api_keys: HashMap<ProviderId, String>,
    /// The custom command, if configured.
    pub custom: Option<CustomCommand>,
    /// Environment lookup. `None` reads the process environment.
    pub env: Option<EnvLookup>,
    /// PATH lookup for harness binaries. `None` uses `which`.
    pub find_binary: Option<BinaryLookup>,
}

impl BackendOverrides {
    fn var(&self, name: &str) -> Option<String> {
        let v = match &self.env {
            Some(f) => f(name),
            None => std::env::var(name).ok(),
        };
        v.filter(|v| !v.trim().is_empty())
    }

    fn binary(&self, name: &str) -> Option<std::path::PathBuf> {
        match &self.find_binary {
            Some(f) => f(name),
            None => which::which(name).ok(),
        }
    }

    fn api_key(&self, id: ProviderId) -> Option<(String, &'static str)> {
        for var in id.key_vars() {
            if let Some(v) = self.var(var) {
                return Some((v, var));
            }
        }
        self.api_keys
            .get(&id)
            .filter(|k| !k.is_empty())
            .map(|k| (k.clone(), "config.toml"))
    }

    fn base_url(&self, id: ProviderId) -> Option<String> {
        if let Some(u) = self.base_urls.get(&id) {
            return Some(u.clone());
        }
        if id == ProviderId::Ollama {
            return self.var("OLLAMA_HOST").map(|h| {
                let h = h.trim_end_matches('/');
                let h = if h.starts_with("http") {
                    h.to_string()
                } else {
                    format!("http://{h}")
                };
                format!("{h}/v1")
            });
        }
        id.base_url_var().and_then(|v| self.var(v))
    }
}

/// The outcome of checking one provider.
#[derive(Debug, Clone)]
pub struct Detected {
    /// The provider.
    pub id: ProviderId,
    /// Whether it can be used right now.
    pub available: bool,
    /// Why (e.g. "ANTHROPIC_API_KEY is set", "found /usr/bin/claude").
    pub reason: String,
}

/// Check one provider without building it.
fn check(id: ProviderId, o: &BackendOverrides) -> Detected {
    let (available, reason) = if let Some(h) = id.harness() {
        match o.binary(h.binary()) {
            Some(path) => (true, format!("found {}", path.display())),
            None => (false, format!("`{}` not on PATH", h.binary())),
        }
    } else {
        match id {
            ProviderId::Ollama => match o.base_url(id) {
                Some(url) => (true, format!("OLLAMA_HOST → {url}")),
                None => (false, "OLLAMA_HOST not set".into()),
            },
            ProviderId::Custom => match &o.custom {
                Some(c) if !c.0.is_empty() => (true, format!("command `{}`", c.0.join(" "))),
                _ => (false, "not configured".into()),
            },
            _ => match o.api_key(id) {
                Some((_, "config.toml")) => (true, "key in config.toml".into()),
                Some((_, source)) => (true, format!("{source} is set")),
                None => (false, format!("{} not set", id.key_vars().join(" / "))),
            },
        }
    };
    Detected {
        id,
        available,
        reason,
    }
}

/// Check every provider (for `skillterm doctor`).
pub fn detect_all(o: &BackendOverrides) -> Vec<Detected> {
    ProviderId::ALL.iter().map(|id| check(*id, o)).collect()
}

/// The first available provider, if any.
pub fn detect(o: &BackendOverrides) -> Option<Detected> {
    ProviderId::ALL
        .iter()
        .map(|id| check(*id, o))
        .find(|d| d.available)
}

/// Build a backend for `id`.
pub fn build(id: ProviderId, o: &BackendOverrides) -> Result<Box<dyn Backend>, AgentError> {
    if let Some(kind) = id.harness() {
        let path = o.binary(kind.binary()).ok_or_else(|| {
            AgentError::NotConfigured(format!(
                "{} (`{}`) is not installed. Install it with: {}",
                kind.display_name(),
                kind.binary(),
                kind.install_hint()
            ))
        })?;
        return Ok(Box::new(Harness::with_binary(kind, path)));
    }
    match id {
        ProviderId::Custom => {
            let cmd = o.custom.clone().unwrap_or_default();
            Ok(Box::new(Custom::new(cmd.0)?))
        }
        ProviderId::Anthropic => {
            let (key, var) = o.api_key(id).ok_or_else(|| missing_key(id))?;
            let credential = if var == "ANTHROPIC_AUTH_TOKEN" {
                Credential::Bearer(key)
            } else {
                Credential::ApiKey(key)
            };
            Ok(Box::new(Anthropic::new(credential, o.base_url(id))))
        }
        ProviderId::Ollama => Ok(Box::new(OpenAiCompatible::new(
            Preset::Ollama,
            None,
            o.base_url(id),
        ))),
        other => {
            let preset = other
                .preset()
                .expect("remaining providers are OpenAI-compatible");
            let (key, _) = o.api_key(other).ok_or_else(|| missing_key(other))?;
            Ok(Box::new(OpenAiCompatible::new(
                preset,
                Some(key),
                o.base_url(other),
            )))
        }
    }
}

fn missing_key(id: ProviderId) -> AgentError {
    AgentError::NotConfigured(format!(
        "{} needs an API key: {}",
        id.display_name(),
        id.setup_hint()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overrides(vars: &[(&'static str, &'static str)], bins: &[&'static str]) -> BackendOverrides {
        let vars: HashMap<&str, &str> = vars.iter().copied().collect();
        let bins: Vec<&str> = bins.to_vec();
        BackendOverrides {
            env: Some(Box::new(move |k| vars.get(k).map(|v| v.to_string()))),
            find_binary: Some(Box::new(move |b| {
                bins.contains(&b)
                    .then(|| std::path::PathBuf::from(format!("/usr/bin/{b}")))
            })),
            ..Default::default()
        }
    }

    #[test]
    fn nothing_available() {
        assert!(detect(&overrides(&[], &[])).is_none());
    }

    #[test]
    fn api_key_beats_harness() {
        let d = detect(&overrides(&[("OPENAI_API_KEY", "sk")], &["claude"])).unwrap();
        assert_eq!(d.id, ProviderId::OpenAi);
        assert_eq!(d.reason, "OPENAI_API_KEY is set");
    }

    #[test]
    fn harness_detected_when_no_keys() {
        let d = detect(&overrides(&[], &["codex", "opencode"])).unwrap();
        assert_eq!(d.id, ProviderId::Codex);
        assert!(build(d.id, &overrides(&[], &["codex"])).is_ok());
    }

    #[test]
    fn ollama_host_normalized() {
        let o = overrides(&[("OLLAMA_HOST", "127.0.0.1:11434")], &[]);
        let d = detect(&o).unwrap();
        assert_eq!(d.id, ProviderId::Ollama);
        assert_eq!(
            o.base_url(ProviderId::Ollama).unwrap(),
            "http://127.0.0.1:11434/v1"
        );
    }

    #[test]
    fn build_reports_missing_key_and_binary() {
        let o = overrides(&[], &[]);
        let err = build(ProviderId::Anthropic, &o).err().unwrap();
        assert!(err.to_string().contains("ANTHROPIC_API_KEY"));
        let err = build(ProviderId::ClaudeCode, &o).err().unwrap();
        assert!(
            err.to_string()
                .contains("npm install -g @anthropic-ai/claude-code")
        );
    }

    #[test]
    fn parses_aliases() {
        assert_eq!(
            "claude".parse::<ProviderId>().unwrap(),
            ProviderId::ClaudeCode
        );
        assert_eq!(
            "Cursor".parse::<ProviderId>().unwrap(),
            ProviderId::CursorAgent
        );
        assert!(
            "nope"
                .parse::<ProviderId>()
                .unwrap_err()
                .contains("claude-code")
        );
        for id in ProviderId::ALL {
            assert_eq!(id.as_str().parse::<ProviderId>().unwrap(), id);
        }
    }
}
