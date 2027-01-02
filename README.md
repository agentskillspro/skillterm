# skillterm

**Make your coding agent fluent in any CLI.**

Your agent guesses flags. skillterm reads the tool's real `--help`, man page or docs and writes an [Agent Skill](https://agentskills.io) (`SKILL.md`) that Claude Code, Codex and other agents load automatically, so the next command they run is the right one.

[![CI](https://github.com/agentskillspro/skillterm/actions/workflows/ci.yml/badge.svg)](https://github.com/agentskillspro/skillterm/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](https://github.com/agentskillspro/skillterm/blob/main/LICENSE)

![skillterm writes a jq skill from jq's own --help and man page, then Ctrl+G turns plain English into a kubectl command](https://raw.githubusercontent.com/agentskillspro/skillterm/main/assets/hero.gif)

<sub>Recorded with skillterm 0.1.0 in a demo container. Claude Code's responses are replayed from real runs and the wait is shortened; real generation takes 1–3 minutes.</sub>

- **Free, local, no account.** It uses whatever LLM you already have and works out of the box.
- **Grounded in real docs.** Skills are written from the tool installed on your machine, not from memory.
- **Lands where your agent looks.** `~/.claude/skills` when Claude Code is set up, or your repo's `.claude/skills` with `--project`.

## Get going in 60 seconds

```bash
brew install agentskillspro/tap/skillterm   # or: cargo install --locked --git https://github.com/agentskillspro/skillterm skillterm
skillterm generate kubectl                  # write a skill from kubectl's own --help and man page
```

skillterm is not on crates.io, npm or the other package registries yet (see [Install](#install)); both commands above build it from source (Homebrew fetches Rust for the build; the `cargo` line needs [Rust](https://rustup.rs)).

That's it. Next time you ask your agent to do something with kubectl, it loads the skill and uses the exact syntax.

skillterm finds an LLM automatically, in this order:

| You have | skillterm uses it |
|---|---|
| `ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `GEMINI_API_KEY`, `OPENROUTER_API_KEY` or `GROQ_API_KEY` | direct API call |
| Claude Code, Codex CLI, Gemini CLI, Cursor Agent or opencode installed | runs it headless in an empty temporary folder ([what each one can do](#how-agent-clis-are-run)) |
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

Registry installs are checked against their SHA-256 before anything reaches your skills folder. AgentSkillsPro bundles must also carry a valid Ed25519 signature whenever the registry signs (set `require_signatures = true` to always require one), and a skill installed signed can't be updated to an unsigned copy. GitHub, git and local sources have nothing to check against, so review them before installing. `update` never overwrites a skill you've edited unless you pass `--force`.

![Installing kubectl and gh skills from the community registry, then listing them](https://raw.githubusercontent.com/agentskillspro/skillterm/main/assets/install.gif)

**Give your team a private skill registry**

```bash
skillterm index ~/work/team-skills       # any folder with skills/<name>/SKILL.md
```

If you commit `index.json`, run this from the registry root in CI.

```sh
skillterm index --check
```

The check writes nothing and exits 1 if the index is missing or stale. Add `--json` for the added, removed and changed skill names. To fix a stale index, run `skillterm index` locally and commit the result. Use the same `--name` and `--base-url` options for both commands.

Point everyone's config at the `index.json` it writes (a shared folder, or a private repo's raw URL with `token_env`; see [Configuration](#configuration-optional)), and `skillterm search` / `install` include your team's skills.

**Keep skills current**

```bash
skillterm list --outdated
skillterm update --all
```

## Let your agent use it

```bash
skillterm setup
```

That installs a small skillterm skill for each coding agent on your machine (Claude Code, Codex). From then on, when your agent meets a CLI it doesn't know, it checks for a skill, installs one, or writes one from the tool's own docs, without you asking.

skillterm is built to be driven by agents:

- **It knows who's calling.** Run from Codex, skills go to `~/.agents/skills`; from Claude Code, to `~/.claude/skills`. Inside a sandbox that can't write there, it uses the repo's project folder; if the sandbox protects that too (Codex and Claude Code's sandbox both do), it stages the skill, so the agent can use it right away, and returns the exact command to finish installing it once approved.
- **`--json` on every command**, including errors (`{"error": {"message", "exit_code", "hint"}}`), with stable exit codes.
- **Never prompts** outside a terminal, and long steps print plain progress lines instead of spinners.
- **`skillterm guide`** gives an agent the whole tool in one page.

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
| `skillterm setup` | Your coding agents learn to use skillterm themselves |
| `skillterm doctor` | A checkup of your LLM, skills folders, registries and shell |
| `skillterm config show\|set\|get` | Pin a provider, model or skills folder |
| `skillterm index [dir]` | Build a team registry or verify it with `--check` |
| `skillterm publish` | Share a skill with the community registry or AgentSkillsPro |
| `skillterm auth login` | Optional: paid skills and publishing on AgentSkillsPro |

Exit codes are script-friendly: `0` success, `1` error, `2` usage, `3` network, `4` login, API key or payment needed, `5` staged but not installed because an agent sandbox protects the skills folder.

## Install

> **Not published yet.** 0.1.0 has not been tagged, so every option below except
> Homebrew will work once it is released ([#3](https://github.com/agentskillspro/skillterm/issues/3)).
> Until then, use `brew install agentskillspro/tap/skillterm` or
> `cargo install --locked --git https://github.com/agentskillspro/skillterm skillterm`;
> both build from source.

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

# Registries replace the defaults, so list every one you want, in search order.
[[registries]]
name = "team"                       # a private team registry: any folder with an index.json
kind = "index"
url = "~/work/team-skills/index.json"
# token_env = "TEAM_SKILLS_TOKEN"   # for an index behind authentication (e.g. a private repo's raw URL)

[[registries]]
name = "community"
kind = "index"
url = "https://raw.githubusercontent.com/agentskillspro/skillterm-registry/main/index.json"

[[registries]]
name = "pro"
kind = "pro"
url = "https://api.agentskillspro.com"
```

Environment variables override the file: `SKILLTERM_PROVIDER`, `SKILLTERM_MODEL`, `SKILLTERM_ASSIST_MODEL`, `SKILLTERM_SKILLS_DIR`, `SKILLTERM_HOME`. Full reference: [skillterm.agentskillspro.com/docs](https://skillterm.agentskillspro.com/docs/).

## Use with AgentSkillsPro (optional)

[AgentSkillsPro](https://www.agentskillspro.com) is a marketplace of verified, signed skills. Search it alongside the free community registry with no account; log in only to install paid skills you own or to publish your own:

```bash
skillterm search payments --registry pro
skillterm auth login
skillterm publish ./my-skill
```

## How agent CLIs are run

skillterm reads the documentation itself and passes it to the model as text, so the model never needs to run commands. Each agent CLI gets only its own provider's API key (never your AgentSkillsPro token) and runs in an empty temporary folder:

| Agent CLI | Restriction |
|---|---|
| Claude Code | all tools disabled (web search only with `--from-search`), no MCP servers |
| Codex CLI | read-only sandbox |
| Gemini CLI, Cursor Agent, opencode | their default non-interactive mode; your own permission settings for those tools apply |

For documentation you don't trust, prefer an API key or Claude Code.

## Privacy

skillterm runs locally and has no telemetry. Documentation is read on your machine and sent only to the LLM you chose. `search` and `install` query the registries you have configured (by default the community registry on GitHub and AgentSkillsPro); remove one with a `[[registries]]` list in config to keep queries elsewhere.

To report a vulnerability, see [SECURITY.md](https://github.com/agentskillspro/skillterm/blob/main/SECURITY.md).

## Contributing

See [CONTRIBUTING.md](https://github.com/agentskillspro/skillterm/blob/main/CONTRIBUTING.md). Share skills by opening a pull request on the [community registry](https://github.com/agentskillspro/skillterm-registry).

## License

MIT
