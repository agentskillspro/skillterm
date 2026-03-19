//! Agent runtime abstraction for executing headless AI agents

use async_trait::async_trait;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::time::timeout;
use tracing::{debug, info, warn};

use crate::error::AgentError;
use crate::output::AgentOutput;

/// Configuration for an agent task
#[derive(Debug, Clone)]
pub struct AgentTask {
    /// The prompt to send to the agent
    pub prompt: String,

    /// Working directory for the agent
    pub cwd: PathBuf,

    /// Skill files to load as system prompt
    pub skills: Vec<PathBuf>,

    /// Tools the agent is allowed to use
    pub allowed_tools: Vec<String>,

    /// Maximum duration for the task
    pub timeout: Duration,

    /// Model to use (e.g., "sonnet", "opus")
    pub model: String,
}

impl Default for AgentTask {
    fn default() -> Self {
        Self {
            prompt: String::new(),
            cwd: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            skills: Vec::new(),
            allowed_tools: vec![
                "Bash".to_string(),
                "Read".to_string(),
                "Write".to_string(),
                "Edit".to_string(),
                "Glob".to_string(),
                "Grep".to_string(),
                "WebSearch".to_string(),
                "WebFetch".to_string(),
            ],
            timeout: Duration::from_secs(300), // 5 minutes default
            model: "sonnet".to_string(),
        }
    }
}

impl AgentTask {
    /// Create a new agent task with the given prompt
    pub fn new(prompt: impl Into<String>) -> Self {
        Self {
            prompt: prompt.into(),
            ..Default::default()
        }
    }

    /// Set the working directory
    pub fn cwd(mut self, cwd: impl Into<PathBuf>) -> Self {
        self.cwd = cwd.into();
        self
    }

    /// Add a skill file to load
    pub fn skill(mut self, skill: impl Into<PathBuf>) -> Self {
        self.skills.push(skill.into());
        self
    }

    /// Set the allowed tools
    pub fn allowed_tools(mut self, tools: Vec<String>) -> Self {
        self.allowed_tools = tools;
        self
    }

    /// Set the timeout duration
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Set the model
    pub fn model(mut self, model: impl Into<String>) -> Self {
        self.model = model.into();
        self
    }
}

/// Trait for agent runtimes that can execute tasks
#[async_trait]
pub trait AgentRuntime: Send + Sync {
    /// Execute an agent task and return the output
    async fn execute(&self, task: AgentTask) -> Result<AgentOutput, AgentError>;

    /// Check if the agent runtime is available
    async fn is_available(&self) -> bool;

    /// Get the name of this runtime
    fn name(&self) -> &str;
}

/// Claude Code runtime implementation
pub struct ClaudeCodeRuntime {
    /// Path to the claude binary (default: "claude")
    binary_path: String,
}

impl Default for ClaudeCodeRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl ClaudeCodeRuntime {
    /// Create a new Claude Code runtime with default binary path
    pub fn new() -> Self {
        Self {
            binary_path: "claude".to_string(),
        }
    }

    /// Create a new runtime with a custom binary path
    pub fn with_binary_path(binary_path: impl Into<String>) -> Self {
        Self {
            binary_path: binary_path.into(),
        }
    }

    /// Load and concatenate skill files into a system prompt
    async fn load_skills(&self, skills: &[PathBuf]) -> Result<String, AgentError> {
        let mut system_prompt = String::new();

        for skill_path in skills {
            let content = tokio::fs::read_to_string(skill_path)
                .await
                .map_err(|e| AgentError::SkillReadFailed(format!("{}: {}", skill_path.display(), e)))?;

            if !system_prompt.is_empty() {
                system_prompt.push_str("\n\n---\n\n");
            }
            system_prompt.push_str(&content);
        }

        Ok(system_prompt)
    }

    /// Build the command arguments for claude CLI
    fn build_args(&self, task: &AgentTask, system_prompt: &str) -> Vec<String> {
        let mut args = vec![
            "--print".to_string(),
            "--output-format".to_string(),
            "json".to_string(),
            "--model".to_string(),
            task.model.clone(),
            "--dangerously-skip-permissions".to_string(),
        ];

        // Add system prompt if we have skills loaded
        if !system_prompt.is_empty() {
            args.push("--system-prompt".to_string());
            args.push(system_prompt.to_string());
        }

        // Add allowed tools
        if !task.allowed_tools.is_empty() {
            args.push("--allowedTools".to_string());
            args.push(task.allowed_tools.join(","));
        }

        // Add -- to separate options from positional arguments
        // This ensures the prompt isn't misinterpreted as a flag
        args.push("--".to_string());

        // Add the prompt as positional argument
        args.push(task.prompt.clone());

        args
    }
}

#[async_trait]
impl AgentRuntime for ClaudeCodeRuntime {
    async fn execute(&self, task: AgentTask) -> Result<AgentOutput, AgentError> {
        // Check if binary exists
        if !self.is_available().await {
            return Err(AgentError::BinaryNotFound(self.binary_path.clone()));
        }

        // Load skills into system prompt
        let system_prompt = self.load_skills(&task.skills).await?;

        debug!(
            skills_count = task.skills.len(),
            system_prompt_len = system_prompt.len(),
            "Loaded skills into system prompt"
        );

        // Build command arguments
        let args = self.build_args(&task, &system_prompt);

        debug!(
            binary = %self.binary_path,
            cwd = %task.cwd.display(),
            args_count = args.len(),
            "Executing claude command"
        );

        // Create the command
        let mut cmd = Command::new(&self.binary_path);
        cmd.args(&args)
            .current_dir(&task.cwd)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        // Spawn the process
        let mut child = cmd.spawn()?;

        // Wait for completion with timeout
        let result = timeout(task.timeout, async {
            let status = child.wait().await?;

            let mut stdout = String::new();
            let mut stderr = String::new();

            if let Some(mut out) = child.stdout.take() {
                out.read_to_string(&mut stdout).await?;
            }
            if let Some(mut err) = child.stderr.take() {
                err.read_to_string(&mut stderr).await?;
            }

            Ok::<_, std::io::Error>((status, stdout, stderr))
        })
        .await;

        match result {
            Ok(Ok((status, stdout, stderr))) => {
                if !status.success() {
                    let code = status.code().unwrap_or(-1);
                    warn!(
                        exit_code = code,
                        stderr = %stderr,
                        "Claude command failed"
                    );
                    return Err(AgentError::NonZeroExit { code, stderr });
                }

                // Parse the JSON output
                debug!(stdout_len = stdout.len(), "Parsing agent output");

                let output: AgentOutput = serde_json::from_str(&stdout)?;

                if output.is_error {
                    return Err(AgentError::AgentReportedError(output.result));
                }

                info!(
                    duration = %output.duration_display(),
                    cost = %output.cost_display(),
                    turns = output.num_turns,
                    "Agent task completed"
                );

                Ok(output)
            }
            Ok(Err(e)) => Err(AgentError::ProcessSpawnFailed(e)),
            Err(_) => {
                // Timeout occurred - process is killed automatically due to kill_on_drop
                warn!(timeout = ?task.timeout, "Agent task timed out");
                Err(AgentError::Timeout(task.timeout))
            }
        }
    }

    async fn is_available(&self) -> bool {
        Command::new("which")
            .arg(&self.binary_path)
            .output()
            .await
            .map(|output| output.status.success())
            .unwrap_or(false)
    }

    fn name(&self) -> &str {
        "claude-code"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_agent_task_builder() {
        let task = AgentTask::new("Generate a skill")
            .cwd("/tmp")
            .model("opus")
            .timeout(Duration::from_secs(60));

        assert_eq!(task.prompt, "Generate a skill");
        assert_eq!(task.cwd, PathBuf::from("/tmp"));
        assert_eq!(task.model, "opus");
        assert_eq!(task.timeout, Duration::from_secs(60));
    }

    #[test]
    fn test_build_args() {
        let runtime = ClaudeCodeRuntime::new();
        let task = AgentTask::new("Test prompt")
            .model("sonnet")
            .allowed_tools(vec!["Bash".to_string(), "Write".to_string()]);

        let args = runtime.build_args(&task, "System prompt content");

        assert!(args.contains(&"--print".to_string()));
        assert!(args.contains(&"--output-format".to_string()));
        assert!(args.contains(&"json".to_string()));
        assert!(args.contains(&"--model".to_string()));
        assert!(args.contains(&"sonnet".to_string()));
        assert!(args.contains(&"--system-prompt".to_string()));
        assert!(args.contains(&"System prompt content".to_string()));
        assert!(args.contains(&"--allowedTools".to_string()));
        assert!(args.contains(&"Bash,Write".to_string()));
        assert!(args.contains(&"--".to_string())); // Options/positional separator
        assert!(args.contains(&"Test prompt".to_string()));
    }
}
