#!/bin/sh
# skillterm installer for Linux and macOS.
#
#   curl -fsSL https://skillterm.agentskillspro.com/install.sh | sh
#   curl -fsSL .../install.sh | sh -s -- --version v0.1.0
#
# Downloads skillterm-<version>-<target>.tar.gz from GitHub releases, verifies
# it against the published .sha256 file (and refuses to install on mismatch),
# and installs the binary to ~/.local/bin (or $SKILLTERM_INSTALL_DIR).
# Windows: use scripts/install.ps1.

set -eu

REPO="agentskillspro/skillterm"
INSTALL_DIR="${SKILLTERM_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${SKILLTERM_VERSION:-}"
TMP_DIR=""

if [ -t 2 ] && [ -z "${NO_COLOR:-}" ]; then
    RED=$(printf '\033[31m')
    GREEN=$(printf '\033[32m')
    YELLOW=$(printf '\033[33m')
    BOLD=$(printf '\033[1m')
    RESET=$(printf '\033[0m')
else
    RED=""
    GREEN=""
    YELLOW=""
    BOLD=""
    RESET=""
fi

say() { printf '%s\n' "$*" >&2; }
info() { say "${GREEN}==>${RESET} $*"; }
warn() { say "${YELLOW}warning:${RESET} $*"; }

cargo_hint() {
    say ""
    say "You can also build from source with Rust (https://rustup.rs):"
    say "  cargo install skillterm"
}

die() {
    say "${RED}error:${RESET} $*"
    cargo_hint
    exit 1
}

cleanup() {
    if [ -n "$TMP_DIR" ] && [ -d "$TMP_DIR" ]; then
        rm -rf "$TMP_DIR"
    fi
}
trap cleanup EXIT INT TERM

usage() {
    cat <<EOF
Install skillterm from GitHub releases.

Usage: install.sh [--version vX.Y.Z] [--dir DIR]

Options:
  -v, --version VERSION  Version to install, e.g. v0.1.0 (default: latest release)
  -d, --dir DIR          Install directory (default: \$SKILLTERM_INSTALL_DIR or ~/.local/bin)
  -h, --help             Show this help

Environment:
  SKILLTERM_INSTALL_DIR  Install directory
  SKILLTERM_VERSION      Version to install
EOF
}

need() {
    command -v "$1" >/dev/null 2>&1 || die "'$1' is required but was not found"
}

# download URL DEST
download() {
    if command -v curl >/dev/null 2>&1; then
        curl --proto '=https' --tlsv1.2 -fsSL --retry 3 -o "$2" "$1"
    elif command -v wget >/dev/null 2>&1; then
        wget --https-only -q -O "$2" "$1"
    else
        die "curl or wget is required"
    fi
}

# Print the Rust target triple of the release asset for this machine.
detect_target() {
    os=$(uname -s)
    arch=$(uname -m)
    case "$os" in
        Linux)
            case "$arch" in
                x86_64 | amd64) echo "x86_64-unknown-linux-musl" ;;
                aarch64 | arm64) echo "aarch64-unknown-linux-musl" ;;
                *) die "no prebuilt skillterm for Linux $arch" ;;
            esac
            ;;
        Darwin)
            # A shell running under Rosetta reports x86_64 on Apple silicon.
            if [ "$arch" = "x86_64" ] && [ "$(sysctl -n hw.optional.arm64 2>/dev/null || echo 0)" = "1" ]; then
                arch="arm64"
            fi
            case "$arch" in
                x86_64) echo "x86_64-apple-darwin" ;;
                arm64 | aarch64) echo "aarch64-apple-darwin" ;;
                *) die "no prebuilt skillterm for macOS $arch" ;;
            esac
            ;;
        MINGW* | MSYS* | CYGWIN* | Windows_NT)
            die "on Windows, use PowerShell: irm https://skillterm.agentskillspro.com/install.ps1 | iex"
            ;;
        *)
            die "no prebuilt skillterm for $os $arch"
            ;;
    esac
}

latest_version() {
    api="$TMP_DIR/latest.json"
    download "https://api.github.com/repos/$REPO/releases/latest" "$api" ||
        die "could not look up the latest release (GitHub API). Pass --version vX.Y.Z to skip this."
    tag=$(sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$api" | head -n 1)
    [ -n "$tag" ] || die "could not parse the latest release tag"
    echo "$tag"
}

sha256_file() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{print $1}'
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | awk '{print $1}'
    else
        die "sha256sum or shasum is required to verify the download"
    fi
}

path_hint() {
    case ":$PATH:" in
        *":$INSTALL_DIR:"*) return 0 ;;
    esac
    say ""
    warn "$INSTALL_DIR is not on your PATH. Add it with:"
    case "${SHELL:-}" in
        */fish) say "  fish_add_path $INSTALL_DIR" ;;
        */zsh) say "  echo 'export PATH=\"$INSTALL_DIR:\$PATH\"' >> ~/.zshrc && exec zsh" ;;
        *) say "  echo 'export PATH=\"$INSTALL_DIR:\$PATH\"' >> ~/.bashrc && exec bash" ;;
    esac
}

main() {
    while [ $# -gt 0 ]; do
        case "$1" in
            -v | --version)
                [ $# -ge 2 ] || die "$1 needs a value, e.g. --version v0.1.0"
                VERSION="$2"
                shift 2
                ;;
            --version=*)
                VERSION="${1#*=}"
                shift
                ;;
            -d | --dir)
                [ $# -ge 2 ] || die "$1 needs a directory"
                INSTALL_DIR="$2"
                shift 2
                ;;
            --dir=*)
                INSTALL_DIR="${1#*=}"
                shift
                ;;
            -h | --help)
                usage
                exit 0
                ;;
            *)
                usage >&2
                die "unknown option: $1"
                ;;
        esac
    done

    need uname
    need tar
    need mktemp
    TMP_DIR=$(mktemp -d 2>/dev/null || mktemp -d -t skillterm)

    target=$(detect_target)

    if [ -z "$VERSION" ]; then
        info "Looking up the latest release"
        VERSION=$(latest_version)
    fi
    # Accept 0.1.0 or v0.1.0; tags are v-prefixed, asset names are not.
    version="${VERSION#v}"
    case "$version" in
        [0-9]*.[0-9]*.[0-9]*) ;;
        *) die "invalid version '$VERSION' (expected vX.Y.Z)" ;;
    esac

    asset="skillterm-${version}-${target}.tar.gz"
    base="https://github.com/$REPO/releases/download/v${version}"

    info "Downloading ${BOLD}skillterm v${version}${RESET} for $target"
    download "$base/$asset" "$TMP_DIR/$asset" ||
        die "download failed: $base/$asset"
    download "$base/$asset.sha256" "$TMP_DIR/$asset.sha256" ||
        die "checksum download failed: $base/$asset.sha256"

    expected=$(awk '{print $1; exit}' "$TMP_DIR/$asset.sha256" | tr 'A-F' 'a-f')
    actual=$(sha256_file "$TMP_DIR/$asset")
    case "$expected" in
        [0-9a-f]*) ;;
        *) die "malformed checksum file for $asset" ;;
    esac
    if [ "${#expected}" -ne 64 ] || [ "$expected" != "$actual" ]; then
        die "checksum mismatch for $asset (expected $expected, got $actual). Not installing."
    fi
    info "Checksum verified (sha256 $actual)"

    mkdir -p "$TMP_DIR/extract"
    tar -xzf "$TMP_DIR/$asset" -C "$TMP_DIR/extract" skillterm ||
        die "could not extract skillterm from $asset"

    mkdir -p "$INSTALL_DIR" || die "cannot create $INSTALL_DIR"
    # Copy then rename, so a running skillterm is never half-overwritten.
    cp "$TMP_DIR/extract/skillterm" "$INSTALL_DIR/.skillterm.tmp.$$" ||
        die "cannot write to $INSTALL_DIR (set SKILLTERM_INSTALL_DIR or use --dir)"
    chmod 0755 "$INSTALL_DIR/.skillterm.tmp.$$"
    mv -f "$INSTALL_DIR/.skillterm.tmp.$$" "$INSTALL_DIR/skillterm"

    info "Installed $("$INSTALL_DIR/skillterm" --version 2>/dev/null || echo "skillterm v$version") to $INSTALL_DIR/skillterm"
    path_hint

    say ""
    say "Next steps:"
    say "  skillterm doctor             # check your LLM and skills folders"
    say "  eval \"\$(skillterm init zsh)\" # Ctrl+G assist and Tab completion (or bash / fish)"
}

main "$@"
