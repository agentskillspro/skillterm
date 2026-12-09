//! Migrate command - converts legacy skills to spec-compliant format
//!
//! Migrates skills from the old skillterm-specific format to the
//! Agent Skills specification (https://agentskills.io/specification).

use anyhow::{Context, Result};
use clap::Args;
use std::fs;
use std::path::PathBuf;

use crate::app::App;
use crate::skill::Skill;

#[derive(Args)]
pub struct Opts {
    /// Skill to migrate (default: all)
    pub skill: Option<String>,

    /// Show what would change without writing
    #[arg(long)]
    pub dry_run: bool,

    /// Only this skills folder
    #[arg(long, value_name = "DIR")]
    pub skills_dir: Option<PathBuf>,
}

/// Run the migrate command
pub fn run(app: &App, o: Opts) -> Result<()> {
    let dry_run = o.dry_run;
    let dirs = app.read_dirs(o.skills_dir.as_deref())?;
    let skills = if let Some(name) = o.skill {
        vec![Skill::find(&name, &dirs)?]
    } else {
        let mut all = Vec::new();
        for d in &dirs {
            all.extend(Skill::load_all(d)?);
        }
        all
    };

    if skills.is_empty() {
        println!("No skills found to migrate.");
        return Ok(());
    }

    let mut migrated_count = 0;
    let mut skipped_count = 0;

    for skill in &skills {
        if !skill.metadata.has_legacy_fields() {
            if dry_run {
                println!("  [SKIP] {} - already spec-compliant", skill.metadata.name);
            }
            skipped_count += 1;
            continue;
        }

        if dry_run {
            println!("  [WOULD MIGRATE] {}", skill.metadata.name);
            print_migration_preview(&skill.metadata);
        } else {
            migrate_skill(skill)?;
            println!("  [MIGRATED] {}", skill.metadata.name);
        }
        migrated_count += 1;
    }

    println!();
    if dry_run {
        println!("Dry run complete:");
        println!("  Would migrate: {} skill(s)", migrated_count);
        println!("  Already compliant: {} skill(s)", skipped_count);
        println!();
        println!("Run without --dry-run to apply changes.");
    } else {
        println!("Migration complete:");
        println!("  Migrated: {} skill(s)", migrated_count);
        println!("  Skipped (already compliant): {} skill(s)", skipped_count);
    }

    Ok(())
}

/// Print what would change during migration
fn print_migration_preview(metadata: &crate::skill::SkillMetadata) {
    println!("    Fields to migrate to 'metadata' object:");
    if metadata.get_version().is_some() && metadata.has_legacy_fields() {
        println!("      - version");
    }
    if metadata.get_tool_version().is_some() {
        println!("      - tool-version");
    }
    if metadata.get_api_version().is_some() {
        println!("      - api-version");
    }
    if metadata.get_generated().is_some() {
        println!("      - generated");
    }
    if !metadata.get_tags().is_empty() {
        println!("      - tags");
    }
    if metadata.get_argument_hint().is_some() {
        println!("      - argument-hint");
    }
    if metadata.get_author().is_some() {
        println!("      - author");
    }
}

/// Migrate a single skill to spec-compliant format
fn migrate_skill(skill: &Skill) -> Result<()> {
    let skill_file = skill.path.join("SKILL.md");
    let content = fs::read_to_string(&skill_file)
        .with_context(|| format!("Failed to read {}", skill_file.display()))?;

    // Parse the file to get frontmatter boundaries
    let content = content.trim();
    if !content.starts_with("---") {
        anyhow::bail!("Invalid SKILL.md format: no frontmatter");
    }

    let rest = &content[3..];
    let end_pos = rest
        .find("\n---")
        .ok_or_else(|| anyhow::anyhow!("No closing --- found for frontmatter"))?;

    // Get the body content (after frontmatter)
    let body = &rest[end_pos + 4..]; // Skip the "\n---"

    // Create spec-compliant metadata
    let migrated = skill.metadata.to_spec_compliant();

    // Serialize to YAML
    let yaml = serde_yaml::to_string(&migrated)?;

    // Build new file content
    let mut new_content = format!("---\n{}---{}", yaml, body);
    if !new_content.ends_with('\n') {
        new_content.push('\n');
    }

    // Write back
    fs::write(&skill_file, new_content)
        .with_context(|| format!("Failed to write {}", skill_file.display()))?;

    Ok(())
}
