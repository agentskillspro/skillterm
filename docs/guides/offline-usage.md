# Offline Usage

Skillterm works offline for cached skills and can generate new skills using local LLMs.

## Offline Capabilities

| Feature | Offline Support |
|---------|-----------------|
| Tab completion (cached skills) | Full |
| List/show installed skills | Full |
| Search local skills | Full |
| Generate from man pages + Ollama | Full |
| Generate with cloud LLMs | None |
| Install from registry | None |
| Web documentation fetching | None |

## Configuration for Offline Use

### Disable Network Features

```toml
# ~/.skillterm/config.toml

[registry]
# Disable auto-sync
auto_sync = false

[generation]
# Disable web doc fetching
fetch_web_docs = false

# Disable SaaS detection (requires network)
saas_detection = false
```

### Use Local LLM

Configure Ollama for local generation:

```toml
[general]
default_provider = "ollama"

[providers.ollama]
base_url = "http://localhost:11434"
model = "llama3.2"
```

## Setting Up Ollama

### Install Ollama

```bash
# Linux
curl -fsSL https://ollama.com/install.sh | sh

# macOS
brew install ollama
```

### Pull a Model

```bash
# General purpose (recommended)
ollama pull llama3.2

# Code-focused
ollama pull codellama

# Smaller/faster
ollama pull mistral
```

### Start Ollama Server

```bash
# Start server (runs in background)
ollama serve

# Verify it's running
curl http://localhost:11434/api/tags
```

### Configure Skillterm

```toml
[general]
default_provider = "ollama"

[providers.ollama]
base_url = "http://localhost:11434"
model = "llama3.2"
timeout_secs = 120  # Local models may be slower
```

## Offline Skill Generation

With Ollama configured, generate skills from man pages:

```bash
# Generate using local LLM
skillterm generate curl

# Output:
# Provider: ollama (llama3.2)
# Parsing man page for: curl
# Generating skill locally...
# Skill saved to: ~/.skillterm/skills/curl/SKILL.md
```

### Limitations

- No web documentation fetching
- Quality may vary compared to cloud models
- Slower generation (depends on hardware)
- SaaS products won't have documentation context

## Pre-Caching Skills

Before going offline, cache skills you'll need:

```bash
# Install commonly needed skills
skillterm install kubectl
skillterm install docker
skillterm install git
skillterm install aws-s3
skillterm install terraform

# Generate from man pages while online (uses cloud LLM)
skillterm generate curl
skillterm generate wget
skillterm generate jq

# List cached skills
skillterm list
```

## Offline Workflow

### Check What's Available

```bash
# List local skills
skillterm list --local

# Search local skills
skillterm search --local docker
```

### Use Tab Completion

Tab completion works fully offline for cached skills:

```bash
kubectl get <TAB>    # Works with cached kubectl skill
docker run <TAB>     # Works with cached docker skill
```

### Generate New Skills

```bash
# Generate from man pages with local LLM
skillterm generate awk

# This will:
# 1. Parse local man page
# 2. Use Ollama for generation
# 3. Save skill locally
```

## Synchronization Strategy

### Before Going Offline

```bash
# Update all installed skills
skillterm update --all

# Install anticipated needs
skillterm install <skills-you-need>

# Verify
skillterm list
```

### When Back Online

```bash
# Sync with registry
skillterm update --check

# Update outdated skills
skillterm update --all

# Generate skills that need web docs
skillterm generate stripe --from-url https://stripe.com/docs/stripe-cli
```

## Portable Setup

Create a portable skillterm configuration:

```bash
# Export your skills
tar -czf skills-backup.tar.gz ~/.skillterm/skills/

# On another machine (offline)
tar -xzf skills-backup.tar.gz -C ~/
```

### Docker-Based Offline Setup

```dockerfile
FROM rust:latest

# Install skillterm
RUN cargo install skillterm

# Install Ollama
RUN curl -fsSL https://ollama.com/install.sh | sh

# Pull model
RUN ollama pull llama3.2

# Copy pre-cached skills
COPY skills/ /root/.skillterm/skills/

# Copy config
COPY config.toml /root/.skillterm/config.toml
```

## Troubleshooting

### "Provider not available"

```bash
# Check Ollama is running
curl http://localhost:11434/api/tags

# If not running, start it
ollama serve
```

### "Model not found"

```bash
# List available models
ollama list

# Pull required model
ollama pull llama3.2
```

### Slow Generation

Local models can be slow. Options:

1. Use a smaller model:
   ```toml
   [providers.ollama]
   model = "mistral"  # Faster than llama3.2
   ```

2. Increase timeout:
   ```toml
   [providers.ollama]
   timeout_secs = 300
   ```

3. Upgrade hardware (GPU helps significantly)

### "Skill not found"

The skill wasn't cached before going offline:

```bash
# Check if it exists locally
skillterm show <name>

# If not, generate from man page
skillterm generate <name> --from-man
```

## Hardware Recommendations

For good offline experience with local LLMs:

| Component | Minimum | Recommended |
|-----------|---------|-------------|
| RAM | 8 GB | 16+ GB |
| GPU | None | NVIDIA with 8GB+ VRAM |
| Storage | 10 GB | 50+ GB (for models) |

Smaller models (Mistral 7B, Phi-2) work on modest hardware.
Larger models (Llama 70B, Mixtral) need significant resources.
