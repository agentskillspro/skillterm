# Agent Runtimes

Skillterm uses **agent runtimes** (Claude Code, Codex) instead of raw LLM APIs. This gives access to full agent capabilities: web search, file operations, bash commands, and multi-step reasoning.

## Why Agent Runtimes?

| Capability | Raw LLM API | Agent Runtime |
|------------|-------------|---------------|
| Text completion | Yes | Yes |
| Web search | No | Yes |
| Web fetch | No | Yes |
| File read/write | No | Yes |
| Bash commands | No | Yes |
| Multi-step reasoning | Manual | Automatic |
| Tool selection | Manual | Automatic |
| Error recovery | Manual | Automatic |

## Supported Runtimes

### Claude Code (Primary)

Anthropic's official CLI agent with full tool access.

```toml
[agent]
runtime = "claude-code"

[agent.claude-code]
binary = "claude"  # or full path
model = "claude-sonnet-4-20250514"
timeout_secs = 300
```

**Installation:**
```bash
# Install Claude Code
npm install -g @anthropic-ai/claude-code

# Or via direct download
curl -fsSL https://claude.ai/install.sh | sh
```

**Verify:**
```bash
claude --version
```

### Codex (Alternative)

OpenAI's code-focused agent.

```toml
[agent]
runtime = "codex"

[agent.codex]
binary = "codex"
model = "gpt-4"
approval_mode = "full-auto"
timeout_secs = 300
```

**Installation:**
```bash
npm install -g @openai/codex
```

## How It Works

When you run `skillterm generate kubectl`:

1. **Skillterm** prepares the task with:
   - Working directory: `~/.skillterm/skills/`
   - Bootstrap skills: `skill-creator`, `saas-detector`
   - Prompt: "Generate a skill for 'kubectl'"

2. **Agent Runtime** (Claude Code/Codex) executes:
   - Loads bootstrap skills as context
   - Uses web search to find documentation
   - Fetches and analyzes docs
   - Generates SKILL.md following the format
   - Writes file to skills directory

3. **Result** is captured and displayed

```
┌─────────────────────────────────────────────────────────────────────┐
│                         skillterm generate kubectl                   │
└─────────────────────────────────┬───────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────┐
│                       Claude Code (Headless)                         │
│                                                                      │
│  Skills Loaded:                                                      │
│    • skill-creator                                                  │
│    • saas-detector                                                  │
│                                                                      │
│  Agent Actions:                                                      │
│    1. WebSearch "kubectl documentation"                             │
│    2. WebFetch kubernetes.io/docs/reference/kubectl/                │
│    3. Bash "man kubectl"                                            │
│    4. Generate SKILL.md following skill-creator format              │
│    5. Write ~/.skillterm/skills/kubectl/SKILL.md                    │
│                                                                      │
└─────────────────────────────────────────────────────────────────────┘
```

## Configuration

### Full Configuration Example

```toml
# ~/.skillterm/config.toml

[agent]
# Which runtime to use
runtime = "claude-code"

# Fallback runtime if primary unavailable
fallback = "codex"

# Runtime-specific settings
[agent.claude-code]
binary = "claude"
model = "claude-sonnet-4-20250514"
timeout_secs = 300

[agent.codex]
binary = "codex"
model = "gpt-4"
approval_mode = "full-auto"
timeout_secs = 300

# Tool permissions
[agent.permissions]
# Web access
allow_web_search = true
allow_web_fetch = true

# File access (within allowed paths)
allow_read = true
allow_write = true

# Bash access
allow_bash = true

# Paths the agent can access
allowed_paths = [
    "~/.skillterm/skills",
    "~/.skillterm/bootstrap",
]

# Bash commands the agent can run
allowed_bash_commands = [
    "man",
    "which",
    "ls",
    "cat",
    "head",
    "tail",
    "echo",
]
```

### Environment Variables

```bash
# For Claude Code
export ANTHROPIC_API_KEY="sk-ant-..."

# For Codex
export OPENAI_API_KEY="sk-..."
```

## Bootstrap Skills

The agent loads "bootstrap skills" that teach it how to perform tasks:

| Skill | Purpose |
|-------|---------|
| `skill-creator` | Complete instructions for generating SKILL.md files |
| `saas-detector` | How to identify SaaS products and find their docs |

These are shipped with skillterm and located in `~/.skillterm/bootstrap/`.

### skill-creator

Teaches the agent:
- SKILL.md format specification
- How to structure content
- Quality checklist
- Examples of well-formed skills

### saas-detector

Teaches the agent:
- Known SaaS CLI patterns
- How to search for documentation
- How to classify tools
- Documentation URL patterns

## Offline Usage

Without internet, agent capabilities are limited:

| Feature | Online | Offline |
|---------|--------|---------|
| Web search | Yes | No |
| Web fetch | Yes | No |
| Man page parsing | Yes | Yes |
| --help parsing | Yes | Yes |
| Skill generation | Full | Limited |

For offline usage, the agent can still:
- Parse local man pages
- Run `--help` commands
- Generate skills from local documentation

```toml
[agent.permissions]
allow_web_search = false
allow_web_fetch = false
allow_bash = true
```

## Timeout and Performance

| Operation | Typical Time | Timeout |
|-----------|--------------|---------|
| Simple skill | 30-60s | 120s |
| SaaS skill (with web) | 60-120s | 300s |
| Complex skill | 120-180s | 300s |

Adjust timeout in config:

```toml
[agent.claude-code]
timeout_secs = 600  # 10 minutes for complex tasks
```

## Troubleshooting

### "Runtime not found"

```bash
# Check if Claude Code is installed
which claude

# Install if missing
npm install -g @anthropic-ai/claude-code
```

### "Timeout exceeded"

Increase timeout in config or simplify the task:

```toml
[agent.claude-code]
timeout_secs = 600
```

### "Permission denied"

Check agent permissions:

```toml
[agent.permissions]
allow_web_search = true
allow_bash = true
```

### "Authentication failed"

Ensure API key is set:

```bash
export ANTHROPIC_API_KEY="sk-ant-..."
```

## Cost Considerations

Agent operations use API tokens. Approximate costs per skill generation:

| Runtime | Model | Cost per Skill |
|---------|-------|----------------|
| Claude Code | Sonnet | ~$0.03-0.10 |
| Claude Code | Opus | ~$0.10-0.30 |
| Codex | GPT-4 | ~$0.05-0.15 |

Web search and fetch operations are typically included in the agent's base cost.

## Security

### Sandboxing

- Agent only accesses allowed paths
- Bash commands can be restricted
- Web access can be disabled

### Audit Logging

All agent actions are logged:

```toml
[general]
log_level = "debug"
```

Logs show:
- Tasks executed
- Tools used
- Files created/modified
- Errors encountered

## Next Steps

- [Architecture Overview](../architecture/overview.md) - System design
- [Agent Runtime](../architecture/agent-runtime.md) - Detailed agent docs
- [Bootstrap Skills](../architecture/bootstrap-skills.md) - Meta-skill docs
