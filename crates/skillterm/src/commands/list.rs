//! List command - shows installed skills

use anyhow::{Context, Result};
use std::path::PathBuf;

use crate::skill::Skill;

/// Run the list command
pub fn run(tag: Option<String>, json: bool, skills_dir: Option<PathBuf>) -> Result<()> {
    let skills_dir = get_skills_dir(skills_dir)?;

    let skills = Skill::load_all(&skills_dir)?;

    // Filter by tag if specified
    let skills: Vec<_> = if let Some(ref tag) = tag {
        skills
            .into_iter()
            .filter(|s| s.metadata.get_tags().iter().any(|t| t == tag))
            .collect()
    } else {
        skills
    };

    if json {
        print_json(&skills)?;
    } else {
        print_table(&skills, &skills_dir);
    }

    Ok(())
}

/// Get skills directory
fn get_skills_dir(explicit_dir: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(dir) = explicit_dir {
        return Ok(dir);
    }

    let home = dirs::home_dir().context("Could not determine home directory")?;
    Ok(home.join(".skillterm").join("skills"))
}

/// Print skills as JSON
fn print_json(skills: &[Skill]) -> Result<()> {
    #[derive(serde::Serialize)]
    struct SkillInfo {
        name: String,
        version: String,
        tool_version: Option<String>,
        api_version: Option<String>,
        generated: Option<String>,
        tags: Vec<String>,
        path: String,
        size: u64,
        reference_files: Vec<String>,
    }

    let info: Vec<SkillInfo> = skills
        .iter()
        .map(|s| SkillInfo {
            name: s.metadata.name.clone(),
            version: s.metadata.get_version().unwrap_or_default(),
            tool_version: s.metadata.get_tool_version(),
            api_version: s.metadata.get_api_version(),
            generated: s.metadata.get_generated(),
            tags: s.metadata.get_tags(),
            path: s.path.display().to_string(),
            size: s.total_size,
            reference_files: s.reference_files.clone(),
        })
        .collect();

    println!("{}", serde_json::to_string_pretty(&info)?);
    Ok(())
}

/// Print skills as table
fn print_table(skills: &[Skill], skills_dir: &PathBuf) {
    if skills.is_empty() {
        println!("No skills installed.");
        println!();
        println!("Generate a skill with:");
        println!("  skillterm generate <tool-name>");
        println!();
        println!("Skills directory: {}", skills_dir.display());
        return;
    }

    println!();
    println!("Installed Skills:");
    println!();

    // Header
    println!(
        "{:<15} {:<10} {:<12} {:<12} {}",
        "NAME", "VERSION", "TOOL-VER", "GENERATED", "TAGS"
    );
    println!("{}", "-".repeat(70));

    // Rows
    for skill in skills {
        let generated = skill
            .metadata
            .get_generated()
            .unwrap_or_else(|| "-".to_string());

        println!(
            "{:<15} {:<10} {:<12} {:<12} {}",
            skill.metadata.name,
            skill.metadata.get_version().unwrap_or_else(|| "-".to_string()),
            skill.displayed_version(),
            generated,
            skill.tags_display()
        );
    }

    println!();
    println!("Total: {} skill(s)", skills.len());
    println!("Location: {}", skills_dir.display());
}
