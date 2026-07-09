# Configuration Reference

Complete reference for `~/.skillterm/config.toml`.

## Configuration File Location

Skillterm looks for configuration in this order:

1. `$SKILLTERM_CONFIG` environment variable
2. `./.skillterm/config.toml` (project-local)
3. `~/.skillterm/config.toml` (user)
4. `/etc/skillterm/config.toml` (system)

## Full Configuration Example

```toml
# ~/.skillterm/config.toml

#
# General Settings
#
[general]
# Default LLM provider for skill generation
# Options: anthropic, openai, openrouter, ollama
default_provider = "anthropic"

# Fallback providers if default fails
fallback_providers = ["openrouter", "openai"]

# Log level: trace, debug, info, warn, error
log_level = "info"

# Enable telemetry (anonymous usage stats)
telemetry = false

# Cache time-to-live in seconds (default: 1 day)
cache_ttl = 86400

#
# Shell Integration
#
[shell]
# Enable automatic tab completion
auto_complete = true

# Maximum completions to display
max_completions = 20

# Enable skill suggestions in completions
suggest_skills = true

# Completion timeout in milliseconds
timeout_ms = 5000

#
# LLM Providers
#

[providers.anthropic]
# API key (use env var reference for security)
api_key = "${ANTHROPIC_API_KEY}"

# Model to use
# Options: claude-sonnet-4-20250514, claude-opus-4-20250514, claude-haiku-3-5-20241022
model = "claude-sonnet-4-20250514"

# Maximum tokens in response
max_tokens = 4096

# Temperature (0.0-1.0, lower = more deterministic)
temperature = 0.3

# Request timeout in seconds
timeout_secs = 60

[providers.openai]
api_key = "${OPENAI_API_KEY}"

# Model to use
# Options: gpt-4o, gpt-4-turbo, gpt-3.5-turbo
model = "gpt-4o"

max_tokens = 4096
temperature = 0.3
timeout_secs = 60

# Optional: custom base URL (for proxies/enterprise)
# base_url = "https://api.openai.com/v1"

[providers.openrouter]
api_key = "${OPENROUTER_API_KEY}"

# Model in format: provider/model
# Examples: anthropic/claude-sonnet-4, openai/gpt-4o, google/gemini-pro
model = "anthropic/claude-sonnet-4"

max_tokens = 4096
temperature = 0.3
timeout_secs = 60

# Preferred provider order for routing
provider_order = ["anthropic", "openai", "google"]

# Optional: cost limit per request
# max_cost_per_request = 0.10

[providers.ollama]
# Ollama server URL
base_url = "http://localhost:11434"

# Model name (must be pulled first: ollama pull llama3.2)
model = "llama3.2"

# No API key needed for local Ollama
timeout_secs = 120

#
# Registry Settings
#
[registry]
# Registry sources: claudeskillspro, github
sources = ["claudeskillspro", "github"]

# Auto-sync installed skills for updates
auto_sync = true

# Sync interval in seconds
sync_interval = 3600

[registry.skillterm]
# ClaudeSkillPro registry API URL
url = "https://api.claudeskillspro.com"

[registry.github]
# GitHub token for private repos (optional)
token = "${GITHUB_TOKEN}"

# Default branch for GitHub installs
default_branch = "main"

#
# Skill Generation
#
[generation]
# Automatically fetch web docs when man page is insufficient
fetch_web_docs = true

# Maximum web pages to fetch for context
max_web_pages = 5

# Enable SaaS product detection (aws, gcloud, stripe, etc.)
saas_detection = true

# Maximum skill size in lines
max_skill_lines = 500

# Include examples in generated skills
include_examples = true

#
# Storage
#
[storage]
# Local skills directory
skills_path = "~/.skillterm/skills"

# Cache directory
cache_path = "~/.skillterm/cache"

# Maximum cache size in MB
max_cache_size = 500

#
# Network
#
[network]
# HTTP request timeout in seconds
timeout_secs = 30

# Retry settings
max_retries = 3
initial_retry_delay_ms = 1000
max_retry_delay_ms = 30000

# Proxy settings (optional)
# http_proxy = "http://proxy.example.com:8080"
# https_proxy = "https://proxy.example.com:8080"
# no_proxy = "localhost,127.0.0.1"
```

## Section Reference

### [general]

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| `default_provider` | string | `"anthropic"` | Default LLM provider |
| `fallback_providers` | array | `[]` | Providers to try if default fails |
| `log_level` | string | `"info"` | Logging verbosity |
| `telemetry` | bool | `false` | Enable anonymous usage stats |
| `cache_ttl` | int | `86400` | Cache TTL in seconds |

### [shell]

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| `auto_complete` | bool | `true` | Enable tab completion |
| `max_completions` | int | `20` | Max completions to show |
| `suggest_skills` | bool | `true` | Suggest skills in completions |
| `timeout_ms` | int | `5000` | Completion timeout |

### [providers.*]

Common options for all providers:

| Key | Type | Required | Description |
|-----|------|----------|-------------|
| `api_key` | string | Yes* | API key (env var reference supported) |
| `model` | string | Yes | Model identifier |
| `max_tokens` | int | No | Max response tokens |
| `temperature` | float | No | Sampling temperature (0.0-1.0) |
| `timeout_secs` | int | No | Request timeout |

*Not required for Ollama

### [registry]

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| `sources` | array | `["claudeskillspro", "github"]` | Registry sources |
| `auto_sync` | bool | `true` | Auto-check for updates |
| `sync_interval` | int | `3600` | Sync interval in seconds |

### [generation]

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| `fetch_web_docs` | bool | `true` | Fetch web docs when needed |
| `max_web_pages` | int | `5` | Max pages to fetch |
| `saas_detection` | bool | `true` | Detect SaaS CLIs |
| `max_skill_lines` | int | `500` | Max skill file size |
| `include_examples` | bool | `true` | Include examples in skills |

### [storage]

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| `skills_path` | string | `"~/.skillterm/skills"` | Skills directory |
| `cache_path` | string | `"~/.skillterm/cache"` | Cache directory |
| `max_cache_size` | int | `500` | Max cache size (MB) |

### [network]

| Key | Type | Default | Description |
|-----|------|---------|-------------|
| `timeout_secs` | int | `30` | HTTP timeout |
| `max_retries` | int | `3` | Max retry attempts |
| `initial_retry_delay_ms` | int | `1000` | Initial retry delay |
| `max_retry_delay_ms` | int | `30000` | Max retry delay |
| `http_proxy` | string | None | HTTP proxy URL |
| `https_proxy` | string | None | HTTPS proxy URL |
| `no_proxy` | string | None | Proxy bypass list |

## Environment Variable References

Use `${VAR_NAME}` syntax to reference environment variables:

```toml
[providers.anthropic]
api_key = "${ANTHROPIC_API_KEY}"
```

This keeps secrets out of config files.

## Project-Local Configuration

Create `.skillterm/config.toml` in your project root for project-specific settings:

```toml
# .skillterm/config.toml

[general]
# Use a different provider for this project
default_provider = "ollama"

[providers.ollama]
model = "codellama"
```

Project config is merged with user config (project takes precedence).

## Configuration Commands

```bash
# View current config
skillterm config list

# Get specific value
skillterm config get general.default_provider

# Set value
skillterm config set general.default_provider openai

# Edit in $EDITOR
skillterm config edit

# Show config file path
skillterm config path
```
