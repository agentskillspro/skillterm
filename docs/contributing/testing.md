# Testing Guide

Comprehensive guide to testing Skillterm.

## Test Organization

```
skillterm/
├── crates/
│   └── skillterm-*/
│       └── src/
│           └── *.rs         # Unit tests (inline)
└── tests/
    ├── integration/         # Integration tests
    │   ├── cli_tests.rs
    │   ├── skill_tests.rs
    │   └── provider_tests.rs
    └── fixtures/            # Test fixtures
        ├── skills/
        ├── man_pages/
        └── web_docs/
```

## Running Tests

### All Tests

```bash
cargo test --workspace
```

### Specific Crate

```bash
cargo test -p skillterm-core
cargo test -p skillterm-llm
```

### Specific Test

```bash
# By name
cargo test test_skill_parsing

# By module
cargo test skill::format::tests

# With output
cargo test test_name -- --nocapture
```

### Test Categories

```bash
# Unit tests only (fast)
cargo test --lib --workspace

# Integration tests only
cargo test --test '*'

# Doc tests
cargo test --doc --workspace
```

## Unit Tests

Place unit tests in the same file as the code:

```rust
// src/skill/format.rs

pub fn parse_frontmatter(content: &str) -> Result<Frontmatter> {
    // implementation
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_valid_frontmatter() {
        let content = r#"---
name: test
description: Test skill
---
Content here"#;

        let fm = parse_frontmatter(content).unwrap();
        assert_eq!(fm.name, "test");
        assert_eq!(fm.description, "Test skill");
    }

    #[test]
    fn test_parse_missing_name() {
        let content = r#"---
description: Test skill
---
Content"#;

        let result = parse_frontmatter(content);
        assert!(matches!(result, Err(Error::Skill(SkillError::MissingField { .. }))));
    }

    #[test]
    fn test_parse_no_frontmatter() {
        let content = "Just content, no frontmatter";

        let result = parse_frontmatter(content);
        assert!(result.is_err());
    }
}
```

## Integration Tests

### CLI Tests

```rust
// tests/integration/cli_tests.rs

use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn test_version() {
    let mut cmd = Command::cargo_bin("skillterm").unwrap();
    cmd.arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("skillterm"));
}

#[test]
fn test_help() {
    let mut cmd = Command::cargo_bin("skillterm").unwrap();
    cmd.arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Commands:"));
}

#[test]
fn test_list_empty() {
    let mut cmd = Command::cargo_bin("skillterm").unwrap();
    cmd.arg("list")
        .env("SKILLTERM_SKILLS_PATH", "/tmp/empty_skills")
        .assert()
        .success();
}

#[test]
fn test_generate_invalid_command() {
    let mut cmd = Command::cargo_bin("skillterm").unwrap();
    cmd.args(["generate", "nonexistent-command-12345"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}
```

### Async Tests

```rust
// tests/integration/provider_tests.rs

use skillterm_llm::providers::MockProvider;

#[tokio::test]
async fn test_mock_provider_completion() {
    let provider = MockProvider::new();

    let request = CompletionRequest {
        messages: vec![Message::user("Hello")],
        ..Default::default()
    };

    let response = provider.complete(request).await.unwrap();
    assert!(!response.content.is_empty());
}

#[tokio::test]
async fn test_mock_provider_skill_generation() {
    let provider = MockProvider::new();
    let context = DocContext::new("test-command");

    let skill = provider.generate_skill(&context).await.unwrap();

    assert_eq!(skill.name, "test-command");
    assert!(!skill.description.is_empty());
}
```

## Mocking

### Mock LLM Provider

```rust
// crates/skillterm-llm/src/providers/mock.rs

pub struct MockProvider {
    responses: HashMap<String, String>,
}

impl MockProvider {
    pub fn new() -> Self {
        Self {
            responses: HashMap::new(),
        }
    }

    pub fn with_response(mut self, prompt: &str, response: &str) -> Self {
        self.responses.insert(prompt.to_string(), response.to_string());
        self
    }
}

#[async_trait]
impl LlmProvider for MockProvider {
    fn name(&self) -> &'static str {
        "mock"
    }

    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse> {
        // Return mock response
        Ok(CompletionResponse {
            content: self.responses
                .get(&request.messages.last().unwrap().content)
                .cloned()
                .unwrap_or_else(|| "Mock response".to_string()),
            ..Default::default()
        })
    }
}
```

### Mock HTTP

Use `wiremock` for HTTP mocking:

```rust
use wiremock::{MockServer, Mock, ResponseTemplate};
use wiremock::matchers::{method, path};

#[tokio::test]
async fn test_registry_search() {
    let mock_server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/v1/skills"))
        .respond_with(ResponseTemplate::new(200)
            .set_body_json(json!({
                "skills": [{"name": "kubectl", "version": "1.0.0"}],
                "total": 1
            })))
        .mount(&mock_server)
        .await;

    let client = RegistryClient::new(&mock_server.uri());
    let results = client.search("kubectl", &Default::default()).await.unwrap();

    assert_eq!(results.skills.len(), 1);
    assert_eq!(results.skills[0].name, "kubectl");
}
```

## Test Fixtures

### Skill Fixtures

```
tests/fixtures/skills/
├── valid/
│   ├── minimal/
│   │   └── SKILL.md
│   ├── complete/
│   │   ├── SKILL.md
│   │   └── references/
│   │       └── api.md
│   └── with_scripts/
│       ├── SKILL.md
│       └── scripts/
│           └── helper.sh
└── invalid/
    ├── no_frontmatter/
    │   └── SKILL.md
    ├── missing_name/
    │   └── SKILL.md
    └── missing_description/
        └── SKILL.md
```

### Loading Fixtures

```rust
use std::path::PathBuf;

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

#[test]
fn test_load_valid_skill() {
    let path = fixture_path("skills/valid/minimal");
    let skill = Skill::load(&path).unwrap();
    assert_eq!(skill.name, "minimal");
}

#[test]
fn test_load_invalid_skill() {
    let path = fixture_path("skills/invalid/no_frontmatter");
    let result = Skill::load(&path);
    assert!(result.is_err());
}
```

## Test Utilities

### Temporary Directories

```rust
use tempfile::TempDir;

#[test]
fn test_skill_storage() {
    let temp_dir = TempDir::new().unwrap();
    let storage = LocalSkillStorage::new(temp_dir.path());

    let skill = Skill::new("test", "Test skill");
    storage.save(&skill).unwrap();

    let loaded = storage.load("test").unwrap().unwrap();
    assert_eq!(loaded.name, skill.name);
}
```

### Test Configuration

```rust
fn test_config() -> Config {
    Config {
        general: GeneralConfig {
            default_provider: "mock".to_string(),
            ..Default::default()
        },
        ..Default::default()
    }
}
```

## Property-Based Testing

Use `proptest` for property-based testing:

```rust
use proptest::prelude::*;

proptest! {
    #[test]
    fn test_skill_name_validation(name in "[a-z][a-z0-9-]{0,63}") {
        let result = validate_skill_name(&name);
        prop_assert!(result.is_ok());
    }

    #[test]
    fn test_skill_name_rejects_invalid(name in "[^a-z].*") {
        let result = validate_skill_name(&name);
        prop_assert!(result.is_err());
    }
}
```

## Coverage

### Generate Coverage Report

```bash
# Install cargo-llvm-cov
cargo install cargo-llvm-cov

# Generate coverage
cargo llvm-cov --workspace --html

# Open report
open target/llvm-cov/html/index.html
```

### Coverage Goals

| Crate | Target |
|-------|--------|
| skillterm-core | 80% |
| skillterm-llm | 70% |
| skillterm-cli | 60% |
| Others | 70% |

## CI Testing

Tests run on every PR:

```yaml
# .github/workflows/test.yml
name: Test

on: [push, pull_request]

jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: cargo test --workspace
      - run: cargo clippy --workspace -- -D warnings
      - run: cargo fmt --all -- --check
```

## Troubleshooting Tests

### Flaky Tests

- Use `#[ignore]` for known flaky tests
- Check for race conditions
- Use proper timeouts

### Slow Tests

```bash
# Run tests with timing
cargo test --workspace -- -Z unstable-options --report-time

# Find slow tests
cargo test --workspace -- -Z unstable-options --report-time 2>&1 | grep "slow"
```

### Debug Failing Tests

```bash
# Show output
cargo test test_name -- --nocapture

# Run single threaded
cargo test test_name -- --test-threads=1

# With logging
RUST_LOG=debug cargo test test_name -- --nocapture
```
