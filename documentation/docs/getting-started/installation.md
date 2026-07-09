# Installation

## Prerequisites

Skillterm relies on an agent runtime to do the actual research and skill writing. Install at least one:

```bash
# Claude Code (recommended)
npm install -g @anthropic-ai/claude-code

# Or Codex
npm install -g @openai/codex
```

## Install Skillterm

### From crates.io

```bash
cargo install skillterm
```

### From source

```bash
git clone https://github.com/claudeskillspro/skillterm
cd skillterm
cargo install --path crates/skillterm
```

The workspace builds two crates:

- `skillterm` - the CLI binary
- `skillterm-agent` - the agent runtime trait and the `ClaudeCodeRuntime` implementation

Rust 1.75+ is required; the workspace pins `edition = "2024"`.

## Configure your agent

Set the API key for whichever runtime you installed:

```bash
# Claude Code
export ANTHROPIC_API_KEY="sk-ant-..."

# Codex
export OPENAI_API_KEY="sk-..."
```

Skillterm itself doesn't read these - the underlying agent does.

## Verify

```bash
skillterm --version
skillterm --help
```

Then continue to [Shell Setup](shell-setup.md).
