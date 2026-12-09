//! `skillterm publish`: share a skill.
//!
//! The community registry takes pull requests on GitHub (no account needed
//! beyond GitHub). AgentSkillsPro publishing needs `skillterm auth login`.

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::Args;
use skillterm_registry::bundle;
use skillterm_registry::pro::Listing;

use crate::app::App;
use crate::skill::Skill;
use crate::{paths, ui};

/// Where community submissions go.
pub const COMMUNITY_REPO: &str = "https://github.com/agentskillspro/skillterm-registry";

#[derive(Args)]
pub struct Opts {
    /// Skill folder, or the name of an installed skill [default: .]
    pub path: Option<String>,

    /// Validate and package without uploading
    #[arg(long)]
    pub dry_run: bool,

    /// Where to publish: pro (AgentSkillsPro) or community (prints PR steps)
    #[arg(long, default_value = "pro")]
    pub to: String,

    /// Registry slug [default: the skill's name]
    #[arg(long)]
    pub slug: Option<String>,

    /// Display name [default: the skill's name]
    #[arg(long)]
    pub name: Option<String>,

    /// Description [default: from SKILL.md]
    #[arg(long)]
    pub description: Option<String>,

    /// Vertical, e.g. devops, payments
    #[arg(long, default_value = "general")]
    pub vertical: String,

    /// Category within the vertical
    #[arg(long, default_value = "general")]
    pub category: String,

    /// Version to publish [default: metadata.version or 1.0.0]
    #[arg(long, value_name = "VERSION")]
    pub skill_version: Option<String>,

    /// Price in US cents (0 = free; paid needs a payout account)
    #[arg(long, default_value_t = 0)]
    pub price_cents: i64,

    /// Private listing for your organisation (Enterprise)
    #[arg(long)]
    pub private: bool,
}

pub async fn run(app: &App, o: Opts) -> Result<()> {
    let dir = resolve(app, o.path.as_deref())?;
    let skill = Skill::load(&dir)
        .with_context(|| format!("{} is not a skill folder", paths::display(&dir)))?;
    let problems: Vec<String> = skill
        .metadata
        .validate()
        .into_iter()
        .filter(|p| !p.contains("legacy"))
        .collect();
    if !problems.is_empty() {
        bail!(
            "fix these before publishing:\n  - {}",
            problems.join("\n  - ")
        );
    }
    let slug = o
        .slug
        .clone()
        .unwrap_or_else(|| paths::slugify(&skill.metadata.name));
    skillterm_registry::validate_slug(&slug)?;
    let bytes = bundle::pack_tar_zst(&dir)?;

    if o.to == "community" {
        println!("The community registry takes pull requests:");
        println!();
        println!("  1. Fork {COMMUNITY_REPO}");
        println!("  2. Copy {} to skills/{slug}/", paths::display(&dir));
        println!("  3. Open a pull request; CI validates the skill and rebuilds index.json");
        return Ok(());
    }
    if o.to != "pro" {
        bail!("--to must be 'pro' or 'community'");
    }

    let listing = Listing {
        slug: slug.clone(),
        name: o
            .name
            .clone()
            .unwrap_or_else(|| skill.metadata.name.clone()),
        description: o
            .description
            .clone()
            .unwrap_or_else(|| skill.metadata.description.trim().to_string()),
        vertical: o.vertical.clone(),
        category: o.category.clone(),
        price_cents: o.price_cents.max(0),
        version: o
            .skill_version
            .clone()
            .or_else(|| skill.metadata.get_version())
            .unwrap_or_else(|| "1.0.0".into()),
        private: o.private,
    };
    println!(
        "{} {} {} · {} files · {:.1} KB bundle",
        ui::green("✓"),
        ui::bold(&listing.slug),
        listing.version,
        1 + skill.reference_files.len(),
        bytes.len() as f64 / 1024.0
    );
    if o.dry_run {
        println!("Valid and packaged. Run without --dry-run to publish to AgentSkillsPro.");
        return Ok(());
    }
    let client = app.pro();
    let spinner = ui::Spinner::start("Uploading to AgentSkillsPro");
    let result = client.publish(&listing, bytes).await;
    spinner.stop();
    let published = result?;
    println!(
        "{} Published {} {} (security scan: {}, sha256 {})",
        ui::green("✓"),
        published.slug,
        published.version,
        if published.scan.is_empty() {
            "n/a"
        } else {
            &published.scan
        },
        &published.sha256[..published.sha256.len().min(12)]
    );
    println!(
        "  Others can install it with {}",
        ui::cmd(&format!("skillterm install pro:{}", published.slug))
    );
    Ok(())
}

fn resolve(app: &App, arg: Option<&str>) -> Result<PathBuf> {
    let arg = arg.unwrap_or(".");
    let p = PathBuf::from(arg);
    if p.join("SKILL.md").is_file() {
        return Ok(p);
    }
    if skillterm_registry::validate_slug(arg).is_ok()
        && let Ok(s) = Skill::find(arg, &app.read_dirs(None)?)
    {
        return Ok(s.path);
    }
    bail!("no SKILL.md in {arg}; pass a skill folder or an installed skill's name")
}
