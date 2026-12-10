//! Where skills live.
//!
//! The default target is wherever the agent that will use the skill actually
//! loads skills from:
//!
//! - **Run by an agent** (detected from its environment, or `--agent` /
//!   `SKILLTERM_AGENT`): that agent's skills folder, e.g. `~/.agents/skills`
//!   for Codex or `~/.claude/skills` for Claude Code. If a sandbox makes it
//!   unwritable, the agent's project folder (`.agents/skills`,
//!   `.claude/skills`) in the current repository is used instead.
//! - **Run by a person**: `skills_dir` from config, else the folder of the
//!   agent installed on this machine (asked once if there are several), else
//!   `~/.skillterm/skills`.
//!
//! `--skills-dir` and `SKILLTERM_SKILLS_DIR` always win.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context, Result, bail};

use crate::config;

/// A coding agent that reads Agent Skills.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Agent {
    /// Claude Code (`~/.claude/skills`, `.claude/skills`).
    #[value(alias = "claude-code")]
    Claude,
    /// Codex CLI (`~/.agents/skills`, `.agents/skills`).
    Codex,
    /// Gemini CLI.
    #[value(alias = "gemini-cli")]
    Gemini,
    /// Cursor Agent.
    #[value(alias = "cursor-agent")]
    Cursor,
    /// opencode.
    Opencode,
    /// Any agent that follows the Agent Skills folder convention.
    #[value(alias = "generic")]
    Agents,
}

impl Agent {
    /// Display name.
    pub fn name(self) -> &'static str {
        match self {
            Agent::Claude => "Claude Code",
            Agent::Codex => "Codex",
            Agent::Gemini => "Gemini CLI",
            Agent::Cursor => "Cursor Agent",
            Agent::Opencode => "opencode",
            Agent::Agents => "Agent Skills",
        }
    }

    /// The user-level skills folder this agent reads.
    pub fn user_dir(self) -> Result<PathBuf> {
        let home = config::user_home()?;
        Ok(match self {
            Agent::Claude => config::env("CLAUDE_CONFIG_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".claude"))
                .join("skills"),
            // The cross-agent Agent Skills location, read by Codex and others.
            _ => home.join(".agents").join("skills"),
        })
    }

    /// The project-level skills folder, relative to the repository root.
    pub fn project_subdir(self) -> &'static str {
        match self {
            Agent::Claude => ".claude/skills",
            _ => ".agents/skills",
        }
    }
}

static AGENT_FLAG: OnceLock<Agent> = OnceLock::new();

/// Record `--agent` (called once at startup).
pub fn set_agent_flag(agent: Option<Agent>) {
    if let Some(a) = agent {
        let _ = AGENT_FLAG.set(a);
    }
}

/// The agent skillterm is working for: `--agent`, `SKILLTERM_AGENT`, or the
/// agent whose process is running skillterm. Markers are checked innermost
/// first, because nested agents inherit their parent's environment.
pub fn calling_agent() -> Option<Agent> {
    if let Some(a) = AGENT_FLAG.get() {
        return Some(*a);
    }
    if let Some(v) = config::env("SKILLTERM_AGENT") {
        use clap::ValueEnum;
        return Agent::from_str(&v, true).ok();
    }
    calling_agent_from(config::env)
}

fn calling_agent_from(var: impl Fn(&str) -> Option<String>) -> Option<Agent> {
    let has = |k: &str| var(k).is_some();
    if has("CODEX_THREAD_ID") || has("CODEX_TOOL_CALL_ID") || has("CODEX_SESSION_ID") {
        return Some(Agent::Codex);
    }
    if has("GEMINI_CLI") {
        return Some(Agent::Gemini);
    }
    if has("CURSOR_AGENT") {
        return Some(Agent::Cursor);
    }
    if has("OPENCODE") {
        return Some(Agent::Opencode);
    }
    if has("CLAUDECODE") || var("AI_AGENT").is_some_and(|v| v.starts_with("claude")) {
        return Some(Agent::Claude);
    }
    // A generic marker some agents set: follow the shared convention.
    var("AI_AGENT").map(|_| Agent::Agents)
}

/// A known agent skills directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentDir {
    /// Agent name for display.
    pub agent: &'static str,
    /// The skills directory.
    pub path: PathBuf,
}

/// Skills folders of the agents installed on this machine.
pub fn agent_dirs() -> Vec<AgentDir> {
    let Ok(home) = config::user_home() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let claude_home = config::env("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".claude"));
    if claude_home.is_dir() {
        out.push(AgentDir {
            agent: "Claude Code",
            path: claude_home.join("skills"),
        });
    }
    let codex_home = config::env("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".codex"));
    if codex_home.is_dir() {
        out.push(AgentDir {
            agent: "Codex",
            path: home.join(".agents").join("skills"),
        });
    }
    out
}

/// skillterm's own fallback directory.
pub fn fallback_dir() -> Result<PathBuf> {
    Ok(config::home_dir()?.join("skills"))
}

/// The repository root (nearest `.git` upwards) or the current directory.
fn project_root() -> Result<PathBuf> {
    let cwd = std::env::current_dir().context("reading the current directory")?;
    Ok(cwd
        .ancestors()
        .find(|d| d.join(".git").exists())
        .unwrap_or(&cwd)
        .to_path_buf())
}

/// The project skills folder for `agent` (default: the calling agent, else
/// Claude Code's `.claude/skills`).
pub fn project_dir(agent: Option<Agent>) -> Result<PathBuf> {
    let agent = agent.or_else(calling_agent).unwrap_or(Agent::Claude);
    Ok(project_root()?.join(agent.project_subdir()))
}

/// True when skills can be written to `dir` (creating it if needed). Agent
/// sandboxes often allow writes only inside the workspace.
pub fn writable(dir: &Path) -> bool {
    std::fs::create_dir_all(dir).is_ok() && tempfile::tempfile_in(dir).is_ok()
}

/// How the target directory was chosen, for `doctor` and the quickstart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// `--skills-dir` or `--project`.
    Flag,
    /// `SKILLTERM_SKILLS_DIR`.
    Env,
    /// `skills_dir` in config.
    Config,
    /// Run by an agent: its skills folder.
    Calling(Agent),
    /// The only agent directory present.
    Agent(&'static str),
    /// Several agents present and no choice made yet; the first is used.
    Ambiguous(Vec<AgentDir>),
    /// No agent found.
    Fallback,
}

/// Resolve the directory skills are written to (without prompting).
pub fn resolve_target(flag: Option<&Path>, cfg: &config::Config) -> Result<(PathBuf, Choice)> {
    if let Some(p) = flag {
        return Ok((p.to_path_buf(), Choice::Flag));
    }
    if let Some(p) = config::env("SKILLTERM_SKILLS_DIR") {
        return Ok((config::expand(&p), Choice::Env));
    }
    // An agent running skillterm needs skills where *it* reads them, even if a
    // person configured a different folder for their own use.
    if let Some(agent) = calling_agent() {
        return Ok((agent.user_dir()?, Choice::Calling(agent)));
    }
    if let Some(p) = &cfg.skills_dir {
        return Ok((config::expand(p), Choice::Config));
    }
    let agents = agent_dirs();
    match agents.as_slice() {
        [] => Ok((fallback_dir()?, Choice::Fallback)),
        [one] => Ok((one.path.clone(), Choice::Agent(one.agent))),
        many => Ok((many[0].path.clone(), Choice::Ambiguous(many.to_vec()))),
    }
}

/// Every directory skills may be read from: the target first, then other agent
/// directories and the fallback, de-duplicated and existing only.
pub fn read_dirs(target: &Path) -> Vec<PathBuf> {
    let mut out = vec![target.to_path_buf()];
    let mut extra: Vec<PathBuf> = agent_dirs().into_iter().map(|a| a.path).collect();
    if let Ok(home) = config::user_home() {
        // Codex also reads its legacy folder.
        extra.push(
            config::env("CODEX_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".codex"))
                .join("skills"),
        );
    }
    if let Ok(f) = fallback_dir() {
        extra.push(f);
    }
    if let Ok(root) = project_root() {
        extra.push(root.join(".claude/skills"));
        extra.push(root.join(".agents/skills"));
    }
    for d in extra {
        if d.is_dir() && !out.iter().any(|o| same_dir(o, &d)) {
            out.push(d);
        }
    }
    out
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Validate a skill name and join it onto `dir`. Every command that turns a
/// user-supplied name into a path goes through here.
pub fn skill_dir(dir: &Path, name: &str) -> Result<PathBuf> {
    if skillterm_registry::validate_slug(name).is_err() {
        bail!("'{name}' is not a valid skill name. Use lowercase letters, digits, '-', '_' or '.'");
    }
    Ok(dir.join(name))
}

/// Turn a tool name like `Redis CLI` or `aws s3` into a valid skill name.
pub fn slugify(name: &str) -> String {
    // Agent Skills names: lowercase letters, digits and single hyphens, at
    // most 64 characters, no leading or trailing hyphen.
    let mut out = String::new();
    for c in name.trim().chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out: String = out.chars().take(64).collect();
    out.trim_end_matches('-').to_string()
}

/// Problems with `name` as an Agent Skills name (the same rules generated
/// SKILL.md files are validated against). Empty when valid.
pub fn skill_name_problems(name: &str) -> Vec<String> {
    let mut meta = crate::skill::SkillMetadata::default();
    meta.name = name.to_string();
    meta.description = "-".into();
    meta.validate()
        .into_iter()
        .filter(|p| p.contains("name"))
        .collect()
}

/// Display a path with `~` for the home directory.
pub fn display(p: &Path) -> String {
    if let Ok(home) = config::user_home()
        && let Ok(rest) = p.strip_prefix(&home)
    {
        return format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display());
    }
    p.display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(slugify("Redis CLI"), "redis-cli");
        assert_eq!(slugify("aws s3"), "aws-s3");
        assert_eq!(slugify("--weird//name--"), "weird-name");
        assert_eq!(slugify("node.js"), "node-js");
        assert_eq!(slugify("python3.11"), "python3-11");
        assert_eq!(slugify("foo_bar"), "foo-bar");
        assert_eq!(slugify(&"a".repeat(80)).len(), 64);
        for n in ["python3.11", "foo_bar", "--x--", "Redis CLI"] {
            assert!(skill_name_problems(&slugify(n)).is_empty(), "{n}");
        }
        assert!(!skill_name_problems("foo_bar").is_empty());
    }

    #[test]
    fn detects_the_innermost_agent() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| v.to_string())
            }
        };
        assert_eq!(calling_agent_from(env(&[])), None);
        assert_eq!(
            calling_agent_from(env(&[("CLAUDECODE", "1")])),
            Some(Agent::Claude)
        );
        assert_eq!(
            calling_agent_from(env(&[("AI_AGENT", "claude-code_2-1-292_agent")])),
            Some(Agent::Claude)
        );
        // Codex launched from Claude Code inherits Claude's variables.
        assert_eq!(
            calling_agent_from(env(&[("CLAUDECODE", "1"), ("CODEX_THREAD_ID", "t")])),
            Some(Agent::Codex)
        );
        assert_eq!(
            calling_agent_from(env(&[("AI_AGENT", "other")])),
            Some(Agent::Agents)
        );
        assert_eq!(Agent::Codex.project_subdir(), ".agents/skills");
        assert_eq!(Agent::Claude.project_subdir(), ".claude/skills");
    }

    #[test]
    fn skill_dir_rejects_traversal() {
        let d = Path::new("/tmp/skills");
        assert!(skill_dir(d, "../etc").is_err());
        assert!(skill_dir(d, "a/b").is_err());
        assert_eq!(skill_dir(d, "jq").unwrap(), d.join("jq"));
    }
}
