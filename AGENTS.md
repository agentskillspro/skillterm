# AGENTS.md

Guidance for coding agents (and people) working in this repository. See also
[CONTRIBUTING.md](CONTRIBUTING.md), which explains the design rules. For
*using* skillterm from an agent, run `skillterm guide` instead.

## What this is

skillterm generates and installs Agent Skills (`SKILL.md`) for command-line
tools, using whichever LLM or agent CLI is available. It is a Rust workspace
(Rust 1.88+) with npm, PyPI, RubyGems and Homebrew packaging.

## Commands (what CI runs)

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked                 # no network or API keys needed
cargo check --workspace --all-targets --locked  # MSRV job (1.88)
cargo deny check
shellcheck scripts/*.sh release/*.sh
(cd packages/npm/skillterm && npm install && npm run typecheck && npm test)   # npm wrapper
bash release/package.sh check-versions          # package versions match Cargo.toml
```

Try the CLI without touching your real skills:
`HOME=$(mktemp -d) cargo run -- doctor --offline`.

## Layout

- `crates/skillterm`: the CLI. `src/commands/*.rs` has one file per command;
  `docs.rs` gathers `--help`/`man` output; `prompts.rs` holds the generation
  prompts; `installed.rs` holds install records; `skills/` holds the bootstrap
  skills embedded in the binary.
- `crates/skillterm-agent`: LLM backends (`api/anthropic.rs`, `api/openai.rs`)
  and headless agent-CLI harnesses (`harness/`), plus detection (`detect.rs`).
- `crates/skillterm-registry`: sources and integrity: `index.rs` (static
  registries), `pro.rs` (AgentSkillsPro), `github.rs`, `bundle.rs` (safe
  extraction), `verify.rs` (SHA-256 and Ed25519).
- `crates/skillterm/tests/`: integration tests running the real binary in an
  isolated `HOME` with wiremock registries, mock LLM APIs and fake agent CLIs.
- `packages/` (npm, pypi, rubygems, homebrew), `release/`, `scripts/`, `demo/`.

## Conventions

- `--json` on every command, with structured errors. Exit codes: 0 success,
  1 error, 2 usage, 3 network, 4 login/API key/payment needed, 5 staged but
  not installed (agent sandbox). Do not change them.
- Standalone first: core commands work with no account, config or hosted
  backend. The LLM never touches the machine; harnesses run in an empty temp
  directory.
- Anything downloaded is hash-checked and safely extracted before it is moved
  into place.
- No test may need network access or real credentials. `tests/live_api.rs` is
  `#[ignore]`d.
- Add a line to `CHANGELOG.md` for user-visible changes.

## Do not touch

- The verification and extraction code in `skillterm-registry` (`verify.rs`,
  `bundle.rs`) without an issue that agrees the change.
- Versions, `release/` and `.github/workflows/release.yml`, unless the issue
  is about releasing (see RELEASING.md). `assets/` GIFs come from `demo/*.tape`.
- Report security problems privately through the Security tab ("Report a
  vulnerability").

## Picking work

Issues labelled [`agent-ready`](https://github.com/agentskillspro/skillterm/issues?q=is%3Aissue+is%3Aopen+label%3Aagent-ready)
name the files involved and say when the work is done. The roadmap is the
[AgentSkillsPro board](https://github.com/orgs/agentskillspro/projects/1)
and [ROADMAP.md](ROADMAP.md). Comment on an issue before starting, and link it
from your PR.
