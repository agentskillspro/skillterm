# Agent Runtimes

Skillterm delegates skill research and generation to a headless coding agent. Two runtimes are supported.

## Runtime priority

1. **Claude Code** - primary (Anthropic's official CLI)
2. **Codex** - secondary (OpenAI alternative)
3. **Custom** - future, via the pluggable `AgentRuntime` trait

## The `AgentRuntime` trait

The `skillterm-agent` crate defines the trait that any runtime must implement:

```rust
pub struct AgentTask {
    pub prompt: String,
    pub cwd: PathBuf,
    pub skills: Vec<PathBuf>,
    pub allowed_tools: Vec<String>,
    pub timeout: Duration,
    pub model: String,
}

pub trait AgentRuntime {
    async fn execute(&self, task: AgentTask) -> Result<AgentOutput>;
    async fn is_available(&self) -> bool;
    fn name(&self) -> &str;
}
```

The CLI builds an `AgentTask`, hands it to a runtime, and parses the structured `AgentOutput`.

## Claude Code (validated)

The Claude Code runtime invokes the agent in headless print mode:

```bash
claude --print --output-format json --model sonnet \
  --dangerously-skip-permissions \
  --system-prompt "$(cat skill-creator.md)" \
  "Generate a SKILL.md for 'curl'. Save to ~/.skillterm/skills/curl/SKILL.md"
```

Key flags:

- `--print` runs headless and exits.
- `--output-format json` returns a structured result including cost / token usage.
- `--system-prompt` is how bootstrap skills are injected (not `--skill`).
- `--dangerously-skip-permissions` permits Bash and Write tool calls non-interactively.

### Capability matrix

| Capability            | Claude Code             | Codex   | Notes                            |
|-----------------------|-------------------------|---------|----------------------------------|
| Headless mode         | yes (`--print`)         | TBD     | Works                            |
| Skill/context loading | yes (`--system-prompt`) | TBD     | Inject full skill content        |
| WebSearch             | built-in                | TBD     | Automatic                        |
| WebFetch              | built-in                | TBD     | Automatic                        |
| Bash execution        | built-in                | TBD     | Needs `--dangerously-skip-permissions` |
| File write            | built-in                | TBD     | Needs `--dangerously-skip-permissions` |
| Streaming output      | not in print mode       | TBD     | Use session_id for continuation  |
| JSON output           | yes (`--output-format`) | TBD     | Includes cost / usage            |

## Codex

Codex support is planned via `--quiet --approval-mode full-auto`. The same `AgentRuntime` trait applies; specific flag handling lives in the runtime implementation.
