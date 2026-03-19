# Skillterm Documentation

Welcome to the Skillterm documentation. This guide covers everything from installation to advanced usage and architecture.

## Project Status

See [ROADMAP.md](../ROADMAP.md) for the implementation plan and current status.

## Quick Links

| Section | Description |
|---------|-------------|
| [Getting Started](getting-started/installation.md) | Installation, shell setup, first skill |
| [Concepts](concepts/skills.md) | Core concepts: skills, agents, registry |
| [Guides](guides/generating-skills.md) | How-to guides for common tasks |
| [Reference](reference/cli.md) | CLI commands, configuration, skill format |
| [Architecture](architecture/overview.md) | Agent-based system design |
| [Contributing](contributing/development.md) | Development setup and guidelines |

## Getting Started

1. **[Installation](getting-started/installation.md)** - Install via cargo or binary releases
2. **[Shell Setup](getting-started/shell-setup.md)** - Configure zsh, bash, or fish integration
3. **[First Skill](getting-started/first-skill.md)** - Generate your first skill

## Core Concepts

- **[Skills](concepts/skills.md)** - Understanding the SKILL.md format
- **[Providers](concepts/providers.md)** - LLM provider architecture
- **[Registry](concepts/registry.md)** - Local cache and cloud registry

## Guides

- **[Generating Skills](guides/generating-skills.md)** - From man pages, URLs, and web search
- **[Publishing Skills](guides/publishing-skills.md)** - Share skills to the registry
- **[Custom Skills](guides/custom-skills.md)** - Write skills manually
- **[Offline Usage](guides/offline-usage.md)** - Using skillterm without internet

## Reference

- **[CLI Reference](reference/cli.md)** - Complete command documentation
- **[Configuration](reference/config.md)** - config.toml options
- **[Skill Format](reference/skill-format.md)** - SKILL.md specification
- **[Registry API](reference/api.md)** - API documentation

## Architecture

- **[Overview](architecture/overview.md)** - System architecture
- **[Data Flow](architecture/data-flow.md)** - Query processing pipeline
- **[Crate Structure](architecture/crate-structure.md)** - Cargo workspace layout

## Contributing

- **[Development](contributing/development.md)** - Setting up for development
- **[Testing](contributing/testing.md)** - Running and writing tests
- **[Releasing](contributing/releasing.md)** - Release process
