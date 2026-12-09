//! Configuration: `~/.skillterm/config.toml`, environment variables and flags.
//!
//! Nothing here is required. Every setting has a default that works out of the
//! box; the file only exists to pin choices.
//!
//! Precedence: command-line flag > environment variable > config file > default.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// The community registry index on GitHub.
pub const COMMUNITY_INDEX_URL: &str = skillterm_registry::index::DEFAULT_INDEX_URL;
/// The AgentSkillsPro API.
pub const PRO_URL: &str = skillterm_registry::pro::DEFAULT_URL;

/// On-disk configuration. All fields optional.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Where skills are installed and generated. Default: auto-detected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skills_dir: Option<String>,

    /// LLM provider: `auto` or a provider id (`anthropic`, `claude-code`, ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,

    /// Model overrides per task.
    #[serde(default, skip_serializing_if = "Models::is_empty")]
    pub models: Models,

    /// Per-provider settings (base_url, api_key, command).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub providers: BTreeMap<String, ProviderSettings>,

    /// Registries searched by `search` and `install`, in order.
    /// Default: the community index, then AgentSkillsPro.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registries: Option<Vec<RegistryConfig>>,

    /// Shell assist settings.
    #[serde(default, skip_serializing_if = "AssistConfig::is_empty")]
    pub assist: AssistConfig,

    /// Refuse AgentSkillsPro bundles without a valid signature, even from a
    /// server that publishes no signing keys. Default: required only when the
    /// server signs (or the skill was installed signed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub require_signatures: Option<bool>,
}

/// Model overrides.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Models {
    /// Model for `generate`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generate: Option<String>,
    /// Model for `assist` (Ctrl+G).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assist: Option<String>,
}

impl Models {
    fn is_empty(&self) -> bool {
        self.generate.is_none() && self.assist.is_none()
    }
}

/// Settings for one provider.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ProviderSettings {
    /// API base URL override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    /// API key. Prefer the provider's environment variable instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    /// For `custom`: the command to run, prompt on stdin, answer on stdout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<Vec<String>>,
}

/// A registry source.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RegistryConfig {
    /// Name used in `name:skill` and output.
    pub name: String,
    /// `index` (static index.json) or `pro` (AgentSkillsPro API).
    pub kind: RegistryKind,
    /// Index URL/path, or API base URL.
    pub url: String,
    /// For `index` registries behind authentication (e.g. a private repo's
    /// raw URL): the environment variable holding a bearer token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_env: Option<String>,
}

/// Registry kinds.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RegistryKind {
    /// A static `index.json`.
    Index,
    /// The AgentSkillsPro API.
    Pro,
}

/// Shell assist settings.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AssistConfig {
    /// Timeout in seconds for one suggestion (default 45).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u64>,
}

impl AssistConfig {
    fn is_empty(&self) -> bool {
        self.timeout_secs.is_none()
    }
}

/// The skillterm home directory: `$SKILLTERM_HOME` or `~/.skillterm`.
pub fn home_dir() -> Result<PathBuf> {
    if let Some(h) = env("SKILLTERM_HOME") {
        return Ok(PathBuf::from(h));
    }
    Ok(user_home()?.join(".skillterm"))
}

/// The user's home directory.
pub fn user_home() -> Result<PathBuf> {
    // Honour an explicit HOME everywhere (Windows' profile lookup ignores it),
    // so Git Bash users, sandboxes and tests get the home they asked for.
    if let Some(h) = env("HOME") {
        return Ok(PathBuf::from(h));
    }
    dirs::home_dir().context("could not determine your home directory; set HOME or SKILLTERM_HOME")
}

/// Read a non-empty environment variable.
pub fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// Expand a leading `~/`.
pub fn expand(path: &str) -> PathBuf {
    if let Some(rest) = path
        .strip_prefix("~/")
        .or_else(|| (path == "~").then_some(""))
        && let Ok(home) = user_home()
    {
        return home.join(rest);
    }
    PathBuf::from(path)
}

/// Default config path: `$SKILLTERM_CONFIG` or `<home>/config.toml`.
pub fn default_path() -> Result<PathBuf> {
    match env("SKILLTERM_CONFIG") {
        Some(p) => Ok(expand(&p)),
        None => Ok(home_dir()?.join("config.toml")),
    }
}

impl Config {
    /// Load from `path`; a missing file is an empty config.
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text)
                .with_context(|| format!("invalid config file {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    /// Write to `path`, creating parent directories.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let body = toml::to_string_pretty(self)?;
        let text = format!("# skillterm configuration. See `skillterm config show`.\n{body}");
        write_private(path, text.as_bytes()).with_context(|| format!("writing {}", path.display()))
    }

    /// Registries in effect, with env overrides applied.
    pub fn effective_registries(&self) -> Vec<RegistryConfig> {
        let mut regs = self.registries.clone().unwrap_or_else(|| {
            vec![
                RegistryConfig {
                    name: "community".into(),
                    kind: RegistryKind::Index,
                    url: COMMUNITY_INDEX_URL.into(),
                    token_env: None,
                },
                RegistryConfig {
                    name: "pro".into(),
                    kind: RegistryKind::Pro,
                    url: PRO_URL.into(),
                    token_env: None,
                },
            ]
        });
        for r in &mut regs {
            match r.kind {
                RegistryKind::Index if r.name == "community" => {
                    if let Some(u) = env("SKILLTERM_INDEX_URL") {
                        r.url = u;
                    }
                }
                RegistryKind::Pro => {
                    if let Some(u) = env("SKILLTERM_REGISTRY_URL") {
                        r.url = u;
                    }
                }
                _ => {}
            }
        }
        regs
    }

    /// The AgentSkillsPro API URL (first `pro` registry, or the default).
    pub fn pro_url(&self) -> String {
        self.effective_registries()
            .into_iter()
            .find(|r| r.kind == RegistryKind::Pro)
            .map(|r| r.url)
            .or_else(|| env("SKILLTERM_REGISTRY_URL"))
            .unwrap_or_else(|| PRO_URL.into())
    }

    /// Whether every AgentSkillsPro install must be signed
    /// (`require_signatures` or `SKILLTERM_REQUIRE_SIGNATURES=1`).
    pub fn require_signatures(&self) -> bool {
        env("SKILLTERM_REQUIRE_SIGNATURES")
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            || self.require_signatures.unwrap_or(false)
    }

    /// Get a dotted key for `config get`.
    pub fn get_key(&self, key: &str) -> Result<Option<String>> {
        Ok(match key {
            "skills_dir" => self.skills_dir.clone(),
            "provider" => self.provider.clone(),
            "models.generate" => self.models.generate.clone(),
            "models.assist" => self.models.assist.clone(),
            "assist.timeout_secs" => self.assist.timeout_secs.map(|v| v.to_string()),
            "require_signatures" => self.require_signatures.map(|v| v.to_string()),
            other => {
                if let Some(rest) = other.strip_prefix("providers.")
                    && let Some((p, field)) = rest.split_once('.')
                {
                    let s = self.providers.get(p);
                    return Ok(match field {
                        "base_url" => s.and_then(|s| s.base_url.clone()),
                        "api_key" => s.and_then(|s| s.api_key.as_ref().map(|_| "********".into())),
                        "command" => s.and_then(|s| s.command.as_ref().map(|c| c.join(" "))),
                        _ => anyhow::bail!("unknown key '{key}'. {}", KEYS_HELP),
                    });
                }
                anyhow::bail!("unknown key '{key}'. {}", KEYS_HELP)
            }
        })
    }

    /// Set a dotted key for `config set`. An empty value unsets it.
    pub fn set_key(&mut self, key: &str, value: &str) -> Result<()> {
        let v = (!value.trim().is_empty()).then(|| value.trim().to_string());
        match key {
            "skills_dir" => self.skills_dir = v,
            "provider" => {
                if let Some(p) = &v
                    && p != "auto"
                {
                    p.parse::<skillterm_agent::ProviderId>()
                        .map_err(anyhow::Error::msg)?;
                }
                self.provider = v;
            }
            "require_signatures" => {
                self.require_signatures = v
                    .map(|s| {
                        s.parse::<bool>()
                            .context("require_signatures must be true or false")
                    })
                    .transpose()?
            }
            "models.generate" => self.models.generate = v,
            "models.assist" => self.models.assist = v,
            "assist.timeout_secs" => {
                self.assist.timeout_secs = v
                    .map(|s| {
                        s.parse::<u64>()
                            .context("timeout must be a number of seconds")
                    })
                    .transpose()?
            }
            other => {
                let Some((p, field)) = other
                    .strip_prefix("providers.")
                    .and_then(|r| r.split_once('.'))
                else {
                    anyhow::bail!("unknown key '{key}'. {}", KEYS_HELP);
                };
                p.parse::<skillterm_agent::ProviderId>()
                    .map_err(anyhow::Error::msg)?;
                let s = self.providers.entry(p.to_string()).or_default();
                match field {
                    "base_url" => s.base_url = v,
                    "api_key" => s.api_key = v,
                    "command" => {
                        s.command = v.map(|c| c.split_whitespace().map(String::from).collect())
                    }
                    _ => anyhow::bail!("unknown key '{key}'. {}", KEYS_HELP),
                }
                if *s == ProviderSettings::default() {
                    self.providers.remove(p);
                }
            }
        }
        Ok(())
    }
}

/// Write `bytes` atomically with owner-only permissions (the file can hold
/// API keys), tightening an existing file's permissions too.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    std::io::Write::write_all(&mut tmp, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tmp.as_file()
            .set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

/// Keys accepted by `config get/set`.
pub const KEYS_HELP: &str = "Keys: skills_dir, provider, require_signatures, models.generate, models.assist, assist.timeout_secs, providers.<id>.base_url, providers.<id>.api_key, providers.<id>.command";

/// A commented starter config for `config init`.
pub const TEMPLATE: &str = r#"# skillterm configuration
#
# Everything is optional. skillterm auto-detects an LLM (API keys in your
# environment, then Claude Code, Codex, Gemini CLI, Cursor Agent or opencode on
# your PATH) and installs skills where your agent will find them.

# Where skills are written. Default: ~/.claude/skills when Claude Code is set
# up, ~/.codex/skills for Codex (you're asked once if both are), otherwise
# ~/.skillterm/skills.
# skills_dir = "~/.claude/skills"

# Pin a provider: anthropic, openai, gemini, openrouter, groq, ollama,
# claude-code, codex, gemini-cli, cursor-agent, opencode, custom.
# provider = "claude-code"

# [models]
# generate = "claude-opus-5-5"
# assist = "claude-haiku-4-5"

# [providers.ollama]
# base_url = "http://localhost:11434/v1"

# Any program that reads a prompt on stdin and prints the answer:
# [providers.custom]
# command = ["llm", "-m", "gpt-4o-mini"]

# Registries searched by `search` and `install`, in order:
# [[registries]]
# name = "community"
# kind = "index"
# url = "https://raw.githubusercontent.com/agentskillspro/skillterm-registry/main/index.json"
#
# [[registries]]
# name = "team"
# kind = "index"
# url = "~/work/team-skills/index.json"
#
# A private repo's raw URL, authenticated with a token from the environment:
# [[registries]]
# name = "team"
# kind = "index"
# url = "https://raw.githubusercontent.com/acme/agent-skills/main/index.json"
# token_env = "TEAM_SKILLS_TOKEN"
#
# [[registries]]
# name = "pro"
# kind = "pro"
# url = "https://api.agentskillspro.com"
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_parses_and_is_empty() {
        let c: Config = toml::from_str(TEMPLATE).unwrap();
        assert_eq!(c, Config::default());
    }

    #[test]
    fn get_set_roundtrip() {
        let mut c = Config::default();
        c.set_key("provider", "claude").unwrap();
        c.set_key("models.assist", "haiku").unwrap();
        c.set_key("providers.custom.command", "llm -m x").unwrap();
        assert!(c.set_key("provider", "nope").is_err());
        assert!(c.set_key("bogus", "1").is_err());
        let text = toml::to_string_pretty(&c).unwrap();
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(
            back.get_key("models.assist").unwrap().as_deref(),
            Some("haiku")
        );
        assert_eq!(
            back.get_key("providers.custom.command").unwrap().as_deref(),
            Some("llm -m x")
        );
        let mut c = back;
        c.set_key("providers.custom.command", "").unwrap();
        assert!(c.providers.is_empty());
    }

    #[test]
    fn unknown_fields_rejected() {
        assert!(toml::from_str::<Config>("bogus = 1").is_err());
    }

    #[test]
    fn default_registries() {
        let regs = Config::default().effective_registries();
        assert_eq!(regs[0].name, "community");
        assert_eq!(regs[1].kind, RegistryKind::Pro);
    }
}
