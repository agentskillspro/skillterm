# Contributing to skillterm

Thanks for helping. Bug reports, skills and pull requests are all welcome.

## Develop

```bash
cargo build
cargo test --workspace          # unit + integration tests, no network or API keys needed
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
```

Run the CLI against a throwaway home so you never touch your real skills:

```bash
HOME=$(mktemp -d) cargo run -- doctor --offline
```

## Layout

| Crate | Purpose |
|---|---|
| `crates/skillterm` | The CLI: commands, config, documentation gathering, prompts, install/update logic |
| `crates/skillterm-agent` | LLM backends behind one `Backend` trait: Anthropic and OpenAI-compatible APIs, and headless agent CLIs (Claude Code, Codex, Gemini CLI, Cursor Agent, opencode, custom command) plus auto-detection |
| `crates/skillterm-registry` | Skill sources and integrity: static `index.json` registries, the AgentSkillsPro API, GitHub/git/local sources, safe archive extraction, SHA-256 and Ed25519 verification |

Design rules:

- **Standalone first.** Every core command must work with no account, no config and no hosted backend. Registries are optional and failures degrade to cached or local results.
- **The LLM never touches the machine.** skillterm gathers documentation itself (sandboxed `--help`, `man`, URL fetches) and sends it in the prompt. Harnesses run in an empty temp directory with tools disabled (web search only when asked).
- **Verify before writing.** Anything downloaded is hash-checked, extracted with path-traversal and link protection, validated, then moved into place atomically.
- **Outcome-focused output.** Messages say what the user gets and what to run next.

## Tests

- Unit tests live next to the code.
- `crates/skillterm/tests/` runs the real binary in an isolated `HOME` with mock registries (wiremock), mock LLM APIs and fake agent CLIs on `PATH`. Add a test there for any new command or flag.
- No test may require network access or real credentials.
- `scripts/e2e-local-api.sh` runs the account flows (login, publish, signed install, tamper rejection, paid skills, logout) against a real AgentSkillsPro API built from `../api-claudeskillspro-com` by default (legacy: the API checkout keeps its pre-rename directory name; pass another path as the first argument), with throwaway Postgres and MinIO containers. Run it before releases that touch `auth`, `publish` or the `pro` registry.
- `cargo test -p skillterm --test live_api -- --ignored` with `SKILLTERM_LIVE_API_URL` set checks a deployed API (staging or production).

## Bootstrap skills

`crates/skillterm/skills/` holds the skills that guide generation. They are embedded in the binary. Edit them to improve every generated skill; `skillterm generate --bootstrap-dir <dir>` tries changes without rebuilding.

## Demos

`demo/*.tape` are [VHS](https://github.com/charmbracelet/vhs) scripts for the README and website recordings. `scripts/record-demos.sh` renders them with Docker.

## Releasing

See [RELEASING.md](RELEASING.md).
