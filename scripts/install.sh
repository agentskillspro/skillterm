#!/bin/sh
# Skillterm installer script
# Usage: curl -fsSL https://raw.githubusercontent.com/claudeskillspro/skillterm/main/scripts/install.sh | sh

set -e

# Configuration
GITHUB_REPO="claudeskillspro/skillterm"
BINARY_NAME="skillterm"
INSTALL_DIR="${SKILLTERM_INSTALL_DIR:-$HOME/.local/bin}"

# Colors (if terminal supports)
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

info() { printf "${GREEN}[INFO]${NC} %s\n" "$1"; }
warn() { printf "${YELLOW}[WARN]${NC} %s\n" "$1"; }
error() { printf "${RED}[ERROR]${NC} %s\n" "$1" >&2; }
step() { printf "${BLUE}==>${NC} %s\n" "$1"; }

# Detect platform
detect_platform() {
    local platform
    platform="$(uname -s | tr '[:upper:]' '[:lower:]')"

    case "$platform" in
        linux*)
            # Check for WSL
            if grep -qi microsoft /proc/version 2>/dev/null; then
                echo "linux"  # WSL uses Linux binaries
            else
                echo "linux"
            fi
            ;;
        darwin*)
            echo "darwin"
            ;;
        msys*|mingw*|cygwin*)
            echo "windows"
            ;;
        freebsd*)
            echo "freebsd"
            ;;
        *)
            error "Unsupported platform: $platform"
            exit 1
            ;;
    esac
}

# Detect architecture
detect_arch() {
    local arch
    arch="$(uname -m)"

    case "$arch" in
        x86_64|amd64)
            echo "x86_64"
            ;;
        arm64|aarch64)
            echo "arm64"
            ;;
        armv7l|armv7)
            echo "armv7"
            ;;
        i386|i686)
            error "32-bit x86 is not supported"
            exit 1
            ;;
        *)
            error "Unsupported architecture: $arch"
            exit 1
            ;;
    esac
}

# Check for required commands
check_dependencies() {
    local missing=""

    # Need either curl or wget
    if ! command -v curl >/dev/null 2>&1 && ! command -v wget >/dev/null 2>&1; then
        missing="curl or wget"
    fi

    # Need tar for extraction
    if ! command -v tar >/dev/null 2>&1; then
        missing="${missing:+$missing, }tar"
    fi

    if [ -n "$missing" ]; then
        error "Missing required commands: $missing"
        exit 1
    fi
}

# HTTP GET request (curl or wget)
http_get() {
    local url="$1"
    local output="$2"

    if command -v curl >/dev/null 2>&1; then
        if [ -n "$output" ]; then
            curl -fsSL "$url" -o "$output"
        else
            curl -fsSL "$url"
        fi
    elif command -v wget >/dev/null 2>&1; then
        if [ -n "$output" ]; then
            wget -qO "$output" "$url"
        else
            wget -qO- "$url"
        fi
    else
        error "Neither curl nor wget found"
        exit 1
    fi
}

# Get latest release version from GitHub API
get_latest_version() {
    local url="https://api.github.com/repos/${GITHUB_REPO}/releases/latest"
    local response

    response=$(http_get "$url") || {
        error "Failed to fetch latest version from GitHub"
        return 1
    }

    echo "$response" | grep '"tag_name"' | sed -E 's/.*"([^"]+)".*/\1/'
}

# Download and install binary from GitHub releases
download_binary() {
    local version="$1"
    local platform="$2"
    local arch="$3"

    # Map to release artifact naming
    local target_name
    case "$platform-$arch" in
        linux-x86_64)     target_name="skillterm-linux-x86_64" ;;
        linux-arm64)      target_name="skillterm-linux-arm64" ;;
        darwin-x86_64)    target_name="skillterm-darwin-x86_64" ;;
        darwin-arm64)     target_name="skillterm-darwin-arm64" ;;
        windows-x86_64)   target_name="skillterm-windows-x86_64" ;;
        freebsd-x86_64)   target_name="skillterm-freebsd-x86_64" ;;
        *)
            warn "No pre-built binary available for $platform-$arch"
            return 1
            ;;
    esac

    local ext="tar.gz"
    [ "$platform" = "windows" ] && ext="zip"

    local url="https://github.com/${GITHUB_REPO}/releases/download/${version}/${target_name}.${ext}"
    local tmpdir
    tmpdir="$(mktemp -d)"

    step "Downloading ${target_name} ${version}..."

    http_get "$url" "${tmpdir}/archive.${ext}" || {
        warn "Download failed from: $url"
        rm -rf "$tmpdir"
        return 1
    }

    step "Extracting..."
    cd "$tmpdir"

    if [ "$ext" = "zip" ]; then
        if command -v unzip >/dev/null 2>&1; then
            unzip -q "archive.zip"
        else
            error "unzip not found, cannot extract Windows binary"
            rm -rf "$tmpdir"
            return 1
        fi
    else
        tar xzf "archive.tar.gz"
    fi

    # Create install directory
    mkdir -p "$INSTALL_DIR"

    # Find and install binary
    local binary_name="skillterm"
    [ "$platform" = "windows" ] && binary_name="skillterm.exe"

    if [ -f "$binary_name" ]; then
        mv "$binary_name" "$INSTALL_DIR/"
        chmod +x "$INSTALL_DIR/$binary_name"
    else
        error "Binary not found in archive"
        rm -rf "$tmpdir"
        return 1
    fi

    rm -rf "$tmpdir"
    return 0
}

# Fallback: install via cargo
install_via_cargo() {
    step "Installing via cargo..."

    if ! command -v cargo >/dev/null 2>&1; then
        error "Cargo not found."
        echo ""
        echo "Install Rust from https://rustup.rs:"
        echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
        echo ""
        echo "Then run this installer again, or install directly:"
        echo "  cargo install skillterm"
        exit 1
    fi

    cargo install skillterm || {
        error "cargo install failed"
        exit 1
    }

    info "Installed via cargo"
}

# Check if install dir is in PATH
check_path() {
    case ":$PATH:" in
        *":$INSTALL_DIR:"*)
            return 0
            ;;
        *)
            echo ""
            warn "$INSTALL_DIR is not in your PATH"
            echo ""
            echo "Add this to your shell configuration:"
            echo ""
            echo "  # For bash (~/.bashrc or ~/.bash_profile):"
            echo "  export PATH=\"\$HOME/.local/bin:\$PATH\""
            echo ""
            echo "  # For zsh (~/.zshrc):"
            echo "  export PATH=\"\$HOME/.local/bin:\$PATH\""
            echo ""
            echo "  # For fish (~/.config/fish/config.fish):"
            echo "  fish_add_path \$HOME/.local/bin"
            echo ""
            return 1
            ;;
    esac
}

# Print shell integration instructions
print_shell_setup() {
    echo ""
    echo "To enable shell integration, add to your shell config:"
    echo ""
    echo "  # Bash (~/.bashrc)"
    echo "  eval \"\$(skillterm init bash)\""
    echo ""
    echo "  # Zsh (~/.zshrc)"
    echo "  eval \"\$(skillterm init zsh)\""
    echo ""
    echo "  # Fish (~/.config/fish/config.fish)"
    echo "  skillterm init fish | source"
    echo ""
    echo "  # PowerShell (\$PROFILE)"
    echo "  Invoke-Expression (skillterm init powershell | Out-String)"
    echo ""
}

# Print usage
usage() {
    cat << EOF
Skillterm Installer

Usage: $0 [OPTIONS]

OPTIONS:
  -v, --version VERSION    Install specific version (default: latest)
  -d, --dir DIRECTORY      Install directory (default: ~/.local/bin)
  -f, --force              Force reinstall even if already installed
  --skip-path-check        Don't warn about PATH configuration
  --cargo                  Force installation via cargo
  -h, --help               Show this help

ENVIRONMENT:
  SKILLTERM_INSTALL_DIR    Override install directory
  SKILLTERM_VERSION        Override version to install

Examples:
  # Install latest version
  curl -fsSL https://raw.githubusercontent.com/claudeskillspro/skillterm/main/scripts/install.sh | sh

  # Install specific version
  curl -fsSL https://raw.githubusercontent.com/claudeskillspro/skillterm/main/scripts/install.sh | sh -s -- -v v0.2.0

  # Install to custom directory
  curl -fsSL https://raw.githubusercontent.com/claudeskillspro/skillterm/main/scripts/install.sh | sh -s -- -d /usr/local/bin
EOF
}

# Main
main() {
    local version=""
    local force=false
    local skip_path_check=false
    local use_cargo=false

    # Parse arguments
    while [ $# -gt 0 ]; do
        case "$1" in
            -v|--version)
                version="$2"
                shift 2
                ;;
            -d|--dir)
                INSTALL_DIR="$2"
                shift 2
                ;;
            -f|--force)
                force=true
                shift
                ;;
            --skip-path-check)
                skip_path_check=true
                shift
                ;;
            --cargo)
                use_cargo=true
                shift
                ;;
            -h|--help)
                usage
                exit 0
                ;;
            *)
                error "Unknown option: $1"
                usage
                exit 1
                ;;
        esac
    done

    echo ""
    echo "  ┌─────────────────────────────────────┐"
    echo "  │     Skillterm Installer             │"
    echo "  │     AI-powered CLI skills           │"
    echo "  └─────────────────────────────────────┘"
    echo ""

    # Check if already installed
    if [ "$force" = false ] && command -v skillterm >/dev/null 2>&1; then
        local current_version
        current_version=$(skillterm --version 2>/dev/null | head -1 || echo "unknown")
        info "skillterm is already installed: $current_version"
        echo "Use --force to reinstall"
        exit 0
    fi

    check_dependencies

    local platform arch
    platform="$(detect_platform)"
    arch="$(detect_arch)"

    info "Platform: $platform, Architecture: $arch"
    info "Install directory: $INSTALL_DIR"

    # Force cargo installation if requested
    if [ "$use_cargo" = true ]; then
        install_via_cargo
        exit 0
    fi

    # Get version (allow override via env var or argument)
    version="${version:-${SKILLTERM_VERSION:-}}"
    if [ -z "$version" ]; then
        step "Fetching latest version..."
        version=$(get_latest_version) || {
            warn "Could not determine latest version"
            install_via_cargo
            exit 0
        }
    fi

    info "Version: $version"

    # Try binary download first
    if download_binary "$version" "$platform" "$arch"; then
        info "Successfully installed skillterm to $INSTALL_DIR/skillterm"
    else
        warn "Binary download failed, falling back to cargo"
        install_via_cargo
    fi

    # Check PATH
    if [ "$skip_path_check" = false ]; then
        check_path || true
    fi

    # Verify installation
    echo ""
    if command -v skillterm >/dev/null 2>&1; then
        info "Installation complete!"
        skillterm --version
    elif [ -x "$INSTALL_DIR/skillterm" ]; then
        info "Installation complete!"
        "$INSTALL_DIR/skillterm" --version
        echo ""
        warn "Note: You may need to restart your shell or update PATH"
    else
        warn "Installation may have issues - binary not found"
    fi

    print_shell_setup
}

main "$@"
