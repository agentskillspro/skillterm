//! skillterm - AI-powered CLI skill generator
//!
//! Generate comprehensive CLI documentation (skills) using Claude Code.

mod commands;
mod skill;

use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(name = "skillterm")]
#[command(version, about = "AI-powered CLI skill generator")]
#[command(propagate_version = true)]
struct Cli {
    /// Enable verbose output
    #[arg(short, long, global = true)]
    verbose: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate a skill for a CLI tool
    Generate {
        /// Name of the tool to generate skill for (e.g., curl, jq, kubectl)
        tool: String,

        /// Output directory (default: ~/.skillterm/skills)
        #[arg(short, long)]
        output: Option<std::path::PathBuf>,

        /// Model to use (opus, sonnet)
        #[arg(short, long, default_value = "opus")]
        model: String,

        /// Skills directory to load bootstrap skills from
        #[arg(long)]
        skills_dir: Option<std::path::PathBuf>,

        /// Only detect tool type (CLI/SaaS) without generating skill
        #[arg(long)]
        detect_only: bool,
    },

    /// Convert natural language to CLI command (used by shell integration)
    Assist {
        /// Natural language description or partial command
        input: String,

        /// Model to use (opus, sonnet, haiku)
        #[arg(short, long, default_value = "haiku")]
        model: String,

        /// Skills directory
        #[arg(long)]
        skills_dir: Option<std::path::PathBuf>,
    },

    /// Output shell integration script
    Init {
        /// Shell type (zsh, bash, fish)
        shell: String,
    },

    /// List installed skills
    List {
        /// Filter by tag
        #[arg(long)]
        tag: Option<String>,

        /// Output as JSON
        #[arg(long)]
        json: bool,

        /// Skills directory (default: ~/.skillterm/skills)
        #[arg(long)]
        skills_dir: Option<std::path::PathBuf>,
    },

    /// Show details of a skill
    Show {
        /// Name of the skill to show
        name: String,

        /// Also print SKILL.md content
        #[arg(long)]
        content: bool,

        /// Output as JSON
        #[arg(long)]
        json: bool,

        /// Skills directory (default: ~/.skillterm/skills)
        #[arg(long)]
        skills_dir: Option<std::path::PathBuf>,
    },

    /// Remove an installed skill
    Remove {
        /// Name of the skill to remove
        name: String,

        /// Skip confirmation
        #[arg(long)]
        force: bool,

        /// Show what would be removed without removing
        #[arg(long)]
        dry_run: bool,

        /// Skills directory (default: ~/.skillterm/skills)
        #[arg(long)]
        skills_dir: Option<std::path::PathBuf>,
    },

    /// Migrate skills to Agent Skills spec format
    ///
    /// Converts legacy skillterm-specific fields (version, author, tags, etc.)
    /// to the standard 'metadata' object per https://agentskills.io/specification
    Migrate {
        /// Name of specific skill to migrate (default: migrate all)
        skill: Option<String>,

        /// Preview changes without writing
        #[arg(long)]
        dry_run: bool,

        /// Skills directory (default: ~/.skillterm/skills)
        #[arg(long)]
        skills_dir: Option<std::path::PathBuf>,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize logging (suppress for assist command unless verbose)
    let is_assist = matches!(cli.command, Commands::Assist { .. });
    let filter = if cli.verbose {
        EnvFilter::new("debug")
    } else if is_assist {
        EnvFilter::new("error") // Quiet for shell integration
    } else {
        EnvFilter::new("info")
    };

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .init();

    match cli.command {
        Commands::Generate {
            tool,
            output,
            model,
            skills_dir,
            detect_only,
        } => {
            commands::generate::run(tool, output, model, skills_dir, detect_only).await?;
        }
        Commands::Assist {
            input,
            model,
            skills_dir,
        } => {
            commands::assist::run(input, model, skills_dir).await?;
        }
        Commands::Init { shell } => {
            commands::init::run(shell)?;
        }
        Commands::List {
            tag,
            json,
            skills_dir,
        } => {
            commands::list::run(tag, json, skills_dir)?;
        }
        Commands::Show {
            name,
            content,
            json,
            skills_dir,
        } => {
            commands::show::run(name, content, json, skills_dir)?;
        }
        Commands::Remove {
            name,
            force,
            dry_run,
            skills_dir,
        } => {
            commands::remove::run(name, force, dry_run, skills_dir)?;
        }
        Commands::Migrate {
            skill,
            dry_run,
            skills_dir,
        } => {
            commands::migrate::run(skill, dry_run, skills_dir)?;
        }
    }

    Ok(())
}
