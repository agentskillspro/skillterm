# skillterm

Make your coding agent fluent in any CLI: generate and install Agent Skills (`SKILL.md`).

![skillterm writes a jq skill from jq's own --help and man page, then Ctrl+G turns plain English into a kubectl command](https://raw.githubusercontent.com/agentskillspro/skillterm/main/assets/hero.gif)

Your coding agent guesses CLI flags. skillterm gives it a skill written from the tool's real `--help`, man page or docs, so the next command it runs is the right one.

- **Teach your agent any CLI in one command:** `skillterm generate kubectl` (or your team's internal tool).
- **Install ready-made skills:** `skillterm install terraform` from the free community registry, GitHub or AgentSkillsPro, with registry downloads hash-checked before they touch your skills folder.
- **Get the right command from plain English:** press Ctrl+G in zsh, bash, fish or PowerShell.
- **Free, local, no account:** it uses the LLM you already have (an API key, or Claude Code, Codex, Gemini CLI, Cursor Agent or opencode).

## Install

```sh
pipx install skillterm      # recommended: isolated, on your PATH
# or
pip install skillterm
uvx skillterm --help        # run once without installing
```

The wheel contains the native `skillterm` binary for your platform (Linux
x86_64/aarch64 for glibc and musl, macOS Intel and Apple silicon, Windows
x86_64) and puts it on your PATH. There is no Python runtime dependency; the
small `skillterm` Python module only exists so `python -m skillterm` works.

## Quick start

```sh
skillterm doctor            # which LLM and skills folders were found
skillterm generate jq       # write a skill for jq from its --help and man page
skillterm search stripe     # find community and AgentSkillsPro skills
skillterm install gh:anthropics/skills/skills/pdf
eval "$(skillterm init zsh)"   # Ctrl+G assist and Tab completion
```

## Links

- Website: https://skillterm.agentskillspro.com
- Source, issues and other install methods: https://github.com/agentskillspro/skillterm

MIT licensed.
