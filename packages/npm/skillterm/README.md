# @agentskillspro/skillterm

Make your coding agent fluent in any CLI: generate and install Agent Skills (`SKILL.md`).

![skillterm writes a jq skill from jq's own --help and man page, then Ctrl+G turns plain English into a kubectl command](https://raw.githubusercontent.com/agentskillspro/skillterm/main/assets/hero.gif)

Your coding agent guesses CLI flags. skillterm gives it a skill written from the tool's real `--help`, man page or docs, so the next command it runs is the right one.

- **Teach your agent any CLI in one command:** `skillterm generate kubectl` (or your team's internal tool).
- **Install ready-made skills:** `skillterm install terraform` from the free community registry, GitHub or AgentSkillsPro, with registry downloads hash-checked before they touch your skills folder.
- **Get the right command from plain English:** press Ctrl+G in zsh, bash, fish or PowerShell.
- **Free, local, no account:** it uses the LLM you already have (an API key, or Claude Code, Codex, Gemini CLI, Cursor Agent or opencode).

## Install

```sh
npm install -g @agentskillspro/skillterm
# or run once without installing
npx @agentskillspro/skillterm --help
```

npm installs a prebuilt native binary for your platform (Linux x64/arm64,
macOS x64/arm64, Windows x64) as an optional dependency; there is no
postinstall script and no download at runtime. If you install with
`--omit=optional`, the binary is skipped and `skillterm` will tell you how to
fix it.

Other ways to install: `brew install agentskillspro/tap/skillterm`,
`cargo install skillterm`, `pipx install skillterm`, `gem install skillterm`,
or the install script from the
[GitHub releases](https://github.com/agentskillspro/skillterm/releases).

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
- Source and issues: https://github.com/agentskillspro/skillterm

MIT licensed.
