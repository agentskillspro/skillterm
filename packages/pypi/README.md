# skillterm

Make your coding agent fluent in any CLI: generate and install Agent Skills (`SKILL.md`).

skillterm writes a skill for any CLI or product from its `--help`, man page or
docs using the LLM you already have (an API key for Anthropic, OpenAI, Gemini,
OpenRouter, Groq or Ollama, or an agent CLI such as Claude Code, Codex, Gemini
CLI, Cursor Agent or opencode). It installs ready-made skills from the
community registry, AgentSkillsPro, GitHub or any git URL, with SHA-256 and
Ed25519 verification, and adds Ctrl+G "describe it, get the command" plus
skill-powered Tab completion to zsh, bash, fish and PowerShell.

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
