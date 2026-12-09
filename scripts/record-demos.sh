#!/usr/bin/env bash
# Render the README/website recordings with VHS inside Docker.
#
#   scripts/record-demos.sh [scene...]     # default: every tape in demo/tapes
#
# Output: demo/out/<scene>.{gif,webm,mp4,png}. The demo container replays
# responses Claude Code produced in real runs (demo/fixtures) so recordings are
# reproducible and free; the registry is a local checkout of
# skillterm-registry (override with SKILLTERM_REGISTRY_DIR).
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
registry=${SKILLTERM_REGISTRY_DIR:-$root/../skillterm-registry}
[ -f "$registry/index.json" ] || { echo "no index.json in $registry (run scripts/registry.py build there)" >&2; exit 1; }

cargo build --release -p skillterm --manifest-path "$root/Cargo.toml"

ctx=$(mktemp -d)
trap 'rm -rf "$ctx"' EXIT
cp -r "$root/demo/Dockerfile" "$root/demo/claude-replay.sh" "$root/demo/zshrc" "$root/demo/config.toml" "$root/demo/fixtures" "$ctx/"
cp "$root/target/release/skillterm" "$ctx/"
docker build -q -t skillterm-demo "$ctx" >/dev/null

mkdir -p "$root/demo/out"
if [ $# -eq 0 ]; then
  for tape in "$root"/demo/tapes/*.tape; do
    name=$(basename "$tape" .tape)
    [ "$name" = settings ] || set -- "$@" "$name"
  done
fi
for scene in "$@"; do
  echo "recording $scene"
  docker run --rm \
    -v "$root/demo/tapes:/demo/tapes:ro" \
    -v "$root/demo/out:/out" \
    -v "$registry:/srv/skillterm-registry:ro" \
    skillterm-demo "/demo/tapes/$scene.tape" >/dev/null
done
docker run --rm -v "$root/demo/out:/out" alpine:3 chown -R "$(id -u):$(id -g)" /out
ls -la "$root/demo/out"
