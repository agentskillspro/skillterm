//! `skillterm doctor`: everything skillterm depends on, checked in one go.

use std::time::{Duration, Instant};

use anyhow::Result;
use clap::Args;
use serde_json::json;

use crate::app::{App, Registry};
use crate::skill::Skill;
use crate::{auth, config, llm, paths, ui};

#[derive(Args)]
pub struct Opts {
    /// Output JSON
    #[arg(long)]
    pub json: bool,

    /// Skip network checks
    #[arg(long)]
    pub offline: bool,
}

pub async fn run(app: &App, o: Opts) -> Result<()> {
    let mut tips: Vec<String> = Vec::new();

    // Skills folders.
    let (target, choice) = paths::resolve_target(None, &app.cfg)?;
    let dirs = paths::read_dirs(&target);
    let folders: Vec<(String, usize, bool)> = dirs
        .iter()
        .map(|d| {
            (
                paths::display(d),
                Skill::load_all(d).map(|s| s.len()).unwrap_or(0),
                d == &target,
            )
        })
        .collect();
    if let paths::Choice::Ambiguous(_) = choice {
        tips.push(format!(
            "Several agents are installed. Pick where skills go: {}",
            ui::cmd("skillterm config set skills_dir ~/.claude/skills")
        ));
    }

    // LLM providers.
    let overrides = llm::overrides(&app.cfg);
    let providers = skillterm_agent::detect_all(&overrides);
    let requested = llm::requested(app.provider.as_deref(), &app.cfg);
    let active = match &requested {
        Ok(Some(id)) => match providers.iter().find(|d| d.id == *id) {
            // A pinned provider that can't run is a problem, not "active".
            Some(d) if !d.available => {
                tips.push(format!(
                    "{} is selected in your settings but isn't available ({}). {} — or run `skillterm config set provider auto`",
                    id.display_name(),
                    d.reason,
                    id.setup_hint()
                ));
                None
            }
            _ => Some((id.to_string(), "selected in settings".to_string())),
        },
        Ok(None) => skillterm_agent::detect(&overrides).map(|d| (d.id.to_string(), d.reason)),
        Err(e) => {
            tips.push(format!("Invalid provider setting: {e}"));
            None
        }
    };
    if active.is_none() {
        tips.push("No LLM found: export ANTHROPIC_API_KEY=... or install Claude Code/Codex to use generate and Ctrl+G".into());
    }

    // Registries.
    let mut registries = Vec::new();
    for reg in app.registries()? {
        let (url, status) = if o.offline {
            (registry_url(&reg), "skipped".to_string())
        } else {
            check_registry(&reg).await
        };
        registries.push((reg.name().to_string(), url, status));
    }

    // Login and shell.
    let login = if config::env("SKILLTERM_TOKEN").is_some() {
        "SKILLTERM_TOKEN set".to_string()
    } else if auth::load().is_some() {
        "logged in".to_string()
    } else {
        "not logged in (optional)".to_string()
    };
    let shell = std::env::var("SHELL")
        .ok()
        .and_then(|s| s.rsplit('/').next().map(String::from));
    let hooked = shell.as_deref().and_then(rc_file).map(|rc| {
        std::fs::read_to_string(&rc)
            .map(|t| t.contains("skillterm init"))
            .unwrap_or(false)
    });
    if hooked == Some(false)
        && let Some(sh) = &shell
    {
        let line = if sh == "fish" {
            "skillterm init fish | source".to_string()
        } else {
            format!("eval \"$(skillterm init {sh})\"")
        };
        tips.push(format!(
            "Enable Ctrl+G and skill-powered Tab: add {} to {}",
            ui::cmd(&line),
            rc_file(sh).map(|p| paths::display(&p)).unwrap_or_default()
        ));
    }

    if o.json {
        let v = json!({
            "version": env!("CARGO_PKG_VERSION"),
            "config": { "path": app.cfg_path.display().to_string(), "exists": app.cfg_path.exists() },
            "skills": {
                "target": target.display().to_string(),
                "target_reason": super::config_cmd::describe_choice(&choice),
                "folders": folders.iter().map(|(p, n, t)| json!({"path": p, "skills": n, "target": t})).collect::<Vec<_>>(),
            },
            "llm": {
                "active": active.as_ref().map(|(id, why)| json!({"provider": id, "reason": why})),
                "providers": providers.iter().map(|d| json!({"id": d.id.as_str(), "available": d.available, "reason": d.reason})).collect::<Vec<_>>(),
            },
            "registries": registries.iter().map(|(n, u, s)| json!({"name": n, "url": u, "status": s})).collect::<Vec<_>>(),
            "login": login,
            "shell": { "name": shell, "integrated": hooked },
            "tips": tips,
        });
        println!("{}", serde_json::to_string_pretty(&v)?);
        return Ok(());
    }

    println!("{} {}", ui::bold("skillterm"), env!("CARGO_PKG_VERSION"));
    println!();
    println!("{}", ui::bold("Skills"));
    for (p, n, t) in &folders {
        let tag = if *t {
            format!(
                "  {}",
                ui::dim(&format!(
                    "← new skills go here ({})",
                    super::config_cmd::describe_choice(&choice)
                ))
            )
        } else {
            String::new()
        };
        println!(
            "  {} {p} {}{tag}",
            ui::mark(true),
            ui::dim(&format!("({n} skills)"))
        );
    }
    println!();
    println!("{}", ui::bold("LLM"));
    match &active {
        Some((id, why)) => println!(
            "  {} using {} {}",
            ui::green("●"),
            ui::bold(id),
            ui::dim(&format!("({why})"))
        ),
        None => println!("  {} none available", ui::red("●")),
    }
    for d in providers.iter().filter(|d| d.available) {
        println!(
            "  {} {:<13} {}",
            ui::mark(true),
            d.id.as_str(),
            ui::dim(&d.reason)
        );
    }
    let missing: Vec<&str> = providers
        .iter()
        .filter(|d| !d.available)
        .map(|d| d.id.as_str())
        .collect();
    if !missing.is_empty() {
        println!(
            "  {}",
            ui::dim(&format!(
                "also supported: {} (`skillterm doctor --json` for details)",
                missing.join(", ")
            ))
        );
    }
    println!();
    println!("{}", ui::bold("Registries"));
    for (name, url, status) in &registries {
        let ok = status.starts_with("ok");
        println!(
            "  {} {:<10} {} {}",
            ui::mark(ok),
            name,
            status,
            ui::dim(url)
        );
    }
    println!();
    println!("{}", ui::bold("Account"));
    println!(
        "  {} AgentSkillsPro: {login}",
        ui::mark(!login.starts_with("not"))
    );
    println!();
    println!("{}", ui::bold("Shell"));
    match (&shell, hooked) {
        (Some(sh), Some(true)) => println!(
            "  {} {sh}: Ctrl+G and Tab integration installed",
            ui::mark(true)
        ),
        (Some(sh), _) => println!("  {} {sh}: integration not installed", ui::mark(false)),
        (None, _) => println!("  {} unknown shell", ui::mark(false)),
    }
    println!();
    if tips.is_empty() {
        println!("{} All set.", ui::green("✓"));
    } else {
        println!("{}", ui::bold("Suggestions"));
        for t in tips {
            println!("  • {t}");
        }
    }
    Ok(())
}

fn registry_url(reg: &Registry) -> String {
    match reg {
        Registry::Index(c) => c.url().to_string(),
        Registry::Pro { client, .. } => client.base_url().to_string(),
    }
}

async fn check_registry(reg: &Registry) -> (String, String) {
    let started = Instant::now();
    let url = registry_url(reg);
    let status = match reg {
        Registry::Index(c) => match c.load().await {
            Ok(l) if l.stale => "offline, using cache".to_string(),
            Ok(l) => format!(
                "ok · {} skills · {} ms",
                l.index.skills.len(),
                started.elapsed().as_millis()
            ),
            Err(e) => short(&e.to_string()),
        },
        Registry::Pro { client, .. } => {
            let http = reqwest::Client::builder()
                .user_agent(skillterm_registry::http::USER_AGENT)
                .timeout(Duration::from_secs(8))
                .build()
                .expect("static client");
            match http
                .get(format!("{}/health", client.base_url()))
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => {
                    format!("ok · {} ms", started.elapsed().as_millis())
                }
                Ok(r) => format!("HTTP {}", r.status().as_u16()),
                Err(e) => short(&if e.is_timeout() {
                    "timed out".to_string()
                } else {
                    "unreachable".to_string()
                }),
            }
        }
    };
    (url, status)
}

fn short(s: &str) -> String {
    ui::truncate(s, 60)
}

fn rc_file(shell: &str) -> Option<std::path::PathBuf> {
    let home = config::user_home().ok()?;
    Some(match shell {
        "zsh" => std::env::var_os("ZDOTDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or(home.clone())
            .join(".zshrc"),
        "bash" => home.join(".bashrc"),
        "fish" => home.join(".config/fish/config.fish"),
        _ => return None,
    })
}
