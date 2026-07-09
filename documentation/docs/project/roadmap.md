# Roadmap

Skillterm is built in phases. Phases 0-4 are complete; Phase 5 (Registry) is the current focus.

## Phase 0 - Agent Runtime Validation (complete)

Validated the headless agent approach end-to-end:

- Claude Code `--print` mode
- Skill loading via `--system-prompt`
- Tool permissions (WebSearch, WebFetch, Bash, Write)
- Latency / token-usage measurements

Codex headless integration is still TBD; the capability matrix is tracked alongside Claude Code.

## Phase 1 - MVP (complete)

- `skills/skill-creator/SKILL.md` defines the format
- `skillterm-agent` crate implements the `AgentRuntime` trait and `ClaudeCodeRuntime`
- `skillterm generate <tool>` produces a multi-file skill

## Phase 2 - SaaS Detection (complete)

- `skills/saas-detector/SKILL.md` defines classification
- Single-phase generation includes detection (`--detect-only` exposes just the classification)
- Test matrix: `curl` (CLI), `stripe` (SaaS), `gh` (SaaS) - all pass

## Phase 3 - Shell Integration (complete)

- `skillterm assist` converts natural language to commands
- `skillterm init` emits zsh/bash/fish integration
- `Ctrl+G` widget for interactive command generation, ~1-2s using haiku

## Phase 4 - Skill Management (complete)

- `skillterm list` (tag filter, JSON output)
- `skillterm show` (metadata, files, sizes, optional body)
- `skillterm remove` (confirm / `--force` / `--dry-run`)
- Version tracking: `tool-version`, `api-version`, `generated`

## Phase 5 - Registry Integration (in progress)

Goals: share and install skills.

Design decision still open between:

- **GitHub-only** - `skillterm install gh:user/repo/skill`, no central service
- **First-party + GitHub** - ClaudeSkillPro registry with search, ratings, verified skills, GitHub as fallback

Planned work:

- `skillterm-registry` crate (GitHub client; optional ClaudeSkillPro API client)
- `skillterm install <name>` / `skillterm install gh:user/repo`
- `skillterm search <query>`
- `skillterm publish` (if first-party registry)

## Phase 6 - Polish & Release

- Complete docs, examples, demo GIF
- Unit + integration tests across all crates
- Publish to crates.io, GitHub releases with binaries, Homebrew formula
- Finalize bootstrap skills

Exit criterion: v0.1.0 released.

## Success metrics

| Metric                    | Target  |
|---------------------------|---------|
| Skill generation time     | < 60s   |
| Skill quality score       | > 80%   |
| Tab completion latency    | < 100ms |
| Supported CLI tools       | > 50    |
| Supported SaaS CLIs       | > 30    |

## Risks & mitigations

| Risk                 | Impact | Mitigation                                |
|----------------------|--------|-------------------------------------------|
| Agent API changes    | High   | Abstract behind trait, pin versions       |
| Rate limiting        | Medium | Caching, backoff, local fallback          |
| Poor skill quality   | Medium | Iterate on the `skill-creator` prompt     |
| Shell compatibility  | Low    | Test matrix, fallback behaviour           |
