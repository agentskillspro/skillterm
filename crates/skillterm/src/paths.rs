//! Where skills live.
//!
//! The default target is wherever your agent will actually load skills from:
//! `~/.claude/skills` when Claude Code is set up, `~/.codex/skills` for Codex,
//! otherwise `~/.skillterm/skills`. If several agents are installed, skillterm
//! asks once (in a terminal) and remembers the answer in config.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::config;

/// A known agent skills directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentDir {
    /// Agent name for display.
    pub agent: &'static str,
    /// The skills directory.
    pub path: PathBuf,
}

/// Agent skill directories whose agent home exists on this machine.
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
            path: codex_home.join("skills"),
        });
    }
    out
}

/// skillterm's own fallback directory.
pub fn fallback_dir() -> Result<PathBuf> {
    Ok(config::home_dir()?.join("skills"))
}

/// The project skills directory: `<git root or cwd>/.claude/skills`.
pub fn project_dir() -> Result<PathBuf> {
    let cwd = std::env::current_dir().context("reading the current directory")?;
    let root = cwd
        .ancestors()
        .find(|d| d.join(".git").exists())
        .unwrap_or(&cwd)
        .to_path_buf();
    Ok(root.join(".claude").join("skills"))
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
    if let Ok(f) = fallback_dir() {
        extra.push(f);
    }
    if let Ok(p) = project_dir() {
        extra.push(p);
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
    fn skill_dir_rejects_traversal() {
        let d = Path::new("/tmp/skills");
        assert!(skill_dir(d, "../etc").is_err());
        assert!(skill_dir(d, "a/b").is_err());
        assert_eq!(skill_dir(d, "jq").unwrap(), d.join("jq"));
    }
}
