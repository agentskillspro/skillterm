# Agent Runtime

Skillterm uses Claude Code or Codex as its agent runtime, invoking them in headless mode to perform intelligent skill generation.

## Supported Runtimes

| Runtime | Description | Status |
|---------|-------------|--------|
| Claude Code | Anthropic's official CLI agent | Primary |
| Codex | OpenAI's code agent | Alternative |
| Custom Agent | Any compatible agent runtime | Extensible |

## Headless Invocation

### Claude Code

```bash
claude \
  --print \                          # Non-interactive, print output
  --output-format json \             # Structured output
  --cwd ~/.skillterm/skills \        # Working directory
  --allowedTools "Read,Write,Bash,WebSearch,WebFetch,Glob,Grep" \
  --prompt "Generate a skill for 'kubectl'. Follow the skill-creator instructions."
```

### With Skills Context

```bash
claude \
  --print \
  --cwd ~/.skillterm/skills \
  --skill ~/.skillterm/bootstrap/skill-creator \
  --skill ~/.skillterm/bootstrap/saas-detector \
  --prompt "Generate a skill for 'stripe'"
```

### Codex (Alternative)

```bash
codex \
  --quiet \
  --approval-mode full-auto \
  --working-dir ~/.skillterm/skills \
  --context-file ~/.skillterm/bootstrap/skill-creator/SKILL.md \
  "Generate a skill for 'kubectl'"
```

## Rust Integration

### Agent Trait

```rust
// crates/skillterm-agent/src/lib.rs

use async_trait::async_trait;

#[async_trait]
pub trait AgentRuntime: Send + Sync {
    /// Execute a task and return the result
    async fn execute(&self, task: AgentTask) -> Result<AgentResult>;

    /// Check if the runtime is available
    async fn is_available(&self) -> bool;

    /// Get runtime name
    fn name(&self) -> &'static str;
}

pub struct AgentTask {
    /// The task prompt
    pub prompt: String,

    /// Working directory
    pub cwd: PathBuf,

    /// Skills to load as context
    pub skills: Vec<PathBuf>,

    /// Allowed tools
    pub allowed_tools: Vec<String>,

    /// Timeout in seconds
    pub timeout: u64,
}

pub struct AgentResult {
    /// Whether the task succeeded
    pub success: bool,

    /// Output text
    pub output: String,

    /// Files created/modified
    pub files_changed: Vec<PathBuf>,

    /// Execution time
    pub duration: Duration,
}
```

### Claude Code Implementation

```rust
// crates/skillterm-agent/src/claude_code.rs

use std::process::Command;
use tokio::process::Command as AsyncCommand;

pub struct ClaudeCodeRuntime {
    binary_path: PathBuf,
    config: ClaudeCodeConfig,
}

pub struct ClaudeCodeConfig {
    pub model: String,
    pub timeout_secs: u64,
    pub allow_web: bool,
    pub allow_bash: bool,
}

impl ClaudeCodeRuntime {
    pub fn new(config: ClaudeCodeConfig) -> Result<Self> {
        let binary_path = which::which("claude")
            .map_err(|_| Error::RuntimeNotFound("claude"))?;

        Ok(Self { binary_path, config })
    }

    fn build_command(&self, task: &AgentTask) -> AsyncCommand {
        let mut cmd = AsyncCommand::new(&self.binary_path);

        cmd.arg("--print")
           .arg("--output-format").arg("json")
           .arg("--cwd").arg(&task.cwd);

        // Add skills
        for skill in &task.skills {
            cmd.arg("--skill").arg(skill);
        }

        // Add allowed tools
        let tools = task.allowed_tools.join(",");
        cmd.arg("--allowedTools").arg(&tools);

        // Add prompt
        cmd.arg("--prompt").arg(&task.prompt);

        cmd
    }
}

#[async_trait]
impl AgentRuntime for ClaudeCodeRuntime {
    async fn execute(&self, task: AgentTask) -> Result<AgentResult> {
        let mut cmd = self.build_command(&task);

        let start = Instant::now();

        let output = tokio::time::timeout(
            Duration::from_secs(task.timeout),
            cmd.output()
        ).await??;

        let duration = start.elapsed();

        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let result: serde_json::Value = serde_json::from_str(&stdout)?;

            Ok(AgentResult {
                success: true,
                output: result["output"].as_str().unwrap_or("").to_string(),
                files_changed: extract_files_changed(&result),
                duration,
            })
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(Error::AgentFailed(stderr.to_string()))
        }
    }

    async fn is_available(&self) -> bool {
        Command::new(&self.binary_path)
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn name(&self) -> &'static str {
        "claude-code"
    }
}
```

### Codex Implementation

```rust
// crates/skillterm-agent/src/codex.rs

pub struct CodexRuntime {
    binary_path: PathBuf,
    config: CodexConfig,
}

pub struct CodexConfig {
    pub model: String,
    pub timeout_secs: u64,
    pub approval_mode: String,
}

impl CodexRuntime {
    pub fn new(config: CodexConfig) -> Result<Self> {
        let binary_path = which::which("codex")
            .map_err(|_| Error::RuntimeNotFound("codex"))?;

        Ok(Self { binary_path, config })
    }
}

#[async_trait]
impl AgentRuntime for CodexRuntime {
    async fn execute(&self, task: AgentTask) -> Result<AgentResult> {
        let mut cmd = AsyncCommand::new(&self.binary_path);

        cmd.arg("--quiet")
           .arg("--approval-mode").arg("full-auto")
           .arg("--working-dir").arg(&task.cwd);

        // Add context files
        for skill in &task.skills {
            let skill_md = skill.join("SKILL.md");
            cmd.arg("--context-file").arg(&skill_md);
        }

        // Add prompt as positional argument
        cmd.arg(&task.prompt);

        // Execute...
        // Similar to Claude Code implementation
        todo!()
    }

    fn name(&self) -> &'static str {
        "codex"
    }
}
```

## Task Construction

### Generate Skill Task

```rust
pub fn create_generate_task(
    command_name: &str,
    skills_dir: &Path,
    bootstrap_dir: &Path,
) -> AgentTask {
    AgentTask {
        prompt: format!(
            "Generate a skill for '{}'. \
             Follow the skill-creator instructions precisely. \
             First use saas-detector to check if this is a SaaS product. \
             Write the skill to {}/{}/SKILL.md",
            command_name,
            skills_dir.display(),
            command_name
        ),
        cwd: skills_dir.to_path_buf(),
        skills: vec![
            bootstrap_dir.join("skill-creator"),
            bootstrap_dir.join("saas-detector"),
        ],
        allowed_tools: vec![
            "Read".to_string(),
            "Write".to_string(),
            "Bash".to_string(),
            "WebSearch".to_string(),
            "WebFetch".to_string(),
            "Glob".to_string(),
            "Grep".to_string(),
        ],
        timeout: 300,
    }
}
```

### Search Task

```rust
pub fn create_search_task(
    query: &str,
    skills_dir: &Path,
) -> AgentTask {
    AgentTask {
        prompt: format!(
            "Search for information about '{}'. \
             Use WebSearch to find documentation. \
             Summarize what you find.",
            query
        ),
        cwd: skills_dir.to_path_buf(),
        skills: vec![],
        allowed_tools: vec![
            "WebSearch".to_string(),
            "WebFetch".to_string(),
        ],
        timeout: 60,
    }
}
```

## Configuration

```toml
# ~/.skillterm/config.toml

[agent]
# Primary runtime
runtime = "claude-code"

# Runtime-specific settings
[agent.claude-code]
binary = "claude"              # or full path
model = "claude-sonnet-4-20250514"
timeout_secs = 300

[agent.codex]
binary = "codex"
model = "gpt-4"
approval_mode = "full-auto"
timeout_secs = 300

# Tool permissions
[agent.permissions]
allow_web_search = true
allow_web_fetch = true
allow_bash = true
allow_write = true

# Paths agent can access
allowed_paths = [
    "~/.skillterm/skills",
    "~/.skillterm/bootstrap",
]

# Commands agent can run
allowed_bash_commands = [
    "man",
    "which",
    "ls",
    "cat",
    "head",
    "tail",
]
```

## Error Handling

### Common Errors

| Error | Cause | Resolution |
|-------|-------|------------|
| `RuntimeNotFound` | Claude/Codex not installed | Install runtime |
| `Timeout` | Task took too long | Increase timeout |
| `PermissionDenied` | Tool not allowed | Check permissions |
| `OutputParseFailed` | Invalid agent output | Check agent logs |

### Retry Strategy

```rust
impl AgentRuntime for ClaudeCodeRuntime {
    async fn execute_with_retry(
        &self,
        task: AgentTask,
        max_retries: u32,
    ) -> Result<AgentResult> {
        let mut last_error = None;

        for attempt in 0..max_retries {
            match self.execute(task.clone()).await {
                Ok(result) => return Ok(result),
                Err(e) => {
                    tracing::warn!(
                        "Agent attempt {} failed: {}",
                        attempt + 1,
                        e
                    );
                    last_error = Some(e);

                    // Exponential backoff
                    let delay = Duration::from_secs(2u64.pow(attempt));
                    tokio::time::sleep(delay).await;
                }
            }
        }

        Err(last_error.unwrap())
    }
}
```

## Streaming Output

For long-running tasks, stream output to user:

```rust
pub async fn execute_streaming(
    &self,
    task: AgentTask,
    mut on_output: impl FnMut(&str),
) -> Result<AgentResult> {
    let mut cmd = self.build_command(&task);
    cmd.stdout(Stdio::piped());

    let mut child = cmd.spawn()?;
    let stdout = child.stdout.take().unwrap();
    let reader = BufReader::new(stdout);

    for line in reader.lines() {
        let line = line?;
        on_output(&line);
    }

    let status = child.wait().await?;
    // ...
}
```

## Testing

### Mock Runtime

```rust
pub struct MockRuntime {
    responses: HashMap<String, AgentResult>,
}

impl MockRuntime {
    pub fn new() -> Self {
        Self { responses: HashMap::new() }
    }

    pub fn with_response(mut self, prompt: &str, result: AgentResult) -> Self {
        self.responses.insert(prompt.to_string(), result);
        self
    }
}

#[async_trait]
impl AgentRuntime for MockRuntime {
    async fn execute(&self, task: AgentTask) -> Result<AgentResult> {
        self.responses
            .get(&task.prompt)
            .cloned()
            .ok_or(Error::NotMocked)
    }
}
```

### Integration Test

```rust
#[tokio::test]
async fn test_claude_code_runtime() {
    let runtime = ClaudeCodeRuntime::new(Default::default()).unwrap();

    if !runtime.is_available().await {
        eprintln!("Claude Code not installed, skipping test");
        return;
    }

    let task = AgentTask {
        prompt: "What is 2 + 2?".to_string(),
        cwd: std::env::temp_dir(),
        skills: vec![],
        allowed_tools: vec![],
        timeout: 30,
    };

    let result = runtime.execute(task).await.unwrap();
    assert!(result.success);
    assert!(result.output.contains("4"));
}
```
