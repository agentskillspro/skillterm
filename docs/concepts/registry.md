# Skill Registry

The skill registry allows you to share and discover skills created by the community. Skillterm supports two registry sources: the official ClaudeSkillPro registry and GitHub-based repositories.

## Registry Sources

### ClaudeSkillPro (First-Party)

The official skill registry with:
- Curated, verified skills
- Search and discovery
- Version management
- Download statistics
- User ratings

### GitHub Repositories

Install skills directly from GitHub:
- Personal skill collections
- Organization-specific skills
- Fork and customize existing skills
- Version via git tags

## Configuration

```toml
[registry]
# Enable registry sources
sources = ["claudeskillspro", "github"]

# Auto-sync installed skills
auto_sync = true
sync_interval = 3600  # seconds

# ClaudeSkillPro registry settings
[registry.skillterm]
url = "https://api.claudeskillspro.com"

# GitHub settings
[registry.github]
# Optional: GitHub token for private repos
token = "${GITHUB_TOKEN}"
```

## Installing Skills

### From ClaudeSkillPro

```bash
# Search the registry
skillterm search kubectl

# Install latest version
skillterm install kubectl

# Install specific version
skillterm install kubectl@1.2.0
```

### From GitHub

```bash
# Install from GitHub repo
skillterm install gh:username/kubectl-skill

# Install from a specific branch
skillterm install gh:username/kubectl-skill@main

# Install from a tag
skillterm install gh:username/kubectl-skill@v1.0.0

# Install from organization
skillterm install gh:myorg/internal-skills/aws-deploy
```

### URL Format

```
gh:owner/repo[/path][@ref]

Examples:
  gh:skillterm/skills                    # Root of repo
  gh:skillterm/skills/kubectl            # Subdirectory
  gh:skillterm/skills@v1.0.0             # Specific tag
  gh:company/internal@main               # Branch
```

## Publishing Skills

### To ClaudeSkillPro

1. **Create an account**
   ```bash
   skillterm auth login
   # Opens browser for authentication
   ```

2. **Publish your skill**
   ```bash
   # From skill directory
   cd ~/.skillterm/skills/my-skill
   skillterm publish

   # Or specify path
   skillterm publish ./my-skill
   ```

3. **Set visibility**
   ```bash
   # Public (default)
   skillterm publish --public

   # Unlisted (accessible via direct link)
   skillterm publish --unlisted
   ```

### To GitHub

1. **Create a repository**
   ```bash
   mkdir my-skills && cd my-skills
   git init
   ```

2. **Add your skill**
   ```
   my-skills/
   ├── kubectl/
   │   └── SKILL.md
   └── aws-s3/
       └── SKILL.md
   ```

3. **Push to GitHub**
   ```bash
   git add .
   git commit -m "Add skills"
   git remote add origin git@github.com:username/my-skills.git
   git push -u origin main
   ```

4. **Share the install command**
   ```bash
   skillterm install gh:username/my-skills/kubectl
   ```

## Skill Discovery

### Search

```bash
# Search by name
skillterm search kubectl

# Search with filters
skillterm search --category devops kubernetes
skillterm search --author anthropic

# Search only local
skillterm search --local docker

# Search only remote
skillterm search --remote aws
```

### Browse Categories

```bash
# List categories
skillterm registry categories

# Browse a category
skillterm registry browse devops
```

### Popular Skills

```bash
# Most downloaded
skillterm registry popular

# Recently updated
skillterm registry recent
```

## Skill Versioning

Skills on ClaudeSkillPro support semantic versioning:

```bash
# Install latest
skillterm install kubectl

# Install specific version
skillterm install kubectl@1.2.0

# Install version range
skillterm install kubectl@^1.0.0  # Any 1.x.x

# Update to latest
skillterm update kubectl

# Update all skills
skillterm update --all
```

## Local Cache

Installed skills are cached locally:

```
~/.skillterm/
├── skills/              # Installed skills
│   ├── kubectl/
│   └── aws-s3/
└── cache/
    └── registry/
        └── index.json   # Registry metadata cache
```

### Cache Management

```bash
# Clear registry cache
skillterm cache clear registry

# Force re-download
skillterm install kubectl --force

# Check for updates
skillterm update --check
```

## Authentication

### ClaudeSkillPro

```bash
# Login (opens browser)
skillterm auth login

# Check status
skillterm auth status

# Logout
skillterm auth logout
```

### GitHub (for private repos)

```bash
# Set GitHub token
export GITHUB_TOKEN="ghp_..."

# Or in config
[registry.github]
token = "${GITHUB_TOKEN}"
```

## Offline Usage

Skills work offline once installed:

```toml
[registry]
# Disable auto-sync for offline mode
auto_sync = false
```

The local skill cache is always available, even without internet.

## Data Flow

```
┌─────────────────────────────────────────────────────────────┐
│  skillterm install kubectl                                   │
└──────────────────────────┬──────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────────┐
│  Registry Router                                             │
│  - Check local cache first                                   │
│  - Try ClaudeSkillPro                                        │
│  - Try GitHub if gh: prefix                                  │
└──────────────────────────┬──────────────────────────────────┘
                           │
         ┌─────────────────┴─────────────────┐
         ▼                                   ▼
┌─────────────────┐               ┌─────────────────┐
│  ClaudeSkillPro │               │     GitHub      │
│                 │               │                 │
│  GET /skills/   │               │  GET /repos/    │
│    kubectl      │               │  .../contents   │
└────────┬────────┘               └────────┬────────┘
         │                                 │
         └────────────────┬────────────────┘
                          │
                          ▼
┌─────────────────────────────────────────────────────────────┐
│  Local Storage                                               │
│  ~/.skillterm/skills/kubectl/SKILL.md                       │
└─────────────────────────────────────────────────────────────┘
```

## Next Steps

- [Publishing Skills](../guides/publishing-skills.md)
- [Custom Skills](../guides/custom-skills.md)
- [Configuration Reference](../reference/config.md)
