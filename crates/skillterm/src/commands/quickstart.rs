//! `skillterm` with no arguments: a personalised quickstart.

use anyhow::Result;

use crate::app::App;
use crate::skill::Skill;
use crate::{llm, paths, ui};

/// Popular CLIs worth a skill, in suggestion order.
const POPULAR: &[&str] = &[
    "kubectl",
    "terraform",
    "gh",
    "docker",
    "aws",
    "gcloud",
    "az",
    "jq",
    "ffmpeg",
    "rg",
    "helm",
    "psql",
    "stripe",
    "vercel",
    "flyctl",
    "git",
    "curl",
    "rsync",
    "tar",
    "sed",
    "awk",
];

pub async fn run(app: &App) -> Result<()> {
    let (target, choice) = paths::resolve_target(None, &app.cfg)?;
    let dirs = paths::read_dirs(&target);
    let installed: Vec<String> = dirs
        .iter()
        .flat_map(|d| Skill::load_all(d).unwrap_or_default())
        .map(|s| s.dir_name())
        .collect();

    println!(
        "{} {}",
        ui::bold("skillterm"),
        ui::dim(&format!(
            "{} · make your coding agent fluent in any CLI",
            env!("CARGO_PKG_VERSION")
        ))
    );
    println!();

    let overrides = llm::overrides(&app.cfg);
    let llm_line = match llm::requested(app.provider.as_deref(), &app.cfg) {
        Ok(Some(id)) => Some(format!("{} {}", ui::green("✓"), id.display_name())),
        _ => skillterm_agent::detect(&overrides).map(|d| {
            format!(
                "{} {} {}",
                ui::green("✓"),
                d.id.display_name(),
                ui::dim(&format!("({})", d.reason))
            )
        }),
    };
    let has_llm = llm_line.is_some();
    println!(
        "  {} {}",
        ui::label("LLM", 8),
        llm_line.unwrap_or_else(|| format!(
            "{} none yet — set ANTHROPIC_API_KEY or install Claude Code / Codex",
            ui::yellow("!")
        ))
    );
    println!(
        "  {} {} {}",
        ui::label("Skills", 8),
        paths::display(&target),
        ui::dim(&format!(
            "({} installed · {})",
            installed.len(),
            super::config_cmd::describe_choice(&choice)
        ))
    );
    println!();
    println!("{}", ui::bold("Try"));

    let suggestion = POPULAR
        .iter()
        .find(|t| !installed.iter().any(|i| i == *t) && which::which(t).is_ok())
        .copied();
    if has_llm {
        let tool = suggestion.unwrap_or("jq");
        println!(
            "  {} {}",
            ui::cmd_padded(&format!("skillterm generate {tool}"), 40),
            ui::dim(&format!("# teach your agent {tool} from its own docs"))
        );
    }
    println!(
        "  {} {}",
        ui::cmd_padded("skillterm search kubernetes", 40),
        ui::dim("# find ready-made skills")
    );
    let shell = std::env::var("SHELL")
        .ok()
        .and_then(|s| s.rsplit('/').next().map(String::from))
        .unwrap_or_else(|| "zsh".into());
    let init = if shell == "fish" {
        "skillterm init fish | source".to_string()
    } else {
        format!("eval \"$(skillterm init {shell})\"")
    };
    println!(
        "  {} {}",
        ui::cmd_padded(&init, 40),
        ui::dim("# Ctrl+G: plain English → command")
    );
    println!(
        "  {} {}",
        ui::cmd_padded("skillterm setup", 40),
        ui::dim("# let your agents use skillterm themselves")
    );
    println!(
        "  {} {}",
        ui::cmd_padded("skillterm doctor", 40),
        ui::dim("# check your setup")
    );
    println!();
    println!(
        "{}",
        ui::dim(
            "All commands: skillterm --help · Docs: https://skillterm.agentskillspro.com/docs/"
        )
    );
    Ok(())
}
