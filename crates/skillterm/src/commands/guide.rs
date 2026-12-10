//! `skillterm guide` and `skillterm setup`: make skillterm usable by agents.
//!
//! The guide is a SKILL.md compiled into the binary. `guide` prints it, so an
//! agent learns the whole tool from one command; `setup` installs it as a
//! skill where agents load skills, so they reach for skillterm on their own.

use std::path::PathBuf;

use anyhow::Result;
use clap::Args;

use crate::app::App;
use crate::paths::{self, Agent};
use crate::{installed, ui};

/// The bundled skill that teaches agents to use skillterm.
pub const SKILL: &str = include_str!("../../skills/skillterm/SKILL.md");

/// Print the agent guide.
pub fn guide() -> Result<()> {
    if ui::json() {
        ui::print_json(&serde_json::json!({ "guide": SKILL }));
    } else {
        print!("{SKILL}");
    }
    Ok(())
}

#[derive(Args)]
pub struct SetupOpts {
    /// Install for this repository (in each agent's project folder) instead of your user folders
    #[arg(long)]
    pub project: bool,

    /// Replace a copy you edited
    #[arg(long)]
    pub force: bool,

    /// Install into this folder only
    #[arg(long, value_name = "DIR")]
    pub skills_dir: Option<PathBuf>,
}

/// Install the skillterm skill for the calling agent, or for every agent on
/// this machine when a person runs it.
pub fn setup(app: &mut App, o: SetupOpts) -> Result<()> {
    let targets: Vec<(String, PathBuf)> = if let Some(d) = &o.skills_dir {
        vec![("folder".into(), d.clone())]
    } else if let Some(agent) = paths::calling_agent() {
        vec![(agent.name().into(), app.target_dir(None, o.project, true)?)]
    } else {
        let mut agents: Vec<Agent> = Vec::new();
        for a in paths::agent_dirs() {
            agents.push(if a.agent == "Claude Code" {
                Agent::Claude
            } else {
                Agent::Codex
            });
        }
        if agents.is_empty() {
            // No agent found: the shared Agent Skills folder is the best bet.
            agents.push(Agent::Agents);
        }
        agents
            .into_iter()
            .map(|a| {
                let dir = if o.project {
                    paths::project_dir(Some(a))
                } else {
                    a.user_dir()
                };
                dir.map(|d| (a.name().to_string(), d))
            })
            .collect::<Result<_>>()?
    };

    let staging = tempfile::tempdir()?;
    std::fs::write(staging.path().join("SKILL.md"), SKILL)?;
    let origin = skillterm_registry::Origin {
        kind: "bundled".into(),
        location: format!("skillterm {}", env!("CARGO_PKG_VERSION")),
        id: Some("skillterm".into()),
        version: Some(env!("CARGO_PKG_VERSION").into()),
        reference: None,
        sha256: None,
        signed: false,
    };

    let mut results = Vec::new();
    for (agent, dir) in targets {
        let existing = dir.join("skillterm");
        let edits = installed::local_changes(&existing);
        let outcome = if existing.exists() && !edits.is_empty() && !o.force {
            serde_json::json!({"agent": agent, "path": existing.display().to_string(), "action": "kept_local_changes", "changed_files": edits})
        } else {
            match installed::install(staging.path(), &dir, "skillterm", Some(&origin), true) {
                Ok(path) => {
                    serde_json::json!({"agent": agent, "path": path.display().to_string(), "action": "installed"})
                }
                Err(e) => {
                    serde_json::json!({"agent": agent, "path": existing.display().to_string(), "action": "failed", "error": format!("{e:#}")})
                }
            }
        };
        results.push(outcome);
    }

    let failed = results.iter().filter(|r| r["action"] == "failed").count();
    if ui::json() {
        ui::print_json(&serde_json::json!({ "results": results }));
    } else {
        for r in &results {
            let path = PathBuf::from(r["path"].as_str().unwrap_or_default());
            match r["action"].as_str() {
                Some("installed") => println!(
                    "{} {} can now use skillterm (skill installed at {})",
                    ui::green("✓"),
                    r["agent"].as_str().unwrap_or_default(),
                    paths::display(&path)
                ),
                Some("staged") => ui::warn(format!(
                    "{} can't be written from this sandbox; staged at {}. Finish with: {}",
                    r["intended_path"].as_str().unwrap_or_default(),
                    paths::display(&path),
                    r["finish_with"].as_str().unwrap_or_default()
                )),
                Some("kept_local_changes") => ui::warn(format!(
                    "{} has local edits; left as is (use --force to replace)",
                    paths::display(&path)
                )),
                _ => ui::warn(format!(
                    "couldn't install for {}: {}",
                    r["agent"].as_str().unwrap_or_default(),
                    r["error"].as_str().unwrap_or_default()
                )),
            }
        }
        if !ui::quiet() && failed == 0 {
            println!();
            println!(
                "Agents load new skills in their next session. Ask one to \"get a skill for <some CLI>\" to try it."
            );
        }
    }
    if failed > 0 {
        return Err(crate::Reported(crate::exit::ERROR).into());
    }
    if results.iter().any(|r| r["action"] == "staged") {
        return Err(crate::Reported(crate::exit::NEEDS_PERMISSION).into());
    }
    Ok(())
}
