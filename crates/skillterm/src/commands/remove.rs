//! `skillterm remove`: delete an installed skill.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::Args;

use crate::app::App;
use crate::skill::Skill;
use crate::{paths, ui};

#[derive(Args)]
pub struct Opts {
    /// Skill to remove
    pub name: String,

    /// Don't ask for confirmation
    #[arg(long, short = 'y', visible_alias = "yes")]
    pub force: bool,

    /// Show what would be removed
    #[arg(long)]
    pub dry_run: bool,

    /// Only this skills folder
    #[arg(long, value_name = "DIR")]
    pub skills_dir: Option<PathBuf>,
}

pub fn run(app: &App, o: Opts) -> Result<()> {
    let dirs = app.read_dirs(o.skills_dir.as_deref())?;
    let skill = Skill::find(&o.name, &dirs)?;
    let files = list_files(&skill.path)?;
    let summary = format!(
        "{} ({} file{}, {}) at {}",
        skill.dir_name(),
        files.len(),
        if files.len() == 1 { "" } else { "s" },
        skill.size_display(),
        paths::display(&skill.path)
    );
    if o.dry_run && crate::ui::json() {
        crate::ui::print_json(&serde_json::json!({
            "dry_run": true, "would_remove": skill.dir_name(), "path": skill.path.display().to_string(), "files": files,
        }));
        return Ok(());
    }
    if o.dry_run {
        println!("Would remove {summary}:");
        for f in &files {
            println!("  {f}");
        }
        return Ok(());
    }
    if !o.force {
        if !ui::interactive() {
            anyhow::bail!("refusing to remove {summary} without confirmation; pass --force");
        }
        if !ui::confirm(&format!("Remove {summary}?"), false) {
            println!("Cancelled.");
            return Ok(());
        }
    }
    std::fs::remove_dir_all(&skill.path)
        .with_context(|| format!("removing {}", paths::display(&skill.path)))?;
    if ui::json() {
        ui::print_json(
            &serde_json::json!({"removed": skill.dir_name(), "path": skill.path.display().to_string()}),
        );
        return Ok(());
    }
    println!("{} Removed {}", ui::green("✓"), skill.dir_name());
    Ok(())
}

fn list_files(dir: &Path) -> Result<Vec<String>> {
    let mut out = Vec::new();
    walk(dir, dir, &mut out)?;
    out.sort();
    Ok(out)
}

fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) -> Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let ft = e.file_type()?;
        if ft.is_dir() {
            walk(base, &e.path(), out)?;
        } else {
            out.push(
                e.path()
                    .strip_prefix(base)
                    .unwrap_or(&e.path())
                    .display()
                    .to_string(),
            );
        }
    }
    Ok(())
}
