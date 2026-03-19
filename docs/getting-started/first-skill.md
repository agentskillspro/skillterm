# Your First Skill

This tutorial walks you through generating your first skill with Skillterm.

## Prerequisites

1. [Skillterm installed](installation.md)
2. [Shell integration configured](shell-setup.md)
3. An LLM API key configured

## Configure an LLM Provider

Set your API key as an environment variable:

```bash
# Anthropic (recommended)
export ANTHROPIC_API_KEY="sk-ant-api03-..."

# Or OpenAI
export OPENAI_API_KEY="sk-..."

# Or OpenRouter (access to many models)
export OPENROUTER_API_KEY="sk-or-v1-..."
```

Add this to your shell config (`~/.zshrc`, `~/.bashrc`, etc.) for persistence.

## Generate a Skill from Man Page

Let's generate a skill for `curl`:

```bash
skillterm generate curl
```

Output:
```
Parsing man page for: curl
Extracting options and examples...
Generating skill with claude-sonnet-4...
Skill saved to: ~/.skillterm/skills/curl/SKILL.md

Skill 'curl' generated successfully!
```

## View the Generated Skill

```bash
skillterm show curl
```

This displays the generated SKILL.md:

```yaml
---
name: curl
description: Transfer data with URLs. HTTP, HTTPS, FTP client for API requests, file downloads, and web interactions.
---

## Overview

curl is a command-line tool for transferring data using various protocols.

## Common Operations

### GET Request
curl https://api.example.com/data

### POST JSON
curl -X POST https://api.example.com/data \
  -H "Content-Type: application/json" \
  -d '{"key": "value"}'

### Download File
curl -O https://example.com/file.zip

### With Authentication
curl -u username:password https://api.example.com/protected

## Options Reference

| Option | Description |
|--------|-------------|
| -X, --request | HTTP method (GET, POST, PUT, DELETE) |
| -H, --header | Add HTTP header |
| -d, --data | POST data |
| -o, --output | Write output to file |
| -O | Save with remote filename |
| -u, --user | Authentication credentials |
| -v, --verbose | Verbose output |
```

## Generate from Web Documentation

For SaaS tools without man pages, generate from web docs:

```bash
# Auto-detect and fetch docs
skillterm generate stripe

# Or specify a URL
skillterm generate stripe --from-url https://stripe.com/docs/stripe-cli
```

Skillterm detects that `stripe` is a SaaS CLI and fetches documentation automatically.

## Generate from Search

When you don't have a specific URL:

```bash
skillterm generate terraform --from-search
```

This searches the web for documentation and generates a skill.

## Test Your Skill

Now use tab completion:

```bash
curl -X P<TAB>
# Completes to: POST, PUT, PATCH
```

## List Your Skills

```bash
skillterm list
```

Output:
```
NAME        SOURCE      UPDATED
curl        man_page    2 minutes ago
stripe      web_docs    just now
```

## Install from Registry

Browse and install community skills:

```bash
# Search the registry
skillterm search kubectl

# Install a skill
skillterm install kubectl

# Install from GitHub
skillterm install gh:username/kubectl-skill
```

## Dry Run

Preview a skill without saving:

```bash
skillterm generate docker --dry-run
```

## Next Steps

- [Generating Skills](../guides/generating-skills.md) - Advanced generation options
- [Custom Skills](../guides/custom-skills.md) - Write skills manually
- [Publishing Skills](../guides/publishing-skills.md) - Share your skills
