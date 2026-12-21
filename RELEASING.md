# Releasing skillterm

Releases are cut by pushing a `vX.Y.Z` tag. `.github/workflows/release.yml`
then builds and validates every channel for that exact commit, and only
then publishes. Nothing is published from a laptop.

Two rules the workflow enforces:

- **Nothing goes public until every package format has been built and
  smoke-tested** (see [How the release workflow runs](#how-the-release-workflow-runs)).
- **Published bytes are immutable.** A version's release assets are never
  replaced. If a fix is needed, cut a new version (see
  [If something fails](#if-something-fails)).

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

Archives are reproducible: `release/package.sh archive` fixes the entry
order, owners (`0:0`), modes and timestamps (`SOURCE_DATE_EPOCH`, which the
workflow sets to the tagged commit's time; tar uses GNU tar `--sort=name
--mtime --owner=0 --group=0 --numeric-owner` and `gzip -n`, zip uses `zip
-X` or Python's `zipfile` with fixed times). Packaging the same binary twice
gives the same bytes, and every build job checks this. The binaries
themselves are only reproducible on a best-effort basis (same toolchain,
same runner image); the guarantee that matters is the next one.

| Channel | Package | How it is published |
| --- | --- | --- |
| GitHub Releases | archives + `.sha256` + `SHA256SUMS` | draft created with `gh release create --draft`, assets added with `release/package.sh release-upload` (never `--clobber`), published with `gh release edit --draft=false`, all with `GITHUB_TOKEN` |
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

The release workflow checks these before building anything: on a tag, a
missing secret, an npm token that `npm whoami` rejects or a tap token that
can't read `agentskillspro/homebrew-tap` stops the release before anything
is published. A dry run lists the same problems as warnings in its summary,
so run one after setting the secrets.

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
- Recommended: turn on release immutability in the repository settings
  (Releases section). GitHub then refuses to change a published release's assets
  or tag, which backs up the workflow's own never-replace rule. The
  workflow already uploads everything to a draft before publishing, which
  is what immutable releases require.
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
   The GitHub release notes are taken from this section (GitHub's list of
   merged PRs and new contributors is appended). Without it the release
   stops before anything is published.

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
   branch with "Dry run" ticked. This runs every build and validation job
   (all five targets, all wheels and the sdist, the crates, the npm
   packages, the gem, the formula, `install.sh`, MSRV, cargo-deny) and
   uploads the packages as workflow artifacts. It creates no release and
   publishes nothing.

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

8. **Watch the run:** `gh run watch`. The archives land in a draft
   release first; the release becomes public, and the registries are
   published, only after every validation job is green (see below).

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

## How the release workflow runs

Everything is built from the tagged commit, and nothing public happens
until all of it has been validated:

| Stage | Jobs (`needs`) | What it proves |
| --- | --- | --- |
| Prepare | `prepare` | Tag equals `v` + `Cargo.toml` version, every manifest agrees; sets `SOURCE_DATE_EPOCH` (tagged commit time) and the MSRV. |
| Build and validate | `test`, `msrv`, `deny` (prepare); `build`, `pypi-build`, `pypi-sdist`, `validate-crates` (prepare, test); `validate-pypi` (pypi-build, pypi-sdist); `validate-npm`, `validate-gem`, `validate-homebrew`, `validate-install-sh` (build) | Tests on three OSes, MSRV `cargo check`, cargo-deny (advisories, bans, licenses, sources); every binary built, static (Linux) and smoke-tested, archived reproducibly; all wheels + sdist built, `twine check`ed, the Linux x86_64 wheel installed and run; `cargo package --workspace`; the npm platform and main packages packed, installed together from the tarballs and run; the gem built and installed against the built archives (served locally), then run; the Homebrew formula rendered with the real checksums and `ruby -c`'d; `install.sh` run against the built archives on Linux and macOS, plus a wrong checksum refused. |
| Draft | `github-draft` (build) | Archives, `.sha256` files and `SHA256SUMS` uploaded to a **draft** release (not public). Runs alongside validation. |
| Gate | `release-gate` (all build and validate jobs) | Passes only if every job above passed. |
| Publish | `github-publish` (release-gate, github-draft), then `crates`, `npm`, `pypi`, `rubygems`, `homebrew` (github-publish) | Draft flipped to published; then the registries get the exact artifacts that were validated (npm tarballs, gem, wheels, formula). |

A dry run (a manual run with "Dry run" ticked) stops after the gate: the
draft and publish jobs are skipped.

## If something fails

**Release assets are immutable.** The workflow never uses `gh release
upload --clobber`. `release/package.sh release-upload` uploads only assets
the release does not have yet; for an asset that already exists it compares
the sha256 and skips it if identical, or fails with "bytes changed for an
existing version; cut a new version" if not. (An upload that GitHub reports
as incomplete was never downloadable, so it is the one thing that is
replaced.) Package registries never replace a published version either, so
one version always means one set of bytes and the published checksums stay
valid.

- **A job failed before the gate** (nothing is public yet): fix the cause.
  If the fix needs no code change (a flaky runner, an expired secret), use
  "Re-run failed jobs" on the same run; it reuses the artifacts of the jobs
  that passed. If the fix needs a code change, the tag has to move to a new
  commit: delete the draft release (`gh release delete vX.Y.Z --yes`; it was
  never public, so nothing references it) and the tag, fix, and tag again.
  Simplest is to bump to the next patch version instead.
- **A publish job failed after the gate**: every publish step is
  idempotent. Versions already on crates.io, npm or RubyGems are skipped,
  PyPI uses `skip-existing`, the GitHub release keeps its assets
  (identical ones are skipped) and the tap commit is skipped when the
  formula is unchanged. Use "Re-run failed jobs" on the same run.
- **"bytes changed for an existing version"**: a rebuild produced different
  archives than the ones already on the release (for example a new run on
  the same tag with a different toolchain). Do not delete or replace the
  assets of a published release: users, `install.sh`, the gem, the Homebrew
  formula and downstream mirrors already pinned those checksums. Bump the
  version (`release/release.sh --set-version <next patch version>`) and
  release that.

Published versions on crates.io, npm, PyPI and RubyGems cannot be
overwritten. If a broken version got out, yank it (`cargo yank`,
`npm deprecate`, PyPI "yank", `gem yank`) and release a patch version.
