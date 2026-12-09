# skillterm-registry

[![crates.io](https://img.shields.io/crates/v/skillterm-registry.svg)](https://crates.io/crates/skillterm-registry)
[![docs.rs](https://docs.rs/skillterm-registry/badge.svg)](https://docs.rs/skillterm-registry)

Let your tool install Agent Skills (`SKILL.md`) from anywhere they live without
trusting what arrives: a community `index.json`, the AgentSkillsPro registry,
GitHub repositories, any git remote, or a local folder or archive all end in the
same safe staging directory. You get archives unpacked with path-traversal,
symlink and size protection, registry files checked against their SHA-256, and
AgentSkillsPro bundles verified with Ed25519 signatures when the server signs
them.

This is the registry layer of [skillterm](https://crates.io/crates/skillterm),
the CLI that makes your coding agent fluent in any CLI. Most people want the
binary: `cargo install skillterm`.

## Install

```sh
cargo add skillterm-registry
cargo add tokio --features macros,rt-multi-thread
```

## Usage

Parse what a user typed, fetch it, and get back a directory containing
`SKILL.md` plus a provenance record to store next to the installed skill.

```rust,no_run
use skillterm_registry::{github, source::Source};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Names accepted before `:` to pin a registry, e.g. `community:jq`.
    let registries = ["community", "pro"];

    match Source::parse("gh:anthropics/skills/skills/pdf", &registries)? {
        Source::GitHub { owner, repo, path, reference } => {
            let staged = github::fetch_github(
                github::DEFAULT_CODELOAD_URL,
                &owner,
                &repo,
                path.as_deref(),
                reference.as_deref(),
            )
            .await?;
            println!("SKILL.md is in {}", staged.root.display());
            println!("origin: {:?}", staged.origin);
        }
        Source::Local(path) => {
            let staged = github::fetch_local(&path)?;
            println!("SKILL.md is in {}", staged.root.display());
        }
        other => println!("handled elsewhere: {other:?}"),
    }
    Ok(())
}
```

See the `index`, `pro` and `verify` modules for registry search, AgentSkillsPro
downloads and signature checks.

## License

MIT. See [LICENSE](LICENSE).
