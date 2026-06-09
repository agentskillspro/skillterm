# Contributing

Skillterm is MIT-licensed and developed in the open.

## Repository layout

```
skillterm/
  crates/
    skillterm/         # CLI binary (commands: generate, assist, init, list, show, remove, migrate)
    skillterm-agent/   # AgentRuntime trait + ClaudeCodeRuntime
  skills/              # Bootstrap skills
    skill-creator/
    saas-detector/
  packages/            # Distribution metadata (homebrew, npm, pypi, rubygems)
  scripts/             # install.sh, install.ps1, validate-agent.sh
  release/             # release.sh
  docs/                # Source docs (this MkDocs site mirrors a curated slice)
```

## Toolchain

- Rust 1.75+ (workspace pins `edition = "2024"`)
- An agent runtime (`claude-code` or `codex`) for end-to-end testing
- Node + npm for installing those runtimes

## Building

```bash
cargo build --workspace
cargo install --path crates/skillterm-cli
```

## Validating an agent setup

`scripts/validate-agent.sh` checks that an installed agent runtime can be invoked headlessly with the flags Skillterm relies on.

## Improving Skillterm

Because the agent's behaviour is driven by `skills/skill-creator` and `skills/saas-detector`, the most impactful changes are usually to those bootstrap skills rather than to Rust code. When you change them, regenerate a representative skill (e.g. `curl`, `stripe`, `gh`) and review the diff.

## License

MIT - see `LICENSE` in the repository root.
