//! Show command - displays skill details

use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;

use crate::skill::Skill;

/// Run the show command
pub fn run(name: String, content: bool, json: bool, skills_dir: Option<PathBuf>) -> Result<()> {
    let skills_dir = get_skills_dir(skills_dir)?;

    let skill = Skill::get(&name, &skills_dir)?;

    if json {
        print_json(&skill, content)?;
    } else {
        print_details(&skill, content)?;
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

/// Print skill as JSON
fn print_json(skill: &Skill, include_content: bool) -> Result<()> {
    #[derive(serde::Serialize)]
    struct SkillDetail {
        name: String,
        description: String,
        version: String,
        tool_version: Option<String>,
        api_version: Option<String>,
        generated: Option<String>,
        tags: Vec<String>,
        argument_hint: Option<String>,
        author: Option<String>,
        path: String,
        size: u64,
        size_display: String,
        reference_files: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        content: Option<String>,
    }

    let skill_content = if include_content {
        let skill_file = skill.path.join("SKILL.md");
        Some(fs::read_to_string(&skill_file)?)
    } else {
        None
    };

    let detail = SkillDetail {
        name: skill.metadata.name.clone(),
        description: skill.metadata.description.clone(),
        version: skill.metadata.get_version().unwrap_or_default(),
        tool_version: skill.metadata.get_tool_version(),
        api_version: skill.metadata.get_api_version(),
        generated: skill.metadata.get_generated(),
        tags: skill.metadata.get_tags(),
        argument_hint: skill.metadata.get_argument_hint(),
        author: skill.metadata.get_author(),
        path: skill.path.display().to_string(),
        size: skill.total_size,
        size_display: skill.size_display(),
        reference_files: skill.reference_files.clone(),
        content: skill_content,
    };

    println!("{}", serde_json::to_string_pretty(&detail)?);
    Ok(())
}

/// Print skill details
fn print_details(skill: &Skill, include_content: bool) -> Result<()> {
    println!();
    println!("Name:         {}", skill.metadata.name);
    println!(
        "Description:  {}",
        skill.metadata.description.lines().next().unwrap_or("-")
    );
    println!(
        "Version:      {}",
        skill.metadata.get_version().unwrap_or_else(|| "-".to_string())
    );

    if let Some(ref tv) = skill.metadata.get_tool_version() {
        println!("Tool Version: {}", tv);
    }
    if let Some(ref av) = skill.metadata.get_api_version() {
        println!("API Version:  {}", av);
    }
    if let Some(ref generated) = skill.metadata.get_generated() {
        println!("Generated:    {}", generated);
    }
    if let Some(ref author) = skill.metadata.get_author() {
        println!("Author:       {}", author);
    }
    if let Some(ref hint) = skill.metadata.get_argument_hint() {
        println!("Usage:        {}", hint);
    }

    let tags = skill.metadata.get_tags();
    println!(
        "Tags:         {}",
        if tags.is_empty() {
            "-".to_string()
        } else {
            tags.join(", ")
        }
    );

    println!();
    println!("Files:");

    // SKILL.md
    let skill_file = skill.path.join("SKILL.md");
    let skill_size = fs::metadata(&skill_file).map(|m| m.len()).unwrap_or(0);
    println!("  SKILL.md ({})", format_size(skill_size));

    // Reference files
    if !skill.reference_files.is_empty() {
        for ref_file in &skill.reference_files {
            let ref_path = skill.path.join("references").join(ref_file);
            let ref_size = fs::metadata(&ref_path).map(|m| m.len()).unwrap_or(0);
            println!("  references/{} ({})", ref_file, format_size(ref_size));
        }
    }

    println!();
    println!("Total Size:   {}", skill.size_display());
    println!("Location:     {}", skill.path.display());

    if include_content {
        println!();
        println!("{}", "=".repeat(60));
        println!("SKILL.md Content:");
        println!("{}", "=".repeat(60));
        println!();

        let content = fs::read_to_string(&skill_file)?;
        println!("{}", content);
    }

    Ok(())
}

/// Format file size for display
fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}
