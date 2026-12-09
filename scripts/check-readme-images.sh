#!/usr/bin/env bash
# Fail if any README references an image that doesn't exist.
#
# Images hosted in this repository (raw.githubusercontent.com/agentskillspro/
# skillterm/main/<path>, or relative paths) must exist as files. External
# images (badges) are fetched only when CHECK_EXTERNAL=1.
set -euo pipefail
cd "$(dirname "$0")/.."
raw_prefix="https://raw.githubusercontent.com/agentskillspro/skillterm/main/"
status=0
while IFS= read -r readme; do
  while IFS= read -r url; do
    case "$url" in
      "$raw_prefix"*)
        path=${url#"$raw_prefix"}
        if [ -f "$path" ]; then echo "ok      $readme -> $path"; else echo "MISSING $readme -> $path"; status=1; fi
        ;;
      http://* | https://*)
        if [ "${CHECK_EXTERNAL:-0}" = 1 ]; then
          code=$(curl -s -o /dev/null -w '%{http_code}' -L --max-time 15 "$url" || echo 000)
          if [ "$code" = 200 ]; then echo "ok      $readme -> $url"; else echo "BROKEN  $readme -> $url ($code)"; status=1; fi
        fi
        ;;
      *)
        dir=$(dirname "$readme")
        if [ -f "$dir/$url" ]; then echo "ok      $readme -> $url"; else echo "MISSING $readme -> $url"; status=1; fi
        ;;
    esac
  done < <(grep -oE '!\[[^]]*\]\([^)]+\)' "$readme" | sed -E 's/.*\]\(([^) ]+).*/\1/')
done < <(git ls-files '*README.md')
exit $status
