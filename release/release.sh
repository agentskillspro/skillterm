#!/usr/bin/env bash
# Local release helper. The real release is done by
# .github/workflows/release.yml when a vX.Y.Z tag is pushed; this script never
# uploads anything to crates.io, npm, PyPI, RubyGems or Homebrew.
#
#   release/release.sh                      # dry run (default), see below
#   release/release.sh --set-version 0.2.0  # bump every manifest, then dry run
#   release/release.sh --publish            # dry run, then tag vX.Y.Z and push
#                                           # the tag (CI publishes), after
#                                           # an explicit confirmation
#
# The dry run, using the same release/package.sh as CI:
#   1. checks every package manifest carries the workspace version
#   2. runs fmt, clippy and tests (skip with --skip-tests)
#   3. builds the release binary for this machine's release target
#   4. creates dist/skillterm-<version>-<target>.tar.gz (.zip) + .sha256,
#      twice, and checks both archives are byte-identical (archive
#      timestamps come from SOURCE_DATE_EPOCH, default HEAD's commit time)
#   5. renders the Homebrew formula into dist/ (zero checksums for targets
#      not built here) and the npm platform package for this machine
#   6. cargo publish --dry-run -p skillterm-agent, and cargo package for the
#      whole workspace (the other crates cannot be dry-run until their
#      dependencies are on crates.io)

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PKG="$ROOT/release/package.sh"
DIST="$ROOT/dist"

skip_tests=false
publish=false
set_version=""
target=""

usage() {
    sed -n '2,23p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
    cat <<'EOF'

Options:
  --set-version X.Y.Z  Write X.Y.Z into Cargo.toml (workspace + internal deps)
                       and the npm, PyPI and RubyGems manifests first
  --target TRIPLE      Build this target instead of the host's release target
  --skip-tests         Skip fmt, clippy and tests
  --publish            After a successful dry run, create and push tag vX.Y.Z
                       (asks for confirmation; CI then publishes)
  -h, --help           Show this help
EOF
}

step() { printf '\n\033[1;34m==>\033[0m \033[1m%s\033[0m\n' "$*"; }
warn() { printf '\033[33mwarning:\033[0m %s\n' "$*" >&2; }
die() {
    printf '\033[31merror:\033[0m %s\n' "$*" >&2
    exit 1
}

while [ $# -gt 0 ]; do
    case "$1" in
        --set-version)
            [ $# -ge 2 ] || die "--set-version needs X.Y.Z"
            set_version="${2#v}"
            shift 2
            ;;
        --target)
            [ $# -ge 2 ] || die "--target needs a triple"
            target="$2"
            shift 2
            ;;
        --skip-tests) skip_tests=true; shift ;;
        --publish) publish=true; shift ;;
        -h | --help) usage; exit 0 ;;
        *) die "unknown option: $1 (see --help)" ;;
    esac
done

cd "$ROOT"

# The release target that matches this machine (see TARGETS in package.sh).
host_release_target() {
    case "$(uname -s)-$(uname -m)" in
        Linux-x86_64) echo x86_64-unknown-linux-musl ;;
        Linux-aarch64 | Linux-arm64) echo aarch64-unknown-linux-musl ;;
        Darwin-x86_64) echo x86_64-apple-darwin ;;
        Darwin-arm64) echo aarch64-apple-darwin ;;
        MINGW*-x86_64 | MSYS*-x86_64 | CYGWIN*-x86_64) echo x86_64-pc-windows-msvc ;;
        *) die "no release target for $(uname -s) $(uname -m); pass --target" ;;
    esac
}

if [ -n "$set_version" ]; then
    step "Setting version $set_version"
    [[ "$set_version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || die "invalid version: $set_version"
    old="$("$PKG" workspace-version)"
    # [workspace.package] version and the internal path deps' version pins.
    sed -i.bak -E \
        -e "s/^version = \"${old//./\\.}\"/version = \"${set_version}\"/" \
        -e "s/^(skillterm-(agent|registry) = \\{ path = \"[^\"]+\", version = )\"[^\"]+\"/\\1\"${set_version}\"/" \
        Cargo.toml
    rm -f Cargo.toml.bak
    "$PKG" sync-versions "$set_version"
    cargo update --workspace --offline >/dev/null 2>&1 || cargo update --workspace >/dev/null
    echo "Updated Cargo.toml, Cargo.lock and packages/. Add a CHANGELOG.md entry for $set_version."
fi

version="$("$PKG" workspace-version)"
target="${target:-$(host_release_target)}"

step "Checking versions ($version)"
"$PKG" check-versions "$version"
if ! grep -q "^## \[$version\]" CHANGELOG.md; then
    warn "CHANGELOG.md has no '## [$version]' section; the GitHub release notes will be empty"
fi

if [ "$skip_tests" = false ]; then
    step "fmt, clippy, tests"
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked
fi

step "Building $target"
target_dir="target"
case "$target" in
    *-linux-musl)
        if command -v cross >/dev/null 2>&1; then
            # Separate target dir: build scripts compiled on the host (newer
            # glibc) must not be reused inside cross's container.
            target_dir="target/cross"
            CARGO_TARGET_DIR="$target_dir" cross build --release --locked --target "$target" -p skillterm
        else
            warn "cross not found; trying cargo (needs: rustup target add $target, and a musl C toolchain for ring)"
            cargo build --release --locked --target "$target" -p skillterm
        fi
        ;;
    *)
        rustup target add "$target" >/dev/null 2>&1 || true
        cargo build --release --locked --target "$target" -p skillterm
        ;;
esac
bin="$target_dir/$target/release/skillterm"
[ -f "$bin.exe" ] && bin="$bin.exe"
"$bin" --version

step "Packaging into dist/"
# Same timestamp source as CI (the commit time), so archives are reproducible.
SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct)}"
export SOURCE_DATE_EPOCH
rm -rf "$DIST"
"$PKG" archive "$version" "$target" "$bin" "$DIST"
repro="$(mktemp -d)"
"$PKG" archive "$version" "$target" "$bin" "$repro" >/dev/null
cmp -s "$DIST"/*.sha256 "$repro"/*.sha256 ||
    die "packaging the same binary twice gave different archives (see release/package.sh archive)"
rm -rf "$repro"
echo "archive is reproducible: $(cat "$DIST"/*.sha256)"
ALLOW_MISSING=1 "$PKG" formula "$version" "$DIST" "$DIST/homebrew/skillterm.rb"
if command -v ruby >/dev/null 2>&1; then
    ruby -c "$DIST/homebrew/skillterm.rb" >/dev/null
fi
"$PKG" npm-platform "$version" "$DIST" "$DIST/npm"
if command -v npm >/dev/null 2>&1; then
    for dir in "$DIST"/npm/*/; do
        (cd "$dir" && npm pack --dry-run >/dev/null 2>&1) || die "npm pack failed in $dir"
    done
fi
ls -l "$DIST"

step "crates.io dry run"
cargo publish --dry-run --locked --allow-dirty -p skillterm-agent
cargo package --workspace --locked --allow-dirty

step "Dry run complete for v$version"

if [ "$publish" = false ]; then
    echo "Nothing was published. To release: commit, then run with --publish (or push tag v$version)."
    exit 0
fi

step "Publishing v$version (tag push; CI does the uploads)"
[ -z "$(git status --porcelain)" ] || die "working tree is not clean; commit first"
branch="$(git rev-parse --abbrev-ref HEAD)"
[ "$branch" = main ] || warn "you are on '$branch', not main"
git rev-parse -q --verify "refs/tags/v$version" >/dev/null && die "tag v$version already exists"

echo "This will create tag v$version at $(git rev-parse --short HEAD) and push it to origin."
echo "The release workflow will then build and validate every channel, upload the"
echo "archives to a draft GitHub release, and only after everything passed publish"
echo "the release and push to crates.io, npm, PyPI, RubyGems and Homebrew."
echo "Published versions and release assets are never replaced: a fix needs a new version."
read -r -p "Type the version ($version) to continue: " answer
[ "$answer" = "$version" ] || die "aborted"

git tag -a "v$version" -m "skillterm v$version"
git push origin "v$version"
echo "Pushed v$version. Follow the run: gh run watch \$(gh run list --workflow release.yml -L 1 --json databaseId -q '.[0].databaseId')"
