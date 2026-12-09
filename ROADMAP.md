# Roadmap

Shipped in 0.1.0: standalone generation with any LLM (API keys, agent CLIs, local models), community and AgentSkillsPro registries, GitHub/git/local installs with integrity checks, Ctrl+G assist and skill-powered Tab completion, update checks, publishing.

Next:

- **Skill evals:** `skillterm test <skill>` runs a set of tasks with and without the skill and reports whether the agent's commands got more accurate.
- **Refresh on upgrade:** detect when an installed tool's version changes and offer to regenerate its skill.
- **More harnesses:** add new agent CLIs as they gain a stable headless mode.
- **Team registries:** `skillterm registry init` to scaffold a private `index.json` registry with CI.

Ideas and votes: [GitHub issues](https://github.com/agentskillspro/skillterm/issues).
