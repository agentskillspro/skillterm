# Skillterm Vision

## The Problem

AI agents (Claude Code, Codex, GPT-based agents) frequently fail when executing CLI commands and interacting with SaaS APIs because they:

1. **Hallucinate command syntax** - Outdated training data leads to incorrect flags and options
2. **Miss authentication steps** - Don't know how to get API keys or configure credentials
3. **Lack SaaS-specific knowledge** - Each service has unique workflows, environment variables, and gotchas
4. **Can't access man pages** - Training data may not include current documentation

## The Solution

**Skillterm** generates comprehensive, always-accurate documentation ("skills") that agents can load as context when using CLI tools and SaaS APIs.

```
Agent Task: "Create a Stripe subscription for user@example.com"
                            ↓
        Agent loads: skillterm skill for "stripe"
                            ↓
        Skill provides:
          - Authentication: STRIPE_API_KEY env var, stripe login
          - Commands: stripe subscriptions create --customer cus_xxx
          - API patterns: POST /v1/subscriptions
          - Common errors and solutions
                            ↓
        Agent executes correct commands with proper auth
```

## Primary Use Case: Agent Tool Use

Skills are tool documentation optimized for AI agent consumption.

### What Makes a Good Skill

| Aspect | Why It Matters for Agents |
|--------|---------------------------|
| **Complete command reference** | Agent knows all available operations |
| **Authentication setup** | Agent can configure credentials before running commands |
| **Environment variables** | Agent sets correct env vars |
| **Example patterns** | Agent has templates to modify |
| **Error handling** | Agent can diagnose and recover from failures |

### Agent Integration Flow

```
┌─────────────────────────────────────────────────────────┐
│                     AI Agent                            │
│  (Claude Code, Codex, custom agent)                     │
└─────────────────────────────────────────────────────────┘
                          │
                          │ "I need to use kubectl"
                          ▼
┌─────────────────────────────────────────────────────────┐
│                   Skill Loader                          │
│  - Check local cache (~/.skillterm/skills/)             │
│  - Pull from registry if missing                        │
│  - Generate on-demand if not in registry                │
└─────────────────────────────────────────────────────────┘
                          │
                          │ Inject skill into context
                          ▼
┌─────────────────────────────────────────────────────────┐
│                   Agent Context                         │
│  System prompt now includes:                            │
│  - kubectl command reference                            │
│  - Authentication (kubeconfig setup)                    │
│  - Common patterns (get, describe, apply, logs)         │
│  - Troubleshooting guide                                │
└─────────────────────────────────────────────────────────┘
                          │
                          │ Agent executes with knowledge
                          ▼
┌─────────────────────────────────────────────────────────┐
│              Successful CLI Execution                   │
│  kubectl get pods -n production                         │
└─────────────────────────────────────────────────────────┘
```

### Skill Types

| Type | Example | Primary Source | Key Sections |
|------|---------|----------------|--------------|
| **CLI Tool** | curl, jq, grep | Man pages | Commands, Options, Examples |
| **SaaS CLI** | stripe, gh, vercel | Web docs | Auth, API, Quick Start, Env Vars |
| **Cloud Provider** | aws, gcloud, az | Web docs | Service-specific, IAM, Regions |
| **DevOps** | kubectl, terraform, docker | Man + Web | Resources, State, Patterns |

## Secondary Use Case: Human Terminal Assistance

While skills are primarily for agents, humans can also benefit from AI-assisted command generation.

### Dedicated Key Trigger (Ctrl+G)

```bash
# User types natural language or partial command:
$ curl post json to stripe api
                              ↑
                        User hits Ctrl+G
                              ↓
# Skillterm intercepts:
# 1. Detects "curl" and "stripe" → loads both skills
# 2. Sends to AI: "Convert to command: curl post json to stripe api"
# 3. AI generates actual command using skill knowledge
                              ↓
# Terminal shows generated command:
$ curl -X POST https://api.stripe.com/v1/customers \
    -H "Authorization: Bearer $STRIPE_API_KEY" \
    -H "Content-Type: application/x-www-form-urlencoded" \
    -d "email=user@example.com"
                              ↑
                   User can edit and execute
```

### Why Dedicated Key (Not Ghost Text)

| Approach | Pros | Cons |
|----------|------|------|
| Ghost text (Copilot-style) | Seamless, discoverable | Latency issues, complex terminal UI |
| **Dedicated key (Ctrl+G)** | Explicit intent, works everywhere, simpler | Must learn keybinding |
| Special prefix (`? curl...`) | Clear intent | Extra typing, non-standard |

**Chosen: Dedicated key** because:
1. User explicitly requests AI help (no unwanted latency)
2. Works in any terminal (zsh, bash, fish)
3. Simpler implementation
4. Can be customized per user preference

## Architecture

```
┌─────────────────────────────────────────────────────────┐
│                    Skills Layer                         │
│  ~/.skillterm/skills/                                   │
│  ├── curl/SKILL.md                                      │
│  ├── kubectl/SKILL.md + references/                     │
│  ├── stripe/SKILL.md + references/                      │
│  └── ...                                                │
└─────────────────────────────────────────────────────────┘
                          │
          ┌───────────────┴───────────────┐
          ▼                               ▼
┌─────────────────────┐       ┌─────────────────────────┐
│   Agent Runtime     │       │   Shell Integration     │
│   (skillterm-agent) │       │   (skillterm-shell)     │
│                     │       │                         │
│ - Load skills       │       │ - Ctrl+G keybinding     │
│ - Execute via       │       │ - Natural language →    │
│   Claude Code       │       │   command conversion    │
│ - Parse output      │       │ - Skill-aware context   │
└─────────────────────┘       └─────────────────────────┘
          │                               │
          ▼                               ▼
┌─────────────────────┐       ┌─────────────────────────┐
│   Agent Use Case    │       │   Human Use Case        │
│                     │       │                         │
│ "Deploy to Vercel"  │       │ curl post json<Ctrl+G>  │
│ Agent loads skill,  │       │ → actual curl command   │
│ executes correctly  │       │                         │
└─────────────────────┘       └─────────────────────────┘
```

## Skill Distribution

### Local Generation
```bash
skillterm generate kubectl
# Creates ~/.skillterm/skills/kubectl/
```

### Registry (Future)
```bash
skillterm install kubectl          # From skillterm registry
skillterm install gh:user/kubectl  # From GitHub
```

### On-Demand (Future)
```bash
# Agent encounters unknown tool
# Skillterm generates skill automatically
# Caches for future use
```

## Success Metrics

| Metric | Target | Why |
|--------|--------|-----|
| Agent task success rate | +30% with skills | Primary value proposition |
| Skill generation quality | >90% accuracy | Skills must be trustworthy |
| Human Ctrl+G latency | <2 seconds | Usable interactive experience |
| Skill coverage | 100+ tools | Useful out of the box |

## Non-Goals

1. **Replace man pages** - Skills complement, not replace documentation
2. **Full terminal emulator** - We integrate with existing shells
3. **Universal AI assistant** - Focused specifically on CLI/SaaS tool use
4. **Real-time collaboration** - Single-user tool
