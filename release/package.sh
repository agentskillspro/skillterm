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
#       Archives are reproducible: entry order, timestamps (SOURCE_DATE_EPOCH,
#       default: HEAD's commit time), owners and modes are fixed, so the same
#       binary always gives the same archive bytes and checksum.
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
#   release/package.sh release-upload <tag> <dir>
#       Upload every file in <dir> to the existing GitHub release <tag>
#       without ever replacing an asset: one that is already there must have
#       the same sha256 (it is then skipped), otherwise this fails. Needs `gh`
#       and GH_TOKEN.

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

warn() {
    echo "package.sh: warning: $*" >&2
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

# Timestamp written into archives: SOURCE_DATE_EPOCH (the release workflow
# sets it to the tagged commit's time), else HEAD's commit time. Clamped to
# 1980-01-01, the earliest time a zip entry can hold.
source_date_epoch() {
    local epoch="${SOURCE_DATE_EPOCH:-}"
    if [ -z "$epoch" ]; then
        epoch="$(git -C "$ROOT" log -1 --format=%ct 2>/dev/null || true)"
        epoch="${epoch:-315532800}"
    fi
    case "$epoch" in
        *[!0-9]*) die "SOURCE_DATE_EPOCH must be a Unix timestamp (got '$epoch')" ;;
    esac
    [ "$epoch" -ge 315532800 ] || epoch=315532800
    echo "$epoch"
}

# set_mtime <epoch> <file>... (works with GNU and BSD date/touch).
set_mtime() {
    local epoch="$1" stamp
    shift
    stamp="$(date -u -d "@$epoch" +%Y%m%d%H%M.%S 2>/dev/null || date -u -r "$epoch" +%Y%m%d%H%M.%S)"
    TZ=UTC touch -t "$stamp" "$@"
}

# GNU tar: `tar` on Linux and Git Bash, `gtar` (brew install gnu-tar) on macOS.
gnu_tar() {
    local t
    for t in tar gtar; do
        if command -v "$t" >/dev/null 2>&1 && "$t" --version 2>/dev/null | grep -q 'GNU tar'; then
            echo "$t"
            return 0
        fi
    done
    return 1
}

# A Python that can write zips (python3, or `python` on Windows runners).
zip_python() {
    local p
    for p in python3 python; do
        if command -v "$p" >/dev/null 2>&1 && "$p" -c 'import zipfile, zlib' >/dev/null 2>&1; then
            echo "$p"
            return 0
        fi
    done
    return 1
}

# make_tar_gz <out-file> <epoch> <stage-dir> <file>...
make_tar_gz() {
    local out="$1" epoch="$2" stage="$3" tar_bin
    shift 3
    if tar_bin="$(gnu_tar)"; then
        (cd "$stage" && "$tar_bin" --format=gnu --sort=name --mtime="@$epoch" \
            --owner=0 --group=0 --numeric-owner -cf - "$@") | gzip -n -9 >"$out"
    else
        warn "GNU tar not found (macOS: brew install gnu-tar); $(basename "$out") is not byte-reproducible"
        (cd "$stage" && COPYFILE_DISABLE=1 tar -cf - "$@") | gzip -n -9 >"$out"
    fi
}

# make_zip <out-file> <epoch> <stage-dir> <file>...
make_zip() {
    local out="$1" epoch="$2" stage="$3" py
    shift 3
    if command -v zip >/dev/null 2>&1; then
        # -X: no extra fields (uid/gid, extended timestamps). Zip entries hold
        # DOS local time, so pin the time zone.
        (cd "$stage" && TZ=UTC zip -q -X -D -9 "$out" "$@")
    elif py="$(zip_python)"; then
        (cd "$stage" && "$py" -I - "$out" "$epoch" "$@") <<'PY'
import sys, time, zipfile

out, epoch, files = sys.argv[1], int(sys.argv[2]), sys.argv[3:]
stamp = time.gmtime(max(epoch, 315532800))[:6]
with zipfile.ZipFile(out, "w") as z:
    for name in files:
        info = zipfile.ZipInfo(name, date_time=stamp)
        info.create_system = 3  # Unix, so the mode below is kept
        mode = 0o755 if name.endswith(".exe") else 0o644
        info.external_attr = (0o100000 | mode) << 16
        info.compress_type = zipfile.ZIP_DEFLATED
        with open(name, "rb") as f:
            z.writestr(info, f.read(), compresslevel=9)
PY
    elif command -v 7z >/dev/null 2>&1; then
        warn "neither zip nor python found; $(basename "$out") is not byte-reproducible"
        (cd "$stage" && 7z a -tzip -bd "$out" "$@" >/dev/null)
    else
        die "need zip, python or 7z to create $(basename "$out")"
    fi
}

cmd_archive() {
    [ $# -eq 4 ] || die "usage: archive <version> <target> <binary> <out-dir>"
    local version="$1" target="$2" binary="$3" out="$4"
    [ -f "$binary" ] || die "binary not found: $binary"
    mkdir -p "$out"
    out="$(cd "$out" && pwd)"

    local name ext stage bin_name epoch
    name="$(archive_name "$version" "$target")"
    ext="$(ext_for "$target")"
    bin_name="skillterm"
    [ "$ext" = zip ] && bin_name="skillterm.exe"
    epoch="$(source_date_epoch)"

    # Fixed names, order, modes, owners and mtimes: rebuilding from the same
    # binary gives the same bytes. (Published assets are never replaced; see
    # cmd_release_upload.)
    stage="$(mktemp -d)"
    cp "$binary" "$stage/$bin_name"
    cp "$ROOT/LICENSE" "$stage/LICENSE"
    cp "$ROOT/README.md" "$stage/README.md"
    chmod 0755 "$stage/$bin_name"
    chmod 0644 "$stage/LICENSE" "$stage/README.md"
    set_mtime "$epoch" "$stage/$bin_name" "$stage/LICENSE" "$stage/README.md"

    rm -f "$out/$name" "$out/$name.sha256"
    if [ "$ext" = zip ]; then
        make_zip "$out/$name" "$epoch" "$stage" "$bin_name" LICENSE README.md
    else
        # Flat archive: `skillterm` at the top level (Homebrew, install.sh and
        # the npm packaging all rely on this layout).
        make_tar_gz "$out/$name" "$epoch" "$stage" "$bin_name" LICENSE README.md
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

# Release assets are immutable once uploaded: package registries never replace
# a published version, and users, install scripts and the Homebrew formula
# pin these checksums. An asset that already exists is compared, never
# replaced.
cmd_release_upload() {
    [ $# -eq 2 ] || die "usage: release-upload <tag> <dir>"
    local tag="$1" dir="$2"
    command -v gh >/dev/null 2>&1 || die "release-upload needs the GitHub CLI (gh)"
    [ -d "$dir" ] || die "not a directory: $dir"

    # "<name> <state> <digest>" for each asset already on the release.
    local existing
    existing="$(gh release view "$tag" --json assets \
        --jq '.assets[] | [.name, (.state // "uploaded"), (.digest // "-")] | @tsv')" ||
        die "cannot read release $tag"

    local tmp file name state digest want have bad=0 uploads=()
    tmp="$(mktemp -d)"
    for file in "$dir"/*; do
        [ -f "$file" ] || continue
        name="$(basename "$file")"
        state="$(awk -F'\t' -v n="$name" '$1 == n { print $2; exit }' <<<"$existing")"
        digest="$(awk -F'\t' -v n="$name" '$1 == n { print $3; exit }' <<<"$existing")"
        if [ -z "$state" ]; then
            uploads+=("$file")
            continue
        fi
        if [ "$state" != uploaded ]; then
            # An upload that never completed was never downloadable.
            echo "release-upload: $name: incomplete upload (state $state); replacing it" >&2
            gh release delete-asset "$tag" "$name" --yes
            uploads+=("$file")
            continue
        fi
        want="$(sha256_of "$file")"
        case "$digest" in
            sha256:*) have="${digest#sha256:}" ;;
            *)
                gh release download "$tag" --pattern "$name" --dir "$tmp"
                have="$(sha256_of "$tmp/$name")"
                ;;
        esac
        if [ "$have" = "$want" ]; then
            echo "release-upload: $name: already on $tag with the same sha256; skipping"
        else
            echo "::error::$name on release $tag has sha256 $have but the new build has $want" >&2
            bad=1
        fi
    done
    rm -rf "$tmp"

    if [ "$bad" -ne 0 ]; then
        die "bytes changed for an existing version: release $tag already has different assets. Published assets are never replaced; cut a new version (see RELEASING.md)."
    fi
    if [ "${#uploads[@]}" -gt 0 ]; then
        # No --clobber: if an asset with the same name appeared meanwhile,
        # gh fails instead of overwriting it.
        gh release upload "$tag" "${uploads[@]}"
        printf 'release-upload: uploaded %s\n' "${uploads[@]##*/}"
    fi
}

main() {
    [ $# -ge 1 ] || die "usage: package.sh <targets|archive|formula|npm-platform|sync-versions|check-versions|workspace-version|notes|release-upload> ..."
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
        release-upload) cmd_release_upload "$@" ;;
        *) die "unknown command: $cmd" ;;
    esac
}

main "$@"
