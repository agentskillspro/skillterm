# @agentskillspro/skillterm

Make your coding agent fluent in any CLI: generate and install Agent Skills (`SKILL.md`).

skillterm writes a skill for any CLI or product from its `--help`, man page or
docs using the LLM you already have (an API key, or Claude Code, Codex, Gemini
CLI, Cursor Agent or opencode), and installs ready-made skills from the
community registry, AgentSkillsPro, GitHub or any git URL, with SHA-256 and
Ed25519 verification. It also adds Ctrl+G "describe it, get the command" and
skill-powered Tab completion to zsh, bash, fish and PowerShell.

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
