# Skill Format Specification

This document defines the SKILL.md format used by Skillterm. The format follows the [Agent Skills specification](https://agentskills.io/specification), ensuring compatibility with other tools that support this standard.

## File Structure

A skill is a directory containing at minimum a `SKILL.md` file:

```
my-skill/
├── SKILL.md              # Required: main skill definition
├── references/           # Optional: additional documentation
│   ├── api.md
│   └── examples.md
├── scripts/              # Optional: helper scripts
│   └── helper.sh
└── assets/               # Optional: images, data files
    └── diagram.png
```

## SKILL.md Format

### Basic Structure

```yaml
---
name: skill-name
description: Brief description of when to use this skill
---

# Skill Name

Markdown content with instructions, examples, and documentation.
```

### Frontmatter (YAML)

The file must start with YAML frontmatter between `---` markers.

#### Required Fields

| Field | Type | Max Length | Description |
|-------|------|------------|-------------|
| `name` | string | 64 chars | Unique identifier (lowercase, numbers, hyphens only). Must match parent directory name. |
| `description` | string | 1024 chars | What the skill does and when to use it. Include trigger keywords. |

#### Optional Standard Fields

| Field | Type | Max Length | Description |
|-------|------|------------|-------------|
| `license` | string | - | License name or reference to bundled license file |
| `compatibility` | string | 500 chars | Environment requirements (system packages, network access, etc.) |
| `allowed-tools` | string | - | Space-delimited list of pre-approved tools (experimental) |
| `metadata` | object | - | Arbitrary key-value mapping for extension fields |

#### Extension Fields (via `metadata`)

Use the `metadata` object for custom fields not defined by the spec:

```yaml
---
name: kubectl
description: Kubernetes CLI for cluster management
metadata:
  version: "1.0.0"
  tool-version: "1.29.0"
  author: skillterm
  tags:
    - kubernetes
    - devops
  argument-hint: "[command] [type] [name] [flags]"
---
```

Common extension fields:

| Field | Description |
|-------|-------------|
| `metadata.version` | Skill format version (e.g., "1.0.0") |
| `metadata.tool-version` | CLI tool version documented (e.g., "1.29.0") |
| `metadata.api-version` | API version for SaaS products (e.g., "2024-12-01") |
| `metadata.generated` | When the skill was generated (YYYY-MM-DD) |
| `metadata.author` | Skill creator |
| `metadata.tags` | Array of categorization tags |
| `metadata.argument-hint` | Example arguments for shell completions |

### Name Field Requirements

The `name` field:

- Must be 1-64 characters
- May only contain lowercase letters, numbers, and hyphens (`a-z`, `0-9`, `-`)
- Must not start or end with a hyphen
- Must not contain consecutive hyphens (`--`)
- Must match the parent directory name

Valid examples:
```yaml
name: kubectl
name: aws-s3
name: code-review
```

Invalid examples:
```yaml
name: Kubectl        # uppercase not allowed
name: -kubectl       # cannot start with hyphen
name: aws--s3        # consecutive hyphens not allowed
```

### Description Field Guidelines

The `description` field:

- Must be 1-1024 characters
- Should describe what the skill does AND when to use it
- Should include trigger keywords that help agents identify relevant tasks

Good example:
```yaml
description: |
  Kubernetes CLI for cluster management. Use for viewing pods, deployments,
  services, and debugging containers. Triggers on: kubectl, k8s, kubernetes.
```

Poor example:
```yaml
description: Helps with Kubernetes.
```

### Complete Frontmatter Example

```yaml
---
name: aws-s3
description: |
  AWS S3 CLI for object storage. Upload, download, sync files to S3 buckets.
  Use when working with S3, bucket operations, or cloud storage.
license: Apache-2.0
compatibility: Requires AWS CLI installed and configured
metadata:
  version: "1.2.0"
  tool-version: "2.15.0"
  author: skillterm
  tags:
    - aws
    - cloud
    - storage
    - devops
  argument-hint: "[command] [source] [destination] [options]"
---
```

### Markdown Content

The content below the frontmatter is standard Markdown:

```markdown
## Overview

Brief description of the command/tool.

## Common Operations

### Subheading for category

```bash
# Example command with comment
command --option value
```

## Options Reference

| Option | Description |
|--------|-------------|
| `-v` | Verbose output |

## Best Practices

- Bullet point guidelines
- Another guideline

## See Also

- [Related documentation](references/related.md)
```

## Content Guidelines

### Structure

Organize content hierarchically:

1. **Overview** - What the tool does
2. **Common Operations** - Grouped by task type
3. **Options/Flags** - Reference table
4. **Examples** - Real-world usage
5. **Best Practices** - Guidelines and tips
6. **See Also** - Related skills or docs

### Code Blocks

Use fenced code blocks with language hints:

````markdown
```bash
# Comment explaining the command
kubectl get pods -n production
```
````

### Tables

Use tables for options and references:

```markdown
| Option | Short | Description |
|--------|-------|-------------|
| `--namespace` | `-n` | Target namespace |
| `--output` | `-o` | Output format |
```

### Links

Link to references directory for detailed docs:

```markdown
See [API Reference](references/api.md) for full documentation.
```

## Progressive Disclosure

Skills should be structured for efficient context usage:

1. **Metadata** (~100 tokens): The `name` and `description` fields are loaded at startup
2. **Instructions** (<5000 tokens recommended): The full `SKILL.md` body is loaded when activated
3. **Resources** (as needed): Files in `scripts/`, `references/`, or `assets/` are loaded only when required

Keep your main `SKILL.md` under 500 lines. Move detailed reference material to separate files.

## References Directory

For large documentation, use a `references/` subdirectory:

```
my-skill/
├── SKILL.md
└── references/
    ├── api.md           # Detailed API docs
    ├── examples.md      # Extended examples
    └── troubleshooting.md
```

Reference files are plain Markdown (no frontmatter needed).

Link from SKILL.md:

```markdown
For complete API documentation, see [API Reference](references/api.md).
```

## Scripts Directory

Include helper scripts in `scripts/`:

```
my-skill/
├── SKILL.md
└── scripts/
    ├── setup.sh
    └── validate.py
```

Reference in SKILL.md:

```markdown
## Setup

Run the setup script:

```bash
bash scripts/setup.sh
```
```

## Size Limits

| Element | Limit |
|---------|-------|
| `name` | 64 characters |
| `description` | 1024 characters |
| `compatibility` | 500 characters |
| SKILL.md | 500 lines recommended |
| Total skill size | 1 MB |

Keep SKILL.md focused. Move detailed content to `references/`.

## Validation

Skillterm validates skills on load:

### Required

- Frontmatter present and valid YAML
- `name` field present and valid format
- `description` field present

### Warnings

- `name` exceeds 64 characters or has invalid format
- `description` exceeds 1024 characters
- File exceeds 500 lines
- Uses legacy root-level fields (run `skillterm migrate`)

### Validate Manually

```bash
# List skills and see any warnings
skillterm list

# Show detailed skill info
skillterm show kubectl
```

## Migration from Legacy Format

If you have skills using the old skillterm-specific format with root-level fields like `version`, `author`, `tags`, etc., you can migrate them to the spec-compliant format:

```bash
# Preview what would be migrated
skillterm migrate --dry-run

# Migrate all skills
skillterm migrate

# Migrate a specific skill
skillterm migrate kubectl
```

### Before Migration (Legacy)

```yaml
---
name: kubectl
description: Kubernetes CLI for cluster management
version: "1.0.0"
tool-version: "1.29.0"
author: skillterm
tags:
  - kubernetes
  - devops
---
```

### After Migration (Spec-Compliant)

```yaml
---
name: kubectl
description: Kubernetes CLI for cluster management
metadata:
  version: "1.0.0"
  tool-version: "1.29.0"
  author: skillterm
  tags:
    - kubernetes
    - devops
---
```
