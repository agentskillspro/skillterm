# Releasing skillterm

Releases are cut by pushing a `vX.Y.Z` tag. `.github/workflows/release.yml`
then tests, builds, packages and publishes every channel. Nothing is
published from a laptop.

## What gets released

| Target                       | Runner          | Archive                                          |
| ---------------------------- | --------------- | ------------------------------------------------ |
| `x86_64-unknown-linux-musl`  | ubuntu (cross)  | `skillterm-<version>-x86_64-unknown-linux-musl.tar.gz`  |
| `aarch64-unknown-linux-musl` | ubuntu (cross)  | `skillterm-<version>-aarch64-unknown-linux-musl.tar.gz` |
| `x86_64-apple-darwin`        | macos           | `skillterm-<version>-x86_64-apple-darwin.tar.gz`        |
| `aarch64-apple-darwin`       | macos           | `skillterm-<version>-aarch64-apple-darwin.tar.gz`       |
| `x86_64-pc-windows-msvc`     | windows         | `skillterm-<version>-x86_64-pc-windows-msvc.zip`        |

`<version>` has no `v` (`skillterm-0.1.0-...`); the tag and the download
path do (`releases/download/v0.1.0/`). Each archive holds `skillterm`
(`skillterm.exe`), `LICENSE` and `README.md` at the top level and has a
`<archive>.sha256` file next to it (`sha256sum` format). The release also
gets a combined `SHA256SUMS`. The Linux binaries are static (musl), so one
archive works on every distribution.

The target list, archive names, Homebrew formula rendering and npm platform
packages all come from `release/package.sh`, which both CI and
`release/release.sh` use.

| Channel | Package | How it is published |
| --- | --- | --- |
| GitHub Releases | archives + `.sha256` + `SHA256SUMS` | `gh release create` with `GITHUB_TOKEN` |
| crates.io | `skillterm-agent`, `skillterm-registry`, `skillterm` (in that order) | `cargo publish` with `CARGO_REGISTRY_TOKEN` |
| npm | `@agentskillspro/skillterm-{linux-x64,linux-arm64,darwin-x64,darwin-arm64,win32-x64}`, then `@agentskillspro/skillterm` | `npm publish --provenance` with `NPM_TOKEN` |
| PyPI | `skillterm` (maturin binary wheels for manylinux, musllinux, macOS, Windows, plus sdist) | trusted publishing (OIDC), no secret |
| RubyGems | `skillterm` (downloads and SHA-256-verifies the release binary at install time) | `gem push` with `RUBYGEMS_API_KEY` |
| Homebrew | `agentskillspro/homebrew-tap` `Formula/skillterm.rb` | rendered from `packages/homebrew/skillterm.rb.tmpl` with the real checksums, pushed with `HOMEBREW_TAP_TOKEN` |
| Install scripts | `https://skillterm.agentskillspro.com/install.sh` and `/install.ps1` (sources: `scripts/install.sh`, `scripts/install.ps1`) | served by the website, which must deploy the copies from `main`; they download the release archives and verify the `.sha256` |

Prereleases (`vX.Y.Z-rc.N`) go to GitHub (marked prerelease), crates.io,
npm under the `next` dist-tag, and PyPI. They are not pushed to Homebrew or
RubyGems.

## One-time setup

Repository secrets (Settings > Secrets and variables > Actions):

| Secret | Used by | What it needs |
| --- | --- | --- |
| `CARGO_REGISTRY_TOKEN` | crates.io | crates.io API token with `publish-new` and `publish-update` scopes for the three crates. |
| `NPM_TOKEN` | npm | npm granular access token (or automation token) with publish rights to the `@agentskillspro` scope. It must bypass 2FA for publishing. |
| `RUBYGEMS_API_KEY` | RubyGems | RubyGems API key with the "Push rubygem" scope. Exposed to `gem push` as `GEM_HOST_API_KEY`. |
| `HOMEBREW_TAP_TOKEN` | Homebrew | Fine-grained GitHub token with Contents: read and write on `agentskillspro/homebrew-tap` only. |

PyPI needs no secret. On pypi.org, add a trusted publisher for project
`skillterm`: owner `agentskillspro`, repository `skillterm`, workflow
`release.yml`, environment `pypi`. For the very first upload, create it as a
"pending publisher". Also create a GitHub environment named `pypi` (you can
require a reviewer there as a final manual gate).

Other one-time steps:

- Create `agentskillspro/homebrew-tap` (a `Formula/` directory is created on
  the first release). Users install with
  `brew install agentskillspro/tap/skillterm`.
- Create the `@agentskillspro` npm organisation.
- The GitHub repository must be **public** before the first real release:
  `install.sh`, `install.ps1`, the Ruby gem and the Homebrew formula
  download anonymously from GitHub Releases, and npm provenance only works
  for public repositories (the workflow leaves out `--provenance` while the
  repository is private).
- RubyGems: the gemspec does not set `rubygems_mfa_required`, because the
  workflow pushes with an API key and cannot answer an OTP prompt. If you
  switch to RubyGems trusted publishing (`rubygems/release-gem`), you can
  turn it on.

## Release steps

1. **Start from an up-to-date `main`** with green CI.

2. **Bump the version everywhere:**

   ```sh
   release/release.sh --set-version 0.2.0 --skip-tests
   ```

   This updates `[workspace.package] version` and the internal dependency
   pins in `Cargo.toml`, `Cargo.lock`, `packages/npm/skillterm/package.json`
   (version and `optionalDependencies`), `packages/rubygems/skillterm.gemspec`,
   `packages/rubygems/lib/skillterm.rb` and
   `packages/pypi/python/skillterm/__init__.py`. (The PyPI package version
   itself comes from `Cargo.toml`.) `release/package.sh check-versions`
   verifies they agree; CI and the release workflow both run it.

3. **Update `CHANGELOG.md`:** move the `Unreleased` entries under
   `## [0.2.0] - YYYY-MM-DD` and update the compare links at the bottom.
   The GitHub release notes are taken from this section.

4. **Dry run locally:**

   ```sh
   release/release.sh
   ```

   Runs fmt, clippy and tests, builds this machine's release target,
   creates the archive and checksum in `dist/`, renders the Homebrew formula
   and npm platform package, runs `cargo publish --dry-run -p
   skillterm-agent` and `cargo package --workspace`. It publishes nothing.
   (`skillterm-registry` and `skillterm` cannot be `cargo publish
   --dry-run`'d until the crates they depend on exist on crates.io at the
   new version; `cargo package --workspace` verifies them against a
   temporary local registry instead.)

5. **Optional: dry run in CI.** Actions > Release > Run workflow on your
   branch with "Dry run" ticked. This builds all five targets, all wheels,
   the gem, the npm packages and the formula, and uploads them as workflow
   artifacts without publishing.

6. **Commit and merge** the version bump (`chore: release v0.2.0`).

7. **Tag and push** from the merged `main`:

   ```sh
   git switch main && git pull
   git tag -a v0.2.0 -m "skillterm v0.2.0"
   git push origin v0.2.0
   ```

   or `release/release.sh --publish`, which does the dry run and then the
   same tag and push after you type the version to confirm. The workflow
   refuses to publish if the tag does not equal `v` + the `Cargo.toml`
   version, or if any package manifest disagrees.

8. **Watch the run:** `gh run watch`. Order: tests on Linux, macOS and
   Windows; build and smoke-test the binaries; create the GitHub release;
   then crates.io, npm, PyPI, RubyGems and Homebrew in parallel.

9. **Verify:**

   ```sh
   curl -fsSL https://skillterm.agentskillspro.com/install.sh | sh -s -- --version v0.2.0
   cargo install skillterm --version 0.2.0
   npx @agentskillspro/skillterm@0.2.0 --version
   pipx run skillterm==0.2.0 --version
   gem install skillterm -v 0.2.0 && skillterm --version
   brew update && brew upgrade agentskillspro/tap/skillterm && skillterm --version
   ```

   Check that https://docs.rs/skillterm-agent and
   https://docs.rs/skillterm-registry built.

## If something fails

Every publish step is idempotent: versions already on crates.io, npm or
RubyGems are skipped, PyPI uses `skip-existing`, the GitHub release's
assets are replaced with `--clobber`, and the tap commit is skipped when
the formula is unchanged. Fix the cause and use "Re-run failed jobs" on the
same run.

Published versions on crates.io, npm, PyPI and RubyGems cannot be
overwritten. If a broken version got out, yank it (`cargo yank`,
`npm deprecate`, PyPI "yank", `gem yank`) and release a patch version.
