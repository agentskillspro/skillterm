# CLI Reference

Complete reference for all Skillterm commands.

## Global Options

```
skillterm [OPTIONS] <COMMAND>

Options:
  -c, --config <PATH>     Path to config file [default: ~/.skillterm/config.toml]
  -v, --verbose           Increase verbosity (-v, -vv, -vvv)
  -q, --quiet             Suppress non-essential output
      --provider <NAME>   Override default LLM provider
      --no-color          Disable colored output
  -h, --help              Print help
  -V, --version           Print version
```

## Commands

### complete

Handle shell tab completion. Called by shell integration hooks.

```bash
skillterm complete [OPTIONS] <LINE> [CURSOR_POS]

Arguments:
  <LINE>         Full command line
  [CURSOR_POS]   Cursor position in line [default: end of line]

Options:
  --shell <TYPE>     Shell type: bash, zsh, fish [default: auto-detect]
  --format <FORMAT>  Output format: plain, json [default: plain]
  --timeout <MS>     Timeout in milliseconds [default: 5000]
```

**Examples:**

```bash
# Generate completions for "git sta"
skillterm complete "git sta" 7

# JSON output
skillterm complete --format json "kubectl get p" 14
```

---

### generate

Generate a skill from man pages, documentation, or web search.

```bash
skillterm generate [OPTIONS] <COMMAND>

Arguments:
  <COMMAND>   Command to generate skill for

Options:
  --from-man              Generate from system man page [default]
  --from-url <URL>        Generate from specific documentation URL
  --from-search           Search web for documentation
  --provider <NAME>       LLM provider to use
  --model <MODEL>         Override default model
  --output <PATH>         Output directory [default: ~/.skillterm/skills/]
  --dry-run               Preview without saving
  --force                 Overwrite existing skill
  --no-cache              Don't use cached documentation
```

**Examples:**

```bash
# Generate from man page
skillterm generate curl

# Generate from URL
skillterm generate stripe --from-url https://stripe.com/docs/stripe-cli

# Generate from web search
skillterm generate terraform --from-search

# Preview without saving
skillterm generate docker --dry-run

# Use specific provider
skillterm generate kubectl --provider openai
```

---

### search

Search for skills locally and in the registry.

```bash
skillterm search [OPTIONS] <QUERY>

Arguments:
  <QUERY>   Search query

Options:
  --local               Search only local skills
  --remote              Search only registry
  --category <CAT>      Filter by category
  --author <NAME>       Filter by author
  --limit <N>           Maximum results [default: 20]
  --format <FORMAT>     Output format: table, json, plain [default: table]
```

**Examples:**

```bash
# Search all sources
skillterm search kubernetes

# Local only
skillterm search --local docker

# Filter by category
skillterm search --category devops deployment

# JSON output
skillterm search --format json aws
```

---

### install

Install a skill from the registry or GitHub.

```bash
skillterm install [OPTIONS] <NAME>

Arguments:
  <NAME>   Skill name, version, or GitHub reference
           Examples: kubectl, kubectl@1.2.0, gh:user/repo

Options:
  --version <VER>    Specific version to install
  --force            Overwrite existing skill
  --no-deps          Don't install dependencies
```

**Examples:**

```bash
# Install from registry
skillterm install kubectl

# Specific version
skillterm install kubectl@1.2.0

# From GitHub
skillterm install gh:username/kubectl-skill

# From GitHub subdirectory
skillterm install gh:org/skills/aws-deploy@v1.0.0
```

---

### publish

Publish a skill to the registry.

```bash
skillterm publish [OPTIONS] [PATH]

Arguments:
  [PATH]   Path to skill directory [default: current directory]

Options:
  --name <NAME>         Override skill name
  --description <DESC>  Override description
  --category <CAT>      Skill category
  --public              Make publicly visible [default]
  --unlisted            Accessible only via direct link
  --dry-run             Validate without publishing
```

**Examples:**

```bash
# Publish current directory
cd ~/.skillterm/skills/my-skill
skillterm publish

# Publish specific path
skillterm publish ./my-skill

# Set category
skillterm publish --category devops ./deploy-skill

# Validate only
skillterm publish --dry-run ./my-skill
```

---

### list

List installed skills.

```bash
skillterm list [OPTIONS]

Options:
  --local               List local skills [default]
  --remote              List installed from registry
  --category <CAT>      Filter by category
  --format <FORMAT>     Output format: table, json, plain [default: table]
  --sort <FIELD>        Sort by: name, updated, size [default: name]
```

**Examples:**

```bash
# List all local skills
skillterm list

# JSON format
skillterm list --format json

# Sort by recently updated
skillterm list --sort updated
```

---

### show

Display details of a specific skill.

```bash
skillterm show [OPTIONS] <NAME>

Arguments:
  <NAME>   Skill name

Options:
  --raw        Show raw SKILL.md content
  --json       Output as JSON
  --path       Show only the skill path
```

**Examples:**

```bash
# Show skill details
skillterm show kubectl

# Show raw content
skillterm show --raw kubectl

# Get path
skillterm show --path kubectl
```

---

### remove

Remove an installed skill.

```bash
skillterm remove [OPTIONS] <NAME>

Arguments:
  <NAME>   Skill name to remove

Options:
  --force   Skip confirmation prompt
```

**Examples:**

```bash
# Remove with confirmation
skillterm remove old-skill

# Skip confirmation
skillterm remove --force old-skill
```

---

### update

Update installed skills.

```bash
skillterm update [OPTIONS] [NAME]

Arguments:
  [NAME]   Skill name (omit for all skills)

Options:
  --all        Update all skills
  --check      Check for updates without installing
  --force      Force update even if current
```

**Examples:**

```bash
# Update specific skill
skillterm update kubectl

# Update all
skillterm update --all

# Check for updates
skillterm update --check
```

---

### init

Initialize shell integration.

```bash
skillterm init [OPTIONS] <SHELL>

Arguments:
  <SHELL>   Shell type: bash, zsh, fish

Options:
  --stdout   Print to stdout instead of modifying rc file
  --path     Also add skillterm to PATH
```

**Examples:**

```bash
# Add to zshrc
skillterm init zsh

# Print to stdout (for manual installation)
skillterm init zsh --stdout
```

---

### config

Manage configuration.

```bash
skillterm config <COMMAND>

Commands:
  get <KEY>           Get a configuration value
  set <KEY> <VALUE>   Set a configuration value
  list                List all configuration
  edit                Open config in $EDITOR
  path                Print config file path
  test-provider <P>   Test provider connectivity
```

**Examples:**

```bash
# Get a value
skillterm config get general.default_provider

# Set a value
skillterm config set general.default_provider openai

# List all
skillterm config list

# Edit in vim/nano
skillterm config edit

# Test provider
skillterm config test-provider anthropic
```

---

### auth

Manage registry authentication.

```bash
skillterm auth <COMMAND>

Commands:
  login     Authenticate with registry (opens browser)
  logout    Remove stored credentials
  status    Show authentication status
  token     Print current auth token
```

**Examples:**

```bash
# Login
skillterm auth login

# Check status
skillterm auth status

# Logout
skillterm auth logout
```

---

### cache

Manage local caches.

```bash
skillterm cache <COMMAND>

Commands:
  clear [TYPE]   Clear cache (all, registry, docs, man)
  size           Show cache size
  path           Print cache directory path
```

**Examples:**

```bash
# Clear all caches
skillterm cache clear

# Clear specific cache
skillterm cache clear registry

# Show cache size
skillterm cache size
```

## Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | General error |
| 2 | Invalid arguments |
| 3 | Skill not found |
| 4 | Network error |
| 5 | Authentication error |
| 6 | Provider error |

## Environment Variables

| Variable | Description |
|----------|-------------|
| `SKILLTERM_CONFIG` | Config file path |
| `SKILLTERM_LOG_LEVEL` | Log level (trace, debug, info, warn, error) |
| `SKILLTERM_PROVIDER` | Override default provider |
| `ANTHROPIC_API_KEY` | Anthropic API key |
| `OPENAI_API_KEY` | OpenAI API key |
| `OPENROUTER_API_KEY` | OpenRouter API key |
| `GITHUB_TOKEN` | GitHub token for private repos |
