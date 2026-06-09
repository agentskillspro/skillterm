# Your First Skill

With an agent runtime configured and shell integration loaded, generate your first skill.

## Generate a CLI skill

```bash
skillterm generate kubectl
```

The agent will:

1. Load the `skill-creator` bootstrap skill as context.
2. Read `kubectl` man pages and `--help` output via bash.
3. Optionally web-search for additional documentation.
4. Write a multi-file skill to `~/.skillterm/skills/kubectl/SKILL.md`.

## Generate a SaaS skill

```bash
skillterm generate stripe
```

For SaaS targets, the agent also loads `saas-detector`, identifies the service, fetches official documentation via WebFetch, and produces a skill that includes Quick Start, Authentication, API Integration, and Environment Variables sections.

You can stop at the detection step with:

```bash
skillterm generate stripe --detect-only
```

## Use the skill

After generation, tab completion against the tool will pull from the new skill:

```bash
kubectl get <TAB>
```

And the `Ctrl+G` assist binding will use it when relevant:

```text
$ curl post json to api<Ctrl+G>
$ curl -X POST -H "Content-Type: application/json" -d '<json>' <url>
```

## Manage skills

```bash
skillterm list                # list installed skills
skillterm show kubectl        # show metadata and files
skillterm remove kubectl      # delete (with confirmation)
```

See the [CLI reference](../reference/cli.md) for the full command surface.
