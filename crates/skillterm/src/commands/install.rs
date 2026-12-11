//! `skillterm install`: from registries, GitHub, git or a local path.

use std::path::PathBuf;

use anyhow::{Result, anyhow};
use clap::Args;
use skillterm_registry::source::Source;
use skillterm_registry::{RegistryError, Staged, github};

use crate::app::{App, Registry};
use crate::{UsageError, config, installed, paths, ui};

#[derive(Args)]
pub struct Opts {
    /// What to install: jq, pro:slug@1.0.0, gh:owner/repo/path@ref, a .git URL, or a local path
    pub source: String,

    /// Install under a different name
    #[arg(long)]
    pub name: Option<String>,

    /// Replace an existing skill with the same name
    #[arg(long, short)]
    pub force: bool,

    /// Install into this repository's .claude/skills, to share with your team
    #[arg(long, conflicts_with = "skills_dir")]
    pub project: bool,

    /// Where to install [default: your agent's skills folder]
    #[arg(long, value_name = "DIR")]
    pub skills_dir: Option<PathBuf>,
}

pub async fn run(app: &mut App, o: Opts) -> Result<()> {
    let names = app.registry_names();
    let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let source = Source::parse(&o.source, &name_refs).map_err(|e| UsageError(e.to_string()))?;
    if let Some(n) = &o.name {
        paths::skill_dir(std::path::Path::new("."), n)?;
    }
    let target = app.target_dir(o.skills_dir.as_deref(), o.project, true)?;

    let spinner = ui::Spinner::start(format!("Fetching {}", o.source));
    let staged = fetch(app, &source, false).await;
    spinner.stop();
    let staged = staged?;

    let skill = installed::check_staged(&staged.root)?;
    let name = match &o.name {
        Some(n) => n.clone(),
        None => match &source {
            Source::Registry { name, .. } => name.clone(),
            _ => installed::install_name(&skill, None),
        },
    };
    let force = o.force || app.staged_for.is_some();
    let dest = installed::install(&staged.root, &target, &name, Some(&staged.origin), force)?;
    if app.staged_for.is_some() {
        return report_staged(
            app,
            &name,
            &dest,
            serde_json::json!({"version": staged.origin.version, "source": o.source}),
        );
    }

    let trust = trust_note(&staged.origin);
    let from = match staged.origin.kind.as_str() {
        "index" => staged.origin.location.clone(),
        "pro" => app
            .cfg
            .effective_registries()
            .into_iter()
            .find(|r| r.url.trim_end_matches('/') == staged.origin.location.trim_end_matches('/'))
            .map(|r| r.name)
            .unwrap_or_else(|| staged.origin.location.clone()),
        _ => o.source.clone(),
    };
    if ui::json() {
        ui::print_json(&serde_json::json!({
            "installed": name,
            "path": dest.display().to_string(),
            "version": staged.origin.version,
            "source": from,
            "kind": staged.origin.kind,
            "sha256_verified": sha256_verified(&staged.origin),
            "signature_verified": staged.origin.signed,
            "description": skill.metadata.description.trim(),
            "loaded_by": loaded_by(&dest),
        }));
        return Ok(());
    }
    println!(
        "{} Installed {}{} from {} → {}",
        ui::green("✓"),
        ui::bold(&name),
        staged
            .origin
            .version
            .as_deref()
            .map(|v| format!(" {v}"))
            .unwrap_or_default(),
        from,
        paths::display(&dest)
    );
    if !trust.is_empty() {
        ui::note(ui::dim(&format!("  {}", trust.join(", "))));
    }
    if !ui::quiet() {
        let desc = skill.short_description(100);
        if !desc.is_empty() {
            println!("  {}", ui::dim(&desc));
        }
    }
    Ok(())
}

/// Whether the registry gave a digest that the download was checked against.
pub fn sha256_verified(origin: &skillterm_registry::Origin) -> bool {
    origin.sha256.is_some() && matches!(origin.kind.as_str(), "index" | "pro")
}

/// What was verified about a fetched skill, for the line after "Installed".
pub fn trust_note(origin: &skillterm_registry::Origin) -> Vec<String> {
    let mut trust = Vec::new();
    if origin.signed {
        trust.push(ui::green("signature verified"));
    }
    if sha256_verified(origin) {
        trust.push("sha256 verified".to_string());
    }
    trust
}

/// Resolve and stage any source.
/// Resolve and stage any source. `require_signature` forces signed bundles
/// from AgentSkillsPro (set when updating a skill that was installed signed).
pub async fn fetch(app: &App, source: &Source, require_signature: bool) -> Result<Staged> {
    match source {
        Source::Local(p) => Ok(github::fetch_local(p)?),
        Source::Git {
            url,
            reference,
            path,
        } => {
            let (url, reference, path) = (url.clone(), reference.clone(), path.clone());
            Ok(tokio::task::spawn_blocking(move || {
                github::fetch_git(&url, reference.as_deref(), path.as_deref())
            })
            .await??)
        }
        Source::GitHub {
            owner,
            repo,
            path,
            reference,
        } => {
            let base = config::env("SKILLTERM_GITHUB_CODELOAD_URL")
                .unwrap_or_else(|| github::DEFAULT_CODELOAD_URL.to_string());
            Ok(
                github::fetch_github(&base, owner, repo, path.as_deref(), reference.as_deref())
                    .await?,
            )
        }
        Source::Registry {
            registry,
            name,
            version,
        } => {
            fetch_from_registries(
                app,
                registry.as_deref(),
                name,
                version.as_deref(),
                require_signature,
            )
            .await
        }
    }
}

async fn fetch_from_registries(
    app: &App,
    only: Option<&str>,
    name: &str,
    version: Option<&str>,
    require_signature: bool,
) -> Result<Staged> {
    let registries = app.registries()?;
    let mut errors: Vec<(String, RegistryError)> = Vec::new();
    for reg in registries
        .iter()
        .filter(|r| only.is_none_or(|o| o == r.name()))
    {
        let result = match reg {
            Registry::Index(client) => match client.load().await {
                Ok(loaded) => match loaded.index.get(name) {
                    Some(entry) if version.is_none_or(|v| v == entry.version) => {
                        client.fetch(&loaded.index, entry).await
                    }
                    Some(entry) => Err(RegistryError::NotFound(format!(
                        "{name}@{} ({} has {})",
                        version.unwrap_or_default(),
                        client.name(),
                        entry.version
                    ))),
                    None => Err(RegistryError::NotFound(name.to_string())),
                },
                Err(e) => Err(e),
            },
            Registry::Pro { client, .. } => {
                let trust = skillterm_registry::pro::Trust {
                    keys: None,
                    require_signature: require_signature || app.cfg.require_signatures(),
                };
                client.fetch(name, version, trust).await
            }
        };
        match result {
            Ok(staged) => return Ok(staged),
            Err(e) => {
                tracing::debug!(registry = reg.name(), error = %e, "not installed from this registry");
                // Anything other than "not here" is worth stopping for (integrity,
                // payment), except connectivity, where the next registry may work.
                if !matches!(e, RegistryError::NotFound(_)) && !e.is_network() {
                    return Err(anyhow!(e).context(format!("installing from {}", reg.name())));
                }
                errors.push((reg.name().to_string(), e));
            }
        }
    }
    // Every registry was unreachable: report that, not "not found".
    if !errors.is_empty() && errors.iter().all(|(_, e)| e.is_network()) {
        let (reg, e) = errors.swap_remove(0);
        return Err(anyhow!(e).context(format!("{reg} is unreachable")));
    }
    let searched = errors
        .iter()
        .map(|(r, _)| r.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    Err(anyhow!(
        "'{name}{}' isn't in {}. Search with `skillterm search {name}`, or write one from its docs with `skillterm generate {name}`",
        version.map(|v| format!("@{v}")).unwrap_or_default(),
        if searched.is_empty() {
            "any registry".to_string()
        } else {
            searched
        }
    ))
}

/// Which agents read skills from the folder containing `skill_dir`, so callers
/// (people and agents) know the skill will actually be picked up.
pub fn loaded_by(skill_dir: &std::path::Path) -> Vec<&'static str> {
    let Some(folder) = skill_dir.parent() else {
        return Vec::new();
    };
    let s = folder.to_string_lossy().replace('\\', "/");
    let mut out = Vec::new();
    if s.ends_with(".claude/skills") {
        out.push("Claude Code");
    }
    if s.ends_with(".agents/skills") {
        out.extend(["Codex", "agents that follow the Agent Skills convention"]);
    }
    if s.ends_with(".codex/skills") {
        out.push("Codex");
    }
    out
}

/// Report a skill that was staged because the agent's folders are read-only
/// in this sandbox, and exit 5 so callers notice. `extra` adds fields to the
/// JSON result (e.g. generate's cost).
pub fn report_staged(
    app: &App,
    name: &str,
    staged_path: &std::path::Path,
    mut extra: serde_json::Value,
) -> Result<()> {
    let Some(st) = &app.staged_for else {
        return Ok(());
    };
    let finish = format!(
        "skillterm install {} --agent {}",
        staged_path.display(),
        match st.agent {
            crate::paths::Agent::Claude => "claude",
            crate::paths::Agent::Codex => "codex",
            crate::paths::Agent::Gemini => "gemini",
            crate::paths::Agent::Cursor => "cursor",
            crate::paths::Agent::Opencode => "opencode",
            crate::paths::Agent::Agents => "agents",
        }
    );
    let reason = format!(
        "{}'s skills folders ({} and this project's {}) are read-only in this sandbox",
        st.agent.name(),
        paths::display(&st.intended),
        st.agent.project_subdir()
    );
    if ui::json() {
        let mut v = serde_json::json!({
            "installed": false,
            "staged": true,
            "name": name,
            "path": staged_path.display().to_string(),
            "intended_path": st.intended.join(name).display().to_string(),
            "agent": st.agent.name(),
            "reason": reason,
            "use_now": staged_path.join("SKILL.md").display().to_string(),
            "finish_with": finish,
        });
        if let (Some(obj), Some(more)) = (v.as_object_mut(), extra.as_object_mut()) {
            obj.append(more);
        }
        ui::print_json(&v);
    } else {
        ui::warn(format!("{name} is staged, not installed: {reason}."));
        println!(
            "  Use it now:   read {}",
            paths::display(&staged_path.join("SKILL.md"))
        );
        println!(
            "  Finish with:  {}  (outside the sandbox, or with approval)",
            ui::cmd(&finish)
        );
    }
    Err(crate::Reported(crate::exit::NEEDS_PERMISSION).into())
}
