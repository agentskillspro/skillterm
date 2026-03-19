# Development Guide

Set up your development environment for contributing to Skillterm.

## Prerequisites

- **Rust 1.75+** - Install via [rustup](https://rustup.rs)
- **Git** - Version control
- **An LLM API key** - For testing generation (Anthropic recommended)

### Optional

- **Ollama** - For testing local LLM integration
- **Docker** - For containerized testing

## Getting Started

### Clone the Repository

```bash
git clone https://github.com/skillterm/skillterm.git
cd skillterm
```

### Build

```bash
# Build all crates
cargo build --workspace

# Build release binary
cargo build --release -p skillterm-cli
```

### Run

```bash
# Run CLI (debug build)
cargo run -p skillterm-cli -- --help

# Run CLI (release build)
./target/release/skillterm --help
```

### Test

```bash
# Run all tests
cargo test --workspace

# Run specific crate tests
cargo test -p skillterm-core

# Run with output
cargo test --workspace -- --nocapture
```

## Project Structure

```
skillterm/
├── Cargo.toml                # Workspace manifest
├── crates/
│   ├── skillterm-core/       # Core types, parsing
│   ├── skillterm-llm/        # LLM providers
│   ├── skillterm-manpage/    # Man page parsing
│   ├── skillterm-web/        # Web scraping
│   ├── skillterm-registry/   # Registry client
│   ├── skillterm-shell/      # Shell integration
│   └── skillterm-cli/        # CLI binary
├── shell/                    # Shell scripts
├── tests/                    # Integration tests
└── docs/                     # Documentation
```

See [Crate Structure](../architecture/crate-structure.md) for details.

## Development Workflow

### Create a Branch

```bash
# Create feature branch
git checkout -b feature/my-feature

# Create bugfix branch
git checkout -b fix/issue-123
```

### Make Changes

1. Write code
2. Add tests
3. Update documentation if needed

### Format and Lint

```bash
# Format code
cargo fmt --all

# Run clippy
cargo clippy --workspace -- -D warnings
```

### Commit

Follow conventional commits:

```bash
git commit -m "feat(core): add skill validation"
git commit -m "fix(llm): handle rate limiting correctly"
git commit -m "docs: update installation guide"
```

### Submit PR

```bash
git push origin feature/my-feature
# Open PR on GitHub
```

## Code Style

### Rust Style

- Follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)
- Use `rustfmt` defaults
- Enable all clippy warnings

### Documentation

- Document public APIs with `///` comments
- Include examples in documentation
- Keep README and docs in sync

### Error Handling

- Use `thiserror` for error types
- Provide context in error messages
- Use `Result<T>` from `skillterm-core`

```rust
use skillterm_core::error::{Error, Result};

pub fn parse_skill(path: &Path) -> Result<Skill> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| Error::Io(e))?;

    // ...
}
```

### Async Code

- Use `tokio` for async runtime
- Prefer `async_trait` for async traits
- Avoid blocking in async contexts

```rust
use async_trait::async_trait;

#[async_trait]
pub trait MyTrait: Send + Sync {
    async fn do_something(&self) -> Result<()>;
}
```

## Testing

### Unit Tests

Place tests in the same file:

```rust
// src/parser.rs

pub fn parse(input: &str) -> Result<Output> {
    // ...
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_valid_input() {
        let result = parse("valid").unwrap();
        assert_eq!(result.field, "expected");
    }

    #[test]
    fn test_parse_invalid_input() {
        let result = parse("invalid");
        assert!(result.is_err());
    }
}
```

### Integration Tests

Place in `tests/`:

```rust
// tests/integration/skill_generation.rs

use skillterm_core::Skill;
use skillterm_llm::providers::MockProvider;

#[tokio::test]
async fn test_skill_generation() {
    let provider = MockProvider::new();
    let skill = provider.generate_skill(&context).await.unwrap();

    assert_eq!(skill.name, "test");
}
```

### Test Fixtures

Place in `tests/fixtures/`:

```
tests/fixtures/
├── skills/
│   ├── valid/
│   │   └── SKILL.md
│   └── invalid/
│       └── SKILL.md
└── man_pages/
    └── curl.txt
```

### Running Specific Tests

```bash
# Run tests matching pattern
cargo test skill_parsing

# Run tests in specific crate
cargo test -p skillterm-core

# Run integration tests only
cargo test --test integration
```

## Environment Setup

### Environment Variables

Create `.env` for development:

```bash
# .env (not committed)
ANTHROPIC_API_KEY=sk-ant-...
OPENAI_API_KEY=sk-...
SKILLTERM_LOG_LEVEL=debug
```

Load with:

```bash
source .env
```

### VS Code

Recommended extensions:

- `rust-analyzer` - Rust language support
- `Even Better TOML` - TOML syntax
- `crates` - Dependency management

Settings (`.vscode/settings.json`):

```json
{
  "rust-analyzer.cargo.features": "all",
  "rust-analyzer.checkOnSave.command": "clippy"
}
```

### Debugging

Use `RUST_LOG` for logging:

```bash
RUST_LOG=debug cargo run -p skillterm-cli -- generate curl
RUST_LOG=skillterm_llm=trace cargo run -p skillterm-cli -- generate curl
```

## Adding a New Provider

1. Create provider file:
   ```rust
   // crates/skillterm-llm/src/providers/new_provider.rs
   ```

2. Implement `LlmProvider` trait

3. Add to provider module:
   ```rust
   // crates/skillterm-llm/src/providers/mod.rs
   pub mod new_provider;
   ```

4. Add configuration support

5. Add tests

6. Update documentation

## Adding a New Command

1. Create command file:
   ```rust
   // crates/skillterm-cli/src/commands/new_command.rs
   ```

2. Add to commands module:
   ```rust
   // crates/skillterm-cli/src/commands/mod.rs
   pub mod new_command;
   ```

3. Register in CLI app

4. Add tests

5. Update CLI documentation

## Common Tasks

### Update Dependencies

```bash
# Check for outdated dependencies
cargo outdated

# Update dependencies
cargo update
```

### Generate Documentation

```bash
# Generate API docs
cargo doc --workspace --no-deps --open
```

### Profile Performance

```bash
# Build with debug info
cargo build --release

# Profile with flamegraph (requires cargo-flamegraph)
cargo flamegraph -p skillterm-cli -- generate curl
```

## Getting Help

- **Issues** - [GitHub Issues](https://github.com/skillterm/skillterm/issues)
- **Discussions** - [GitHub Discussions](https://github.com/skillterm/skillterm/discussions)

## Next Steps

- [Testing Guide](testing.md) - Detailed testing information
- [Architecture Overview](../architecture/overview.md) - System design
