# SKILL.md Format Specification

Complete specification for the Agent Skills format, based on [agentskills.io/specification](https://agentskills.io/specification).

## File Structure

```
<skill-name>/
├── SKILL.md              # Required: Main skill definition
├── references/           # Optional: Extended documentation
│   ├── commands.md
│   └── examples.md
├── scripts/              # Optional: Helper scripts
│   └── setup.sh
└── assets/               # Optional: Images, data files
    └── diagram.png
```

## SKILL.md Structure

### Frontmatter (Required)

YAML block between `---` markers at the start of the file:

```yaml
---
name: tool-name
description: |
  Description text here. Max 1024 characters.
  Include what the tool does and when to use it.
---
```

With optional fields:

```yaml
---
name: tool-name
description: |
  Description of what the tool does and when to use it.
  Include trigger keywords and primary use cases.
license: MIT
compatibility: Requires git, docker
allowed-tools: Bash(git:*) Read
metadata:
  version: "1.0.0"
  tool-version: "2.5.0"
  author: "author-name"
  argument-hint: "[command] [options]"
  tags:
    - category
    - subcategory
---
```

### Required Fields

| Field | Max Length | Description |
|-------|------------|-------------|
| `name` | 64 chars | Unique identifier (lowercase letters, numbers, hyphens) |
| `description` | 1024 chars | What the tool does and when to use it |

### Optional Standard Fields

| Field | Max Length | Description |
|-------|------------|-------------|
| `license` | - | License name or reference to bundled license file |
| `compatibility` | 500 chars | Environment requirements (system packages, network access, etc.) |
| `allowed-tools` | - | Space-delimited list of pre-approved tools (experimental) |
| `metadata` | - | Arbitrary key-value mapping for extension fields |

### The `metadata` Object

Use the `metadata` field for any additional properties not defined by the Agent Skills spec:

```yaml
metadata:
  version: "1.0.0"           # Skill format version
  tool-version: "2.5.0"      # CLI tool version documented
  api-version: "2024-12-01"  # API version (for SaaS products)
  generated: "2024-02-22"    # When skill was generated
  author: "author-name"      # Skill author
  argument-hint: "[cmd] [options]"  # Example argument pattern
  tags:
    - category
    - subcategory
```

### Name Rules

- Max 64 characters
- Lowercase letters, numbers, and hyphens only (`a-z`, `0-9`, `-`)
- Must not start or end with a hyphen
- Must not contain consecutive hyphens (`--`)
- Must match the parent directory name

Valid examples:
```yaml
name: kubectl
name: aws-s3
name: docker-compose
name: 7zip
```

Invalid examples:
```yaml
name: Docker-Compose  # uppercase not allowed
name: -invalid        # cannot start with hyphen
name: invalid--name   # consecutive hyphens not allowed
name: invalid-        # cannot end with hyphen
```

### Description Best Practices

The description should:
1. Explain what the tool does (primary function)
2. Describe key use cases
3. Include trigger keywords (synonyms, abbreviations)

```yaml
# Good - includes purpose, use cases, and triggers
description: |
  Docker container management. Build images, run containers,
  manage networks. Triggers on: docker, container, dockerfile.

# Bad - too vague
description: A CLI tool

# Bad - no triggers or use cases
description: Manages containers and images
```

## Markdown Content

### Recommended Structure

```markdown
# Tool Name

Brief overview (2-3 sentences).

## Overview

Expanded explanation of purpose and concepts.

## Installation

How to install/setup.

## Authentication

How to configure credentials (if applicable).

## Common Operations

### Category 1
Commands grouped by function.

### Category 2
More commands.

## Options Reference

Table of flags and options.

## Examples

Real-world usage examples.

## Best Practices

Tips and guidelines.

## Troubleshooting

Common issues and solutions.

## See Also

Related resources.
```

### Code Blocks

Always use fenced code blocks with language hint:

````markdown
```bash
# Comment explaining command
kubectl get pods -n production
```
````

### Tables

Use for options, environment variables, etc:

```markdown
| Option | Short | Description |
|--------|-------|-------------|
| `--verbose` | `-v` | Enable verbose output |
```

### Links

```markdown
# Internal reference
See [API Reference](references/api.md)

# External link
[Official Docs](https://example.com)
```

## Size Limits

| Element | Limit |
|---------|-------|
| `name` | 64 characters |
| `description` | 1024 characters |
| `compatibility` | 500 characters |
| SKILL.md | 500 lines recommended |
| Total skill directory | 1 MB |

## Progressive Disclosure

Skills should be structured for efficient use of context:

1. **Metadata** (~100 tokens): The `name` and `description` fields are loaded at startup
2. **Instructions** (< 5000 tokens recommended): The full `SKILL.md` body is loaded when activated
3. **Resources** (as needed): Files in `scripts/`, `references/`, `assets/` are loaded only when required

Keep your main `SKILL.md` under 500 lines. Move detailed reference material to separate files.

## Validation Rules

### Required
- File named `SKILL.md` (case-insensitive)
- Valid YAML frontmatter with opening and closing `---`
- `name` field present and valid
- `description` field present and non-empty

### Warnings
- `name` over 64 characters
- `description` over 1024 characters
- `compatibility` over 500 characters
- File over 500 lines
- Using legacy root-level fields instead of `metadata` object

### Errors
- Invalid YAML syntax
- Missing frontmatter delimiters (`---`)
- Invalid characters in `name`
- Empty `description`
- `name` doesn't match directory name
