//! `skillterm config`: view or change settings.

use anyhow::{Result, bail};
use clap::Subcommand;

use crate::app::App;
use crate::config::{self, TEMPLATE};
use crate::{paths, ui};

#[derive(Subcommand)]
pub enum Cmd {
    /// Print the config file location
    Path,
    /// Show effective settings and where each comes from
    Show,
    /// Write a commented starter config
    Init {
        /// Overwrite an existing file
        #[arg(long)]
        force: bool,
    },
    /// Print one setting
    Get {
        /// Key, e.g. provider or models.assist
        key: String,
    },
    /// Change one setting (empty value unsets it)
    Set {
        /// Key, e.g. provider, skills_dir, models.generate
        key: String,
        /// New value
        #[arg(allow_hyphen_values = true)]
        value: String,
    },
}

pub fn run(app: &mut App, cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::Path => println!("{}", app.cfg_path.display()),
        Cmd::Init { force } => {
            if app.cfg_path.exists() && !force {
                bail!(
                    "{} already exists (use --force to overwrite)",
                    paths::display(&app.cfg_path)
                );
            }
            if let Some(d) = app.cfg_path.parent() {
                std::fs::create_dir_all(d)?;
            }
            std::fs::write(&app.cfg_path, TEMPLATE)?;
            println!("{} Wrote {}", ui::green("✓"), paths::display(&app.cfg_path));
        }
        Cmd::Get { key } => {
            if let Some(v) = app.cfg.get_key(&key)? {
                println!("{v}");
            }
        }
        Cmd::Set { key, value } => {
            app.cfg.set_key(&key, &value)?;
            app.cfg.save(&app.cfg_path)?;
            if value.trim().is_empty() {
                println!("{} Unset {key}", ui::green("✓"));
            } else if key.ends_with("api_key") {
                println!(
                    "{} {key} = ******** (prefer the provider's environment variable)",
                    ui::green("✓")
                );
            } else {
                println!("{} {key} = {value}", ui::green("✓"));
            }
        }
        Cmd::Show => show(app)?,
    }
    Ok(())
}

fn show(app: &App) -> Result<()> {
    if crate::ui::json() {
        let (dir, choice) = paths::resolve_target(None, &app.cfg)?;
        let provider = match crate::llm::requested(app.provider.as_deref(), &app.cfg)? {
            Some(p) => Some(p.to_string()),
            None => {
                skillterm_agent::detect(&crate::llm::overrides(&app.cfg)).map(|d| d.id.to_string())
            }
        };
        crate::ui::print_json(&serde_json::json!({
            "config_path": app.cfg_path.display().to_string(),
            "config_exists": app.cfg_path.exists(),
            "skills_dir": dir.display().to_string(),
            "skills_dir_reason": describe_choice(&choice),
            "calling_agent": paths::calling_agent().map(|a| a.name()),
            "provider": provider,
            "models": {
                "generate": crate::llm::model_for(None, skillterm_agent::Purpose::Generate, &app.cfg),
                "assist": crate::llm::model_for(None, skillterm_agent::Purpose::Assist, &app.cfg),
            },
            "require_signatures": app.cfg.require_signatures(),
            "registries": app.cfg.effective_registries().iter().map(|r| serde_json::json!({
                "name": r.name, "kind": format!("{:?}", r.kind).to_lowercase(), "url": r.url,
            })).collect::<Vec<_>>(),
        }));
        return Ok(());
    }
    let exists = app.cfg_path.exists();
    println!(
        "{} {}{}",
        ui::dim("config:"),
        paths::display(&app.cfg_path),
        if exists {
            ""
        } else {
            " (not created; defaults in use)"
        }
    );
    println!();
    let (dir, choice) = paths::resolve_target(None, &app.cfg)?;
    println!(
        "skills_dir        = {}  {}",
        paths::display(&dir),
        ui::dim(&format!("# {}", describe_choice(&choice)))
    );
    let provider = crate::llm::requested(app.provider.as_deref(), &app.cfg)?;
    match provider {
        Some(p) => println!("provider          = {p}"),
        None => {
            let detected = skillterm_agent::detect(&crate::llm::overrides(&app.cfg));
            match detected {
                Some(d) => println!(
                    "provider          = auto  {}",
                    ui::dim(&format!("# → {} ({})", d.id, d.reason))
                ),
                None => println!(
                    "provider          = auto  {}",
                    ui::dim("# nothing detected; see `skillterm doctor`")
                ),
            }
        }
    }
    let generate = crate::llm::model_for(None, skillterm_agent::Purpose::Generate, &app.cfg);
    let assist = crate::llm::model_for(None, skillterm_agent::Purpose::Assist, &app.cfg);
    println!(
        "models.generate   = {}",
        generate.unwrap_or_else(|| ui::dim("provider default"))
    );
    println!(
        "models.assist     = {}",
        assist.unwrap_or_else(|| ui::dim("provider default"))
    );
    println!(
        "assist.timeout_secs = {}",
        app.cfg.assist.timeout_secs.unwrap_or(45)
    );
    for (name, s) in &app.cfg.providers {
        if let Some(u) = &s.base_url {
            println!("providers.{name}.base_url = {u}");
        }
        if s.api_key.is_some() {
            println!("providers.{name}.api_key = ********");
        }
        if let Some(c) = &s.command {
            println!("providers.{name}.command = {}", c.join(" "));
        }
    }
    println!();
    println!("{}", ui::dim("registries (searched in order):"));
    for r in app.cfg.effective_registries() {
        println!(
            "  {:<10} {:<6} {}",
            r.name,
            format!("{:?}", r.kind).to_lowercase(),
            r.url
        );
    }
    if config::env("SKILLTERM_TOKEN").is_some() || crate::auth::load().is_some() {
        println!();
        println!("{} logged in to AgentSkillsPro", ui::dim("auth:"));
    }
    Ok(())
}

pub fn describe_choice(c: &paths::Choice) -> String {
    match c {
        paths::Choice::Flag => "from --skills-dir".into(),
        paths::Choice::Env => "from SKILLTERM_SKILLS_DIR".into(),
        paths::Choice::Config => "from config".into(),
        paths::Choice::Agent(a) => format!("{a} detected"),
        paths::Choice::Calling(a) => format!("running inside {}", a.name()),
        paths::Choice::Ambiguous(all) => format!(
            "{} agents detected; you'll be asked once (or set skills_dir)",
            all.len()
        ),
        paths::Choice::Fallback => "no agent detected".into(),
    }
}
