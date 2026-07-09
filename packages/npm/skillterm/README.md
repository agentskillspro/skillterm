# @claudeskillspro/skillterm

> skillterm is an open-source agentic terminal assistant that generates Claude Agent Skills (SKILL.md) from your docs and man pages — and installs verified skills from the ClaudeSkillPro registry.

**skillterm** is an AI terminal assistant and CLI copilot. It uses **Claude Code or Codex as an agent runtime** to generate Agent Skills (`SKILL.md`) from man pages, web docs, and SaaS APIs, and installs verified, benchmarked skills from the [ClaudeSkillPro](https://www.claudeskillspro.com/marketplace) marketplace.

## Install

```bash
# Run without installing
npx @claudeskillspro/skillterm --help

# Or install globally
npm install -g @claudeskillspro/skillterm

# Or via cargo
cargo install skillterm
```

This npm package downloads the prebuilt `skillterm` binary for your platform.

## Usage

```bash
# Generate a skill from docs/man pages
skillterm generate kubectl

# Search and install verified skills from ClaudeSkillPro
skillterm search stripe
skillterm show stripe-refunds --registry
skillterm install stripe-refunds
```

The registry defaults to `https://api.claudeskillspro.com` and can be overridden with the `SKILLTERM_REGISTRY_URL` environment variable.

## The confidence stack

| Question | Tool | |
|---|---|---|
| Does the skill fire? | **[pruf](https://pruf.claudeskillspro.com)** | validation & tracing for `SKILL.md` |
| Is it safe? Can I self-host? | **[kungfu](https://kungfu.claudeskillspro.com)** | security scanning + private skills server |
| Which model should run it? | **[serum](https://serum.claudeskillspro.com)** | behavioral LLM testing & AQ scoring |
| Does it produce good output? | **[ClaudeSkillPro](https://www.claudeskillspro.com/benchmarks)** | curated skill evals & benchmarks |

skillterm is the terminal front-door: it authors skills and installs verified ones from ClaudeSkillPro.

## Links

- Micro-site: https://skillterm.claudeskillspro.com
- Repository: https://github.com/claudeskillspro/skillterm
- Marketplace: https://www.claudeskillspro.com/marketplace

MIT licensed.
