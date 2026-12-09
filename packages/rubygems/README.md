# skillterm (RubyGems)

Make your coding agent fluent in any CLI: generate and install Agent Skills (`SKILL.md`).

![skillterm writes a jq skill from jq's own --help and man page, then Ctrl+G turns plain English into a kubectl command](https://raw.githubusercontent.com/agentskillspro/skillterm/main/assets/hero.gif)

Your coding agent guesses CLI flags. skillterm gives it a skill written from the tool's real `--help`, man page or docs, so the next command it runs is the right one.

- **Teach your agent any CLI in one command:** `skillterm generate kubectl` (or your team's internal tool).
- **Install ready-made skills:** `skillterm install terraform` from the free community registry, GitHub or AgentSkillsPro, with registry downloads hash-checked before they touch your skills folder.
- **Get the right command from plain English:** press Ctrl+G in zsh, bash, fish or PowerShell.
- **Free, local, no account:** it uses the LLM you already have (an API key, or Claude Code, Codex, Gemini CLI, Cursor Agent or opencode).

## Install

```sh
gem install skillterm
```

During installation the gem downloads the prebuilt binary matching its own
version for your platform (Linux x86_64/arm64, macOS Intel/Apple silicon,
Windows x86_64) from
[GitHub releases](https://github.com/agentskillspro/skillterm/releases) and
refuses to install it if the SHA-256 checksum does not match. If no binary is
available for your platform, the gem falls back to a `skillterm` already on
your PATH (for example from `cargo install skillterm`).

## Quick start

```sh
skillterm doctor            # which LLM and skills folders were found
skillterm generate jq       # write a skill for jq from its --help and man page
skillterm search stripe     # find community and AgentSkillsPro skills
eval "$(skillterm init zsh)"   # Ctrl+G assist and Tab completion
```

From Ruby:

```ruby
require "skillterm"
stdout, _stderr, status = Skillterm.capture("--version")
```

## Links

- Website: https://skillterm.agentskillspro.com
- Source and issues: https://github.com/agentskillspro/skillterm

MIT licensed.
