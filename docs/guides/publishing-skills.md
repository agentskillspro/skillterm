# Publishing Skills

Share your skills with the community by publishing to the registry.

## Publishing Destinations

| Destination | URL | Description |
|-------------|-----|-------------|
| ClaudeSkillPro | `https://www.claudeskillspro.com/marketplace` | Official registry |
| GitHub | `gh:username/repo` | Git-based sharing |

## Publishing to ClaudeSkillPro

### Prerequisites

1. Create an account at [ClaudeSkillPro](https://www.claudeskillspro.com/marketplace)
2. Authenticate with CLI

### Authentication

```bash
# Login (opens browser)
skillterm auth login

# Check authentication status
skillterm auth status

# Output:
# Authenticated as: username
# Email: user@example.com
# Token expires: 2025-03-20
```

### Publish Your Skill

```bash
# From skill directory
cd ~/.skillterm/skills/my-skill
skillterm publish

# Or specify path
skillterm publish ./my-skill

# With options
skillterm publish ./my-skill \
  --category devops \
  --public
```

### Publication Options

```bash
skillterm publish [OPTIONS] [PATH]

Options:
  --name <NAME>         Override skill name
  --description <DESC>  Override description
  --category <CAT>      Skill category
  --public              Make publicly visible (default)
  --unlisted            Accessible only via direct link
  --dry-run             Validate without publishing
```

### Categories

| Category | Description |
|----------|-------------|
| `devops` | CI/CD, infrastructure, containers |
| `cloud` | AWS, GCP, Azure, cloud services |
| `database` | PostgreSQL, MySQL, Redis, MongoDB |
| `web` | HTTP tools, APIs, web services |
| `system` | Unix utilities, system administration |
| `development` | Programming languages, build tools |
| `security` | Security tools, encryption |

### Validation

Before publishing, validate your skill:

```bash
skillterm publish ./my-skill --dry-run

# Output:
# Validating skill...
# ✓ SKILL.md exists
# ✓ Valid frontmatter
# ✓ Name: my-skill (valid)
# ✓ Description: 150 chars (valid)
# ✓ Content: 200 lines (valid)
#
# Ready to publish!
```

### Versioning

Skills use semantic versioning:

```yaml
---
name: my-skill
description: My awesome skill
version: "1.0.0"
---
```

```bash
# Publish new version
skillterm publish ./my-skill

# Output:
# Publishing my-skill@1.0.0...
# Previous version: 0.9.0
# ✓ Published successfully!
# URL: https://www.claudeskillspro.com/marketplace/skills/my-skill
```

## Publishing to GitHub

Share skills via GitHub repositories.

### Repository Structure

```
my-skills/
├── README.md
├── kubectl/
│   └── SKILL.md
├── aws-s3/
│   ├── SKILL.md
│   └── references/
│       └── commands.md
└── docker/
    └── SKILL.md
```

### Create and Push

```bash
# Create repository
mkdir my-skills && cd my-skills
git init

# Add skills
cp -r ~/.skillterm/skills/kubectl .
cp -r ~/.skillterm/skills/aws-s3 .

# Commit and push
git add .
git commit -m "Add skills"
git remote add origin git@github.com:username/my-skills.git
git push -u origin main
```

### Install Command

Share the install command with others:

```bash
# Single skill
skillterm install gh:username/my-skills/kubectl

# All skills from repo
skillterm install gh:username/my-skills
```

### Versioning with Tags

```bash
# Create version tag
git tag v1.0.0
git push origin v1.0.0

# Users can install specific version
skillterm install gh:username/my-skills@v1.0.0
```

### Private Repositories

For private repos, users need a GitHub token:

```bash
export GITHUB_TOKEN="ghp_..."
skillterm install gh:org/private-skills/kubectl
```

## Best Practices

### Writing Good Skills

1. **Clear description** - Explain when to use the skill
2. **Organized structure** - Use clear headings
3. **Real examples** - Include working commands
4. **Keep it focused** - One tool per skill

### Skill Quality Checklist

- [ ] Name is lowercase with hyphens
- [ ] Description under 200 characters
- [ ] Includes common operations
- [ ] Examples are tested and working
- [ ] Options documented with descriptions
- [ ] Under 500 lines (use references for more)

### README for GitHub Repos

Include a README.md:

```markdown
# My Skills Collection

Skills for Skillterm.

## Installation

```bash
# Install all skills
skillterm install gh:username/my-skills

# Install specific skill
skillterm install gh:username/my-skills/kubectl
```

## Skills

| Skill | Description |
|-------|-------------|
| kubectl | Kubernetes CLI management |
| aws-s3 | AWS S3 operations |
| docker | Docker container management |
```

## Updating Published Skills

### On ClaudeSkillPro

```bash
# Update version in SKILL.md
vim ~/.skillterm/skills/my-skill/SKILL.md

# Republish
skillterm publish ./my-skill
```

### On GitHub

```bash
# Make changes
vim my-skills/kubectl/SKILL.md

# Commit and push
git add .
git commit -m "Update kubectl skill"
git push

# Optionally tag new version
git tag v1.1.0
git push origin v1.1.0
```

## Unpublishing

### From ClaudeSkillPro

```bash
# Remove a skill (requires confirmation)
skillterm unpublish my-skill

# Remove specific version
skillterm unpublish my-skill@1.0.0
```

### From GitHub

Simply delete the directory or repository.

## Discover Published Skills

```bash
# Search registry
skillterm search kubernetes

# Browse by category
skillterm registry browse devops

# View popular skills
skillterm registry popular
```

## Next Steps

- [Custom Skills](custom-skills.md) - Write skills manually
- [Registry Concept](../concepts/registry.md) - How the registry works
