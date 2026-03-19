# Generating Skills

This guide covers all methods for generating skills with Skillterm.

## Generation Sources

Skillterm can generate skills from multiple sources:

| Source | Command | Best For |
|--------|---------|----------|
| Man pages | `--from-man` (default) | System CLI tools |
| URL | `--from-url <URL>` | SaaS docs, specific pages |
| Web search | `--from-search` | Unknown tools |

## From Man Pages

The default method. Parses the system man page for a command.

```bash
# Generate from man page (default)
skillterm generate curl

# Explicitly specify man page source
skillterm generate curl --from-man
```

### What Gets Extracted

- **Synopsis** - Command syntax
- **Description** - Tool overview
- **Options** - Flags and arguments
- **Examples** - Usage examples (if present)
- **See Also** - Related commands

### Requirements

- The command must have a man page installed
- Run `man <command>` to verify

### Supplementing with Web Docs

By default, Skillterm also fetches web documentation to enhance the skill:

```bash
# Generate with web docs (default behavior)
skillterm generate kubectl

# Disable web doc fetching
skillterm generate kubectl --no-web-docs
```

## From URL

Generate from a specific documentation URL.

```bash
# Generate from specific URL
skillterm generate stripe --from-url https://stripe.com/docs/stripe-cli

# Generate from multiple URLs
skillterm generate aws-s3 \
  --from-url https://docs.aws.amazon.com/cli/latest/reference/s3/ \
  --from-url https://docs.aws.amazon.com/cli/latest/userguide/cli-services-s3.html
```

### Supported URL Types

- HTML documentation pages
- Markdown files (raw GitHub, etc.)
- API documentation

### Tips

- Use official documentation URLs
- Prefer reference pages over tutorials
- Include multiple URLs for comprehensive coverage

## From Web Search

Let Skillterm search for documentation automatically.

```bash
# Search web for documentation
skillterm generate terraform --from-search

# Specify search query
skillterm generate terraform --from-search --query "terraform cli commands reference"
```

### How It Works

1. Searches for `<command> documentation`
2. Filters for authoritative sources
3. Fetches top 3-5 results
4. Extracts relevant content
5. Generates skill from combined context

### Limitations

- Requires internet connection
- May not find obscure tools
- Quality depends on search results

## SaaS Product Detection

Skillterm automatically detects SaaS CLIs and fetches their documentation.

### Supported SaaS Products

| CLI | Product |
|-----|---------|
| `aws` | Amazon Web Services |
| `gcloud` | Google Cloud |
| `az` | Microsoft Azure |
| `stripe` | Stripe |
| `gh` | GitHub CLI |
| `heroku` | Heroku |
| `vercel` | Vercel |
| `netlify` | Netlify |
| `fly` | Fly.io |

### Automatic Handling

```bash
# Automatically detected as SaaS
skillterm generate aws-s3

# Output:
# Detected SaaS product: Amazon Web Services
# Fetching documentation from: https://docs.aws.amazon.com/cli/...
# Generating skill with claude-sonnet-4...
# Skill saved to: ~/.skillterm/skills/aws-s3/SKILL.md
```

## Provider Selection

Choose which LLM provider generates the skill.

```bash
# Use specific provider
skillterm generate kubectl --provider openai

# Use specific model
skillterm generate kubectl --provider anthropic --model claude-opus-4-20250514
```

### Provider Comparison

| Provider | Quality | Speed | Cost |
|----------|---------|-------|------|
| Anthropic Claude | Excellent | Medium | Medium |
| OpenAI GPT-4o | Excellent | Fast | Higher |
| OpenRouter | Varies | Varies | Varies |
| Ollama (local) | Good | Slow | Free |

## Output Options

### Dry Run

Preview the generated skill without saving:

```bash
skillterm generate curl --dry-run
```

### Custom Output Path

Save to a specific location:

```bash
# Save to custom directory
skillterm generate curl --output ./my-skills/

# Save to project-local skills
skillterm generate curl --output ./.skillterm/skills/
```

### Overwrite Existing

Force overwrite if skill exists:

```bash
skillterm generate curl --force
```

## Advanced Options

### Skip Cache

Don't use cached documentation:

```bash
skillterm generate kubectl --no-cache
```

### Verbose Output

See what's happening:

```bash
skillterm generate kubectl -v     # Info level
skillterm generate kubectl -vv    # Debug level
skillterm generate kubectl -vvv   # Trace level
```

### Timeout

Set generation timeout:

```bash
skillterm generate kubectl --timeout 120  # 120 seconds
```

## Examples

### Generate Core CLI Skills

```bash
# Standard Unix tools
skillterm generate curl
skillterm generate wget
skillterm generate jq
skillterm generate grep
skillterm generate awk

# Development tools
skillterm generate git
skillterm generate docker
skillterm generate npm
skillterm generate cargo
```

### Generate Cloud CLI Skills

```bash
# AWS
skillterm generate aws-s3
skillterm generate aws-ec2
skillterm generate aws-lambda

# GCP
skillterm generate gcloud-compute
skillterm generate gcloud-run

# Azure
skillterm generate az-vm
skillterm generate az-webapp
```

### Generate from Documentation

```bash
# Kubernetes
skillterm generate kubectl \
  --from-url https://kubernetes.io/docs/reference/kubectl/

# Terraform
skillterm generate terraform \
  --from-url https://developer.hashicorp.com/terraform/cli
```

## Troubleshooting

### "Man page not found"

```bash
# Check if man page exists
man curl

# If not, install documentation
# Ubuntu/Debian
sudo apt install curl

# macOS
brew install curl
```

### "Failed to fetch documentation"

- Check internet connection
- Verify the URL is accessible
- Try a different URL source

### "Provider error"

- Verify API key is set
- Check provider status
- Try a different provider

### "Skill generation timeout"

```bash
# Increase timeout
skillterm generate complex-tool --timeout 180

# Or use a faster provider
skillterm generate complex-tool --provider ollama
```

## Next Steps

- [Custom Skills](custom-skills.md) - Write skills manually
- [Publishing Skills](publishing-skills.md) - Share your skills
