# Skillterm

> Intelligent CLI assistance powered by Claude Code agents and skills

Skillterm transforms your terminal into an intelligent assistant. It uses **Claude Code or Codex as an agent runtime** to automatically generate skills from man pages, web documentation, and SaaS APIs - giving you contextual CLI help on demand.

## Key Innovation: Agent-Based Architecture

Unlike traditional LLM integrations that just make API calls, Skillterm leverages full agent capabilities:

```
Traditional: App -> Prompt -> LLM API -> Parse Response -> Result
Limited: No tools, no web search, just text completion

Skillterm:   App -> Claude Code/Codex (Headless) -> Result
                  +-- WebSearch (find docs)
                  +-- WebFetch  (read docs)
                  +-- Bash      (man pages, --help)
                  +-- Read/Write (skills directory)
                  +-- Skills    (skill-creator, saas-detector)
Powerful: Full agent with web access, file ops, multi-step reasoning
```

## Features

- **Agent-powered generation** - Uses Claude Code/Codex with web search, bash, and file access
- **Bootstrap skills** - Meta-skills teach the agent how to generate skills
- **Dynamic SaaS detection** - Agent searches web to identify and document SaaS CLIs
- **Tab-triggered assistance** - Integrates with zsh, bash, and fish completion
- **Skill registry** - Share skills via the ClaudeSkillPro registry or GitHub repos
- **Offline capable** - Cached skills work without internet

## Next Steps

- [Installation](getting-started/installation.md) - Install the `skillterm` binary
- [Shell Setup](getting-started/shell-setup.md) - Wire up zsh, bash, or fish
- [First Skill](getting-started/first-skill.md) - Generate your first skill
- [Architecture](concepts/architecture.md) - How the agent-based design works

## License

MIT License.
