# Changelog

All notable changes to skillterm are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - Unreleased

First public release. skillterm makes your coding agent fluent in any CLI: it
generates and installs Agent Skills (`SKILL.md`) so Claude Code, Codex and
friends use your tools correctly the first time.

### Added

- **Bring your own LLM, no extra account.** Standalone support for API keys
  (Anthropic, OpenAI, Gemini, OpenRouter, Groq, Ollama) and for agent CLIs you
  already use, run headless (Claude Code, Codex, Gemini CLI, Cursor Agent,
  opencode, or any custom command). The first available backend is detected
  automatically; `--provider` and `config.toml` override it.
- **`skillterm generate`** writes a skill for any CLI or product from its
  `--help` output, man page, documentation URLs, or web search.
- **Install skills from anywhere.** `search`, `install`, `show`, `update`,
  `list` and `remove` work across the community registry, AgentSkillsPro,
  GitHub repositories (`gh:owner/repo[/path][@ref]`), any git URL, and local
  folders or archives. Downloads are checked against their SHA-256 and
  AgentSkillsPro bundles are verified with Ed25519 signatures; archives are
  unpacked with path-traversal, symlink and size protection.
- **Ctrl+G assist**: describe what you want in plain English and get the shell
  command on your prompt, ready to edit or run.
- **Skill-powered Tab completion** for zsh, bash, fish and PowerShell via
  `skillterm init <shell>`.
- **`doctor`** checks your LLM, skills folders, registries and shell setup.
- **`config`**, **`auth`** (optional AgentSkillsPro login for paid skills and
  publishing), **`publish`**, and **`migrate`** (upgrade legacy SKILL.md
  frontmatter to the Agent Skills spec).
- **Offline cache** of registry indexes, so search still answers (from cached
  results) when a registry is unreachable; Tab completion reads installed
  skills locally and never needs the network.
- Prebuilt binaries for Linux (static musl, x86_64 and arm64), macOS (Intel and
  Apple silicon) and Windows (x86_64), with install scripts, Homebrew, npm,
  PyPI, RubyGems and crates.io packages.

[Unreleased]: https://github.com/agentskillspro/skillterm/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/agentskillspro/skillterm/releases/tag/v0.1.0
