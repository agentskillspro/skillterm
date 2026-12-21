# Security

Please report vulnerabilities privately through GitHub's
[private vulnerability reporting](https://github.com/agentskillspro/skillterm/security/advisories/new)
(the Security tab, "Report a vulnerability"). Don't open a public issue.

## Supported versions

skillterm is pre-1.0. Fixes go into the latest release and `main`; older
releases are not patched.

## What to expect

- We aim to acknowledge a report within 3 working days.
- We aim to confirm or rule out the issue within 10 working days and keep you
  updated until it is resolved.
- Fixes ship in a new release with a GitHub security advisory. We credit you
  in the advisory unless you ask us not to.

## In scope

- **Registry integrity and signatures.** Index SHA-256 checks and the Ed25519
  verification of AgentSkillsPro bundles (`asp-bundle-v1` signatures against
  `/.well-known/asp-pubkey.json`), in
  `crates/skillterm-registry/src/verify.rs`. Anything that lets a skill be
  installed without matching its published hash or signature.
- **Archive extraction.** `crates/skillterm-registry/src/bundle.rs` rejects
  absolute paths, `..`, symlinks, hard links and device files, and caps size
  and entry count. Anything that writes outside the skill's directory or
  around those limits.
- **Credential storage.** `skillterm auth login` stores the AgentSkillsPro
  token in `~/.skillterm/credentials.toml` (or `$SKILLTERM_HOME`), with
  owner-only permissions on Unix; `SKILLTERM_TOKEN` takes precedence. Anything
  that leaks the token, including to an agent CLI or LLM provider.
- **Harness isolation.** The LLM never touches the machine: skillterm gathers
  documentation itself (sandboxed `--help`, `man`, URL fetches) and agent CLIs
  run in an empty temporary directory with tools disabled, each with only its
  own provider's key. See [How agent CLIs are run](README.md#how-agent-clis-are-run)
  and [CONTRIBUTING.md](CONTRIBUTING.md). Anything that lets a model or
  untrusted documentation run commands or read files.

## Out of scope

- The behaviour of third-party agent CLIs in their own default modes (Gemini
  CLI, Cursor Agent, opencode), which the README documents as running under
  your own permission settings.
- The content of skills in community registries: skillterm checks integrity,
  not intent. Report a malicious skill to the registry that hosts it.
- The AgentSkillsPro service itself; report those through
  [agentskillspro.com](https://www.agentskillspro.com).
