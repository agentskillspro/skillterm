# Skills

Skills are the core unit of knowledge in Skillterm. They teach the system how to help with specific commands, tools, and workflows.

## What is a Skill?

A skill is a directory containing a `SKILL.md` file and optional supporting resources. Skills follow the [Claude Agent Skills](https://github.com/anthropics/skills) format, making them compatible with Claude Code and other Claude-powered tools.

```
~/.skillterm/skills/
├── kubectl/
│   ├── SKILL.md              # Required: main skill file
│   ├── references/           # Optional: additional docs
│   │   └── api-resources.md
│   └── scripts/              # Optional: helper scripts
│       └── get-contexts.sh
└── aws-s3/
    └── SKILL.md
```

## SKILL.md Format

Every skill has a `SKILL.md` file with two parts:

1. **YAML Frontmatter** - Metadata that tells Skillterm when to use the skill
2. **Markdown Content** - Instructions and examples

### Basic Structure

```yaml
---
name: kubectl
description: |
  Kubernetes CLI for managing clusters, pods, deployments, and services.
  Use for k8s operations, container orchestration, and cluster debugging.
---

## Overview

kubectl is the command-line interface for Kubernetes.

## Common Operations

### Viewing Resources
```bash
kubectl get pods                 # List pods in current namespace
kubectl get pods -A              # All namespaces
kubectl get deployments -o wide  # Detailed deployment info
```

### Debugging
```bash
kubectl describe pod <name>      # Detailed pod info
kubectl logs <pod> -f            # Follow logs
kubectl exec -it <pod> -- sh     # Shell into container
```

## Best Practices

- Always specify namespace with `-n` for clarity
- Use labels for selecting resources: `-l app=myapp`
- Prefer declarative configs over imperative commands
```

### Required Fields

| Field | Description | Max Length |
|-------|-------------|------------|
| `name` | Unique skill identifier (lowercase, hyphens) | 64 chars |
| `description` | When to use this skill, trigger contexts | 200 chars |

### Optional Fields

| Field | Description |
|-------|-------------|
| `argument-hint` | Example arguments shown in completions |
| `version` | Skill version (semver) |
| `author` | Skill creator |
| `tags` | Categorization tags |

## How Skills Are Used

When you type a command and press tab:

1. **Detection** - Skillterm identifies the command (e.g., `kubectl`)
2. **Lookup** - Checks local cache for a matching skill
3. **Loading** - Loads the skill's instructions and examples
4. **Completion** - Generates contextual completions based on the skill

Skills aren't separate programs - they're instructions that guide Skillterm's responses.

## Skill Types

### Reference Skills

Provide knowledge that augments completions:

```yaml
---
name: git-conventions
description: Git commit message conventions and branch naming patterns
---

## Commit Messages

Use conventional commits format:
- feat: new feature
- fix: bug fix
- docs: documentation
- refactor: code refactoring
```

### Task Skills

Provide step-by-step instructions for specific actions:

```yaml
---
name: deploy-kubernetes
description: Deploy application to Kubernetes cluster
---

## Deployment Steps

1. Build container image
2. Push to registry
3. Apply Kubernetes manifests
4. Verify deployment status
```

## Skill Sources

Skills can come from multiple sources:

| Source | Example |
|--------|---------|
| **Man pages** | `skillterm generate curl` |
| **Web docs** | `skillterm generate stripe --from-url ...` |
| **Web search** | `skillterm generate terraform --from-search` |
| **Registry** | `skillterm install kubectl` |
| **Manual** | Create `SKILL.md` yourself |

## Skill Storage Locations

Skillterm searches for skills in order:

1. **Project** - `./.skillterm/skills/`
2. **User** - `~/.skillterm/skills/`
3. **System** - `/usr/share/skillterm/skills/`

Project skills take precedence, allowing per-project customization.

## Best Practices

### Keep Skills Focused

One skill per command or tool. Don't combine unrelated functionality.

### Write Clear Descriptions

The `description` field determines when skills are triggered. Include:
- What the tool does
- Common use cases
- Trigger keywords

### Include Examples

Real command examples are more useful than abstract descriptions:

```markdown
## Examples

### Download a file
curl -O https://example.com/file.zip

### POST JSON data
curl -X POST -H "Content-Type: application/json" \
  -d '{"key": "value"}' https://api.example.com
```

### Keep Skills Under 500 Lines

Large skills slow down completions. Move detailed docs to `references/`.

## Next Steps

- [Generating Skills](../guides/generating-skills.md)
- [Custom Skills](../guides/custom-skills.md)
- [Skill Format Reference](../reference/skill-format.md)
