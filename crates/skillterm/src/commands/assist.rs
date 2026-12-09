//! `skillterm assist`: plain English (or a half-written command) to one shell
//! command, grounded in the skills you have installed.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Result, bail};
use clap::Args;
use skillterm_agent::{CompletionRequest, Purpose};

use crate::app::App;
use crate::skill::Skill;
use crate::{llm, prompts};

/// Most skill text sent with one request (keeps Ctrl+G fast and cheap).
const SKILL_BUDGET: usize = 48 * 1024;

#[derive(Args)]
pub struct Opts {
    /// What you want to do, or a partial command
    #[arg(required = true, num_args = 1.., value_name = "INPUT")]
    pub input: Vec<String>,

    /// Model to use (default: a fast model for your provider)
    #[arg(short, long)]
    pub model: Option<String>,

    /// Give up after this many seconds [default: 45]
    #[arg(long, value_name = "SECS")]
    pub timeout: Option<u64>,

    /// Read skills from this folder only
    #[arg(long, value_name = "DIR")]
    pub skills_dir: Option<PathBuf>,
}

pub async fn run(app: &App, o: Opts) -> Result<()> {
    let input = o.input.join(" ");
    if input.trim().is_empty() {
        bail!("nothing to do: type what you want, then press Ctrl+G");
    }
    let selected = llm::select(app.provider.as_deref(), &app.cfg)?;
    let dirs = app.read_dirs(o.skills_dir.as_deref())?;
    let skills = relevant_skills(&input, &dirs);
    tracing::info!(skills = ?skills.iter().map(|s| &s.0).collect::<Vec<_>>(), "assist context");

    let shell = std::env::var("SHELL")
        .ok()
        .and_then(|s| s.rsplit('/').next().map(String::from))
        .unwrap_or_else(|| {
            if cfg!(windows) {
                "powershell".into()
            } else {
                "sh".into()
            }
        });
    let timeout = o.timeout.or(app.cfg.assist.timeout_secs).unwrap_or(45);
    let req = CompletionRequest::new(
        Purpose::Assist,
        prompts::assist_system(std::env::consts::OS, &shell),
        prompts::assist_user(&input, &skills),
    )
    .model(llm::model_for(
        o.model.as_deref(),
        Purpose::Assist,
        &app.cfg,
    ))
    .timeout(Duration::from_secs(timeout));
    let out = selected.backend.complete(&req).await?;
    let command = extract_command(&out.text);
    if command.is_empty() {
        bail!("the model returned no command");
    }
    print!("{command}");
    Ok(())
}

/// Installed skills for tools mentioned in `input`: the first word, and any
/// word matching an installed skill's directory name or a `tool:` prefix.
pub fn relevant_skills(input: &str, dirs: &[PathBuf]) -> Vec<(String, String)> {
    let words: Vec<String> = input
        .split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_' || c == '.'))
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase())
        .collect();
    // Every installed skill once (first directory wins), with its frontmatter.
    let mut skills: Vec<Skill> = Vec::new();
    for dir in dirs {
        for skill in Skill::load_all(dir).unwrap_or_default() {
            if !skills.iter().any(|s| s.dir_name() == skill.dir_name()) {
                skills.push(skill);
            }
        }
    }
    skills.sort_by_key(|s| s.dir_name());

    // 1. Skills for tools named in the request.
    let named: Vec<&Skill> = skills
        .iter()
        .filter(|s| {
            let name = s.dir_name();
            words.iter().any(|w| {
                *w == name
                    || name.starts_with(&format!("{w}-"))
                    || w.starts_with(&format!("{name}-"))
            })
        })
        .collect();
    // 2. If no tool is named, the skills whose description or tags share the
    //    request's distinctive words ("pods" → kubectl), best two.
    let chosen: Vec<&Skill> = if !named.is_empty() {
        named
    } else {
        let terms: Vec<&String> = words
            .iter()
            .filter(|w| w.chars().count() >= 4 && !STOPWORDS.contains(&w.as_str()))
            .collect();
        let mut scored: Vec<(usize, &Skill)> = skills
            .iter()
            .map(|s| {
                let haystack = format!(
                    "{} {}",
                    s.metadata.description.to_lowercase(),
                    s.metadata.get_tags().join(" ").to_lowercase()
                );
                let hay_words: std::collections::HashSet<&str> = haystack
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|w| !w.is_empty())
                    .collect();
                let score = terms
                    .iter()
                    .filter(|t| {
                        hay_words.contains(t.as_str())
                            || hay_words.contains(t.trim_end_matches('s'))
                    })
                    .count();
                (score, s)
            })
            .filter(|(score, _)| *score > 0)
            .collect();
        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.dir_name().cmp(&b.1.dir_name()))
        });
        scored.into_iter().take(2).map(|(_, s)| s).collect()
    };

    let mut out = Vec::new();
    let mut used = 0usize;
    for skill in chosen {
        let Ok(body) = std::fs::read_to_string(skill.path.join("SKILL.md")) else {
            continue;
        };
        let body: String = body
            .chars()
            .take(SKILL_BUDGET.saturating_sub(used))
            .collect();
        if body.is_empty() {
            break;
        }
        used += body.len();
        out.push((skill.dir_name(), body));
    }
    out
}

/// Words too common to signal which tool a request is about.
const STOPWORDS: &[&str] = &[
    "that", "this", "with", "from", "into", "what", "when", "where", "which", "show", "list",
    "make", "find", "give", "have", "file", "files", "using", "about", "there", "their", "them",
    "then", "than", "only", "some", "more", "most", "every", "each", "should", "would", "could",
    "please", "need", "want", "running", "command", "commands", "line", "the", "and", "for", "all",
    "any",
];

/// Pull a single command out of a model reply.
pub fn extract_command(reply: &str) -> String {
    let t = reply.trim();
    // Prefer the first fenced block if present.
    if let Some(start) = t.find("```") {
        let after = &t[start + 3..];
        let after = after.split_once('\n').map(|(_, r)| r).unwrap_or("");
        let block = after.split("```").next().unwrap_or("");
        return clean_line(block);
    }
    clean_line(t)
}

fn clean_line(s: &str) -> String {
    let lines: Vec<&str> = s.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let joined = lines.join("\n");
    let one = joined.strip_prefix("$ ").unwrap_or(&joined);
    one.trim_matches('`').trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_commands() {
        assert_eq!(extract_command("ls -la"), "ls -la");
        assert_eq!(
            extract_command("```bash\nfind . -size +100M\n```"),
            "find . -size +100M"
        );
        assert_eq!(
            extract_command("Here you go:\n```\ngit status\n```\nThis shows status."),
            "git status"
        );
        assert_eq!(extract_command("$ docker ps"), "docker ps");
        assert_eq!(extract_command("`jq .`"), "jq .");
    }

    #[test]
    fn picks_relevant_skills() {
        let d = tempfile::tempdir().unwrap();
        for n in ["jq", "kubectl", "kubectl-debug", "git"] {
            std::fs::create_dir_all(d.path().join(n)).unwrap();
            std::fs::write(
                d.path().join(n).join("SKILL.md"),
                format!("---\nname: {n}\ndescription: d\n---\n{n} body"),
            )
            .unwrap();
        }
        let got = relevant_skills("kubectl get pods | jq '.items'", &[d.path().to_path_buf()]);
        let names: Vec<_> = got.iter().map(|g| g.0.as_str()).collect();
        assert_eq!(names, vec!["jq", "kubectl", "kubectl-debug"]);
        assert!(relevant_skills("make coffee", &[d.path().to_path_buf()]).is_empty());
    }

    #[test]
    fn falls_back_to_description_keywords() {
        let d = tempfile::tempdir().unwrap();
        for (n, desc) in [
            (
                "kubectl",
                "Kubernetes client: list pods, deployments and services.",
            ),
            ("ffmpeg", "Convert, cut and resize video and audio files."),
        ] {
            std::fs::create_dir_all(d.path().join(n)).unwrap();
            std::fs::write(
                d.path().join(n).join("SKILL.md"),
                format!("---\nname: {n}\ndescription: \"{desc}\"\n---\nbody"),
            )
            .unwrap();
        }
        let dirs = [d.path().to_path_buf()];
        let names = |q: &str| {
            relevant_skills(q, &dirs)
                .into_iter()
                .map(|s| s.0)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names("show pods that are not running in any namespace"),
            vec!["kubectl"]
        );
        assert_eq!(names("resize this video to 720p"), vec!["ffmpeg"]);
        assert!(names("what time is it").is_empty());
    }
}
