//! Choosing and building the LLM backend from flags, env and config.

use anyhow::{Result, anyhow};
use skillterm_agent::{Backend, BackendOverrides, CustomCommand, Detected, ProviderId};

use crate::config::{self, Config};

/// Build overrides (base URLs, keys, custom command) from config.
pub fn overrides(cfg: &Config) -> BackendOverrides {
    let mut o = BackendOverrides::default();
    for (name, s) in &cfg.providers {
        let Ok(id) = name.parse::<ProviderId>() else {
            continue;
        };
        if let Some(u) = &s.base_url {
            o.base_urls.insert(id, u.clone());
        }
        if let Some(k) = &s.api_key {
            o.api_keys.insert(id, k.clone());
        }
        if id == ProviderId::Custom
            && let Some(c) = &s.command
        {
            o.custom = Some(CustomCommand(c.clone()));
        }
    }
    o
}

/// The provider explicitly requested by flag, env or config (not `auto`).
pub fn requested(flag: Option<&str>, cfg: &Config) -> Result<Option<ProviderId>> {
    let raw = flag
        .map(String::from)
        .or_else(|| config::env("SKILLTERM_PROVIDER"))
        .or_else(|| cfg.provider.clone());
    match raw.as_deref().map(str::trim) {
        None | Some("") | Some("auto") => Ok(None),
        Some(p) => p.parse::<ProviderId>().map(Some).map_err(|e| anyhow!(e)),
    }
}

/// A ready backend.
pub struct Selected {
    /// The backend.
    pub backend: Box<dyn Backend>,
}

/// Pick and build a backend.
pub fn select(flag: Option<&str>, cfg: &Config) -> Result<Selected> {
    let o = overrides(cfg);
    if let Some(id) = requested(flag, cfg)? {
        let backend = skillterm_agent::build(id, &o)?;
        return Ok(Selected { backend });
    }
    match skillterm_agent::detect(&o) {
        Some(Detected { id, .. }) => Ok(Selected {
            backend: skillterm_agent::build(id, &o)?,
        }),
        None => Err(skillterm_agent::AgentError::NotConfigured(no_provider_message()).into()),
    }
}

/// The message shown when no LLM is available.
pub fn no_provider_message() -> String {
    "no LLM available. skillterm works with whatever you already have — pick one:\n\
     \n\
     \x20 • an API key:   export ANTHROPIC_API_KEY=...   (or OPENAI_API_KEY, GEMINI_API_KEY, OPENROUTER_API_KEY, GROQ_API_KEY)\n\
     \x20 • an agent CLI: Claude Code, Codex, Gemini CLI, Cursor Agent or opencode on your PATH\n\
     \x20 • local models: export OLLAMA_HOST=127.0.0.1:11434\n\
     \n\
     Commands that don't need an LLM (search, install, list, show, init) work right now."
        .to_string()
}

/// The model to use for a purpose: flag, then env, then config, then backend default.
pub fn model_for(
    flag: Option<&str>,
    purpose: skillterm_agent::Purpose,
    cfg: &Config,
) -> Option<String> {
    let (env_name, cfg_value) = match purpose {
        skillterm_agent::Purpose::Generate => ("SKILLTERM_MODEL", cfg.models.generate.clone()),
        skillterm_agent::Purpose::Assist => ("SKILLTERM_ASSIST_MODEL", cfg.models.assist.clone()),
    };
    flag.map(String::from)
        .or_else(|| config::env(env_name))
        .or(cfg_value)
}
