# Crate Structure

Skillterm is organized as a Cargo workspace with multiple crates, each with a focused responsibility.

## Workspace Layout

```
skillterm/
├── Cargo.toml                    # Workspace manifest
├── Cargo.lock
├── README.md
├── LICENSE
│
├── crates/
│   ├── skillterm-core/           # Core types and utilities
│   ├── skillterm-llm/            # LLM provider abstraction
│   ├── skillterm-manpage/        # Man page parsing
│   ├── skillterm-web/            # Web scraping and fetching
│   ├── skillterm-registry/       # Registry client
│   ├── skillterm-shell/          # Shell integration
│   └── skillterm-cli/            # CLI binary
│
├── shell/                        # Shell plugin scripts
│   ├── skillterm.zsh
│   ├── skillterm.bash
│   └── skillterm.fish
│
└── tests/
    ├── integration/
    └── fixtures/
```

## Crate Dependency Graph

```
                    ┌─────────────────┐
                    │  skillterm-cli  │
                    │    (binary)     │
                    └────────┬────────┘
                             │
        ┌────────────────────┼────────────────────┐
        │                    │                    │
        ▼                    ▼                    ▼
┌───────────────┐   ┌───────────────┐   ┌───────────────┐
│skillterm-shell│   │skillterm-llm  │   │  skillterm-   │
│               │   │               │   │   registry    │
└───────┬───────┘   └───────┬───────┘   └───────┬───────┘
        │                   │                   │
        │           ┌───────┴───────┐           │
        │           │               │           │
        │           ▼               ▼           │
        │   ┌───────────────┐ ┌───────────────┐ │
        │   │  skillterm-   │ │  skillterm-   │ │
        │   │   manpage     │ │     web       │ │
        │   └───────┬───────┘ └───────┬───────┘ │
        │           │                 │         │
        └───────────┼─────────────────┼─────────┘
                    │                 │
                    ▼                 ▼
              ┌───────────────────────────┐
              │      skillterm-core       │
              │                           │
              │  • Types (Skill, Config)  │
              │  • SKILL.md parsing       │
              │  • Storage traits         │
              │  • Error types            │
              └───────────────────────────┘
```

## Crate Details

### skillterm-core

Foundation crate with shared types and utilities.

```
skillterm-core/
├── Cargo.toml
└── src/
    ├── lib.rs
    ├── skill/
    │   ├── mod.rs
    │   ├── format.rs         # SKILL.md parsing
    │   ├── frontmatter.rs    # YAML frontmatter
    │   └── loader.rs         # SkillStorage trait
    ├── config/
    │   ├── mod.rs
    │   └── settings.rs       # Configuration types
    ├── error.rs              # Error types
    └── types.rs              # Common types
```

**Key exports:**
```rust
// Types
pub struct Skill { ... }
pub struct SkillMetadata { ... }
pub struct Config { ... }

// Traits
pub trait SkillStorage: Send + Sync { ... }

// Errors
pub enum Error { ... }
pub type Result<T> = std::result::Result<T, Error>;
```

**Dependencies:**
- `serde` - Serialization
- `serde_yaml` - YAML parsing
- `thiserror` - Error definitions
- `directories` - XDG paths

---

### skillterm-llm

LLM provider abstraction layer.

```
skillterm-llm/
├── Cargo.toml
└── src/
    ├── lib.rs
    ├── provider.rs           # LlmProvider trait
    ├── message.rs            # Message types
    ├── providers/
    │   ├── mod.rs
    │   ├── anthropic.rs      # Anthropic Claude
    │   ├── openai.rs         # OpenAI GPT
    │   ├── openrouter.rs     # OpenRouter
    │   └── ollama.rs         # Local Ollama
    └── router.rs             # Provider routing
```

**Key exports:**
```rust
// Trait
#[async_trait]
pub trait LlmProvider: Send + Sync {
    fn name(&self) -> &'static str;
    async fn complete(&self, req: CompletionRequest) -> Result<CompletionResponse>;
    async fn generate_skill(&self, ctx: &DocContext) -> Result<Skill>;
}

// Providers
pub struct AnthropicProvider { ... }
pub struct OpenAIProvider { ... }
pub struct OpenRouterProvider { ... }
pub struct OllamaProvider { ... }

// Router
pub struct ProviderRouter { ... }
```

**Dependencies:**
- `reqwest` - HTTP client
- `async-trait` - Async traits
- `tokio` - Async runtime
- `zeroize` - Secure memory

---

### skillterm-manpage

System man page parsing.

```
skillterm-manpage/
├── Cargo.toml
└── src/
    ├── lib.rs
    ├── parser.rs             # Man page parser
    ├── extractor.rs          # Structure extraction
    └── converter.rs          # To skill format
```

**Key exports:**
```rust
pub struct ManPage {
    pub name: String,
    pub section: u8,
    pub synopsis: Option<String>,
    pub description: String,
    pub options: Vec<ManOption>,
    pub examples: Vec<ManExample>,
}

pub struct ManPageParser { ... }

impl ManPageParser {
    pub fn parse(&self, command: &str) -> Result<ManPage>;
}
```

**Dependencies:**
- `regex` - Pattern matching
- `skillterm-core`

---

### skillterm-web

Web scraping and documentation fetching.

```
skillterm-web/
├── Cargo.toml
└── src/
    ├── lib.rs
    ├── fetcher.rs            # HTTP client wrapper
    ├── scraper.rs            # HTML parsing
    ├── search.rs             # Web search integration
    └── saas/
        ├── mod.rs
        ├── detector.rs       # SaaS product detection
        ├── aws.rs            # AWS-specific
        ├── stripe.rs         # Stripe-specific
        └── registry.rs       # Known SaaS patterns
```

**Key exports:**
```rust
// Trait
#[async_trait]
pub trait DocFetcher: Send + Sync {
    async fn fetch(&self, query: &str) -> Result<DocContent>;
    fn can_handle(&self, query: &str) -> bool;
}

// SaaS detection
pub struct SaaSDetector { ... }
pub struct SaaSInfo { ... }

impl SaaSDetector {
    pub fn detect(&self, command: &str) -> Option<&SaaSInfo>;
}
```

**Dependencies:**
- `reqwest` - HTTP client
- `scraper` - HTML parsing
- `html5ever` - HTML tokenizer
- `skillterm-core`

---

### skillterm-registry

Cloud registry client for skill sharing.

```
skillterm-registry/
├── Cargo.toml
└── src/
    ├── lib.rs
    ├── client.rs             # Registry API client
    ├── auth.rs               # Authentication
    ├── upload.rs             # Skill publishing
    ├── download.rs           # Skill fetching
    └── github.rs             # GitHub-based registry
```

**Key exports:**
```rust
// Trait
#[async_trait]
pub trait RegistryClient: Send + Sync {
    async fn search(&self, query: &str, ...) -> Result<SearchResults>;
    async fn download(&self, name: &str, version: Option<&str>) -> Result<Skill>;
    async fn publish(&self, skill: &Skill, token: &AuthToken) -> Result<PublishResult>;
}

// Implementations
pub struct SkilltermRegistry { ... }  // First-party
pub struct GitHubRegistry { ... }     // GitHub-based
```

**Dependencies:**
- `reqwest` - HTTP client
- `tar`, `flate2` - Archive handling
- `skillterm-core`

---

### skillterm-shell

Shell integration and completion handling.

```
skillterm-shell/
├── Cargo.toml
└── src/
    ├── lib.rs
    ├── completion.rs         # Completion handler
    ├── zsh.rs                # Zsh-specific
    ├── bash.rs               # Bash-specific
    ├── fish.rs               # Fish-specific
    └── scripts/
        ├── mod.rs
        ├── zsh.rs            # Embedded zsh script
        ├── bash.rs           # Embedded bash script
        └── fish.rs           # Embedded fish script
```

**Key exports:**
```rust
pub struct CompletionContext {
    pub line: String,
    pub cursor_pos: usize,
    pub words: Vec<String>,
    pub shell: ShellType,
}

pub struct Completion {
    pub value: String,
    pub description: Option<String>,
}

pub trait CompletionHandler {
    fn complete(&self, ctx: &CompletionContext) -> Result<Vec<Completion>>;
    fn completion_script(&self, shell: ShellType) -> &'static str;
}
```

**Dependencies:**
- `skillterm-core`

---

### skillterm-cli

Main binary crate with CLI interface.

```
skillterm-cli/
├── Cargo.toml
└── src/
    ├── main.rs
    ├── app.rs                # CLI application
    └── commands/
        ├── mod.rs
        ├── complete.rs       # Tab completion
        ├── generate.rs       # Skill generation
        ├── search.rs         # Search skills
        ├── install.rs        # Install from registry
        ├── publish.rs        # Publish to registry
        ├── list.rs           # List skills
        ├── show.rs           # Show skill details
        ├── remove.rs         # Remove skill
        ├── update.rs         # Update skills
        ├── init.rs           # Shell integration
        ├── config.rs         # Configuration
        ├── auth.rs           # Authentication
        └── cache.rs          # Cache management
```

**Dependencies:**
- All other skillterm crates
- `clap` - CLI parsing
- `tokio` - Async runtime
- `tracing` - Logging

## Workspace Cargo.toml

```toml
[workspace]
resolver = "2"
members = [
    "crates/skillterm-core",
    "crates/skillterm-llm",
    "crates/skillterm-manpage",
    "crates/skillterm-web",
    "crates/skillterm-registry",
    "crates/skillterm-shell",
    "crates/skillterm-cli",
]

[workspace.package]
version = "0.1.0"
edition = "2024"
authors = ["Skillterm Contributors"]
license = "MIT OR Apache-2.0"
repository = "https://github.com/skillterm/skillterm"

[workspace.dependencies]
# Async
tokio = { version = "1.40", features = ["full"] }
async-trait = "0.1"

# Serialization
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
serde_yaml = "0.9"
toml = "0.8"

# HTTP
reqwest = { version = "0.12", features = ["json", "rustls-tls"] }

# HTML
scraper = "0.20"

# CLI
clap = { version = "4.5", features = ["derive", "env"] }

# Errors
thiserror = "2.0"
anyhow = "1.0"

# Logging
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }

# Filesystem
directories = "5.0"

# Security
zeroize = { version = "1.8", features = ["derive"] }

# Internal
skillterm-core = { path = "crates/skillterm-core" }
skillterm-llm = { path = "crates/skillterm-llm" }
skillterm-manpage = { path = "crates/skillterm-manpage" }
skillterm-web = { path = "crates/skillterm-web" }
skillterm-registry = { path = "crates/skillterm-registry" }
skillterm-shell = { path = "crates/skillterm-shell" }
```

## Build & Test

```bash
# Build all crates
cargo build --workspace

# Build release binary
cargo build --release -p skillterm-cli

# Run all tests
cargo test --workspace

# Run specific crate tests
cargo test -p skillterm-core

# Check formatting
cargo fmt --check --all

# Run clippy
cargo clippy --workspace -- -D warnings
```
