# skillterm

> skillterm is an open-source agentic terminal assistant that generates Claude Agent Skills (SKILL.md) from your docs and man pages — and installs verified skills from the ClaudeSkillPro registry.

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Website](https://img.shields.io/badge/site-skillterm.claudeskillspro.com-6e56cf.svg)](https://skillterm.claudeskillspro.com)

**skillterm** is an AI terminal assistant and CLI copilot. It uses **Claude Code or Codex as an agent runtime** to automatically generate Agent Skills (`SKILL.md`) from man pages, web documentation, and SaaS APIs — then lets you install verified, benchmarked skills straight from the ClaudeSkillPro marketplace. Author skills locally, validate them, and pull down the ones the community already trusts, all from your terminal.

Keywords: *AI terminal assistant, CLI copilot, generate SKILL.md, Claude Code CLI, agentic terminal, install claude skills.*

## Key Innovation: Agent-Based Architecture

Unlike traditional LLM integrations that just make API calls, skillterm leverages full agent capabilities:

```
┌─────────────────────────────────────────────────────────────────────────────┐
│  Traditional: App → Prompt → LLM API → Parse Response → Result             │
│  Limited: No tools, no web search, just text completion                    │
├─────────────────────────────────────────────────────────────────────────────┤
│  skillterm:  App → Claude Code/Codex (Headless) → Result                   │
│                         ├── WebSearch (find docs)                          │
│                         ├── WebFetch (read docs)                           │
│                         ├── Bash (man pages, --help)                       │
│                         ├── Read/Write (skills directory)                  │
│                         └── Skills (skill-creator, saas-detector)          │
│  Powerful: Full agent with web access, file ops, multi-step reasoning     │
└─────────────────────────────────────────────────────────────────────────────┘
```

## Features

- **Agent-powered generation** - Uses Claude Code/Codex with web search, bash, and file access to generate `SKILL.md`
- **Bootstrap skills** - Meta-skills teach the agent how to generate skills
- **Dynamic SaaS detection** - Agent searches web to identify and document SaaS CLIs
- **Tab-triggered assistance** - Integrates with zsh, bash, and fish completion
- **ClaudeSkillPro registry** - Search, show, and install verified skills from the CSP marketplace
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

# From npm
npx @claudeskillspro/skillterm --help

# From source
git clone https://github.com/claudeskillspro/skillterm
cd skillterm
cargo install --path crates/skillterm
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

# Search the ClaudeSkillPro registry and install a verified skill
skillterm search stripe
skillterm install stripe-refunds
```

## Registry

skillterm is the terminal front-door to the **ClaudeSkillPro (CSP) registry** — the place to discover, vet, and install Agent Skills. skillterm authors skills locally and installs verified ones from ClaudeSkillPro.

```bash
# Search the marketplace (compact table: name, vertical, price, trust badge)
skillterm search "postgres backups"
skillterm search stripe --vertical payments

# Inspect a skill: verified seal, pruf quality score, eval score
skillterm show stripe-refunds --registry

# Install a skill into ~/.skillterm/skills (paid skills print a purchase link)
skillterm install stripe-refunds
```

- The registry base URL defaults to `https://api.claudeskillspro.com` and can be overridden with the `SKILLTERM_REGISTRY_URL` environment variable.
- Free skills install directly. **Paid skills** without an entitlement return a clear message with a purchase link (`https://www.claudeskillspro.com/marketplace/<slug>`).
- Each registry skill carries a **✓ CSP Verified** seal, a **pruf quality score** (0–100), and an optional **eval score** from the ClaudeSkillPro benchmarks.

Skills you author with skillterm can be validated with **[pruf](https://pruf.claudeskillspro.com)** (does the skill fire?) and security-scanned with **[kungfu](https://kungfu.claudeskillspro.com)** (is it safe? can I self-host?) before you publish them.

### The confidence stack

| Question | Tool | |
|---|---|---|
| Does the skill fire? | **[pruf](https://pruf.claudeskillspro.com)** | validation & tracing for `SKILL.md` |
| Is it safe? Can I self-host? | **[kungfu](https://kungfu.claudeskillspro.com)** | security scanning + private skills server |
| Which model should run it? | **[serum](https://serum.claudeskillspro.com)** | behavioral LLM testing & AQ scoring |
| Does it produce good output? | **[ClaudeSkillPro](https://www.claudeskillspro.com/benchmarks)** | curated skill evals & benchmarks |

**skillterm** is the terminal front-door of this stack: it authors skills and installs verified ones from ClaudeSkillPro.

## How It Works

```
┌─────────────────────────────────────────────────────────────────────────────┐
│  $ skillterm generate stripe                                                │
└─────────────────────────────────┬───────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│  skillterm CLI (Orchestrator)                                               │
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

skillterm ships with "meta-skills" that teach the agent how to work:

| Skill | Purpose |
|-------|---------|
| **skill-creator** | Complete instructions for generating SKILL.md files |
| **saas-detector** | How to identify SaaS products and find their docs |

These are loaded as context when the agent runs, ensuring consistent, high-quality skill generation.

## Skills Format

Skills are Claude-compatible markdown files (`SKILL.md`):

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
...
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
# ClaudeSkillPro is the default registry; GitHub repos are an optional secondary source.
sources = ["claudeskillspro", "github"]
# Override the API base URL (or set SKILLTERM_REGISTRY_URL).
url = "https://api.claudeskillspro.com"
auto_sync = true
```

## Commands

| Command | Description |
|---------|-------------|
| `skillterm generate <cmd>` | Generate a skill using the agent |
| `skillterm search <query>` | Search the ClaudeSkillPro registry |
| `skillterm show <slug> --registry` | Show registry skill details (verified, quality, eval score) |
| `skillterm install <slug>` | Install a skill from ClaudeSkillPro |
| `skillterm list` | List installed skills |
| `skillterm show <name>` | Show a locally installed skill |
| `skillterm remove <name>` | Remove an installed skill |
| `skillterm migrate` | Migrate skills to the Agent Skills spec format |
| `skillterm assist <input>` | Natural language → CLI command (shell integration) |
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
│   ├── skillterm/            # Main binary (CLI, commands, skill parsing)
│   ├── skillterm-agent/      # Agent runtime (Claude Code, Codex)
│   └── skillterm-registry/   # ClaudeSkillPro registry client
├── skills/                   # Bootstrap skills
│   ├── skill-creator/        # Meta-skill for generating skills
│   └── saas-detector/        # Meta-skill for SaaS identification
├── packages/                 # Distribution scaffolds (npm, homebrew, pypi, rubygems)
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

---

**skillterm** · [Micro-site](https://skillterm.claudeskillspro.com) · [ClaudeSkillPro Marketplace](https://www.claudeskillspro.com/marketplace) · Sibling tools: [pruf](https://pruf.claudeskillspro.com) · [kungfu](https://kungfu.claudeskillspro.com) · [serum](https://serum.claudeskillspro.com) · MIT licensed
