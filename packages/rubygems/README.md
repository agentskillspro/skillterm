# skillterm (RubyGems)

Make your coding agent fluent in any CLI: generate and install Agent Skills (`SKILL.md`).

skillterm writes a skill for any CLI or product from its `--help`, man page or
docs using the LLM you already have (an API key, or Claude Code, Codex, Gemini
CLI, Cursor Agent or opencode), installs ready-made skills from the community
registry, AgentSkillsPro, GitHub or any git URL with SHA-256 and Ed25519
verification, and adds Ctrl+G command assist and skill-powered Tab completion
to zsh, bash, fish and PowerShell.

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
