//! `skillterm complete`: offline completions mined from installed skills.
//!
//! Given the command line up to the cursor, suggests the next subcommand or
//! flag using the commands and options documented in the tool's skill. No LLM,
//! no network, so it is fast enough for Tab.

use std::collections::BTreeSet;
use std::path::PathBuf;

use anyhow::Result;
use clap::{Args, ValueEnum};

use crate::app::App;

#[derive(Clone, Copy, ValueEnum, PartialEq, Eq, Default)]
pub enum CompleteFormat {
    #[default]
    Plain,
    Json,
}

#[derive(Args)]
pub struct Opts {
    /// The command line (up to the cursor)
    #[arg(required_unless_present = "list_tools", allow_hyphen_values = true)]
    pub line: Option<String>,

    /// Cursor position in LINE (default: end)
    pub cursor: Option<usize>,

    /// Output format
    #[arg(long, value_enum, default_value_t = CompleteFormat::Plain)]
    pub format: CompleteFormat,

    /// Print the tools that have a skill and are on PATH (used by `init`)
    #[arg(long)]
    pub list_tools: bool,

    /// Only this skills folder
    #[arg(long, value_name = "DIR")]
    pub skills_dir: Option<PathBuf>,
}

pub fn run(app: &App, o: Opts) -> Result<()> {
    let dirs = app.read_dirs(o.skills_dir.as_deref())?;
    if o.list_tools {
        for t in tools_with_skills(&dirs) {
            println!("{t}");
        }
        return Ok(());
    }
    let line = o.line.unwrap_or_default();
    let cut = o.cursor.unwrap_or(line.len()).min(line.len());
    let mut end = cut;
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    let suggestions = complete(&line[..end], &dirs);
    match o.format {
        CompleteFormat::Plain => {
            for s in suggestions {
                println!("{s}");
            }
        }
        CompleteFormat::Json => println!("{}", serde_json::to_string(&suggestions)?),
    }
    Ok(())
}

/// Installed skill names that are also executables on PATH.
pub fn tools_with_skills(dirs: &[PathBuf]) -> Vec<String> {
    let mut out = BTreeSet::new();
    for d in dirs {
        let Ok(entries) = std::fs::read_dir(d) else {
            continue;
        };
        for e in entries.filter_map(Result::ok) {
            let name = e.file_name().to_string_lossy().to_string();
            if e.path().join("SKILL.md").is_file()
                && skillterm_registry::validate_slug(&name).is_ok()
                && which::which(&name).is_ok()
            {
                out.insert(name);
            }
        }
    }
    out.into_iter().collect()
}

/// Suggestions for `line` (text before the cursor).
pub fn complete(line: &str, dirs: &[PathBuf]) -> Vec<String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let Some(tool) = words.first() else {
        return Vec::new();
    };
    let tool = tool.rsplit('/').next().unwrap_or(tool);
    let Some(text) = skill_text(tool, dirs) else {
        return Vec::new();
    };

    // Completing the tool name itself is the shell's job.
    if words.len() == 1 && !line.ends_with(char::is_whitespace) {
        return Vec::new();
    }
    // The word being completed is empty if the line ends with whitespace.
    let (done, current) = if line.ends_with(char::is_whitespace) {
        (&words[1..], "")
    } else {
        (&words[1..words.len() - 1], *words.last().unwrap_or(&""))
    };

    let mut out: BTreeSet<String> = BTreeSet::new();
    if current.starts_with('-') {
        for flag in flags(&text) {
            if flag.starts_with(current) && !done.contains(&flag.as_str()) {
                out.insert(flag);
            }
        }
    } else {
        let positional: Vec<&str> = done
            .iter()
            .copied()
            .filter(|w| !w.starts_with('-'))
            .collect();
        for cmd in command_lines(&text, tool) {
            let toks: Vec<&str> = cmd
                .iter()
                .map(String::as_str)
                .filter(|t| !t.starts_with('-'))
                .collect();
            if toks.len() > positional.len()
                && toks[..positional.len()] == positional[..]
                && let Some(next) = toks.get(positional.len())
                && is_word(next)
                && next.starts_with(current)
            {
                out.insert(next.to_string());
            }
        }
    }
    out.into_iter().take(200).collect()
}

fn skill_text(tool: &str, dirs: &[PathBuf]) -> Option<String> {
    skillterm_registry::validate_slug(tool).ok()?;
    let dir = dirs
        .iter()
        .map(|d| d.join(tool))
        .find(|d| d.join("SKILL.md").is_file())?;
    let mut text = std::fs::read_to_string(dir.join("SKILL.md")).ok()?;
    if let Ok(refs) = std::fs::read_dir(dir.join("references")) {
        for r in refs.filter_map(Result::ok) {
            if let Ok(t) = std::fs::read_to_string(r.path()) {
                text.push('\n');
                text.push_str(&t);
            }
        }
    }
    Some(text)
}

/// Lines in code blocks or inline code that invoke `tool`, tokenised after it.
fn command_lines(text: &str, tool: &str) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let mut in_code = false;
    for raw in text.lines() {
        let l = raw.trim();
        if l.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        let candidates: Vec<&str> = if in_code {
            vec![l.trim_start_matches("$ ")]
        } else {
            l.split('`').skip(1).step_by(2).collect()
        };
        for c in candidates {
            let mut toks = c.split_whitespace();
            if toks.next() == Some(tool) {
                out.push(
                    toks.map(|t| t.trim_matches(|ch| ch == ',' || ch == ';').to_string())
                        .collect(),
                );
            }
        }
    }
    out
}

/// Every `--long` and `-s` flag mentioned.
fn flags(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for tok in text.split(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '`' | ',' | '(' | ')' | '[' | ']' | '|' | '"' | '\'' | '='
            )
    }) {
        let t = tok.trim_end_matches(['.', ':', ';']);
        let valid = if let Some(rest) = t.strip_prefix("--") {
            rest.len() > 1
                && rest.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        } else if let Some(rest) = t.strip_prefix('-') {
            rest.len() == 1 && rest.chars().all(|c| c.is_ascii_alphanumeric())
        } else {
            false
        };
        if valid {
            out.insert(t.to_string());
        }
    }
    out
}

fn is_word(t: &str) -> bool {
    t.len() > 1
        && t.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && t.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, Vec<PathBuf>) {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("kubectl/references")).unwrap();
        std::fs::write(
            d.path().join("kubectl/SKILL.md"),
            "---\nname: kubectl\ndescription: d\n---\n```bash\nkubectl get pods -n <ns> --watch\nkubectl get deployments\nkubectl logs <pod> --follow --tail=100\n```\nUse `kubectl describe pod <name>` to debug.\n",
        )
        .unwrap();
        std::fs::write(
            d.path().join("kubectl/references/more.md"),
            "```\n$ kubectl rollout status deploy/x\n```\n",
        )
        .unwrap();
        let dirs = vec![d.path().to_path_buf()];
        (d, dirs)
    }

    #[test]
    fn completes_subcommands() {
        let (_d, dirs) = fixture();
        assert_eq!(
            complete("kubectl ", &dirs),
            vec!["describe", "get", "logs", "rollout"]
        );
        assert_eq!(complete("kubectl g", &dirs), vec!["get"]);
        assert_eq!(complete("kubectl get ", &dirs), vec!["deployments", "pods"]);
        assert_eq!(complete("kubectl rollout ", &dirs), vec!["status"]);
    }

    #[test]
    fn completes_flags() {
        let (_d, dirs) = fixture();
        assert_eq!(complete("kubectl logs mypod --f", &dirs), vec!["--follow"]);
        let all = complete("kubectl get pods -", &dirs);
        assert!(all.contains(&"-n".to_string()) && all.contains(&"--watch".to_string()));
    }

    #[test]
    fn unknown_tool_or_no_space() {
        let (_d, dirs) = fixture();
        assert!(complete("nope ", &dirs).is_empty());
        assert!(complete("kubectl", &dirs).is_empty());
        assert!(complete("", &dirs).is_empty());
    }
}
