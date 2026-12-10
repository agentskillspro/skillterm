//! `skillterm generate`: write a skill from real documentation.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::Args;
use skillterm_agent::{Backend, CompletionRequest, Purpose};

use crate::app::App;
use crate::docs::{self, Sources};
use crate::prompts::{self, Bootstrap};
use crate::skill::parse_frontmatter;
use crate::{UsageError, installed, llm, paths, ui};

#[derive(Args)]
pub struct Opts {
    /// The CLI or product to write a skill for (e.g. jq, kubectl, stripe)
    pub tool: String,

    /// Skill name (default: derived from TOOL)
    #[arg(long)]
    pub name: Option<String>,

    /// Read `TOOL --help` (default when no --from-* flag is given)
    #[arg(long)]
    pub from_help: bool,

    /// Read `man TOOL` (default when no --from-* flag is given)
    #[arg(long)]
    pub from_man: bool,

    /// Read a documentation page (repeatable)
    #[arg(long, value_name = "URL")]
    pub from_url: Vec<String>,

    /// Let the model research the web (Anthropic API and Claude Code)
    #[arg(long)]
    pub from_search: bool,

    /// Extra guidance, e.g. "focus on our deploy workflow"
    #[arg(long, value_name = "TEXT")]
    pub instructions: Option<String>,

    /// Model to use (default depends on the provider)
    #[arg(short, long)]
    pub model: Option<String>,

    /// Where to write the skill [default: your agent's skills folder]
    #[arg(long, short = 'o', visible_alias = "output", value_name = "DIR")]
    pub skills_dir: Option<PathBuf>,

    /// Write into this repository's .claude/skills, to share with your team
    #[arg(long, conflicts_with = "skills_dir")]
    pub project: bool,

    /// Print the generated files instead of saving them
    #[arg(long)]
    pub dry_run: bool,

    /// Replace an existing skill with the same name
    #[arg(long)]
    pub force: bool,

    /// Re-read documentation instead of using the 7-day cache
    #[arg(long)]
    pub no_cache: bool,

    /// Only classify the tool (CLI vs SaaS, docs, auth) and print YAML
    #[arg(long)]
    pub detect_only: bool,

    /// Use bootstrap skills from this folder instead of the built-in ones
    #[arg(long, value_name = "DIR")]
    pub bootstrap_dir: Option<PathBuf>,
}

pub async fn run(app: &mut App, o: Opts) -> Result<()> {
    let name = match &o.name {
        Some(n) => n.clone(),
        None => paths::slugify(&o.tool),
    };
    // Check against the same rules the generated SKILL.md must pass, before
    // spending anything on the model.
    let problems = paths::skill_name_problems(&name);
    if name.is_empty() || !problems.is_empty() {
        return Err(UsageError(format!(
            "'{name}' can't be a skill name ({}); pass --name with lowercase letters, digits and single hyphens",
            if problems.is_empty() { "empty".to_string() } else { problems.join("; ") }
        ))
        .into());
    }

    // Decide sources. Only plain command names are executed locally.
    let local_ok = o
        .tool
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+'))
        && !o.tool.starts_with('-');
    let explicit = o.from_help || o.from_man || !o.from_url.is_empty() || o.from_search;
    let sources = Sources {
        help: local_ok && (o.from_help || !explicit),
        man: local_ok && (o.from_man || !explicit),
        urls: o.from_url.clone(),
    };
    for u in &sources.urls {
        if !(u.starts_with("http://") || u.starts_with("https://")) {
            return Err(UsageError(format!("--from-url needs an http(s) URL, got '{u}'")).into());
        }
    }

    // Check the destination before spending anything on the model.
    let target = if o.dry_run || o.detect_only {
        None
    } else {
        let dir = app.target_dir(o.skills_dir.as_deref(), o.project, true)?;
        let dest = paths::skill_dir(&dir, &name)?;
        if dest.exists() && !o.force && app.staged_for.is_none() {
            bail!(
                "a skill named '{name}' already exists at {}. Use --force to regenerate it, or --name to pick another name",
                paths::display(&dest)
            );
        }
        Some(dir)
    };

    let selected = llm::select(app.provider.as_deref(), &app.cfg)?;
    let backend = selected.backend;
    let model = llm::model_for(o.model.as_deref(), Purpose::Generate, &app.cfg);

    let spinner = ui::Spinner::start(format!("Reading documentation for {}", o.tool));
    let gathered = docs::gather(
        &o.tool,
        &sources,
        Some(&app.cache_dir()?.join("docs")),
        o.no_cache,
    )
    .await;
    spinner.stop();
    let gathered = gathered?;

    let mut web_search = o.from_search;
    if web_search && !backend.supports_web_search() {
        bail!(
            "{} can't search the web. Pass --from-url <docs page>, or use a provider that can (--provider anthropic or --provider claude-code)",
            backend.display_name()
        );
    }
    if gathered.is_empty() && !web_search {
        if backend.supports_web_search() {
            let why = if gathered.installed {
                format!("couldn't read documentation from the local {}", o.tool)
            } else {
                format!("{} isn't installed here", o.tool)
            };
            ui::note(format!(
                "{} {why}, so {} will research its documentation on the web.",
                ui::dim("•"),
                backend.display_name()
            ));
            web_search = true;
        } else if !local_ok || !gathered.installed {
            bail!(
                "'{}' isn't installed on this machine, so there is no --help or man page to read.\n\
                 Pass its documentation with --from-url <URL>, or use a provider with web search (--provider anthropic or claude-code).",
                o.tool
            );
        } else {
            bail!(
                "found '{}' but couldn't read any documentation from it. Pass --from-url <URL> to use its online docs.",
                o.tool
            );
        }
    } else if !gathered.is_empty() {
        ui::note(format!(
            "{} Read {} for {}{}",
            ui::green("✓"),
            gathered.summary(),
            o.tool,
            gathered
                .version
                .as_deref()
                .map(|v| format!(" ({v})"))
                .unwrap_or_default()
        ));
    }

    let bootstrap = Bootstrap::load(bootstrap_dir(o.bootstrap_dir.as_deref())?.as_deref());

    if o.detect_only {
        let req = CompletionRequest::new(
            Purpose::Assist,
            prompts::detect_system(&bootstrap),
            prompts::detect_user(&o.tool, &gathered),
        )
        .model(model)
        .web_search(web_search && backend.supports_web_search())
        .timeout(std::time::Duration::from_secs(180));
        let spinner = ui::Spinner::start(format!(
            "Classifying {} with {}",
            o.tool,
            backend.display_name()
        ));
        let out = backend.complete(&req).await;
        spinner.stop();
        println!("{}", strip_fences(&out?.text));
        return Ok(());
    }

    let model_label = backend
        .resolve_model(&CompletionRequest::new(Purpose::Generate, "", "").model(model.clone()));
    let spinner = ui::Spinner::start(format!(
        "Writing the {name} skill with {}{} (usually 1-3 minutes)",
        backend.display_name(),
        model_label
            .as_deref()
            .map(|m| format!(" · {m}"))
            .unwrap_or_default()
    ));
    let input = prompts::GenerateInput {
        tool: &o.tool,
        skill_name: &name,
        docs: &gathered,
        web_search,
        today: &installed::today(),
        extra: o.instructions.as_deref(),
    };
    let system = prompts::generate_system(&bootstrap);
    let req = CompletionRequest::new(
        Purpose::Generate,
        system.clone(),
        prompts::generate_user(&input),
    )
    .model(model.clone())
    .web_search(web_search);
    let result = generate_files(backend.as_ref(), &req, &name, &spinner).await;
    spinner.stop();
    let (files, completion) = result?;

    if o.dry_run {
        if ui::json() {
            ui::print_json(&serde_json::json!({
                "dry_run": true,
                "name": name,
                "files": files.iter().map(|f| serde_json::json!({"path": f.path, "content": f.content})).collect::<Vec<_>>(),
            }));
            return Ok(());
        }
        for f in &files {
            println!("=== {} ===\n{}\n", f.path, f.content.trim_end());
        }
        return Ok(());
    }

    let target = target.expect("set unless dry-run/detect-only");
    let staging = tempfile::tempdir()?;
    for f in &files {
        let p = staging.path().join(&f.path);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&p, &f.content)?;
    }
    let origin = skillterm_registry::Origin {
        kind: "generated".into(),
        location: backend.id().into(),
        id: Some(o.tool.clone()),
        version: gathered.version.clone(),
        reference: completion.model.clone().or(model_label.clone()),
        sha256: None,
        signed: false,
    };
    let dest = installed::install(
        staging.path(),
        &target,
        &name,
        Some(&origin),
        o.force || app.staged_for.is_some(),
    )?;
    if app.staged_for.is_some() {
        return super::install::report_staged(
            app,
            &name,
            &dest,
            serde_json::json!({"cost_usd": completion.cost_usd, "provider": backend.id()}),
        );
    }

    let lines: usize = files.iter().map(|f| f.content.lines().count()).sum();
    if ui::json() {
        ui::print_json(&serde_json::json!({
            "created": name,
            "path": dest.display().to_string(),
            "files": files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(),
            "lines": lines,
            "sources": gathered.sections.iter().map(|s| s.source.as_str()).collect::<Vec<_>>(),
            "tool_version": gathered.version,
            "provider": backend.id(),
            "model": completion.model.as_deref().or(model_label.as_deref()),
            "cost_usd": completion.cost_usd,
            "loaded_by": super::install::loaded_by(&dest),
        }));
        return Ok(());
    }
    println!(
        "{} Created {} {}",
        ui::green("✓"),
        ui::bold(&name),
        ui::dim(&format!(
            "({} files, {lines} lines) → {}",
            files.len(),
            paths::display(&dest)
        ))
    );
    let mut stats = Vec::new();
    if let Some(m) = completion.model.as_deref().or(model_label.as_deref()) {
        stats.push(m.to_string());
    }
    if let Some(u) = &completion.usage {
        stats.push(format!(
            "{} in / {} out tokens",
            u.input_tokens, u.output_tokens
        ));
    }
    if let Some(c) = completion.cost_usd {
        stats.push(format!("${c:.3}"));
    }
    if !stats.is_empty() {
        ui::note(ui::dim(&format!("  {}", stats.join(" · "))));
    }
    if !ui::quiet() {
        println!();
        println!(
            "  Review it:   {}",
            ui::cmd(&format!("skillterm show {name} --raw"))
        );
        println!(
            "  Use it:      ask your agent to do something with {} — it loads the skill automatically",
            o.tool
        );
        if !is_agent_dir(&target) {
            println!(
                "  {} {} isn't an agent skills folder; pass --agent claude|codex, --skills-dir <folder>, or set it with `skillterm config set skills_dir ...`",
                ui::yellow("note:"),
                paths::display(&target)
            );
        }
    }
    Ok(())
}

fn is_agent_dir(dir: &Path) -> bool {
    paths::agent_dirs().iter().any(|a| a.path == dir)
        || dir.ends_with(".claude/skills")
        || dir.ends_with(".agents/skills")
        || dir.ends_with(".codex/skills")
}

fn bootstrap_dir(flag: Option<&Path>) -> Result<Option<PathBuf>> {
    if let Some(d) = flag {
        if !d.is_dir() {
            return Err(
                UsageError(format!("--bootstrap-dir {} does not exist", d.display())).into(),
            );
        }
        return Ok(Some(d.to_path_buf()));
    }
    let home = crate::config::home_dir()?.join("bootstrap-skills");
    Ok(home.is_dir().then_some(home))
}

/// One generated file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedFile {
    /// Relative path (`SKILL.md` or `references/*.md`).
    pub path: String,
    /// Content.
    pub content: String,
}

async fn generate_files(
    backend: &dyn Backend,
    req: &CompletionRequest,
    name: &str,
    spinner: &ui::Spinner,
) -> Result<(Vec<GeneratedFile>, skillterm_agent::Completion)> {
    let first = backend
        .complete(req)
        .await
        .context("generating the skill")?;
    let (files, problems) = check_output(&first.text, name);
    if problems.is_empty() {
        return Ok((files, first));
    }
    tracing::info!(?problems, "repairing generated skill");
    spinner.set("Fixing a few problems in the generated skill");
    let mut repair = req.clone();
    repair.prompt = prompts::repair(&first.text, &problems);
    repair.web_search = false;
    let second = backend
        .complete(&repair)
        .await
        .context("repairing the skill")?;
    let (files, problems) = check_output(&second.text, name);
    if !problems.is_empty() {
        bail!(
            "the generated skill is still invalid: {}",
            problems.join("; ")
        );
    }
    Ok((files, second))
}

/// Parse the model output and list problems that must be fixed.
pub fn check_output(text: &str, name: &str) -> (Vec<GeneratedFile>, Vec<String>) {
    let mut problems = Vec::new();
    let mut files = parse_files(text, &mut problems);
    match files.iter_mut().find(|f| f.path == "SKILL.md") {
        None => problems.push("no SKILL.md file in the output".into()),
        Some(skill) => {
            skill.content = set_frontmatter_name(&skill.content, name);
            match parse_frontmatter(&skill.content) {
                Err(e) => problems.push(format!("SKILL.md frontmatter is invalid: {e:#}")),
                Ok(meta) => {
                    for w in meta.validate() {
                        if !w.contains("legacy") {
                            problems.push(format!("SKILL.md {w}"));
                        }
                    }
                }
            }
        }
    }
    (files, problems)
}

fn parse_files(text: &str, problems: &mut Vec<String>) -> Vec<GeneratedFile> {
    let mut files: Vec<GeneratedFile> = Vec::new();
    let mut current: Option<(String, Vec<&str>)> = None;
    for line in text.lines() {
        let t = line.trim();
        if let Some(path) = t
            .strip_prefix("=== FILE:")
            .and_then(|r| r.strip_suffix("==="))
        {
            if let Some((p, body)) = current.take() {
                push_file(&mut files, p, body, problems);
            }
            current = Some((path.trim().to_string(), Vec::new()));
        } else if t == "=== END FILE ===" {
            if let Some((p, body)) = current.take() {
                push_file(&mut files, p, body, problems);
            }
        } else if let Some((_, body)) = current.as_mut() {
            body.push(line);
        }
    }
    if let Some((p, body)) = current.take() {
        push_file(&mut files, p, body, problems);
    }
    if files.is_empty() && text.trim_start().starts_with("---") {
        // The model ignored the protocol but wrote a SKILL.md; accept it.
        files.push(GeneratedFile {
            path: "SKILL.md".into(),
            content: format!("{}\n", text.trim()),
        });
    }
    files
}

fn push_file(
    files: &mut Vec<GeneratedFile>,
    path: String,
    body: Vec<&str>,
    problems: &mut Vec<String>,
) {
    let path = path.trim_start_matches("./").to_string();
    let valid = path == "SKILL.md"
        || path
            .strip_prefix("references/")
            .and_then(|n| n.strip_suffix(".md"))
            .is_some_and(|n| {
                !n.is_empty()
                    && n.chars().all(|c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_'
                    })
            });
    if !valid {
        problems.push(format!(
            "'{path}' is not an allowed file path (use SKILL.md or references/<name>.md)"
        ));
        return;
    }
    if files.iter().any(|f| f.path == path) {
        return;
    }
    if files.len() >= 8 {
        problems.push("too many files; keep to SKILL.md plus at most 6 references".into());
        return;
    }
    let mut content = strip_fences(&body.join("\n"));
    content.push('\n');
    files.push(GeneratedFile { path, content });
}

/// Remove a wrapping ``` fence if the model added one.
fn strip_fences(s: &str) -> String {
    let t = s.trim();
    if let Some(rest) = t.strip_prefix("```") {
        let rest = rest.split_once('\n').map(|(_, r)| r).unwrap_or("");
        return rest
            .trim_end()
            .strip_suffix("```")
            .unwrap_or(rest)
            .trim()
            .to_string();
    }
    t.to_string()
}

/// Force the frontmatter `name:` to `name` (the directory name must match).
fn set_frontmatter_name(content: &str, name: &str) -> String {
    let Some(rest) = content.trim_start().strip_prefix("---") else {
        return content.to_string();
    };
    let Some(end) = rest.find("\n---") else {
        return content.to_string();
    };
    let (front, body) = rest.split_at(end);
    let mut found = false;
    let front: Vec<String> = front
        .lines()
        .map(|l| {
            if !found && l.starts_with("name:") {
                found = true;
                format!("name: {name}")
            } else {
                l.to_string()
            }
        })
        .collect();
    let mut front = front.join("\n");
    if !found {
        front = format!("\nname: {name}{front}");
    }
    format!("---{front}{body}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "=== FILE: SKILL.md ===\n---\nname: wrong\ndescription: Query JSON with jq. Use when filtering JSON.\n---\n# jq\nSee [filters](references/filters.md)\n=== END FILE ===\n=== FILE: references/filters.md ===\n# Filters\n=== END FILE ===\n";

    #[test]
    fn parses_protocol_and_fixes_name() {
        let (files, problems) = check_output(GOOD, "jq");
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(files.len(), 2);
        assert!(files[0].content.starts_with("---\nname: jq\n"));
    }

    #[test]
    fn reports_bad_paths_and_missing_skill() {
        let (_, problems) = check_output(
            "=== FILE: ../evil.sh ===\nrm -rf /\n=== END FILE ===\n",
            "x",
        );
        assert!(problems.iter().any(|p| p.contains("not an allowed")));
        assert!(problems.iter().any(|p| p.contains("no SKILL.md")));
    }

    #[test]
    fn missing_description_is_a_problem() {
        let (_, problems) = check_output(
            "=== FILE: SKILL.md ===\n---\nname: x\n---\nbody\n=== END FILE ===",
            "x",
        );
        assert!(problems.iter().any(|p| p.contains("description")));
    }

    #[test]
    fn accepts_bare_skill_md_and_fences() {
        let (files, problems) = check_output("---\nname: x\ndescription: d\n---\nbody", "x");
        assert!(problems.is_empty());
        assert_eq!(files[0].path, "SKILL.md");
        let fenced = "=== FILE: SKILL.md ===\n```markdown\n---\nname: x\ndescription: d\n---\nbody\n```\n=== END FILE ===";
        let (files, problems) = check_output(fenced, "x");
        assert!(problems.is_empty(), "{problems:?}");
        assert!(files[0].content.starts_with("---"));
    }

    #[test]
    fn inserts_missing_name() {
        assert_eq!(
            set_frontmatter_name("---\ndescription: d\n---\nb", "jq"),
            "---\nname: jq\ndescription: d\n---\nb"
        );
    }
}
