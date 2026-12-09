#!/usr/bin/env bash
# Packaging helpers shared by .github/workflows/release.yml and release/release.sh,
# so archive names, checksums, the Homebrew formula and the npm platform
# packages are produced the same way in CI and on a laptop.
#
#   release/package.sh targets
#       Print the release targets, one per line.
#   release/package.sh archive <version> <target> <binary> <out-dir>
#       Create skillterm-<version>-<target>.tar.gz (.zip on Windows) containing
#       the binary, LICENSE and README.md, plus a .sha256 file next to it.
#   release/package.sh formula <version> <dist-dir> <out-file>
#       Render packages/homebrew/skillterm.rb.tmpl with real checksums.
#   release/package.sh npm-platform <version> <dist-dir> <out-dir>
#       Create one npm package per target archive found in <dist-dir>:
#       <out-dir>/skillterm-<os>-<cpu>/{package.json,bin/skillterm[.exe]}.
#   release/package.sh sync-versions <version>
#       Write <version> into the npm, PyPI and RubyGems package manifests.
#   release/package.sh check-versions [<version>]
#       Fail unless every package manifest carries <version> (default: the
#       workspace version from Cargo.toml).
#   release/package.sh workspace-version
#       Print the workspace version from Cargo.toml.
#   release/package.sh notes <version>
#       Print the CHANGELOG.md section for <version> (empty if none).

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO="agentskillspro/skillterm"
NPM_SCOPE="@agentskillspro"

# The single source of truth for what gets built. Linux uses static musl
# binaries so one archive works on every distribution (glibc or musl).
TARGETS=(
    x86_64-unknown-linux-musl
    aarch64-unknown-linux-musl
    x86_64-apple-darwin
    aarch64-apple-darwin
    x86_64-pc-windows-msvc
)

die() {
    echo "package.sh: $*" >&2
    exit 1
}

# Archive extension for a target.
ext_for() {
    case "$1" in
        *-windows-*) echo zip ;;
        *) echo tar.gz ;;
    esac
}

# npm "<os> <cpu>" for a target (Node's process.platform / process.arch).
npm_platform_for() {
    case "$1" in
        x86_64-unknown-linux-musl) echo "linux x64" ;;
        aarch64-unknown-linux-musl) echo "linux arm64" ;;
        x86_64-apple-darwin) echo "darwin x64" ;;
        aarch64-apple-darwin) echo "darwin arm64" ;;
        x86_64-pc-windows-msvc) echo "win32 x64" ;;
        *) return 1 ;;
    esac
}

archive_name() {
    local version="$1" target="$2"
    echo "skillterm-${version}-${target}.$(ext_for "$target")"
}

sha256_of() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{print $1}'
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | awk '{print $1}'
    else
        die "need sha256sum or shasum"
    fi
}

cmd_targets() {
    printf '%s\n' "${TARGETS[@]}"
}

cmd_archive() {
    [ $# -eq 4 ] || die "usage: archive <version> <target> <binary> <out-dir>"
    local version="$1" target="$2" binary="$3" out="$4"
    [ -f "$binary" ] || die "binary not found: $binary"
    mkdir -p "$out"
    out="$(cd "$out" && pwd)"

    local name ext stage bin_name
    name="$(archive_name "$version" "$target")"
    ext="$(ext_for "$target")"
    bin_name="skillterm"
    [ "$ext" = zip ] && bin_name="skillterm.exe"

    stage="$(mktemp -d)"
    cp "$binary" "$stage/$bin_name"
    chmod 0755 "$stage/$bin_name"
    cp "$ROOT/LICENSE" "$stage/LICENSE"
    cp "$ROOT/README.md" "$stage/README.md"

    rm -f "$out/$name" "$out/$name.sha256"
    if [ "$ext" = zip ]; then
        if command -v zip >/dev/null 2>&1; then
            (cd "$stage" && zip -q -X "$out/$name" "$bin_name" LICENSE README.md)
        elif command -v 7z >/dev/null 2>&1; then
            (cd "$stage" && 7z a -tzip -bd "$out/$name" "$bin_name" LICENSE README.md >/dev/null)
        else
            die "need zip or 7z to create $name"
        fi
    else
        # Flat archive: `skillterm` at the top level (Homebrew, install.sh and
        # the npm packaging all rely on this layout).
        tar -C "$stage" -czf "$out/$name" "$bin_name" LICENSE README.md
    fi

    rm -rf "$stage"

    # sha256sum format: "<hex>  <file name>".
    printf '%s  %s\n' "$(sha256_of "$out/$name")" "$name" >"$out/$name.sha256"
    echo "$out/$name"
}

# Read the hex digest for a target's archive from its .sha256 file.
checksum_for() {
    local version="$1" target="$2" dist="$3" file
    file="$dist/$(archive_name "$version" "$target").sha256"
    [ -f "$file" ] || die "missing checksum file: $file"
    awk '{print $1; exit}' "$file"
}

checksum_or_zero() {
    if [ "${ALLOW_MISSING:-0}" = 1 ] && [ ! -f "$3/$(archive_name "$1" "$2").sha256" ]; then
        echo "formula: no archive for $2; using a zero checksum (local dry run only)" >&2
        printf '%064d\n' 0
    else
        checksum_for "$@"
    fi
}

cmd_formula() {
    [ $# -eq 3 ] || die "usage: formula <version> <dist-dir> <out-file>"
    local version="$1" dist="$2" out="$3"
    local tmpl="$ROOT/packages/homebrew/skillterm.rb.tmpl"
    [ -f "$tmpl" ] || die "missing $tmpl"

    # ALLOW_MISSING=1 (used by release.sh for local dry runs, which only build
    # the host target) writes an all-zero checksum for missing archives. CI
    # never sets it, so a published formula always has real checksums.
    local mac_arm mac_x64 linux_arm linux_x64
    mac_arm="$(checksum_or_zero "$version" aarch64-apple-darwin "$dist")"
    mac_x64="$(checksum_or_zero "$version" x86_64-apple-darwin "$dist")"
    linux_arm="$(checksum_or_zero "$version" aarch64-unknown-linux-musl "$dist")"
    linux_x64="$(checksum_or_zero "$version" x86_64-unknown-linux-musl "$dist")"

    mkdir -p "$(dirname "$out")"
    sed -e "s|@VERSION@|${version}|g" \
        -e "s|@REPO@|${REPO}|g" \
        -e "s|@SHA256_DARWIN_ARM64@|${mac_arm}|g" \
        -e "s|@SHA256_DARWIN_X64@|${mac_x64}|g" \
        -e "s|@SHA256_LINUX_ARM64@|${linux_arm}|g" \
        -e "s|@SHA256_LINUX_X64@|${linux_x64}|g" \
        "$tmpl" >"$out"
    if grep -q '@[A-Z0-9_]*@' "$out"; then
        die "unrendered placeholders left in $out"
    fi
    echo "$out"
}

cmd_npm_platform() {
    [ $# -eq 3 ] || die "usage: npm-platform <version> <dist-dir> <out-dir>"
    local version="$1" dist="$2" out="$3"
    local tmpl="$ROOT/packages/npm/package.json.tmpl"
    [ -f "$tmpl" ] || die "missing $tmpl"
    mkdir -p "$out"

    local target archive os cpu pkg_dir bin_name count=0
    for target in "${TARGETS[@]}"; do
        archive="$dist/$(archive_name "$version" "$target")"
        if [ ! -f "$archive" ]; then
            echo "npm-platform: no archive for $target, skipping" >&2
            continue
        fi
        read -r os cpu <<<"$(npm_platform_for "$target")"
        pkg_dir="$out/skillterm-${os}-${cpu}"
        bin_name="skillterm"
        [ "$os" = win32 ] && bin_name="skillterm.exe"

        rm -rf "$pkg_dir"
        mkdir -p "$pkg_dir/bin"
        if [ "$(ext_for "$target")" = zip ]; then
            unzip -q -o "$archive" "$bin_name" -d "$pkg_dir/bin"
        else
            tar -xzf "$archive" -C "$pkg_dir/bin" "$bin_name"
        fi
        chmod 0755 "$pkg_dir/bin/$bin_name"
        cp "$ROOT/LICENSE" "$pkg_dir/LICENSE"

        sed -e "s|\${PKG_NAME}|${NPM_SCOPE}/skillterm-${os}-${cpu}|g" \
            -e "s|\${PKG_VERSION}|${version}|g" \
            -e "s|\${PKG_OS}|${os}|g" \
            -e "s|\${PKG_ARCH}|${cpu}|g" \
            -e "s|\${PKG_TARGET}|${target}|g" \
            "$tmpl" >"$pkg_dir/package.json"
        # shellcheck disable=SC2016 # backticks are Markdown, not command substitution
        printf '# %s/skillterm-%s-%s\n\nThe `skillterm` binary for %s-%s (%s).\nInstall [`%s/skillterm`](https://www.npmjs.com/package/%s/skillterm) instead; it picks the right one.\n' \
            "$NPM_SCOPE" "$os" "$cpu" "$os" "$cpu" "$target" "$NPM_SCOPE" "$NPM_SCOPE" >"$pkg_dir/README.md"
        echo "$pkg_dir"
        count=$((count + 1))
    done
    [ "$count" -gt 0 ] || die "no archives found in $dist"
}

cmd_sync_versions() {
    [ $# -eq 1 ] || die "usage: sync-versions <version>"
    local v="$1"
    local npm_pkg="$ROOT/packages/npm/skillterm/package.json"
    local gemspec="$ROOT/packages/rubygems/skillterm.gemspec"
    local gemlib="$ROOT/packages/rubygems/lib/skillterm.rb"
    local pyinit="$ROOT/packages/pypi/python/skillterm/__init__.py"

    # npm: package version and every optionalDependency pin.
    node -e '
        const fs = require("fs");
        const [file, v] = process.argv.slice(1);
        const p = JSON.parse(fs.readFileSync(file, "utf8"));
        p.version = v;
        for (const k of Object.keys(p.optionalDependencies || {})) p.optionalDependencies[k] = v;
        fs.writeFileSync(file, JSON.stringify(p, null, 2) + "\n");
    ' "$npm_pkg" "$v"

    # RubyGems and the Python shim. (PyPI takes its version from Cargo.toml.)
    sed -i.bak -E "s/^(  spec\.version = )\"[^\"]*\"/\1\"${v}\"/" "$gemspec" && rm -f "$gemspec.bak"
    sed -i.bak -E "s/^(  VERSION = )\"[^\"]*\"/\1\"${v}\"/" "$gemlib" && rm -f "$gemlib.bak"
    sed -i.bak -E "s/^__version__ = \"[^\"]*\"/__version__ = \"${v}\"/" "$pyinit" && rm -f "$pyinit.bak"
}

cmd_workspace_version() {
    # First `version = "..."` at the start of a line is [workspace.package].
    sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -n 1
}

cmd_check_versions() {
    local v="${1:-$(cmd_workspace_version)}" bad=0 got
    check() {
        if [ "$2" != "$v" ]; then
            echo "version mismatch: $1 has '$2', expected '$v'" >&2
            bad=1
        fi
    }
    check Cargo.toml "$(cmd_workspace_version)"
    got="$(node -p 'require(process.argv[1]).version' "$ROOT/packages/npm/skillterm/package.json")"
    check packages/npm/skillterm/package.json "$got"
    while read -r dep; do
        check "packages/npm/skillterm/package.json optionalDependencies" "$dep"
    done < <(node -e '
        const p = require(process.argv[1]);
        for (const v of Object.values(p.optionalDependencies || {})) console.log(v);
    ' "$ROOT/packages/npm/skillterm/package.json")
    got="$(sed -n 's/^  spec\.version = "\(.*\)"/\1/p' "$ROOT/packages/rubygems/skillterm.gemspec")"
    check packages/rubygems/skillterm.gemspec "$got"
    got="$(sed -n 's/^  VERSION = "\(.*\)"/\1/p' "$ROOT/packages/rubygems/lib/skillterm.rb")"
    check packages/rubygems/lib/skillterm.rb "$got"
    got="$(sed -n 's/^__version__ = "\(.*\)"/\1/p' "$ROOT/packages/pypi/python/skillterm/__init__.py")"
    check packages/pypi/python/skillterm/__init__.py "$got"
    [ "$bad" -eq 0 ] || die "run: release/package.sh sync-versions $v"
    echo "all package versions are $v"
}

cmd_notes() {
    [ $# -eq 1 ] || die "usage: notes <version>"
    awk -v v="$1" '
        index($0, "## [" v "]") == 1 { found = 1; next }
        found && /^## \[/ { exit }
        found { print }
    ' "$ROOT/CHANGELOG.md"
}

main() {
    [ $# -ge 1 ] || die "usage: package.sh <targets|archive|formula|npm-platform|sync-versions|check-versions|workspace-version|notes> ..."
    local cmd="$1"
    shift
    case "$cmd" in
        targets) cmd_targets "$@" ;;
        archive) cmd_archive "$@" ;;
        formula) cmd_formula "$@" ;;
        npm-platform) cmd_npm_platform "$@" ;;
        sync-versions) cmd_sync_versions "$@" ;;
        check-versions) cmd_check_versions "$@" ;;
        workspace-version) cmd_workspace_version ;;
        notes) cmd_notes "$@" ;;
        *) die "unknown command: $cmd" ;;
    esac
}

main "$@"
