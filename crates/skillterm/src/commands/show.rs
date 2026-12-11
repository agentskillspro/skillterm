//! `skillterm show`: details of an installed skill, or a registry listing.

use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use serde_json::json;

use crate::app::{App, Registry};
use crate::installed;
use crate::skill::Skill;
use crate::{paths, ui};

#[derive(Args)]
pub struct Opts {
    /// Skill name (or registry slug with --registry)
    pub name: String,

    /// Look it up in the registries instead of locally
    #[arg(long)]
    pub registry: bool,

    /// Print SKILL.md as-is
    #[arg(long, visible_alias = "content")]
    pub raw: bool,

    /// Print only the skill's folder path
    #[arg(long, conflicts_with = "raw")]
    pub path: bool,

    /// Only this skills folder
    #[arg(long, value_name = "DIR")]
    pub skills_dir: Option<PathBuf>,
}

pub async fn run(app: &App, o: Opts) -> Result<()> {
    if o.registry {
        return show_registry(app, &o).await;
    }
    let dirs = app.read_dirs(o.skills_dir.as_deref())?;
    let skill = Skill::find(&o.name, &dirs)?;
    let skill_md = skill.path.join("SKILL.md");

    if o.path {
        println!("{}", skill.path.display());
        return Ok(());
    }
    if o.raw && !crate::ui::json() {
        print!("{}", std::fs::read_to_string(&skill_md)?);
        return Ok(());
    }
    let record = installed::read_record(&skill.path);
    let problems: Vec<String> = skill.metadata.validate();
    if crate::ui::json() {
        let mut v = json!({
            "name": skill.dir_name(),
            "description": skill.metadata.description,
            "version": skill.metadata.get_version(),
            "tool_version": skill.metadata.get_tool_version(),
            "generated": skill.metadata.get_generated(),
            "author": skill.metadata.get_author(),
            "tags": skill.metadata.get_tags(),
            "path": skill.path.display().to_string(),
            "size": skill.total_size,
            "reference_files": skill.reference_files,
            "origin": record.as_ref().map(|r| &r.origin),
            "installed_at": record.as_ref().map(|r| &r.installed_at),
            "problems": problems,
        });
        if o.raw {
            v["content"] = json!(std::fs::read_to_string(&skill_md)?);
        }
        println!("{}", serde_json::to_string_pretty(&v)?);
        return Ok(());
    }

    println!("{}", ui::bold(&skill.dir_name()));
    println!("{}", skill.metadata.description.trim());
    println!();
    let mut kv: Vec<(&str, String)> = Vec::new();
    if let Some(v) = skill.metadata.get_version() {
        kv.push(("Version", v));
    }
    if let Some(v) = skill.metadata.get_tool_version() {
        kv.push(("Tool version", v));
    }
    if let Some(v) = skill.metadata.get_generated() {
        kv.push(("Generated", v));
    }
    if let Some(v) = skill.metadata.get_author() {
        kv.push(("Author", v));
    }
    let tags = skill.metadata.get_tags();
    if !tags.is_empty() {
        kv.push(("Tags", tags.join(", ")));
    }
    if let Some(r) = &record {
        let o = &r.origin;
        let mut src = format!("{} {}", o.kind, o.location);
        if let Some(id) = &o.id {
            src.push_str(&format!(" ({id})"));
        }
        kv.push(("Source", src));
        let mut trust = Vec::new();
        if o.signed {
            trust.push("signature verified".to_string());
        }
        if o.sha256.is_some() && matches!(o.kind.as_str(), "index" | "pro") {
            trust.push("sha256 verified".to_string());
        }
        if !trust.is_empty() {
            kv.push(("Integrity", trust.join(", ")));
        }
        kv.push(("Installed", r.installed_at.clone()));
    }
    let mut files = vec!["SKILL.md".to_string()];
    files.extend(
        skill
            .reference_files
            .iter()
            .map(|f| format!("references/{f}")),
    );
    kv.push(("Files", files.join(", ")));
    kv.push(("Size", skill.size_display()));
    kv.push(("Location", paths::display(&skill.path)));
    for (k, v) in kv {
        println!("  {} {v}", ui::label(k, 13));
    }
    if !problems.is_empty() {
        println!();
        for p in problems {
            ui::warn(p);
        }
    }
    Ok(())
}

async fn show_registry(app: &App, o: &Opts) -> Result<()> {
    // Accept what `search` prints in its `install` field: `pro:slug`, `name@1.2.0`.
    let names = app.registry_names();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let (only, wanted) = match skillterm_registry::source::Source::parse(&o.name, &refs) {
        Ok(skillterm_registry::source::Source::Registry { registry, name, .. }) => (registry, name),
        _ => (None, o.name.clone()),
    };
    let mut last_err = None;
    for reg in app.registries()? {
        if only.as_deref().is_some_and(|r| r != reg.name()) {
            continue;
        }
        match &reg {
            Registry::Index(client) => match client.load().await {
                Ok(loaded) => {
                    if let Some(e) = loaded.index.get(&wanted) {
                        if crate::ui::json() {
                            let mut v = serde_json::to_value(e)?;
                            v["registry"] = json!(client.name());
                            println!("{}", serde_json::to_string_pretty(&v)?);
                        } else {
                            println!(
                                "{} {}",
                                ui::bold(&e.name),
                                ui::dim(&format!("({})", client.name()))
                            );
                            println!("{}", e.description.trim());
                            println!();
                            if !e.version.is_empty() {
                                println!("  {} {}", ui::label("Version", 13), e.version);
                            }
                            if let Some(a) = &e.author {
                                println!("  {} {a}", ui::label("Author", 13));
                            }
                            if let Some(l) = &e.license {
                                println!("  {} {l}", ui::label("License", 13));
                            }
                            if !e.tags.is_empty() {
                                println!("  {} {}", ui::label("Tags", 13), e.tags.join(", "));
                            }
                            println!(
                                "  {} {}",
                                ui::label("Files", 13),
                                e.files
                                    .iter()
                                    .map(|f| f.path.as_str())
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            );
                            println!("  {} Free", ui::label("Price", 13));
                            println!();
                            println!(
                                "Install with: {}",
                                ui::cmd(&format!("skillterm install {}", e.name))
                            );
                        }
                        return Ok(());
                    }
                }
                Err(e) => last_err = Some(e),
            },
            Registry::Pro { name, client } => match client.get_skill(&wanted).await {
                Ok(row) => {
                    let evals = client.evals(&row.slug).await.ok();
                    if crate::ui::json() {
                        let mut v = serde_json::to_value(&row)?;
                        v["registry"] = json!(name);
                        v["price"] = json!(row.price_display());
                        if let Some(e) = evals {
                            v["evals"] = e;
                        }
                        println!("{}", serde_json::to_string_pretty(&v)?);
                        return Ok(());
                    }
                    println!(
                        "{} {}",
                        ui::bold(&row.name),
                        ui::dim(&format!("({name}: {})", row.slug))
                    );
                    println!("{}", row.description.trim());
                    println!();
                    let rows = [
                        ("Version", row.version.clone()),
                        ("Price", row.price_display()),
                        (
                            "Verified",
                            if row.verified {
                                ui::green("✓ AgentSkillsPro Verified")
                            } else {
                                "no".into()
                            },
                        ),
                        ("Quality", format!("{} / 100", row.quality)),
                        (
                            "Eval score",
                            row.eval_score
                                .map(|s| format!("{s} / 100"))
                                .unwrap_or_else(|| "n/a".into()),
                        ),
                        ("Vertical", format!("{} / {}", row.vertical, row.category)),
                    ];
                    for (k, v) in rows {
                        println!("  {} {v}", ui::label(k, 13));
                    }
                    if !row.is_free() {
                        println!("  {} {}", ui::label("Buy", 13), row.marketplace_url());
                    }
                    println!();
                    println!(
                        "Install with: {}",
                        ui::cmd(&format!("skillterm install {name}:{}", row.slug))
                    );
                    return Ok(());
                }
                Err(skillterm_registry::RegistryError::NotFound(_)) => {}
                Err(e) => last_err = Some(e),
            },
        }
    }
    match last_err {
        Some(e) => Err(anyhow::anyhow!(e).context(format!("looking up '{}'", o.name))),
        None => anyhow::bail!(
            "'{}' isn't in any registry. Try `skillterm search {}`",
            o.name,
            o.name
        ),
    }
}
