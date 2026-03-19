//! Generate command - creates skills for CLI tools

use anyhow::{Context, Result};
use skillterm_agent::{AgentRuntime, AgentTask, ClaudeCodeRuntime};
use std::path::PathBuf;
use std::time::Duration;
use tracing::{info, warn};

/// Default skills directory (relative to project root or installation)
const DEFAULT_SKILLS_DIR: &str = "skills";

/// Bootstrap skills to load for skill generation
const BOOTSTRAP_SKILLS: &[&str] = &["skill-creator/SKILL.md", "saas-detector/SKILL.md"];

/// Run the generate command
pub async fn run(
    tool: String,
    output: Option<PathBuf>,
    model: String,
    skills_dir: Option<PathBuf>,
    detect_only: bool,
) -> Result<()> {
    if detect_only {
        info!(tool = %tool, "Detecting tool type");
    } else {
        info!(tool = %tool, model = %model, "Generating skill");
    }

    // Determine output directory (only needed for generation mode)
    let tool_dir = if detect_only {
        // Use temp dir for detect_only mode (cwd for the agent)
        std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."))
    } else {
        let output_dir = match output {
            Some(dir) => dir,
            None => {
                let home = dirs::home_dir().context("Could not determine home directory")?;
                home.join(".skillterm").join("skills")
            }
        };

        // Create output directory structure
        let tool_dir = output_dir.join(&tool);
        tokio::fs::create_dir_all(&tool_dir)
            .await
            .context("Failed to create output directory")?;

        info!(output = %tool_dir.display(), "Output directory");
        tool_dir
    };

    // Find skills directory
    let skills_dir = find_skills_dir(skills_dir).await?;
    info!(skills_dir = %skills_dir.display(), "Using skills directory");

    // Load bootstrap skills
    let skill_paths: Vec<PathBuf> = BOOTSTRAP_SKILLS
        .iter()
        .map(|s| skills_dir.join(s))
        .filter(|p| p.exists())
        .collect();

    if skill_paths.is_empty() {
        warn!("No bootstrap skills found. Generation may be less accurate.");
    } else {
        info!(count = skill_paths.len(), "Loaded bootstrap skills");
    }

    // Create the agent runtime
    let runtime = ClaudeCodeRuntime::new();

    // Check if Claude Code is available
    if !runtime.is_available().await {
        anyhow::bail!(
            "Claude Code not found. Install it with: npm install -g @anthropic-ai/claude-code"
        );
    }

    // Build the prompt based on mode
    let prompt = if detect_only {
        build_detect_prompt(&tool)
    } else {
        build_prompt(&tool, &tool_dir)
    };

    // Create the agent task with appropriate timeout
    let timeout_secs = if detect_only { 120 } else { 600 }; // 2 min for detect, 10 min for generate
    let task = AgentTask::new(prompt)
        .cwd(&tool_dir)
        .model(&model)
        .timeout(Duration::from_secs(timeout_secs))
        .allowed_tools(vec![
            "Bash".to_string(),
            "Read".to_string(),
            "Write".to_string(),
            "Edit".to_string(),
            "Glob".to_string(),
            "Grep".to_string(),
            "WebSearch".to_string(),
            "WebFetch".to_string(),
        ]);

    // Add skills to the task
    let task = skill_paths
        .into_iter()
        .fold(task, |task, skill| task.skill(skill));

    // Execute the task
    if detect_only {
        println!("Detecting tool type for '{}'...", tool);
    } else {
        println!("Generating skill for '{}'...", tool);
        println!("This may take 1-3 minutes depending on complexity.");
    }
    println!();

    let output = runtime.execute(task).await?;

    // Display results
    println!();
    if detect_only {
        println!("=== Detection Complete ===");
    } else {
        println!("=== Generation Complete ===");
    }
    println!("Duration: {}", output.duration_display());
    println!("Cost: {}", output.cost_display());
    println!("Turns: {}", output.num_turns);
    println!();
    println!("Result:");
    println!("{}", output.result);
    println!();

    // Check if SKILL.md was created (skip for detect_only mode)
    if !detect_only {
        let skill_file = tool_dir.join("SKILL.md");
        if skill_file.exists() {
            println!("Skill created: {}", skill_file.display());

            // Check for reference files
            let refs_dir = tool_dir.join("references");
            if refs_dir.exists() {
                let mut entries = tokio::fs::read_dir(&refs_dir).await?;
                let mut ref_files = Vec::new();
                while let Some(entry) = entries.next_entry().await? {
                    if entry.path().extension().is_some_and(|e| e == "md") {
                        ref_files.push(entry.file_name().to_string_lossy().to_string());
                    }
                }
                if !ref_files.is_empty() {
                    println!("Reference files: {}", ref_files.join(", "));
                }
            }
        } else {
            warn!("SKILL.md was not created. Check the output above for errors.");
        }
    }

    Ok(())
}

/// Find the skills directory
async fn find_skills_dir(explicit_dir: Option<PathBuf>) -> Result<PathBuf> {
    // 1. Explicit directory
    if let Some(dir) = explicit_dir {
        if dir.exists() {
            return Ok(dir);
        }
        anyhow::bail!("Specified skills directory does not exist: {}", dir.display());
    }

    // 2. Current directory / skills
    let cwd_skills = PathBuf::from(DEFAULT_SKILLS_DIR);
    if cwd_skills.exists() {
        return Ok(cwd_skills);
    }

    // 3. Home directory ~/.skillterm/bootstrap-skills
    if let Some(home) = dirs::home_dir() {
        let home_skills = home.join(".skillterm").join("bootstrap-skills");
        if home_skills.exists() {
            return Ok(home_skills);
        }
    }

    // 4. Look for skills relative to executable
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            let exe_skills = exe_dir.join("skills");
            if exe_skills.exists() {
                return Ok(exe_skills);
            }
            // Also check parent (for dev builds)
            if let Some(parent) = exe_dir.parent() {
                let parent_skills = parent.join("skills");
                if parent_skills.exists() {
                    return Ok(parent_skills);
                }
            }
        }
    }

    anyhow::bail!(
        "Could not find skills directory. Use --skills-dir to specify the location of bootstrap skills."
    )
}

/// Build the prompt for skill generation
fn build_prompt(tool: &str, output_dir: &PathBuf) -> String {
    format!(
        r#"Generate a comprehensive multi-file skill for '{tool}'.

## Step 1: Classify the Tool

First, use the saas-detector skill to classify '{tool}':
- Check if it matches known SaaS patterns in the saas-detector
- If not found, search the web: "{tool} CLI documentation", "{tool} API"
- Determine: Is this a CLI tool (has man page) or a SaaS product CLI?

Output the classification before proceeding:
- Tool type: [CLI Tool / SaaS Product CLI / Cloud Provider CLI / DevOps CLI]
- Primary documentation source: [man page / web docs URL]

## Step 2: Gather Documentation

Based on classification:

### If CLI Tool (curl, jq, grep, etc.):
1. Run: man {tool}
2. Run: {tool} --help
3. Search web for examples and best practices
4. Man pages are the PRIMARY source

### If SaaS Product CLI (stripe, gh, vercel, etc.):
1. Search for official documentation
2. Find API key setup instructions
3. Find authentication/login workflow
4. Web documentation is the PRIMARY source
5. MUST include:
   - How to sign up and get API keys
   - Authentication setup (login command, env vars, config)
   - Example API calls
   - Quick start from signup to first command

## Step 3: Generate the Skill

Follow the skill-creator instructions to create:
- SKILL.md with proper YAML frontmatter
- references/*.md for detailed documentation

For SaaS products, MUST include these sections:
1. **Quick Start** - signup to first API call workflow
2. **Authentication** - how to get and configure API keys
3. **Environment Variables** - all required and optional vars
4. **API Integration** - example CLI commands and equivalent curl calls

Output location: {output_dir}
- Save main skill to: SKILL.md
- Save reference files to: references/*.md

Remember:
- For CLI tools: man pages PRIMARY, web research SECONDARY
- For SaaS: web docs PRIMARY, must include auth/API setup
- Create multi-file skills for comprehensive documentation
- Follow the exact SKILL.md format specification"#,
        tool = tool,
        output_dir = output_dir.display()
    )
}

/// Build the prompt for tool type detection only
fn build_detect_prompt(tool: &str) -> String {
    format!(
        r#"Detect the type of '{tool}' and output a classification.

Use the saas-detector skill to classify this tool:
1. Check if it matches known SaaS patterns
2. If not found, search the web: "{tool} CLI documentation", "{tool} API"
3. Determine: Is this a CLI tool (has man page) or a SaaS product CLI?

Output ONLY a YAML block with this exact format:

```yaml
tool: {tool}
is_saas: true|false
type: <CLI Tool | SaaS Product CLI | Cloud Provider CLI | DevOps CLI>
product_name: <full product name>
vendor: <company name>
documentation:
  main: <primary docs URL>
  cli_reference: <CLI specific URL if available>
authentication:
  required: true|false
  method: <api_key|oauth|token|login_command|none>
  env_var: <environment variable name if applicable>
  setup_url: <URL to get API keys/tokens if applicable>
```

Do not generate any skill files. Only output the classification."#,
        tool = tool
    )
}
