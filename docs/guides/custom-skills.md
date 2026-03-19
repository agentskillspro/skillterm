# Writing Custom Skills

Create skills manually for tools not covered by automatic generation, or to customize existing skills.

## Quick Start

Create a new skill:

```bash
# Create skill directory
mkdir -p ~/.skillterm/skills/my-tool

# Create SKILL.md
cat > ~/.skillterm/skills/my-tool/SKILL.md << 'EOF'
---
name: my-tool
description: Description of what my-tool does and when to use it
---

# my-tool

Instructions and documentation here.
EOF
```

## Skill Structure

### Minimal Skill

```yaml
---
name: my-tool
description: Brief description (max 200 chars)
---

# my-tool

Content here.
```

### Complete Skill

```yaml
---
name: my-tool
description: |
  Complete tool for X, Y, Z. Use when working with A, B, C.
  Triggers on: my-tool, mytool, mt.
argument-hint: "[command] [options] [args]"
version: "1.0.0"
author: "Your Name"
tags:
  - category1
  - category2
---

# my-tool

Brief overview of the tool.

## Installation

```bash
# Installation command
brew install my-tool
```

## Common Operations

### Basic Usage

```bash
# Basic command
my-tool command --option value
```

### Advanced Usage

```bash
# More complex command
my-tool advanced --flag \
  --option1 value1 \
  --option2 value2
```

## Options Reference

| Option | Short | Description |
|--------|-------|-------------|
| `--help` | `-h` | Show help |
| `--verbose` | `-v` | Verbose output |
| `--config` | `-c` | Config file path |

## Examples

### Example 1: Basic Usage

```bash
# Description of what this does
my-tool basic-command
```

### Example 2: With Options

```bash
# Description
my-tool advanced-command \
  --option value
```

## Best Practices

- Tip 1
- Tip 2
- Tip 3

## Troubleshooting

### Common Issue 1

Solution...

### Common Issue 2

Solution...

## See Also

- [Related documentation](references/related.md)
- External link: https://example.com
```

## Writing Effective Descriptions

The `description` field is critical - it determines when your skill is triggered.

### Good Descriptions

```yaml
description: |
  Docker container management CLI. Use for building images, running containers,
  managing volumes and networks. Triggers on: docker, container, image, compose.
```

```yaml
description: |
  PostgreSQL command-line client. Use for database queries, schema management,
  and psql sessions. Triggers on: psql, postgres, pg, database queries.
```

### Bad Descriptions

```yaml
# Too vague
description: A CLI tool

# Missing trigger contexts
description: Tool for managing things

# Too long (over 200 chars)
description: This is a very long description that goes on and on...
```

## Organizing Content

### Use Clear Headings

```markdown
## Overview
Brief intro (2-3 sentences)

## Common Operations
Most frequent use cases

## Options Reference
Table of flags/options

## Examples
Real-world usage examples

## Best Practices
Guidelines and tips

## Troubleshooting
Common issues and solutions
```

### Group Related Commands

```markdown
## Viewing Resources

### List all
```bash
command list
```

### Show details
```bash
command show <name>
```

## Modifying Resources

### Create
```bash
command create <name>
```

### Update
```bash
command update <name>
```
```

## Adding References

For large documentation, use a `references/` subdirectory:

```
my-tool/
├── SKILL.md
└── references/
    ├── api.md
    ├── configuration.md
    └── examples.md
```

Link from SKILL.md:

```markdown
## API Reference

See [API Documentation](references/api.md) for full details.
```

## Adding Scripts

Include helper scripts in `scripts/`:

```
my-tool/
├── SKILL.md
└── scripts/
    ├── setup.sh
    └── helper.py
```

Reference in SKILL.md:

```markdown
## Setup

Run the included setup script:

```bash
~/.skillterm/skills/my-tool/scripts/setup.sh
```
```

## Testing Your Skill

### Validate

```bash
skillterm validate ~/.skillterm/skills/my-tool

# Output:
# ✓ SKILL.md exists
# ✓ Valid YAML frontmatter
# ✓ Name: my-tool
# ✓ Description: 150 chars
# ✓ Content: 100 lines
# ⚠ Warning: No examples section found
```

### Test Completions

```bash
# Test that your skill is loaded
skillterm show my-tool

# Test completions
skillterm complete "my-tool " 8
```

## Examples

### CLI Tool Skill

```yaml
---
name: jq
description: |
  JSON processor for parsing, filtering, and transforming JSON data.
  Use for JSON manipulation, API response processing, and data extraction.
---

# jq

Lightweight and flexible command-line JSON processor.

## Basic Usage

```bash
# Pretty print JSON
echo '{"name":"test"}' | jq '.'

# Extract field
echo '{"name":"test"}' | jq '.name'
```

## Common Filters

| Filter | Description |
|--------|-------------|
| `.` | Identity (pretty print) |
| `.field` | Extract field |
| `.[]` | Iterate array |
| `select(cond)` | Filter by condition |
| `map(expr)` | Transform array elements |

## Examples

### Extract nested field
```bash
curl api.example.com | jq '.data.users[0].name'
```

### Filter array
```bash
jq '.[] | select(.active == true)' data.json
```
```

### Internal Tool Skill

```yaml
---
name: company-deploy
description: |
  Internal deployment tool for Company services. Use for staging
  and production deployments, rollbacks, and status checks.
---

# company-deploy

Internal deployment CLI for Company infrastructure.

## Prerequisites

- VPN connected
- AWS credentials configured
- Access to deploy role

## Deployments

### Deploy to Staging

```bash
company-deploy staging my-service --version v1.2.3
```

### Deploy to Production

```bash
company-deploy production my-service --version v1.2.3 --confirm
```

### Rollback

```bash
company-deploy rollback my-service --to-version v1.2.2
```

## Status

```bash
# Check deployment status
company-deploy status my-service

# View deployment history
company-deploy history my-service --limit 10
```
```

## Tips

### Keep It Focused

One skill per tool. Don't combine unrelated commands.

### Real Examples

Use actual working commands, not pseudocode.

### Update Regularly

Keep skills current as tools evolve.

### Test Before Sharing

Validate and test completions before publishing.

## Next Steps

- [Publishing Skills](publishing-skills.md) - Share with others
- [Skill Format Reference](../reference/skill-format.md) - Full specification
