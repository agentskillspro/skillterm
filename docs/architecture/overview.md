# Architecture Overview

Skillterm is a Rust-based orchestrator that leverages **Claude Code or Codex as the agent runtime** for intelligent skill generation. Instead of making raw LLM API calls, skillterm invokes Claude Code/Codex in headless mode with access to the skills directory and bootstrap skills.

## Core Innovation: Agent-Based Architecture

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                         Traditional LLM Approach                             │
│                                                                              │
│   App  ──▶  Build Prompt  ──▶  LLM API  ──▶  Parse Response  ──▶  Result   │
│                                                                              │
│   Limited: No tools, no web search, no file access, just text completion    │
└─────────────────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────────────────┐
│                       Skillterm Agent Approach                               │
│                                                                              │
│   Skillterm  ──▶  Claude Code/Codex (Headless)  ──▶  Result                 │
│                         │                                                    │
│                         ├── Web Search (find docs)                          │
│                         ├── Web Fetch (read docs)                           │
│                         ├── Bash (run man, --help)                          │
│                         ├── Read/Write (skills dir)                         │
│                         └── Skills (skill-creator, saas-detector)           │
│                                                                              │
│   Powerful: Full agent capabilities, tools, web access, file operations    │
└─────────────────────────────────────────────────────────────────────────────┘
```

## High-Level Architecture

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                              User's Terminal                                 │
│                                                                              │
│  $ skillterm generate stripe                                                │
└─────────────────────────────────────────────────────────────────────────────┘
                                     │
                                     ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│                            skillterm CLI                                     │
│                                                                              │
│  ┌───────────────────────────────────────────────────────────────────────┐  │
│  │ Orchestrator                                                           │  │
│  │                                                                        │  │
│  │  • Parse command                                                       │  │
│  │  • Check local skill cache                                            │  │
│  │  • Prepare agent invocation                                           │  │
│  │  • Execute Claude Code/Codex headless                                 │  │
│  │  • Capture and store results                                          │  │
│  └───────────────────────────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────────────────────────┘
                                     │
                                     │ Invokes headless agent
                                     ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│                     Claude Code / Codex (Headless Mode)                      │
│                                                                              │
│  Working Directory: ~/.skillterm/skills/                                    │
│                                                                              │
│  ┌─────────────────────────────────────────────────────────────────────┐    │
│  │ Bootstrap Skills Loaded:                                             │    │
│  │                                                                      │    │
│  │  • skill-creator    (how to generate skills)                        │    │
│  │  • saas-detector    (identify SaaS products via web search)         │    │
│  │                                                                      │    │
│  └─────────────────────────────────────────────────────────────────────┘    │
│                                                                              │
│  ┌─────────────────────────────────────────────────────────────────────┐    │
│  │ Available Tools:                                                     │    │
│  │                                                                      │    │
│  │  • WebSearch    - Find documentation online                         │    │
│  │  • WebFetch     - Read documentation pages                          │    │
│  │  • Bash         - Run man pages, --help, system commands            │    │
│  │  • Read/Write   - Access skills directory                           │    │
│  │  • Glob/Grep    - Search existing skills                            │    │
│  │                                                                      │    │
│  └─────────────────────────────────────────────────────────────────────┘    │
│                                                                              │
│  Task: "Generate a skill for 'stripe'. Use the skill-creator instructions." │
│                                                                              │
└─────────────────────────────────────────────────────────────────────────────┘
                                     │
                                     │ Agent performs:
                                     │  1. Load saas-detector skill
                                     │  2. WebSearch "stripe CLI documentation"
                                     │  3. WebFetch stripe.com/docs/stripe-cli
                                     │  4. Load skill-creator skill
                                     │  5. Generate SKILL.md following format
                                     │  6. Write to ~/.skillterm/skills/stripe/
                                     ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│                              Output                                          │
│                                                                              │
│  ~/.skillterm/skills/stripe/SKILL.md                                       │
│                                                                              │
└─────────────────────────────────────────────────────────────────────────────┘
```

## Key Components

### 1. Skillterm CLI (Rust)

The orchestrator that:
- Parses user commands
- Manages local skill cache
- Invokes Claude Code/Codex in headless mode
- Handles shell integration
- Manages registry sync

### 2. Claude Code/Codex Agent Runtime

The intelligent backend that:
- Has access to all Claude Code tools (web search, fetch, bash, files)
- Loads bootstrap skills as instructions
- Performs multi-step research and generation
- Writes results to skills directory

### 3. Bootstrap Skills

Meta-skills that teach the agent how to work:

| Skill | Purpose |
|-------|---------|
| `skill-creator` | Complete instructions for generating SKILL.md files |
| `saas-detector` | How to identify SaaS products and find their docs |

### 4. Skills Directory

```
~/.skillterm/
├── skills/                      # User's generated/installed skills
│   ├── kubectl/
│   │   └── SKILL.md
│   ├── stripe/
│   │   └── SKILL.md
│   └── ...
├── bootstrap/                   # Bootstrap skills (read-only)
│   ├── skill-creator/
│   │   ├── SKILL.md
│   │   └── references/
│   └── saas-detector/
│       └── SKILL.md
└── config.toml
```

## Agent Invocation

### Headless Claude Code

```bash
# Skillterm internally runs:
claude --headless \
  --cwd ~/.skillterm/skills \
  --skill-path ~/.skillterm/bootstrap \
  --prompt "Generate a skill for 'kubectl'. Follow the skill-creator instructions."
```

### Headless Codex

```bash
# Alternative with Codex:
codex --headless \
  --working-dir ~/.skillterm/skills \
  --context-file ~/.skillterm/bootstrap/skill-creator/SKILL.md \
  --task "Generate a skill for 'kubectl'"
```

## Agent Configuration

```toml
# ~/.skillterm/config.toml

[agent]
# Which agent runtime to use
runtime = "claude-code"  # or "codex"

# Path to agent binary
claude_code_path = "claude"
codex_path = "codex"

# Agent model (if configurable)
model = "claude-sonnet-4-20250514"

# Timeout for agent execution
timeout_secs = 300

# Allow web access
allow_web = true

# Allow bash execution
allow_bash = true

[agent.permissions]
# Directories agent can access
allowed_paths = [
  "~/.skillterm/skills",
  "~/.skillterm/bootstrap",
]
```

## Skill Generation Flow (Agent-Based)

```
┌─────────────────────────────────────────────────────────────────────────────┐
│ User: skillterm generate stripe                                              │
└─────────────────────────────────┬───────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 1. ORCHESTRATOR (Rust)                                                       │
│                                                                              │
│    • Check if "stripe" skill exists locally → No                            │
│    • Prepare agent invocation                                                │
│    • Set working directory to ~/.skillterm/skills/                          │
│    • Load bootstrap skills as context                                        │
│                                                                              │
└─────────────────────────────────┬───────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 2. AGENT EXECUTION (Claude Code Headless)                                    │
│                                                                              │
│    Task: "Generate a skill for 'stripe'"                                    │
│    Context: skill-creator + saas-detector skills loaded                     │
│                                                                              │
│    ┌─────────────────────────────────────────────────────────────────┐      │
│    │ Agent Reasoning:                                                 │      │
│    │                                                                  │      │
│    │ 1. "stripe" - let me check if this is a SaaS product           │      │
│    │    → Load saas-detector skill                                   │      │
│    │    → Yes, Stripe is a SaaS CLI                                  │      │
│    │                                                                  │      │
│    │ 2. Find documentation                                           │      │
│    │    → WebSearch: "stripe CLI documentation"                      │      │
│    │    → Found: stripe.com/docs/stripe-cli                          │      │
│    │                                                                  │      │
│    │ 3. Fetch and analyze documentation                              │      │
│    │    → WebFetch: stripe.com/docs/stripe-cli                       │      │
│    │    → WebFetch: stripe.com/docs/stripe-cli/commands              │      │
│    │    → Extract commands, options, examples                        │      │
│    │                                                                  │      │
│    │ 4. Generate skill following skill-creator format                │      │
│    │    → Load skill-creator skill                                   │      │
│    │    → Create SKILL.md with proper structure                      │      │
│    │                                                                  │      │
│    │ 5. Write to skills directory                                    │      │
│    │    → mkdir stripe/                                              │      │
│    │    → Write SKILL.md                                             │      │
│    └─────────────────────────────────────────────────────────────────┘      │
│                                                                              │
└─────────────────────────────────┬───────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│ 3. RESULT                                                                    │
│                                                                              │
│    ~/.skillterm/skills/stripe/SKILL.md created                              │
│    Agent output captured and displayed to user                               │
│                                                                              │
└─────────────────────────────────────────────────────────────────────────────┘
```

## Why Agent-Based Architecture?

### Advantages Over Raw LLM APIs

| Aspect | Raw LLM API | Agent Runtime |
|--------|-------------|---------------|
| Web Search | Not available | Built-in |
| Web Fetch | Not available | Built-in |
| File Access | Not available | Built-in |
| Bash Commands | Not available | Built-in |
| Multi-step Reasoning | Manual orchestration | Automatic |
| Tool Selection | Manual | Automatic |
| Error Recovery | Manual | Automatic |

### Skill-Driven Intelligence

The agent's behavior is controlled by skills:
- **skill-creator**: Defines how to generate skills
- **saas-detector**: Defines how to identify SaaS products
- **Future skills**: Can add more meta-skills for specialized tasks

This means improvements are made by updating skills, not code.

## Crate Structure (Simplified)

```
skillterm/
├── crates/
│   ├── skillterm-core/       # Types, skill parsing, storage
│   ├── skillterm-agent/      # Agent runtime invocation
│   │   ├── claude_code.rs    # Claude Code headless integration
│   │   └── codex.rs          # Codex headless integration
│   ├── skillterm-shell/      # Shell integration
│   ├── skillterm-registry/   # Registry client
│   └── skillterm-cli/        # CLI binary
├── skills/                   # Bootstrap skills (shipped with binary)
│   ├── skill-creator/
│   └── saas-detector/
└── docs/
```

Note: `skillterm-llm`, `skillterm-manpage`, `skillterm-web` are **no longer needed** - the agent handles all of this with its built-in tools.

## Security Considerations

### Agent Sandboxing

- Agent only has access to `~/.skillterm/` directory
- Web access can be disabled if needed
- Bash commands are limited to read-only operations by default

### Skill Validation

- Generated skills are validated before saving
- Malformed SKILL.md files are rejected
- Bootstrap skills are read-only

### Agent Output

- All agent output is captured and logged
- Errors are reported to user
- No silent failures

## Configuration

```toml
# ~/.skillterm/config.toml

[general]
log_level = "info"

[agent]
runtime = "claude-code"
model = "claude-sonnet-4-20250514"
timeout_secs = 300
allow_web = true
allow_bash = true

[shell]
auto_complete = true
max_completions = 20

[registry]
sources = ["skillterm.io", "github"]
auto_sync = true
```

## Next Steps

- [Agent Runtime](agent-runtime.md) - Detailed agent invocation
- [Bootstrap Skills](bootstrap-skills.md) - Meta-skill documentation
- [Crate Structure](crate-structure.md) - Code organization
