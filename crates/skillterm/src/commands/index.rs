//! `skillterm index`: turn a folder of skills into a registry anyone can
//! search and install from (a private team registry is just a folder or repo).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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

    /// Check that index.json is current without writing it
    #[arg(long)]
    pub check: bool,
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
    if o.check {
        return check(&out, &index, &bytes);
    }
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

fn check(out: &Path, index: &Index, expected: &[u8]) -> Result<()> {
    let saved = match std::fs::read(out) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e).with_context(|| format!("reading {}", paths::display(out))),
    };
    // Bytes decide the result. Parsing a stale index only explains the difference.
    let up_to_date = saved.as_deref() == Some(expected);
    let old = match saved.as_deref() {
        None => Some(Index::default()),
        Some(_) if up_to_date => None,
        Some(bytes) => serde_json::from_slice::<Index>(bytes).ok(),
    };
    let mut added = Vec::new();
    let mut changed = Vec::new();
    let mut remaining = BTreeMap::new();
    if let Some(previous) = &old {
        for entry in &previous.skills {
            remaining.insert(entry.name.as_str(), entry);
        }
        for entry in &index.skills {
            let name = entry.name.as_str();
            match remaining.remove(name) {
                None => added.push(name),
                Some(before) if before != entry => changed.push(name),
                _ => {}
            }
        }
    }
    let removed: Vec<_> = remaining.into_keys().collect();

    if ui::json() {
        let abs = out.canonicalize().or_else(|_| std::path::absolute(out))?;
        ui::print_json(&serde_json::json!({
            "index": abs.display().to_string(),
            "up_to_date": up_to_date,
            "added": added,
            "removed": removed,
            "changed": changed,
        }));
    } else if up_to_date {
        println!("{} {} is up to date", ui::green("✓"), paths::display(out));
    } else {
        let reason = if saved.is_none() {
            "is missing"
        } else if old.is_none() {
            "is invalid"
        } else {
            "is out of date"
        };
        eprintln!("{} {} {reason}", ui::red("✗"), paths::display(out));
        for (label, names) in [("added", added), ("removed", removed), ("changed", changed)] {
            if !names.is_empty() {
                eprintln!("  {label}: {}", names.join(", "));
            }
        }
    }

    if !up_to_date {
        return Err(crate::Reported(crate::exit::ERROR).into());
    }
    Ok(())
}
