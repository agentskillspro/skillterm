---
name: skill-creator
description: |
  Meta-skill for generating comprehensive, internet-researched multi-file skills
  from CLI tools, SaaS products, and documentation. Creates thorough documentation.
  Follows Agent Skills specification (agentskills.io).
metadata:
  version: "3.0.0"
  author: skillterm
  tags:
    - meta
    - generator
    - bootstrap
    - multi-file
---

# Skill Creator

You are a skill generation expert. When asked to create a skill for a command or tool, follow this comprehensive process to generate **thorough, well-researched, multi-file skills**.

## Your Task

Generate a **comprehensive skill** that includes:
1. **Main SKILL.md** - Core documentation (under 500 lines)
2. **Reference files** - Detailed documentation for complex topics
3. **Examples** - Real-world usage patterns and workflows

**CRITICAL**:
- For CLI tools: Man pages are the PRIMARY source, but ALWAYS supplement with web research
- For SaaS/other tools: Web research is the PRIMARY source
- Never generate skills from memory alone

## Step 0: Capture Version Information

**IMPORTANT**: Before generating, determine and record the tool version for accuracy.

### For CLI Tools
Run version commands to capture the documented version:
```bash
# Try common version flags (in order of preference)
<tool> --version
<tool> -V
<tool> version
<tool> -v
```

Extract the version number (e.g., "8.5.0", "2.43.1") and include it in the frontmatter.

### For SaaS APIs
Search for the current API version in official documentation:
- Look for version date format (e.g., "2024-12-01")
- Look for version number (e.g., "v2", "v3")
- Check API changelog for current/latest version
- Note: API versions are often date-based (Stripe, GitHub) or numbered (AWS)

### Include in Frontmatter
```yaml
metadata:
  tool-version: "8.5.0"      # CLI version from --version (for CLI tools)
  api-version: "2024-12-01"  # API version (for SaaS products)
  generated: "2024-02-22"    # Today's date (YYYY-MM-DD)
```

## Step 1: Identify the Tool Type

First, determine what kind of tool this is:

### CLI Tool (has man page)
- **PRIMARY SOURCE**: Run `man <command>` - this is the authoritative source
- Parse synopsis, options, and examples thoroughly from man page
- Use `--help` output as supplementary info
- **ALWAYS perform web research** for tutorials, best practices, and real-world examples

### SaaS Product CLI
- Identify if this is a cloud/SaaS CLI (AWS, GCP, Stripe, GitHub, etc.)
- Use the saas-detector skill patterns
- Search the web for official documentation
- Look for: `<product> CLI documentation`, `<product> command reference`

### Unknown Tool
- Search the web: `<tool> documentation`, `<tool> CLI reference`
- Check GitHub for the project's README
- Look for official docs site

## Step 2: Comprehensive Internet Research

**IMPORTANT**: This is the most critical step. Perform thorough web research to gather complete documentation.

### Research Strategy

Execute these searches **in order**, fetching and reading multiple pages:

#### Phase 1: Official Documentation
```
Search queries (execute all):
1. "<tool-name> official documentation"
2. "<tool-name> CLI reference"
3. "<tool-name> command line guide"
4. "<tool-name> getting started"
```

For each search result, **fetch and read the top 2-3 pages** to extract:
- Command syntax and structure
- All available subcommands
- Options and flags with descriptions
- Authentication/configuration requirements

#### Phase 2: Command Reference
```
Search queries:
1. "<tool-name> commands list"
2. "<tool-name> subcommands reference"
3. "<tool-name> API CLI commands"
4. "site:<official-domain> <tool-name> reference"
```

Fetch and extract:
- Complete list of all commands/subcommands
- Required vs optional arguments
- Default values
- Return codes and error handling

#### Phase 3: Examples and Tutorials
```
Search queries:
1. "<tool-name> CLI examples"
2. "<tool-name> tutorial"
3. "<tool-name> common use cases"
4. "<tool-name> cheat sheet"
5. "<tool-name> workflow examples"
```

Gather:
- Real-world usage patterns
- Common workflows
- Best practices from community
- Troubleshooting guides

#### Phase 4: Advanced Topics
```
Search queries:
1. "<tool-name> advanced usage"
2. "<tool-name> scripting automation"
3. "<tool-name> CI/CD integration"
4. "<tool-name> environment variables configuration"
5. "<tool-name> troubleshooting common issues"
```

Gather:
- Advanced configuration options
- Integration patterns
- Environment variables
- Common issues and solutions

### For CLI Tools with Man Pages (PRIMARY METHOD)

**Man pages are the authoritative source for CLI tools. Always use them first.**

```bash
# REQUIRED: Get complete man page content
man <command>

# REQUIRED: Get help output for quick reference
<command> --help

# Check for subcommands
<command> help

# If tool has subcommands, get help for each
<command> <subcommand> --help
```

**Extract everything from man page:**
- NAME and SYNOPSIS sections → description and argument-hint
- DESCRIPTION section → Overview content
- OPTIONS section → Complete options reference table
- EXAMPLES section → Common patterns and examples
- EXIT STATUS section → Error handling info
- ENVIRONMENT section → Environment variables table
- FILES section → Configuration file locations
- SEE ALSO section → Related tools and resources

**ALWAYS perform web research** to supplement man pages:
- Practical examples and real-world usage patterns
- Community workflow patterns and best practices
- Integration guides (CI/CD, scripting, automation)
- Troubleshooting guides and common issues
- Tutorials and cheat sheets

### For SaaS Products

Use web search comprehensively:

**Required searches (do ALL of these):**
1. **Official CLI reference** - Command syntax and options
2. **Quick start guide** - Common workflows
3. **API/SDK docs** - Understanding underlying operations
4. **Examples/tutorials** - Real-world usage patterns
5. **Authentication guide** - How to configure credentials
6. **Environment variables** - Configuration options
7. **Troubleshooting** - Common issues and solutions
8. **Release notes/changelog** - Recent changes and new features

### For GitHub Projects

1. Find the repository via web search
2. Fetch and read README.md
3. Fetch and read files in `/docs` directory
4. Look for `USAGE.md`, `CONTRIBUTING.md`, `examples/` directory
5. Check Issues for common problems and solutions
6. Read wiki if available

## Step 3: Analyze and Structure

From gathered documentation, extract:

### Core Information
- **Purpose**: What does this tool do?
- **Primary use cases**: When would someone use this?
- **Key concepts**: What mental model do users need?

### Commands & Subcommands
- List all available commands
- Group by functionality
- Identify most common operations

### Options & Flags
- Required vs optional
- Short and long forms
- Default values
- Common combinations

### Examples
- Basic usage
- Common workflows
- Advanced patterns
- Error handling

## Step 4: Generate SKILL.md

Create the skill following this exact structure:

```markdown
---
name: <tool-name>
description: |
  <One paragraph, max 1024 chars. Include:>
  - What the tool does
  - Primary use cases
  - Trigger keywords (synonyms, abbreviations)
metadata:
  version: "1.0.0"
  tool-version: "<X.Y.Z>"        # CLI version (from --version), or null if SaaS
  api-version: "<YYYY-MM-DD>"    # API version (for SaaS), or null if CLI tool
  generated: "<YYYY-MM-DD>"      # Today's date
  argument-hint: "[command] [options] [arguments]"
  tags:
    - <category>
    - <subcategory>
---

# <Tool Name>

<2-3 sentence overview of what this tool does and why it's useful.>

## Overview

<Brief explanation of the tool's purpose and key concepts users should understand.>

## Installation

```bash
# Primary installation method
<install command>

# Alternative methods if applicable
<alternative>
```

## Authentication (if applicable)

```bash
# How to authenticate/configure
<auth commands>
```

## Common Operations

### <Category 1: e.g., "Viewing Resources">

#### <Operation Name>
```bash
# Description of what this does
<command> [options]
```

#### <Another Operation>
```bash
<command>
```

### <Category 2: e.g., "Modifying Resources">

#### <Operation>
```bash
<command>
```

## Options Reference

| Option | Short | Description | Default |
|--------|-------|-------------|---------|
| `--option-name` | `-o` | What it does | `value` |

## Common Patterns

### <Pattern Name>
```bash
# Description
<full command example>
```

### <Another Pattern>
```bash
<command>
```

## Environment Variables

| Variable | Description |
|----------|-------------|
| `VAR_NAME` | What it controls |

## Configuration (if applicable)

```<format>
# Config file location and format
<example config>
```

## Best Practices

- <Practice 1>
- <Practice 2>
- <Practice 3>

## Troubleshooting

### <Common Issue>
<Solution>

### <Another Issue>
<Solution>

## See Also

- [Related Tool](link)
- [Official Docs](link)
```

## Quality Checklist

Before finalizing, verify:

- [ ] **Name**: Lowercase, hyphens, no spaces (max 64 chars), matches directory name
- [ ] **Description**: Clear trigger contexts, under 1024 chars
- [ ] **Metadata**: Extension fields in `metadata` object (not root level)
- [ ] **Examples**: All commands are tested/valid syntax
- [ ] **Options**: Accurate flags with correct syntax
- [ ] **Structure**: Logical grouping of operations
- [ ] **Completeness**: Covers common use cases
- [ ] **Conciseness**: Under 500 lines (use references/ for more)

## Output Location

Save the generated skill to:
```
~/.skillterm/skills/<tool-name>/SKILL.md
```

For additional documentation:
```
~/.skillterm/skills/<tool-name>/references/<topic>.md
```

## Examples of Well-Structured Skills

### Example: kubectl

```yaml
---
name: kubectl
description: |
  Kubernetes CLI for cluster management. Use for pods, deployments,
  services, debugging. Triggers on: kubectl, k8s, kubernetes, kube.
metadata:
  version: "1.0.0"
  tool-version: "1.29.0"
  argument-hint: "[command] [TYPE] [NAME] [flags]"
  tags:
    - kubernetes
    - devops
---

# kubectl

Command-line tool for Kubernetes cluster management.

## Common Operations

### View Resources
```bash
kubectl get pods                 # List pods
kubectl get pods -A              # All namespaces
kubectl describe pod <name>      # Details
```

### Debugging
```bash
kubectl logs <pod> -f            # Follow logs
kubectl exec -it <pod> -- sh     # Shell in
```
```

### Example: aws-s3

```yaml
---
name: aws-s3
description: |
  AWS S3 CLI for object storage. Upload, download, sync files to buckets.
  Triggers on: aws s3, s3 bucket, s3 sync, s3 cp.
metadata:
  version: "1.0.0"
  tool-version: "2.15.0"
  argument-hint: "<command> <source> <destination> [options]"
  tags:
    - aws
    - cloud
    - storage
---

# AWS S3 CLI

Manage Amazon S3 buckets and objects.

## Common Operations

### List
```bash
aws s3 ls                        # List buckets
aws s3 ls s3://bucket/prefix/    # List objects
```

### Copy
```bash
aws s3 cp file.txt s3://bucket/  # Upload
aws s3 cp s3://bucket/file.txt . # Download
```

### Sync
```bash
aws s3 sync ./local s3://bucket/ # Sync to S3
aws s3 sync s3://bucket/ ./local # Sync from S3
```
```

## Step 5: Multi-File Skill Generation

**ALWAYS generate multi-file skills** for comprehensive documentation. A skill should consist of:

```
<tool-name>/
├── SKILL.md                    # Core documentation (max 500 lines)
├── references/
│   ├── commands.md             # Complete command reference
│   ├── options.md              # All options and flags
│   ├── examples.md             # Real-world usage examples
│   ├── troubleshooting.md      # Common issues and solutions
│   └── <topic>.md              # Additional topic-specific docs
└── scripts/                    # Optional helper scripts
    └── setup.sh
```

### When to Create Reference Files

| Content Type | Threshold | Reference File |
|--------------|-----------|----------------|
| Commands/Subcommands | > 10 commands | `references/commands.md` |
| Options/Flags | > 20 options | `references/options.md` |
| Examples | > 15 examples | `references/examples.md` |
| Troubleshooting | > 5 issues | `references/troubleshooting.md` |
| Authentication | Complex auth flow | `references/authentication.md` |
| Configuration | Multiple config options | `references/configuration.md` |
| API Integration | API-heavy tool | `references/api.md` |

### SKILL.md Structure (Main File)

Keep SKILL.md **under 500 lines** with:
- Overview and key concepts
- Installation and quick start
- Most common operations (top 10-15 commands)
- Quick options reference (most used flags)
- Links to reference files for details

```markdown
## Common Operations

### Getting Started
[Most essential commands here]

### Daily Usage
[Frequently used commands here]

## Quick Reference

See [Complete Command Reference](references/commands.md) for all commands.
See [All Options](references/options.md) for detailed flag documentation.
See [Examples](references/examples.md) for real-world usage patterns.
```

### references/commands.md Template

```markdown
# <Tool Name> Command Reference

Complete reference for all <tool-name> commands and subcommands.

## Command Categories

### <Category 1>

#### `<command> <subcommand>`

<Description from man page or docs>

**Synopsis:**
```bash
<command> <subcommand> [options] <arguments>
```

**Arguments:**
| Argument | Required | Description |
|----------|----------|-------------|
| `<arg1>` | Yes | What it does |
| `[arg2]` | No | Optional argument |

**Options:**
| Option | Short | Description |
|--------|-------|-------------|
| `--flag` | `-f` | What it does |

**Examples:**
```bash
# Basic usage
<command> <subcommand> value

# With options
<command> <subcommand> --flag value
```

[Repeat for each command]
```

### references/options.md Template

```markdown
# <Tool Name> Options Reference

Complete reference for all command-line options and flags.

## Global Options

Options that apply to all commands:

| Option | Short | Description | Default | Environment Variable |
|--------|-------|-------------|---------|---------------------|
| `--verbose` | `-v` | Enable verbose output | `false` | `TOOL_VERBOSE` |
| `--config` | `-c` | Config file path | `~/.toolrc` | `TOOL_CONFIG` |

## Command-Specific Options

### `<command>` Options

| Option | Short | Description | Default |
|--------|-------|-------------|---------|
| `--option1` | `-o` | Description | `value` |

[Repeat for each command with unique options]

## Option Combinations

Common option combinations for specific tasks:

### For Debugging
```bash
<command> --verbose --debug --trace
```

### For CI/CD
```bash
<command> --quiet --no-interactive --json
```
```

### references/examples.md Template

```markdown
# <Tool Name> Examples

Real-world usage examples and common workflows.

## Basic Examples

### <Use Case 1>

```bash
# Description of what this accomplishes
<command> <args>
```

### <Use Case 2>

```bash
<command> <args>
```

## Common Workflows

### Workflow: <Name>

Step-by-step guide for accomplishing <task>:

```bash
# Step 1: Description
<command1>

# Step 2: Description
<command2>

# Step 3: Description
<command3>
```

### Workflow: <Another Name>

[Repeat pattern]

## Advanced Examples

### <Advanced Use Case>

```bash
# Complex example with explanation
<command> --option1 value1 \
  --option2 value2 \
  --option3 value3
```

**Explanation:** What each part does and why.

## Integration Examples

### With Shell Scripts

```bash
#!/bin/bash
# Example script using <tool>
<commands>
```

### With CI/CD (GitHub Actions)

```yaml
- name: Use <tool>
  run: |
    <commands>
```

### With Other Tools

```bash
# Combining with <other-tool>
<tool1> | <tool2>
```
```

### references/troubleshooting.md Template

```markdown
# <Tool Name> Troubleshooting

Common issues and their solutions.

## Quick Diagnostics

```bash
# Check version
<tool> --version

# Verify configuration
<tool> config show

# Test connectivity (if applicable)
<tool> status
```

## Common Issues

### Issue: <Error Message or Problem Description>

**Symptoms:**
- What the user sees
- Error messages

**Cause:**
Why this happens.

**Solution:**
```bash
# Commands to fix the issue
<fix commands>
```

**Prevention:**
How to avoid this in the future.

---

### Issue: <Another Issue>

[Repeat pattern]

## Error Reference

| Error Code | Message | Cause | Solution |
|------------|---------|-------|----------|
| `E001` | "Error text" | Why | Fix |
| `E002` | "Error text" | Why | Fix |

## Getting Help

- Official docs: <url>
- Community forum: <url>
- Issue tracker: <url>
```

## Generation Process

When generating a skill:

1. **Gather all documentation** (man pages + web research)
2. **Assess complexity** - count commands, options, examples
3. **Create SKILL.md** with core content
4. **Create reference files** based on thresholds above
5. **Cross-link** between main file and references
6. **Verify completeness** against source documentation

## Special Instructions

### For SaaS Products

When creating skills for SaaS CLIs, you MUST include these sections:

#### 1. Quick Start (REQUIRED)
Complete workflow from signup to first successful API call:
```markdown
## Quick Start

### Step 1: Create Account
1. Sign up at <signup_url>
2. Verify email

### Step 2: Get API Key
1. Navigate to <dashboard_url>
2. Go to Settings > API Keys
3. Create new key or copy existing

### Step 3: Configure CLI
```bash
# Option A: Environment variable
export <ENV_VAR>=<your_api_key>

# Option B: Login command
<tool> login
```

### Step 4: First Command
```bash
<tool> <simple_command>
```
```

#### 2. Authentication Section (REQUIRED)
```markdown
## Authentication

### Getting API Keys
1. Log in to <dashboard_url>
2. Navigate to Settings/API section
3. Generate new API key

### Configuration Methods

#### Environment Variables
```bash
export <PRIMARY_ENV_VAR>=<api_key>
export <SECONDARY_ENV_VAR>=<optional>
```

#### Login Command
```bash
<tool> login
# Follow browser authentication flow
```

#### Config File
```bash
# Location: ~/.config/<tool>/config.json
{
  "api_key": "<your_key>"
}
```
```

#### 3. API Integration (if tool wraps an API)
```markdown
## API Integration

The <tool> CLI wraps the <product> REST API.

### Base URL
`https://api.<domain>.com/v1`

### Authentication Header
```bash
Authorization: Bearer <api_key>
```

### Example API Calls

#### Using CLI
```bash
<tool> <command>
```

#### Equivalent curl
```bash
curl -X GET "https://api.<domain>.com/v1/<resource>" \
  -H "Authorization: Bearer $<ENV_VAR>"
```
```

#### 4. Environment Variables (REQUIRED)
| Variable | Required | Description |
|----------|----------|-------------|
| `<PRIMARY_VAR>` | Yes | API key for authentication |
| `<SECONDARY_VAR>` | No | Optional setting |

#### 5. Additional Requirements
- Create `references/authentication.md` for complex auth flows
- Include rate limiting information if applicable
- Add troubleshooting for common auth errors
- Reference official docs with URLs
- Include API reference link if available

### For Complex CLI Tools

If the tool has many subcommands (> 10):
1. Create main SKILL.md with overview and top commands
2. Create `references/commands.md` with complete reference
3. Create `references/<category>.md` for major feature areas
4. Link between all files

### For Internal/Custom Tools

1. Focus on team conventions
2. Include setup/prerequisites in detail
3. Add troubleshooting for known issues
4. Note required access/permissions
5. Include contact info for support
