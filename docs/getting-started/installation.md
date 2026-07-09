# Installation

This guide covers all methods for installing Skillterm.

## Requirements

- **Rust 1.75+** (for building from source)
- **Shell**: zsh, bash, or fish
- **LLM API key**: Anthropic, OpenAI, or OpenRouter (for skill generation)

## Installation Methods

### From crates.io (Recommended)

```bash
cargo install skillterm
```

### From Source

```bash
git clone https://github.com/claudeskillspro/skillterm
cd skillterm
cargo install --path crates/skillterm
```

### Pre-built Binaries

Download from [GitHub Releases](https://github.com/claudeskillspro/skillterm/releases):

```bash
# Linux (x86_64)
curl -L https://github.com/claudeskillspro/skillterm/releases/latest/download/skillterm-linux-x86_64.tar.gz | tar xz
sudo mv skillterm /usr/local/bin/

# macOS (Apple Silicon)
curl -L https://github.com/claudeskillspro/skillterm/releases/latest/download/skillterm-darwin-aarch64.tar.gz | tar xz
sudo mv skillterm /usr/local/bin/

# macOS (Intel)
curl -L https://github.com/claudeskillspro/skillterm/releases/latest/download/skillterm-darwin-x86_64.tar.gz | tar xz
sudo mv skillterm /usr/local/bin/
```

### Homebrew (macOS/Linux)

```bash
brew install skillterm/tap/skillterm
```

### Nix

```bash
nix-env -iA nixpkgs.skillterm
```

## Verify Installation

```bash
skillterm --version
# skillterm 0.1.0
```

## Post-Installation

1. **[Set up shell integration](shell-setup.md)** - Required for tab completion
2. **[Configure an LLM provider](../reference/config.md)** - Required for skill generation
3. **[Generate your first skill](first-skill.md)** - Try it out

## Troubleshooting

### Command not found

Ensure the installation directory is in your `PATH`:

```bash
# Check where skillterm is installed
which skillterm

# Add cargo bin to PATH if needed
export PATH="$HOME/.cargo/bin:$PATH"
```

### Build errors

Ensure you have the required build tools:

```bash
# Ubuntu/Debian
sudo apt install build-essential pkg-config libssl-dev

# macOS
xcode-select --install

# Fedora
sudo dnf install gcc openssl-devel
```

## Next Steps

- [Shell Setup](shell-setup.md) - Configure your shell
