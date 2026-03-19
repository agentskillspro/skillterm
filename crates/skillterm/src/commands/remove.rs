//! Remove command - deletes an installed skill

use anyhow::{Context, Result};
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

use crate::skill::Skill;

/// Run the remove command
pub fn run(name: String, force: bool, dry_run: bool, skills_dir: Option<PathBuf>) -> Result<()> {
    let skills_dir = get_skills_dir(skills_dir)?;

    // Load the skill to verify it exists and get details
    let skill = Skill::get(&name, &skills_dir)?;

    // List files that will be removed
    let files_to_remove = list_files(&skill.path)?;

    if dry_run {
        println!("Would remove skill '{}':", name);
        println!();
        for file in &files_to_remove {
            println!("  - {}", file);
        }
        println!();
        println!("Total: {} file(s), {}", files_to_remove.len(), skill.size_display());
        return Ok(());
    }

    // Confirm unless --force
    if !force {
        println!("Removing skill '{}':", name);
        println!();
        for file in &files_to_remove {
            println!("  - {}", file);
        }
        println!();
        println!("Total: {} file(s), {}", files_to_remove.len(), skill.size_display());
        println!();

        print!("Are you sure? [y/N] ");
        io::stdout().flush()?;

        let mut input = String::new();
        io::stdin().read_line(&mut input)?;

        if !input.trim().eq_ignore_ascii_case("y") {
            println!("Cancelled.");
            return Ok(());
        }
    }

    // Remove the skill directory
    fs::remove_dir_all(&skill.path)
        .with_context(|| format!("Failed to remove skill directory: {}", skill.path.display()))?;

    println!("Skill '{}' removed.", name);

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

/// List all files in a directory recursively
fn list_files(dir: &PathBuf) -> Result<Vec<String>> {
    let mut files = Vec::new();
    list_files_recursive(dir, dir, &mut files)?;
    Ok(files)
}

fn list_files_recursive(base: &PathBuf, dir: &PathBuf, files: &mut Vec<String>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();

        // Get relative path from base
        let relative = path
            .strip_prefix(base)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| path.display().to_string());

        if path.is_file() {
            files.push(relative);
        } else if path.is_dir() {
            list_files_recursive(base, &path, files)?;
        }
    }
    Ok(())
}
