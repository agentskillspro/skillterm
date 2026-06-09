# Architecture

## Agent-based, not API-based

Most LLM integrations stop at "App -> Prompt -> LLM API -> Parse Response". That gives you text completion and nothing else: no tools, no web access, no filesystem.

Skillterm instead spawns a headless coding agent (Claude Code or Codex) and lets the agent use *its* tools:

```
App -> Claude Code/Codex (Headless) -> Result
        +-- WebSearch (find docs)
        +-- WebFetch  (read docs)
        +-- Bash      (man pages, --help)
        +-- Read/Write (skills directory)
        +-- Skills    (skill-creator, saas-detector)
```

The CLI does *not* implement web search, scraping, or man-page parsing. It assembles a task and asks the agent.

## End-to-end flow: `skillterm generate stripe`

```
$ skillterm generate stripe
            |
            v
Skillterm CLI (Orchestrator)
  - Prepares agent task
  - Loads bootstrap skills (skill-creator, saas-detector)
  - Invokes Claude Code headless
            |
            v
Claude Code (Headless Agent)
  1. Load saas-detector  -> "stripe" is a SaaS CLI
  2. WebSearch "stripe CLI documentation"
  3. WebFetch stripe.com/docs/stripe-cli
  4. Load skill-creator  -> Generate SKILL.md format
  5. Write ~/.skillterm/skills/stripe/SKILL.md
            |
            v
Result: ~/.skillterm/skills/stripe/SKILL.md
```

After that, `stripe <TAB>` provides intelligent completions backed by the new skill.

## Why agent-based?

| Aspect              | Raw LLM API           | Agent Runtime          |
|---------------------|-----------------------|------------------------|
| Web search          | Manual implementation | Built-in               |
| Documentation fetch | Manual implementation | Built-in               |
| Man page parsing    | Manual implementation | Agent uses bash        |
| Multi-step reasoning| Manual orchestration  | Automatic              |
| Error handling      | Manual                | Automatic retry        |
| Extensibility       | Write code            | Update skills          |

By using Claude Code / Codex as the runtime, all those capabilities are free. Improvements happen by editing the bootstrap skills, not by changing Rust code.

## Workspace layout

```
skillterm/
  crates/
    skillterm/         # Main binary (CLI commands)
    skillterm-agent/   # Agent runtime trait + Claude Code impl
  skills/              # Bootstrap skills
    skill-creator/     # Meta-skill for generating skills
    saas-detector/     # Meta-skill for SaaS identification
  packages/            # Distribution metadata (homebrew, npm, pypi, rubygems)
  scripts/             # install + agent validation scripts
```
