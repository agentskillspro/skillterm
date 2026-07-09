#!/usr/bin/env bash
# Skillterm release script
# Usage: ./release/release.sh [OPTIONS] [major|minor|patch|VERSION]

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"

# Configuration
GITHUB_REPO="claudeskillspro/skillterm"
TARGETS=(
    "x86_64-unknown-linux-gnu:linux-x86_64:tar.gz"
    "aarch64-unknown-linux-gnu:linux-arm64:tar.gz"
    "x86_64-apple-darwin:darwin-x86_64:tar.gz"
    "aarch64-apple-darwin:darwin-arm64:tar.gz"
    "x86_64-pc-windows-msvc:windows-x86_64:zip"
)

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m'

info() { echo -e "${GREEN}[INFO]${NC} $1"; }
warn() { echo -e "${YELLOW}[WARN]${NC} $1"; }
error() { echo -e "${RED}[ERROR]${NC} $1" >&2; }
step() { echo -e "\n${BLUE}===${NC} ${CYAN}$1${NC} ${BLUE}===${NC}\n"; }

# Get current version from Cargo.toml
get_current_version() {
    grep -m1 '^version' "$PROJECT_ROOT/Cargo.toml" | sed -E 's/.*"([^"]+)".*/\1/'
}

# Bump version (major|minor|patch|X.Y.Z)
bump_version() {
    local bump_type="$1"
    local current_version
    current_version="$(get_current_version)"

    case "$bump_type" in
        major|minor|patch)
            if ! command -v cargo-set-version >/dev/null 2>&1; then
                error "cargo-edit not installed. Run: cargo install cargo-edit"
                exit 1
            fi
            cargo set-version --bump "$bump_type" --workspace
            ;;
        [0-9]*)
            # Direct version string
            if ! command -v cargo-set-version >/dev/null 2>&1; then
                # Manual update if cargo-edit not installed
                sed -i.bak "s/^version = \".*\"/version = \"$bump_type\"/" "$PROJECT_ROOT/Cargo.toml"
                rm -f "$PROJECT_ROOT/Cargo.toml.bak"
            else
                cargo set-version "$bump_type" --workspace
            fi
            ;;
        *)
            error "Invalid version bump type: $bump_type"
            exit 1
            ;;
    esac

    get_current_version
}

# Sync version across all wrapper packages
sync_package_versions() {
    local version="$1"

    info "Syncing version $version across packages..."

    # npm packages
    if [ -f "$PROJECT_ROOT/packages/npm/skillterm/package.json" ]; then
        cd "$PROJECT_ROOT/packages/npm/skillterm"
        if command -v npm >/dev/null 2>&1; then
            npm version "$version" --no-git-tag-version --allow-same-version 2>/dev/null || true
        else
            sed -i.bak "s/\"version\": \".*\"/\"version\": \"$version\"/" package.json
            rm -f package.json.bak
        fi
        cd "$PROJECT_ROOT"
    fi

    # PyPI
    if [ -f "$PROJECT_ROOT/packages/pypi/pyproject.toml" ]; then
        sed -i.bak "s/^version = \".*\"/version = \"$version\"/" \
            "$PROJECT_ROOT/packages/pypi/pyproject.toml"
        rm -f "$PROJECT_ROOT/packages/pypi/pyproject.toml.bak"
    fi

    # RubyGems
    if [ -f "$PROJECT_ROOT/packages/rubygems/skillterm.gemspec" ]; then
        sed -i.bak "s/spec.version.*=.*/spec.version = \"$version\"/" \
            "$PROJECT_ROOT/packages/rubygems/skillterm.gemspec"
        rm -f "$PROJECT_ROOT/packages/rubygems/skillterm.gemspec.bak"
    fi

    # Homebrew formula
    if [ -f "$PROJECT_ROOT/packages/homebrew/Formula/skillterm.rb" ]; then
        sed -i.bak "s/version \".*\"/version \"$version\"/" \
            "$PROJECT_ROOT/packages/homebrew/Formula/skillterm.rb"
        rm -f "$PROJECT_ROOT/packages/homebrew/Formula/skillterm.rb.bak"
    fi
}

# Run tests
run_tests() {
    step "Running Tests"

    cargo test --workspace
    cargo clippy --workspace -- -D warnings
    cargo fmt --all -- --check

    info "All tests passed"
}

# Build for a single target
build_target() {
    local target="$1"
    local name="$2"
    local ext="$3"

    info "Building for $name ($target)..."

    local use_cross=false

    # Determine build method
    case "$target" in
        *-linux-gnu)
            if [ "$(uname -s)" != "Linux" ] || [ "$(uname -m)" != "${target%%-*}" ]; then
                if command -v cross >/dev/null 2>&1; then
                    use_cross=true
                else
                    warn "cross not installed, skipping $target"
                    return 1
                fi
            fi
            ;;
        *-apple-darwin)
            if [ "$(uname -s)" != "Darwin" ]; then
                warn "Cannot cross-compile to Darwin from $(uname -s), skipping"
                return 1
            fi
            ;;
        *-windows-msvc)
            if [ "$(uname -s)" != "MINGW"* ] && [ "$(uname -s)" != "MSYS"* ]; then
                if command -v cross >/dev/null 2>&1; then
                    use_cross=true
                else
                    warn "cross not installed, skipping $target"
                    return 1
                fi
            fi
            ;;
    esac

    # Add target if needed
    rustup target add "$target" 2>/dev/null || true

    # Build
    if $use_cross; then
        cross build --release --target "$target" -p skillterm
    else
        cargo build --release --target "$target" -p skillterm
    fi

    # Package
    local dist_dir="$PROJECT_ROOT/dist"
    mkdir -p "$dist_dir"

    local binary_name="skillterm"
    [ "$ext" = "zip" ] && binary_name="skillterm.exe"

    local archive_name="skillterm-${name}.${ext}"
    local binary_path="$PROJECT_ROOT/target/$target/release/$binary_name"

    if [ ! -f "$binary_path" ]; then
        error "Binary not found: $binary_path"
        return 1
    fi

    cd "$PROJECT_ROOT/target/$target/release"

    if [ "$ext" = "zip" ]; then
        if command -v zip >/dev/null 2>&1; then
            zip -q "$dist_dir/$archive_name" "$binary_name"
        else
            warn "zip not found, creating tar.gz instead"
            tar -czf "$dist_dir/${archive_name%.zip}.tar.gz" "$binary_name"
        fi
    else
        tar -czf "$dist_dir/$archive_name" "$binary_name"
    fi

    cd "$PROJECT_ROOT"

    info "Created $dist_dir/$archive_name"

    # Generate checksum
    cd "$dist_dir"
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$archive_name" > "${archive_name}.sha256"
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$archive_name" > "${archive_name}.sha256"
    fi
    cd "$PROJECT_ROOT"

    return 0
}

# Build all targets
build_all_targets() {
    step "Building Release Binaries"

    # Clean dist directory
    rm -rf "$PROJECT_ROOT/dist"
    mkdir -p "$PROJECT_ROOT/dist"

    local success_count=0
    local fail_count=0

    for target_spec in "${TARGETS[@]}"; do
        IFS=':' read -r target name ext <<< "$target_spec"
        if build_target "$target" "$name" "$ext"; then
            ((success_count++)) || true
        else
            ((fail_count++)) || true
        fi
    done

    info "Built $success_count targets ($fail_count skipped)"

    if [ "$success_count" -eq 0 ]; then
        error "No targets were built successfully"
        exit 1
    fi
}

# Create GitHub release
create_github_release() {
    local version="$1"
    local tag="v$version"

    step "Creating GitHub Release"

    if ! command -v gh >/dev/null 2>&1; then
        error "GitHub CLI (gh) not installed"
        error "Install: https://cli.github.com/"
        exit 1
    fi

    # Check if tag already exists
    if git rev-parse "$tag" >/dev/null 2>&1; then
        warn "Tag $tag already exists"
        read -p "Delete and recreate? (y/N) " -n 1 -r
        echo
        if [[ $REPLY =~ ^[Yy]$ ]]; then
            git tag -d "$tag" 2>/dev/null || true
            git push origin ":refs/tags/$tag" 2>/dev/null || true
        else
            error "Aborted"
            exit 1
        fi
    fi

    # Create tag
    git tag -a "$tag" -m "Release $version"
    git push origin "$tag"

    # Create release with artifacts
    local release_notes=""
    if [ -f "$PROJECT_ROOT/CHANGELOG.md" ]; then
        release_notes="--notes-file $PROJECT_ROOT/CHANGELOG.md"
    else
        release_notes="--generate-notes"
    fi

    # shellcheck disable=SC2086
    gh release create "$tag" \
        --title "$tag" \
        $release_notes \
        "$PROJECT_ROOT/dist"/*

    info "Created release: https://github.com/$GITHUB_REPO/releases/tag/$tag"
}

# Publish to crates.io
publish_crates_io() {
    step "Publishing to crates.io"

    # Publish in dependency order
    local crates=(
        "skillterm-agent"
        "skillterm"
    )

    for crate in "${crates[@]}"; do
        info "Publishing $crate..."
        if cargo publish -p "$crate" --dry-run 2>/dev/null; then
            cargo publish -p "$crate"
            # Wait for crates.io to index
            info "Waiting for crates.io to index..."
            sleep 30
        else
            warn "Skipping $crate (may already be published or has issues)"
        fi
    done

    info "Published to crates.io"
}

# Publish npm packages
publish_npm() {
    local version="$1"

    step "Publishing to npm"

    if ! command -v npm >/dev/null 2>&1; then
        warn "npm not found, skipping npm publish"
        return 1
    fi

    local npm_dir="$PROJECT_ROOT/packages/npm"

    if [ ! -d "$npm_dir/skillterm" ]; then
        warn "npm package not found, skipping"
        return 1
    fi

    # Build TypeScript if needed
    if [ -f "$npm_dir/skillterm/tsconfig.json" ]; then
        cd "$npm_dir/skillterm"
        npm install
        npm run build 2>/dev/null || true
        cd "$PROJECT_ROOT"
    fi

    # Publish platform packages first
    for target_spec in "${TARGETS[@]}"; do
        IFS=':' read -r target name ext <<< "$target_spec"

        # Map target to npm package name
        local npm_os npm_arch pkg_name
        case "$name" in
            linux-x86_64)   npm_os="linux";   npm_arch="x64" ;;
            linux-arm64)    npm_os="linux";   npm_arch="arm64" ;;
            darwin-x86_64)  npm_os="darwin";  npm_arch="x64" ;;
            darwin-arm64)   npm_os="darwin";  npm_arch="arm64" ;;
            windows-x86_64) npm_os="win32";   npm_arch="x64" ;;
            *) continue ;;
        esac

        pkg_name="@skillterm/skillterm-${npm_os}-${npm_arch}"
        local pkg_dir="$npm_dir/skillterm-${npm_os}-${npm_arch}"

        # Skip if archive doesn't exist
        local archive="$PROJECT_ROOT/dist/skillterm-${name}.${ext}"
        if [ ! -f "$archive" ]; then
            warn "Skipping $pkg_name (no binary)"
            continue
        fi

        # Create package directory
        mkdir -p "$pkg_dir/bin"

        # Extract binary
        local binary_name="skillterm"
        [ "$npm_os" = "win32" ] && binary_name="skillterm.exe"

        if [ "$ext" = "zip" ]; then
            unzip -q -o "$archive" -d "$pkg_dir/bin"
        else
            tar -xzf "$archive" -C "$pkg_dir/bin"
        fi

        chmod +x "$pkg_dir/bin/$binary_name" 2>/dev/null || true

        # Create package.json
        cat > "$pkg_dir/package.json" << EOF
{
  "name": "$pkg_name",
  "version": "$version",
  "description": "skillterm binary for ${npm_os}-${npm_arch}",
  "license": "MIT",
  "repository": {
    "type": "git",
    "url": "https://github.com/${GITHUB_REPO}.git"
  },
  "os": ["$npm_os"],
  "cpu": ["$npm_arch"],
  "files": ["bin"]
}
EOF

        # Publish platform package
        cd "$pkg_dir"
        npm publish --access public 2>/dev/null || warn "Failed to publish $pkg_name"
        cd "$PROJECT_ROOT"

        info "Published $pkg_name"
    done

    # Publish main package
    cd "$npm_dir/skillterm"
    npm publish --access public 2>/dev/null || warn "Failed to publish main npm package"
    cd "$PROJECT_ROOT"

    info "Published @skillterm/skillterm"
}

# Publish to PyPI
publish_pypi() {
    local version="$1"

    step "Publishing to PyPI"

    local pypi_dir="$PROJECT_ROOT/packages/pypi"

    if [ ! -f "$pypi_dir/pyproject.toml" ]; then
        warn "PyPI package not found, skipping"
        return 1
    fi

    cd "$pypi_dir"

    if command -v maturin >/dev/null 2>&1; then
        # Use maturin for binary distribution
        maturin build --release
        maturin upload --skip-existing target/wheels/*
    elif command -v twine >/dev/null 2>&1; then
        # Fallback to standard Python packaging
        python -m build 2>/dev/null || pip install build && python -m build
        twine upload --skip-existing dist/*
    else
        warn "Neither maturin nor twine found, skipping PyPI"
        cd "$PROJECT_ROOT"
        return 1
    fi

    cd "$PROJECT_ROOT"
    info "Published to PyPI"
}

# Publish to RubyGems
publish_rubygems() {
    local version="$1"

    step "Publishing to RubyGems"

    local gem_dir="$PROJECT_ROOT/packages/rubygems"

    if [ ! -f "$gem_dir/skillterm.gemspec" ]; then
        warn "RubyGems package not found, skipping"
        return 1
    fi

    if ! command -v gem >/dev/null 2>&1; then
        warn "gem not found, skipping RubyGems"
        return 1
    fi

    cd "$gem_dir"

    # Build gem
    gem build skillterm.gemspec

    # Push
    gem push "skillterm-${version}.gem" || warn "Failed to push to RubyGems"

    cd "$PROJECT_ROOT"
    info "Published to RubyGems"
}

# Update Homebrew tap
update_homebrew() {
    local version="$1"

    step "Updating Homebrew Tap"

    local formula_dir="$PROJECT_ROOT/packages/homebrew/Formula"
    local formula="$formula_dir/skillterm.rb"

    mkdir -p "$formula_dir"

    # Calculate SHA256 checksums
    local darwin_x86_sha="" darwin_arm_sha="" linux_x86_sha="" linux_arm_sha=""

    if [ -f "$PROJECT_ROOT/dist/skillterm-darwin-x86_64.tar.gz.sha256" ]; then
        darwin_x86_sha=$(cut -d' ' -f1 < "$PROJECT_ROOT/dist/skillterm-darwin-x86_64.tar.gz.sha256")
    fi
    if [ -f "$PROJECT_ROOT/dist/skillterm-darwin-arm64.tar.gz.sha256" ]; then
        darwin_arm_sha=$(cut -d' ' -f1 < "$PROJECT_ROOT/dist/skillterm-darwin-arm64.tar.gz.sha256")
    fi
    if [ -f "$PROJECT_ROOT/dist/skillterm-linux-x86_64.tar.gz.sha256" ]; then
        linux_x86_sha=$(cut -d' ' -f1 < "$PROJECT_ROOT/dist/skillterm-linux-x86_64.tar.gz.sha256")
    fi
    if [ -f "$PROJECT_ROOT/dist/skillterm-linux-arm64.tar.gz.sha256" ]; then
        linux_arm_sha=$(cut -d' ' -f1 < "$PROJECT_ROOT/dist/skillterm-linux-arm64.tar.gz.sha256")
    fi

    # Generate formula
    cat > "$formula" << EOF
class Skillterm < Formula
  desc "AI-powered CLI skill generator using Claude Code agents"
  homepage "https://github.com/${GITHUB_REPO}"
  version "${version}"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/${GITHUB_REPO}/releases/download/v${version}/skillterm-darwin-arm64.tar.gz"
      sha256 "${darwin_arm_sha:-PLACEHOLDER}"
    else
      url "https://github.com/${GITHUB_REPO}/releases/download/v${version}/skillterm-darwin-x86_64.tar.gz"
      sha256 "${darwin_x86_sha:-PLACEHOLDER}"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/${GITHUB_REPO}/releases/download/v${version}/skillterm-linux-arm64.tar.gz"
      sha256 "${linux_arm_sha:-PLACEHOLDER}"
    else
      url "https://github.com/${GITHUB_REPO}/releases/download/v${version}/skillterm-linux-x86_64.tar.gz"
      sha256 "${linux_x86_sha:-PLACEHOLDER}"
    end
  end

  def install
    bin.install "skillterm"
  end

  def caveats
    <<~EOS
      To enable shell integration, add to your shell config:

        # Bash (~/.bashrc)
        eval "\$(skillterm init bash)"

        # Zsh (~/.zshrc)
        eval "\$(skillterm init zsh)"

        # Fish (~/.config/fish/config.fish)
        skillterm init fish | source
    EOS
  end

  test do
    assert_match "skillterm", shell_output("\#{bin}/skillterm --version")
  end
end
EOF

    info "Updated Homebrew formula at $formula"

    # Push to tap repository if configured
    local tap_repo="${TAP_REPO:-}"
    if [ -n "$tap_repo" ] && [ -n "${GITHUB_TOKEN:-}" ]; then
        local tap_dir
        tap_dir="$(mktemp -d)"
        git clone "https://${GITHUB_TOKEN}@github.com/${tap_repo}.git" "$tap_dir"
        mkdir -p "$tap_dir/Formula"
        cp "$formula" "$tap_dir/Formula/"
        cd "$tap_dir"
        git config user.name "Release Bot"
        git config user.email "release@claudeskillspro.com"
        git add Formula/skillterm.rb
        git commit -m "Update skillterm to ${version}"
        git push
        cd "$PROJECT_ROOT"
        rm -rf "$tap_dir"
        info "Pushed to homebrew tap: $tap_repo"
    else
        warn "TAP_REPO or GITHUB_TOKEN not set, formula updated locally only"
        info "Copy $formula to your homebrew tap manually"
    fi
}

# Print usage
usage() {
    cat << EOF
Skillterm Release Script

Usage: $0 [OPTIONS] VERSION

VERSION can be:
  major    - Bump major version (1.0.0 -> 2.0.0)
  minor    - Bump minor version (1.0.0 -> 1.1.0)
  patch    - Bump patch version (1.0.0 -> 1.0.1)
  X.Y.Z    - Set exact version

OPTIONS:
  --skip-tests      Skip running tests
  --skip-build      Skip building binaries (use existing dist/)
  --skip-github     Skip creating GitHub release
  --skip-crates     Skip publishing to crates.io
  --skip-npm        Skip publishing to npm
  --skip-pypi       Skip publishing to PyPI
  --skip-rubygems   Skip publishing to RubyGems
  --skip-homebrew   Skip updating Homebrew tap
  --dry-run         Show what would be done without executing
  -h, --help        Show this help

Environment:
  GITHUB_TOKEN          Required for GitHub release and Homebrew tap
  NPM_TOKEN             Required for npm publish (or use npm login)
  CARGO_REGISTRY_TOKEN  Required for crates.io publish
  PYPI_TOKEN            Required for PyPI publish
  GEM_HOST_API_KEY      Required for RubyGems publish
  TAP_REPO              Homebrew tap repository (e.g., claudeskillspro/homebrew-tap)

Example:
  $0 patch                    # Release patch version
  $0 1.2.3                    # Release specific version
  $0 minor --skip-pypi        # Skip PyPI publishing
  $0 patch --skip-build       # Use existing builds in dist/
EOF
}

# Main
main() {
    local version_bump=""
    local skip_tests=false
    local skip_build=false
    local skip_github=false
    local skip_crates=false
    local skip_npm=false
    local skip_pypi=false
    local skip_rubygems=false
    local skip_homebrew=false
    local dry_run=false

    # Parse arguments
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --skip-tests)     skip_tests=true; shift ;;
            --skip-build)     skip_build=true; shift ;;
            --skip-github)    skip_github=true; shift ;;
            --skip-crates)    skip_crates=true; shift ;;
            --skip-npm)       skip_npm=true; shift ;;
            --skip-pypi)      skip_pypi=true; shift ;;
            --skip-rubygems)  skip_rubygems=true; shift ;;
            --skip-homebrew)  skip_homebrew=true; shift ;;
            --dry-run)        dry_run=true; shift ;;
            -h|--help)        usage; exit 0 ;;
            -*)               error "Unknown option: $1"; usage; exit 1 ;;
            *)                version_bump="$1"; shift ;;
        esac
    done

    if [ -z "$version_bump" ]; then
        error "Version bump type required"
        usage
        exit 1
    fi

    cd "$PROJECT_ROOT"

    echo ""
    echo "  ┌─────────────────────────────────────┐"
    echo "  │     Skillterm Release Script        │"
    echo "  └─────────────────────────────────────┘"
    echo ""

    if $dry_run; then
        warn "DRY RUN - no changes will be made"
        echo ""
    fi

    # Bump version
    step "Bumping Version"
    local current_version
    current_version=$(get_current_version)
    info "Current version: $current_version"

    if ! $dry_run; then
        local version
        version=$(bump_version "$version_bump")
        info "New version: $version"
        sync_package_versions "$version"
    else
        info "Would bump to: $version_bump"
        local version="$version_bump"
        [[ "$version" =~ ^(major|minor|patch)$ ]] && version="X.Y.Z"
    fi

    # Run tests
    if ! $skip_tests && ! $dry_run; then
        run_tests
    elif $skip_tests; then
        warn "Skipping tests"
    fi

    # Build binaries
    if ! $skip_build && ! $dry_run; then
        build_all_targets
    elif $skip_build; then
        warn "Skipping build (using existing dist/)"
    fi

    if $dry_run; then
        step "Dry Run Summary"
        echo "Would perform:"
        $skip_github    || echo "  - Create GitHub release"
        $skip_crates    || echo "  - Publish to crates.io"
        $skip_npm       || echo "  - Publish to npm"
        $skip_pypi      || echo "  - Publish to PyPI"
        $skip_rubygems  || echo "  - Publish to RubyGems"
        $skip_homebrew  || echo "  - Update Homebrew tap"
        exit 0
    fi

    # Commit version changes
    if git diff --quiet 2>/dev/null; then
        info "No changes to commit"
    else
        git add -A
        git commit -m "chore: release v${version}"
    fi

    # Create GitHub release
    if ! $skip_github; then
        create_github_release "$version"
    else
        warn "Skipping GitHub release"
    fi

    # Publish to package managers
    if ! $skip_crates; then
        publish_crates_io || warn "crates.io publish had issues"
    else
        warn "Skipping crates.io"
    fi

    if ! $skip_npm; then
        publish_npm "$version" || warn "npm publish had issues"
    else
        warn "Skipping npm"
    fi

    if ! $skip_pypi; then
        publish_pypi "$version" || warn "PyPI publish had issues"
    else
        warn "Skipping PyPI"
    fi

    if ! $skip_rubygems; then
        publish_rubygems "$version" || warn "RubyGems publish had issues"
    else
        warn "Skipping RubyGems"
    fi

    if ! $skip_homebrew; then
        update_homebrew "$version" || warn "Homebrew update had issues"
    else
        warn "Skipping Homebrew"
    fi

    step "Release Complete"
    echo ""
    echo "Released skillterm v${version}"
    echo ""
    echo "Published to:"
    $skip_github   || echo "  - GitHub Releases: https://github.com/$GITHUB_REPO/releases/tag/v${version}"
    $skip_crates   || echo "  - crates.io: https://crates.io/crates/skillterm"
    $skip_npm      || echo "  - npm: https://www.npmjs.com/package/@skillterm/skillterm"
    $skip_pypi     || echo "  - PyPI: https://pypi.org/project/skillterm/"
    $skip_rubygems || echo "  - RubyGems: https://rubygems.org/gems/skillterm"
    $skip_homebrew || echo "  - Homebrew: brew install skillterm/tap/skillterm"
    echo ""
}

main "$@"
