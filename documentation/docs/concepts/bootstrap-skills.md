# Bootstrap Skills

Skillterm ships with **meta-skills** that teach the agent how to do its job. They live in `skills/` in the repo and are passed to the agent as system context.

| Skill              | Purpose                                                        |
|--------------------|----------------------------------------------------------------|
| **skill-creator**  | Complete instructions for generating `SKILL.md` files          |
| **saas-detector**  | How to identify SaaS products and find their official docs     |

Both are loaded as context when the agent runs, so the agent produces consistent, well-structured output without bespoke prompts per tool.

## skill-creator

Defines the `SKILL.md` format, scope rules, and the multi-file layout for richer skills. When the user runs `skillterm generate <tool>`, the agent treats `skill-creator` as the spec for the file it must write.

It also captures the version metadata recorded in the frontmatter (`tool-version`, `api-version`, `generated`).

## saas-detector

Defines the classification step that runs before generation. Given a tool name, the agent:

1. Classifies the tool as a generic CLI or a SaaS / web service.
2. If SaaS, identifies the canonical docs URL and authentication model.
3. Hands the classification to `skill-creator` so the SaaS-specific sections (Quick Start, Authentication, API Integration, Environment Variables) are included.

The standalone classification is also exposed:

```bash
skillterm generate stripe --detect-only
```

## Improving Skillterm

Because the agent's behaviour is driven by these skills, improvements happen by editing the bootstrap skills rather than the Rust code. New meta-skills can be added under `skills/` and loaded into the task by the CLI orchestrator.
