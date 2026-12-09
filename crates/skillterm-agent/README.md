# skillterm-agent

[![crates.io](https://img.shields.io/crates/v/skillterm-agent.svg)](https://crates.io/crates/skillterm-agent)
[![docs.rs](https://docs.rs/skillterm-agent/badge.svg)](https://docs.rs/skillterm-agent)

Ship an LLM feature that works for every user on day one, with no key setup:
one trait reaches whichever LLM they already have. That's an API key (Anthropic,
OpenAI, Gemini, OpenRouter, Groq, Ollama) or an agent CLI they're already logged
in to (Claude Code, Codex, Gemini CLI, Cursor Agent, opencode, or a custom
command), run headless with its tools switched off.

This is the LLM layer of [skillterm](https://crates.io/crates/skillterm), the
CLI that makes your coding agent fluent in any CLI. Most people want the
binary: `cargo install skillterm`.

## Install

```sh
cargo add skillterm-agent
cargo add tokio --features macros,rt-multi-thread
```

## Usage

`detect` picks the first backend that is ready to use (an API key in the
environment, or an agent CLI on `PATH`); `build` turns it into a `Backend`.

```rust,no_run
use skillterm_agent::{BackendOverrides, CompletionRequest, Purpose, build, detect};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let overrides = BackendOverrides::default();
    let found = detect(&overrides)
        .ok_or("no LLM found: set ANTHROPIC_API_KEY or install Claude Code")?;
    let backend = build(found.id, &overrides)?;

    let req = CompletionRequest::new(
        Purpose::Assist,
        "Reply with a single shell command and nothing else.",
        "show the 5 largest files in this directory",
    );
    let out = backend.complete(&req).await?;
    println!("{} ({}): {}", backend.display_name(), found.reason, out.text);
    Ok(())
}
```

`detect_all` reports every provider and why it is or is not available, which
is what `skillterm doctor` prints.

## License

MIT. See [LICENSE](LICENSE).
