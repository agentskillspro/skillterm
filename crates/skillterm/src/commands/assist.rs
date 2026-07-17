//! Assist command - converts natural language to CLI commands

use anyhow::{Context, Result};
use skillterm_agent::{AgentRuntime, AgentTask, ClaudeCodeRuntime};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Known CLI tools to detect in input
const KNOWN_TOOLS: &[&str] = &[
    "curl", "wget", "git", "docker", "kubectl", "helm", "terraform", "aws", "gcloud", "az",
    "gh", "stripe", "vercel", "netlify", "heroku", "fly", "railway", "npm", "yarn", "pnpm",
    "cargo", "rustc", "go", "python", "pip", "node", "deno", "bun", "make", "cmake", "gcc",
    "clang", "jq", "yq", "sed", "awk", "grep", "find", "xargs", "tar", "zip", "unzip", "ssh",
    "scp", "rsync", "ffmpeg", "imagemagick", "pandoc", "latex", "psql", "mysql", "redis-cli",
    "mongo", "sqlite3", "httpie", "http", "openssl", "gpg", "pass", "vault", "consul",
];

/// Run the assist command
pub async fn run(input: String, model: String, skills_dir: Option<PathBuf>) -> Result<()> {
    // Detect tools mentioned in input
    let detected_tools = detect_tools(&input);

    // Find skills directory
    let skills_dir = find_skills_dir(skills_dir)?;

    // Load relevant skills
    let skill_paths = load_skills_for_tools(&detected_tools, &skills_dir);

    // Create the agent runtime
    let runtime = ClaudeCodeRuntime::new();

    // Check if Claude Code is available
    if !runtime.is_available().await {
        anyhow::bail!(
            "Claude Code not found. Install it with: npm install -g @anthropic-ai/claude-code"
        );
    }

    // Build the prompt
    let prompt = build_assist_prompt(&input, &detected_tools);

    // Create the agent task with short timeout (interactive use)
    let task = AgentTask::new(prompt)
        .model(&model)
        .timeout(Duration::from_secs(30)) // Fast response for interactive use
        .allowed_tools(vec![]); // No tools needed, just generate command

    // Add skills to the task
    let task = skill_paths
        .into_iter()
        .fold(task, |task, skill| task.skill(skill));

    // Execute the task
    let output = runtime.execute(task).await?;

    // Output just the command (for shell to capture)
    // Extract command from result - look for code block or clean line
    let command = extract_command(&output.result);
    print!("{}", command);

    Ok(())
}

/// Detect known tools mentioned in the input
fn detect_tools(input: &str) -> Vec<String> {
    let input_lower = input.to_lowercase();
    let words: Vec<&str> = input_lower.split_whitespace().collect();

    KNOWN_TOOLS
        .iter()
        .filter(|tool| words.iter().any(|w| w == *tool || w.starts_with(&format!("{}-", tool))))
        .map(|s| s.to_string())
        .collect()
}

/// Find skills directory
fn find_skills_dir(explicit_dir: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(dir) = explicit_dir
        && dir.exists()
    {
        return Ok(dir);
    }

    // Check home directory
    if let Some(home) = dirs::home_dir() {
        let home_skills = home.join(".skillterm").join("skills");
        if home_skills.exists() {
            return Ok(home_skills);
        }
    }

    // Check current directory
    let cwd_skills = PathBuf::from("skills");
    if cwd_skills.exists() {
        return Ok(cwd_skills);
    }

    // Return home dir even if it doesn't exist (we'll just have no skills)
    Ok(dirs::home_dir()
        .context("Could not determine home directory")?
        .join(".skillterm")
        .join("skills"))
}

/// Load skills for detected tools
fn load_skills_for_tools(tools: &[String], skills_dir: &Path) -> Vec<PathBuf> {
    tools
        .iter()
        .filter_map(|tool| {
            let skill_path = skills_dir.join(tool).join("SKILL.md");
            if skill_path.exists() {
                Some(skill_path)
            } else {
                None
            }
        })
        .collect()
}

/// Build the prompt for command generation
fn build_assist_prompt(input: &str, detected_tools: &[String]) -> String {
    let tools_context = if detected_tools.is_empty() {
        "No specific tools detected. Infer the appropriate command.".to_string()
    } else {
        format!("Detected tools: {}", detected_tools.join(", "))
    };

    format!(
        r#"Convert this to an executable shell command:

"{input}"

{tools_context}

Rules:
1. Output ONLY the command, nothing else
2. No explanations, no markdown, no code blocks
3. Use proper flags and syntax
4. Include placeholders like <value> for user-provided values
5. If multiple commands needed, separate with && or use subshell

Example inputs and outputs:
- "curl post json to api" → curl -X POST -H "Content-Type: application/json" -d '<json>' <url>
- "git commit with message fix bug" → git commit -m "fix bug"
- "find large files over 100mb" → find . -type f -size +100M
- "docker run nginx on port 8080" → docker run -p 8080:80 nginx

Output the command now:"#,
        input = input,
        tools_context = tools_context
    )
}

/// Extract command from AI response
fn extract_command(result: &str) -> String {
    let result = result.trim();

    // If it's wrapped in code block, extract it
    if result.starts_with("```") {
        let lines: Vec<&str> = result.lines().collect();
        if lines.len() >= 2 {
            // Skip first line (```bash or ```) and last line (```)
            let start = 1;
            let end = if lines.last().is_some_and(|l| l.trim() == "```") {
                lines.len() - 1
            } else {
                lines.len()
            };
            return lines[start..end].join("\n").trim().to_string();
        }
    }

    // If it starts with $ or >, strip it
    if let Some(stripped) = result.strip_prefix("$ ") {
        return stripped.to_string();
    }
    if let Some(stripped) = result.strip_prefix("> ") {
        return stripped.to_string();
    }

    result.to_string()
}
