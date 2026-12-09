#!/bin/bash
# Stand-in for Claude Code in the demo container. It replays responses that
# Claude Code returned during real runs (demo/fixtures), with shorter delays.
set -euo pipefail
input=$(cat)
fixtures=/demo/fixtures

# shellcheck disable=SC2016 # literal backticks in the prompt
if grep -q 'Create a skill for `jq`' <<<"$input"; then
  sleep 6
  response=""
  for f in SKILL.md references/examples.md references/filters.md references/options.md references/troubleshooting.md; do
    response+="=== FILE: $f ==="$'\n'"$(cat "$fixtures/jq/$f")"$'\n'"=== END FILE ==="$'\n'
  done
  jq -n --arg r "$response" \
    '{type:"result",subtype:"success",is_error:false,result:$r,total_cost_usd:0.791,modelUsage:{"claude-opus-5-5":{}}}'
  exit 0
fi

request=$(grep -o 'Request: .*' <<<"$input" | head -1 | sed 's/^Request: //')
answer=$(awk -F'\t' -v q="$request" '$1 == q { print $2 }' "$fixtures/assist.tsv")
sleep 1.2
jq -n --arg r "${answer:-echo 'no recorded answer'}" \
  '{type:"result",subtype:"success",is_error:false,result:$r,modelUsage:{"claude-haiku-4-5":{}}}'
