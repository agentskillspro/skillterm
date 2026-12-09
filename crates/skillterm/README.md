# skillterm

**Make your coding agent fluent in any CLI.**

Your agent guesses flags. skillterm reads the tool's real `--help`, man page or docs and writes an [Agent Skill](https://agentskills.io) (`SKILL.md`) that Claude Code, Codex and other agents load automatically, so the next command they run is the right one.

[![crates.io](https://img.shields.io/crates/v/skillterm.svg)](https://crates.io/crates/skillterm)
[![CI](https://github.com/agentskillspro/skillterm/actions/workflows/ci.yml/badge.svg)](https://github.com/agentskillspro/skillterm/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](https://github.com/agentskillspro/skillterm/blob/main/LICENSE)

![skillterm writes a jq skill from jq's own --help and man page, then Ctrl+G turns plain English into a kubectl command](https://raw.githubusercontent.com/agentskillspro/skillterm/main/assets/hero.gif)

- **Free, local, no account.** It uses whatever LLM you already have and works out of the box.
- **Grounded in real docs.** Skills are written from the tool installed on your machine, not from memory.
- **Lands where your agent looks.** `~/.claude/skills` when Claude Code is set up, or your repo's `.claude/skills` with `--project`.

## Get going in 60 seconds

```bash
cargo install skillterm        # or: brew install agentskillspro/tap/skillterm · npx @agentskillspro/skillterm
skillterm generate kubectl     # write a skill from kubectl's own --help and man page
```

That's it. Next time you ask your agent to do something with kubectl, it loads the skill and uses the exact syntax.

skillterm finds an LLM automatically, in this order:

| You have | skillterm uses it |
|---|---|
| `ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `GEMINI_API_KEY`, `OPENROUTER_API_KEY` or `GROQ_API_KEY` | direct API call |
| Claude Code, Codex CLI, Gemini CLI, Cursor Agent or opencode installed | runs it headless with its tools switched off |
| Ollama (`OLLAMA_HOST`) or any command that reads stdin | local models, your own wrapper |

Run `skillterm` with no arguments for a quickstart tailored to your machine, or `skillterm doctor` to see exactly what it found:

![skillterm doctor showing the detected LLM, skills folder, registries and shell integration](https://raw.githubusercontent.com/agentskillspro/skillterm/main/assets/doctor.png)

## Recipes

**Teach your agent your team's internal CLI**

```bash
skillterm generate deployctl --project --instructions "we only deploy to staging from CI"
git add .claude/skills/deployctl && git commit -m "Add deployctl skill"
```

Everyone on the repo now gets an agent that knows `deployctl`.

**Stop your agent guessing kubectl flags, or Stripe's API**

```bash
skillterm generate kubectl                      # reads --help for each subcommand plus the man page
skillterm generate stripe --from-search         # not installed locally? research the official docs
skillterm generate fly --from-url https://fly.io/docs/flyctl/
```

**Get the right command from plain English: Ctrl+G**

```bash
eval "$(skillterm init zsh)"     # or bash / fish / powershell
```

Type `find files larger than 100MB modified in the last week`, press **Ctrl+G**, and the line becomes `find ~ -type f -size +100M -mtime -7`. Answers use your installed skills, and in zsh, bash and fish Tab completes subcommands and flags for tools that have a skill but no completion of their own.

![Ctrl+G turning plain-English requests into kubectl, ffmpeg and gh commands](https://raw.githubusercontent.com/agentskillspro/skillterm/main/assets/assist.gif)

**Install a ready-made skill**

```bash
skillterm search terraform
skillterm install jq                                   # community registry
skillterm install gh:anthropics/skills/skills/pdf      # any GitHub repo
skillterm install ./my-skill                           # a folder, .tar.gz or SKILL.md
```

Registry installs are checked against their SHA-256 before anything reaches your skills folder, and AgentSkillsPro bundles are also Ed25519-signature verified. GitHub, git and local sources have nothing to check against, so review them before installing.

![Installing kubectl and gh skills from the community registry, then listing them](https://raw.githubusercontent.com/agentskillspro/skillterm/main/assets/install.gif)

**Give your team a private skill registry**

```bash
skillterm index ~/work/team-skills       # any folder with skills/<name>/SKILL.md
```

Point everyone's config at the `index.json` it writes (a shared folder or a git repo's raw URL), and `skillterm search` / `install` include your team's skills.

**Keep skills current**

```bash
skillterm list --outdated
skillterm update --all
```

## Commands

| Command | What you get |
|---|---|
| `skillterm generate <tool>` | A skill written from `--help`, `man`, `--from-url` pages or `--from-search` |
| `skillterm search <topic>` | Matches from your installed skills and every registry |
| `skillterm install <source>` | A verified skill from a registry, GitHub, git, or a local path |
| `skillterm list [--outdated]` | What's installed and what has updates |
| `skillterm show <name>` | Details, `--raw` SKILL.md, `--json`, or `--path` |
| `skillterm update [name\|--all]` | Newer versions from wherever each skill came from |
| `skillterm remove <name>` | Clean removal |
| `skillterm assist "<text>"` | One shell command for what you describe (bound to Ctrl+G) |
| `skillterm init <shell>` | Ctrl+G and skill-powered Tab completion |
| `skillterm doctor` | A checkup of your LLM, skills folders, registries and shell |
| `skillterm config show\|set\|get` | Pin a provider, model or skills folder |
| `skillterm index [dir]` | A private team registry from a folder of skills |
| `skillterm publish` | Share a skill with the community registry or AgentSkillsPro |
| `skillterm auth login` | Optional: paid skills and publishing on AgentSkillsPro |

Exit codes are script-friendly: `0` success, `1` error, `2` usage, `3` network, `4` login, API key or payment needed.

## Install

| Platform | Command |
|---|---|
| Any (Rust) | `cargo install skillterm` |
| macOS, Linux | `brew install agentskillspro/tap/skillterm` |
| macOS, Linux | `curl -fsSL https://skillterm.agentskillspro.com/install.sh \| sh` |
| Windows | `irm https://skillterm.agentskillspro.com/install.ps1 \| iex` |
| Node | `npx @agentskillspro/skillterm` or `npm i -g @agentskillspro/skillterm` |
| Python | `pipx install skillterm` |
| Ruby | `gem install skillterm` |

Prebuilt binaries for Linux (static musl), macOS and Windows are on [GitHub Releases](https://github.com/agentskillspro/skillterm/releases).

## Configuration (optional)

Nothing needs configuring. To pin choices, use `skillterm config set` or edit `~/.skillterm/config.toml` (`skillterm config init` writes a commented template):

```toml
provider = "claude-code"            # or anthropic, openai, gemini, openrouter, groq, ollama, codex, ...
skills_dir = "~/.claude/skills"

[models]
generate = "claude-opus-5-5"
assist = "claude-haiku-4-5"

[[registries]]                      # add a private team registry: any folder with an index.json
name = "team"
kind = "index"
url = "~/work/team-skills/index.json"
```

Environment variables override the file: `SKILLTERM_PROVIDER`, `SKILLTERM_MODEL`, `SKILLTERM_ASSIST_MODEL`, `SKILLTERM_SKILLS_DIR`, `SKILLTERM_HOME`. Full reference: [skillterm.agentskillspro.com/docs](https://skillterm.agentskillspro.com/docs/).

## Use with AgentSkillsPro (optional)

[AgentSkillsPro](https://www.agentskillspro.com) is a marketplace of verified, signed skills. Search it alongside the free community registry with no account; log in only to install paid skills you own or to publish your own:

```bash
skillterm search payments --registry pro
skillterm auth login
skillterm publish ./my-skill
```

## Privacy

skillterm runs locally and has no telemetry. Documentation is read on your machine and sent only to the LLM you chose. `search` and `install` query the registries you have configured (by default the community registry on GitHub and AgentSkillsPro); remove one with a `[[registries]]` list in config to keep queries elsewhere.

## Contributing

See [CONTRIBUTING.md](https://github.com/agentskillspro/skillterm/blob/main/CONTRIBUTING.md). Share skills by opening a pull request on the [community registry](https://github.com/agentskillspro/skillterm-registry).

## License

MIT
