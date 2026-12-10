//! `skillterm index`: turn a folder of skills into a registry anyone can
//! search and install from (a private team registry is just a folder or repo).

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::Args;
use skillterm_registry::index::{Index, build_entries};

use crate::skill::Skill;
use crate::{paths, ui};

#[derive(Args)]
pub struct Opts {
    /// Registry folder containing skills/<name>/SKILL.md [default: .]
    pub dir: Option<PathBuf>,

    /// Registry display name
    #[arg(long, default_value = "team")]
    pub name: String,

    /// URL the skill files are served from [default: next to index.json]
    #[arg(long, value_name = "URL")]
    pub base_url: Option<String>,
}

pub fn run(o: Opts) -> Result<()> {
    let dir = o.dir.unwrap_or_else(|| PathBuf::from("."));
    if !dir.join("skills").is_dir() {
        bail!(
            "{} has no skills/ folder. Put each skill in skills/<name>/SKILL.md",
            paths::display(&dir)
        );
    }
    let mut entries = build_entries(&dir, "skills").context("scanning skills/")?;
    let mut problems = Vec::new();
    for e in &mut entries {
        let skill = match Skill::load(&dir.join(&e.path)) {
            Ok(s) => s,
            Err(err) => {
                problems.push(format!("{}: {err:#}", e.name));
                continue;
            }
        };
        let m = &skill.metadata;
        for p in m.validate().into_iter().filter(|p| !p.contains("legacy")) {
            problems.push(format!("{}: {p}", e.name));
        }
        if m.name != e.name {
            problems.push(format!(
                "{}: frontmatter name '{}' must match the folder name",
                e.name, m.name
            ));
        }
        e.description = m
            .description
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        e.version = m.get_version().unwrap_or_else(|| "1.0.0".into());
        e.tags = m.get_tags();
        e.author = m.get_author();
        e.license = m.license.clone();
        e.tool = Some(e.name.clone());
    }
    if !problems.is_empty() {
        bail!("fix these skills first:\n  - {}", problems.join("\n  - "));
    }
    let index = Index {
        format: 1,
        name: o.name,
        files_base_url: o.base_url,
        commit: None,
        skills: entries,
    };
    let out = dir.join("index.json");
    let mut bytes = serde_json::to_vec_pretty(&index)?;
    bytes.push(b'\n');
    std::fs::write(&out, bytes)?;
    let abs = std::fs::canonicalize(&out).unwrap_or(out.clone());
    if ui::json() {
        ui::print_json(&serde_json::json!({
            "index": abs.display().to_string(),
            "registry": index.name,
            "skills": index.skills.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
        }));
        return Ok(());
    }
    println!(
        "{} Wrote {} with {} skill(s)",
        ui::green("✓"),
        paths::display(&out),
        index.skills.len()
    );
    if !ui::quiet() {
        println!();
        println!(
            "Use it (add to ~/.skillterm/config.toml, or commit the folder and use its raw URL):"
        );
        println!();
        println!("  [[registries]]");
        println!("  name = \"{}\"", index.name);
        println!("  kind = \"index\"");
        println!("  url = \"{}\"", abs.display());
    }
    Ok(())
}
