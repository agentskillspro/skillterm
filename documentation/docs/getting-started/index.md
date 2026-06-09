# Getting Started

Skillterm is a Rust CLI that turns your terminal into an agent-driven assistant.

The path from zero to a working installation is three steps:

1. [Installation](installation.md) - install an agent runtime (Claude Code or Codex) and the `skillterm` binary.
2. [Shell Setup](shell-setup.md) - hook `skillterm` into zsh, bash, or fish.
3. [First Skill](first-skill.md) - generate your first skill and use it.

Once you have a runtime configured, `skillterm generate <tool>` will produce a `SKILL.md` for any CLI or SaaS by delegating the research and writing to a headless Claude Code / Codex agent.
