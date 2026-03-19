# Skillterm

> Intelligent CLI assistance powered by Claude Code agents and skills

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.75%2B-orange.svg)](https://www.rust-lang.org/)

Skillterm transforms your terminal into an intelligent assistant. It uses **Claude Code or Codex as an agent runtime** to automatically generate skills from man pages, web documentation, and SaaS APIs - giving you contextual CLI help on demand.

## Key Innovation: Agent-Based Architecture

Unlike traditional LLM integrations that just make API calls, Skillterm leverages full agent capabilities:

```
┌─────────────────────────────────────────────────────────────────────────────┐
│  Traditional: App → Prompt → LLM API → Parse Response → Result             │
│  Limited: No tools, no web search, just text completion                    │
├─────────────────────────────────────────────────────────────────────────────┤
│  Skillterm:  App → Claude Code/Codex (Headless) → Result                   │
│                         ├── WebSearch (find docs)                          │
│                         ├── WebFetch (read docs)                           │
│                         ├── Bash (man pages, --help)                       │
│                         ├── Read/Write (skills directory)                  │
│                         └── Skills (skill-creator, saas-detector)          │
│  Powerful: Full agent with web access, file ops, multi-step reasoning     │
└─────────────────────────────────────────────────────────────────────────────┘
```

## Features

- **Agent-powered generation** - Uses Claude Code/Codex with web search, bash, and file access
- **Bootstrap skills** - Meta-skills teach the agent how to generate skills
- **Dynamic SaaS detection** - Agent searches web to identify and document SaaS CLIs
- **Tab-triggered assistance** - Integrates with zsh, bash, and fish completion
- **Skill registry** - Share skills via skillterm.io or GitHub repos
- **Offline capable** - Cached skills work without internet

## Quick Start

### Prerequisites

Install an agent runtime:

```bash
# Claude Code (recommended)
npm install -g @anthropic-ai/claude-code

# Or Codex
npm install -g @openai/codex
```

### Installation

```bash
# From crates.io
cargo install skillterm

# From source
git clone https://github.com/skillterm/skillterm
cd skillterm
cargo install --path crates/skillterm-cli
```

### Shell Setup

```bash
# Zsh (~/.zshrc)
eval "$(skillterm init zsh)"

# Bash (~/.bashrc)
eval "$(skillterm init bash)"

# Fish (~/.config/fish/config.fish)
skillterm init fish | source
```

### Configure Agent

```bash
# Set your API key (for Claude Code)
export ANTHROPIC_API_KEY="sk-ant-..."

# Or for Codex
export OPENAI_API_KEY="sk-..."
```

### Try It

```bash
# Generate a skill - agent searches web, parses docs, generates skill
skillterm generate kubectl

# Generate a SaaS skill - agent detects SaaS, fetches official docs
skillterm generate stripe

# Use tab completion with your new skills
kubectl get <TAB>
```

## How It Works

```
┌─────────────────────────────────────────────────────────────────────────────┐
│  $ skillterm generate stripe                                                │
└─────────────────────────────────┬───────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│  Skillterm CLI (Orchestrator)                                               │
│                                                                              │
│  • Prepares agent task                                                      │
│  • Loads bootstrap skills (skill-creator, saas-detector)                    │
│  • Invokes Claude Code headless                                             │
└─────────────────────────────────┬───────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│  Claude Code (Headless Agent)                                                │
│                                                                              │
│  Agent reasoning:                                                            │
│  1. Load saas-detector skill → "stripe" is a SaaS CLI                       │
│  2. WebSearch "stripe CLI documentation"                                    │
│  3. WebFetch stripe.com/docs/stripe-cli                                     │
│  4. Load skill-creator skill → Generate proper SKILL.md format              │
│  5. Write ~/.skillterm/skills/stripe/SKILL.md                               │
│                                                                              │
└─────────────────────────────────┬───────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│  Result: ~/.skillterm/skills/stripe/SKILL.md                                │
│                                                                              │
│  Now "stripe <TAB>" provides intelligent completions                        │
└─────────────────────────────────────────────────────────────────────────────┘
```

## Bootstrap Skills

Skillterm ships with "meta-skills" that teach the agent how to work:

| Skill | Purpose |
|-------|---------|
| **skill-creator** | Complete instructions for generating SKILL.md files |
| **saas-detector** | How to identify SaaS products and find their docs |

These are loaded as context when the agent runs, ensuring consistent, high-quality skill generation.

## Skills Format

Skills are Claude-compatible markdown files:

```yaml
---
name: kubectl
description: |
  Kubernetes CLI for cluster management. Use for pods, deployments,
  services, debugging. Triggers on: kubectl, k8s, kubernetes.
---

## Overview

kubectl is the command-line tool for Kubernetes cluster management.

## Common Operations

### View Resources
```bash
kubectl get pods                 # List pods
kubectl get pods -A              # All namespaces
kubectl describe pod <name>      # Details
```

### Debugging
```bash
kubectl logs <pod> -f            # Follow logs
kubectl exec -it <pod> -- sh     # Shell in
```
```

## Configuration

```toml
# ~/.skillterm/config.toml

[agent]
runtime = "claude-code"       # or "codex"
timeout_secs = 300

[agent.claude-code]
binary = "claude"
model = "claude-sonnet-4-20250514"

[agent.permissions]
allow_web_search = true
allow_web_fetch = true
allow_bash = true

[shell]
auto_complete = true
max_completions = 20

[registry]
sources = ["skillterm.io", "github"]
auto_sync = true
```

## Commands

| Command | Description |
|---------|-------------|
| `skillterm generate <cmd>` | Generate skill using agent |
| `skillterm complete <line>` | Handle shell tab completion |
| `skillterm search <query>` | Search local and registry skills |
| `skillterm install <name>` | Install skill from registry |
| `skillterm publish [path]` | Publish skill to registry |
| `skillterm list` | List installed skills |
| `skillterm init <shell>` | Output shell integration script |

## Documentation

- [Getting Started](docs/getting-started/installation.md)
- [Agent Runtimes](docs/concepts/providers.md)
- [Skills Format](docs/concepts/skills.md)
- [CLI Reference](docs/reference/cli.md)
- [Architecture](docs/architecture/overview.md)

## Project Structure

```
skillterm/
├── crates/
│   ├── skillterm-cli/        # Main binary
│   ├── skillterm-core/       # Skill parsing, types
│   ├── skillterm-agent/      # Agent runtime (Claude Code, Codex)
│   ├── skillterm-shell/      # Shell integration
│   └── skillterm-registry/   # Registry client
├── skills/                   # Bootstrap skills
│   ├── skill-creator/        # Meta-skill for generating skills
│   └── saas-detector/        # Meta-skill for SaaS identification
├── shell/                    # Shell plugin scripts
└── docs/                     # Documentation
```

## Why Agent-Based?

| Aspect | Raw LLM API | Agent Runtime |
|--------|-------------|---------------|
| Web search | Manual implementation | Built-in |
| Documentation fetch | Manual implementation | Built-in |
| Man page parsing | Manual implementation | Agent uses bash |
| Multi-step reasoning | Manual orchestration | Automatic |
| Error handling | Manual | Automatic retry |
| Extensibility | Write code | Update skills |

**The key insight**: By using Claude Code/Codex as the runtime, we get all their tools (web search, file ops, bash) for free. Improvements are made by updating bootstrap skills, not code.

## Contributing

See [CONTRIBUTING.md](docs/contributing/development.md) for development setup and guidelines.

## License

MIT License - see [LICENSE](LICENSE) for details.
