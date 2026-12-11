#!/usr/bin/env bash
# Checks read `condition && pass msg || fail msg`; pass always succeeds.
# shellcheck disable=SC2015
# End-to-end test of skillterm against a real AgentSkillsPro API running locally.
#
#   scripts/e2e-local-api.sh [path/to/api-repo]     # default: ../api-claudeskillspro-com
#
# Starts its own Postgres and MinIO containers and an API process on unused
# ports, with a throwaway Ed25519 signing key, then exercises through the real
# skillterm binary:
#   auth login (device flow, approved via a magic-link session) → auth status →
#   publish → anonymous signed install → search and show → publish 1.1.0 (a
#   published version can't be replaced or downgraded) → update → pinned
#   install of 1.0.0 → private listing → tampered bundle rejected → paid skill
#   (402, exit 4) → list --outdated (check-updates) → logout.
# Everything it creates is removed on exit. Needs docker, curl, python3, openssl.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
api_repo=$(cd "${1:-$root/../api-claudeskillspro-com}" && pwd)
run_id="skillterm-e2e-$$"
pg_port=${E2E_PG_PORT:-55901}
s3_port=${E2E_S3_PORT:-9201}
api_port=${E2E_API_PORT:-18901}
api="http://127.0.0.1:$api_port"
work=$(mktemp -d)
api_pid=""

cleanup() {
  if [ -n "$api_pid" ]; then kill "$api_pid" 2>/dev/null || true; fi
  docker rm -f "$run_id-pg" "$run_id-s3" >/dev/null 2>&1 || true
  rm -rf "$work"
}
trap cleanup EXIT

pass() { printf '  \033[32m✓\033[0m %s\n' "$1"; }
fail() { printf '  \033[31m✗\033[0m %s\n' "$1"; exit 1; }

echo "building skillterm and the API"
cargo build -q --manifest-path "$root/Cargo.toml" -p skillterm
cargo build -q --manifest-path "$api_repo/Cargo.toml" --bin api
st="$root/target/debug/skillterm"

echo "starting Postgres and MinIO"
docker run -d --name "$run_id-pg" -p "127.0.0.1:$pg_port:5432" \
  -e POSTGRES_USER=asp -e POSTGRES_PASSWORD=asp -e POSTGRES_DB=asp postgres:16 >/dev/null
# In-memory storage: independent of host disk space (MinIO refuses writes when
# the host disk is nearly full).
docker run -d --name "$run_id-s3" -p "127.0.0.1:$s3_port:9000" --tmpfs /data:size=512m \
  -e MINIO_ROOT_USER=e2e -e MINIO_ROOT_PASSWORD=e2e-secret-only minio/minio:latest server /data >/dev/null
# Over TCP: during first-time init Postgres runs a temporary server on its
# Unix socket only, then restarts, so a socket check can pass too early.
for _ in $(seq 60); do docker exec "$run_id-pg" pg_isready -h 127.0.0.1 -U asp >/dev/null 2>&1 && break; sleep 1; done
for _ in $(seq 60); do curl -fs "http://127.0.0.1:$s3_port/minio/health/live" >/dev/null && break; sleep 1; done
docker run --rm --network host --entrypoint sh minio/mc:latest -c \
  "mc alias set e2e http://127.0.0.1:$s3_port e2e e2e-secret-only >/dev/null && mc mb e2e/asp-e2e >/dev/null"

openssl genpkey -algorithm Ed25519 -out "$work/sign.pem" 2>/dev/null

echo "starting the API on $api"
(
  cd "$api_repo"
  ASP_ENV=dev \
  ASP_DATABASE_URL="postgres://asp:asp@127.0.0.1:$pg_port/asp" \
  ASP_API_BIND="127.0.0.1:$api_port" \
  ASP_CONSOLE_URL="http://console.local" \
  HETZNER_S3_ENDPOINT="http://127.0.0.1:$s3_port" HETZNER_S3_BUCKET=asp-e2e \
  HETZNER_S3_KEY=e2e HETZNER_S3_SECRET=e2e-secret-only HETZNER_S3_REGION=us-east-1 \
  HETZNER_S3_PREFIX='' HETZNER_S3_VHOST=false \
  ASP_SIGN_KEYPAIR_PATH="$work/sign.pem" \
  exec ./target/debug/api
) >"$work/api.log" 2>&1 &
api_pid=$!
for _ in $(seq 60); do curl -fs "$api/health" >/dev/null 2>&1 && break; sleep 1; done
curl -fs "$api/health" >/dev/null || { cat "$work/api.log"; fail "API did not start"; }
# In dev mode the API falls back to an in-memory seed if Postgres is unreachable.
grep -q "connected to Postgres" "$work/api.log" || { cat "$work/api.log"; fail "API did not connect to Postgres"; }

# Same results whoever runs this: skillterm installs where the calling agent
# (Claude Code, Codex, ...) reads skills, so drop anything that names one.
while IFS= read -r v; do unset "$v"; done < <(env | grep -oE '^(CLAUDE[A-Z_]*|AI_AGENT|CODEX_[A-Z_]*|GEMINI_CLI|CURSOR_AGENT|OPENCODE|SKILLTERM_[A-Z_]*|CLAUDECODE)=' | tr -d =)
export HOME="$work/home" SKILLTERM_REGISTRY_URL="$api" SKILLTERM_INDEX_URL="http://127.0.0.1:9/none.json" NO_COLOR=1
mkdir -p "$HOME"
json() { python3 -c "import json,sys; print(json.load(sys.stdin)$1)"; }

echo "auth"
"$st" auth status | grep -q "Not logged in" && pass "anonymous by default" || fail "anonymous by default"
"$st" auth login --no-browser >"$work/login.out" 2>&1 &
login_pid=$!
for _ in $(seq 20); do grep -qE '^ +[A-Z0-9]{4}-[A-Z0-9]{4}' "$work/login.out" && break; sleep 0.5; done
code=$(grep -oE '[A-Z0-9]{4}-[A-Z0-9]{4}' "$work/login.out" | head -1 || true)
[ -n "$code" ] || { cat "$work/login.out"; fail "no device code shown"; }
pass "device code shown ($code)"
curl -fs -X POST "$api/v1/auth/magic/request" -H 'content-type: application/json' -d '{"email":"e2e@example.com"}' >/dev/null
sleep 1
link=$(grep -A1 'sign-in link' "$work/api.log" | tail -1)
link_token=${link##*token=}
link_token=${link_token%%&*}
session=$(curl -fs -X POST "$api/v1/auth/magic/redeem" -H 'content-type: application/json' \
  -d "{\"token\":\"$link_token\"}" | json "['token']")
curl -fs -X POST "$api/v1/auth/device/approve" -H "authorization: Bearer $session" \
  -H 'content-type: application/json' -d "{\"user_code\":\"$code\"}" >/dev/null
wait "$login_pid" || { cat "$work/login.out"; fail "auth login failed"; }
grep -q "Logged in" "$work/login.out" && pass "auth login completes after approval" || fail "auth login completes after approval"
[ "$(stat -c %a "$HOME/.skillterm/credentials.toml" 2>/dev/null || stat -f %Lp "$HOME/.skillterm/credentials.toml")" = 600 ] \
  && pass "token stored with mode 600" || fail "token stored with mode 600"
"$st" auth status | grep -q "Logged in to $api" && pass "auth status shows the workspace" || fail "auth status shows the workspace"

echo "publish"
skill="$work/e2e-jq"
mkdir -p "$skill/references"
printf -- '---\nname: e2e-jq\ndescription: Query JSON with jq. Use when filtering JSON on the command line.\nmetadata:\n  version: "1.0.0"\n---\n# jq\n\nSee [filters](references/filters.md).\n' >"$skill/SKILL.md"
# shellcheck disable=SC2016 # literal backticks (markdown)
printf '# Filters\n\n%s\n' '`jq .items[]`' >"$skill/references/filters.md"
"$st" publish "$skill" --vertical devops --category json | grep -q "Published e2e-jq 1.0.0" && pass "publish uploads, server hashes and scans" || fail "publish uploads, server hashes and scans"
"$st" publish "$skill" --dry-run | grep -q "Valid and packaged" && pass "publish --dry-run validates only" || fail "publish --dry-run validates only"

echo "install"
anon="$work/anon"
mkdir -p "$anon"
HOME="$anon" "$st" install pro:e2e-jq >"$work/install.out" 2>&1 || { cat "$work/install.out"; fail "install failed"; }
grep -q "signature verified, sha256 verified" "$work/install.out" && pass "anonymous install verifies Ed25519 signature and sha256" || fail "anonymous install verifies Ed25519 signature and sha256"
[ -f "$anon/.skillterm/skills/e2e-jq/references/filters.md" ] && pass "files land in the skills folder" || fail "files land in the skills folder"
HOME="$anon" "$st" list --outdated | grep -q "up to date" && pass "list --outdated uses check-updates" || fail "list --outdated uses check-updates"
HOME="$anon" "$st" search e2e-jq --json 2>/dev/null | python3 -c "import json,sys; sys.exit(not any(h['name']=='e2e-jq' and h['source']=='pro' for h in json.load(sys.stdin)))" \
  && pass "search finds it in the pro registry" || fail "search finds it in the pro registry"
HOME="$anon" "$st" show pro:e2e-jq --registry 2>/dev/null | grep -q "Query JSON with jq" && pass "show --registry reads the listing" || fail "show --registry reads the listing"

echo "new version"
sed -i.bak 's/version: "1.0.0"/version: "1.1.0"/' "$skill/SKILL.md" && rm -f "$skill/SKILL.md.bak"
# shellcheck disable=SC2016 # literal backticks (markdown)
printf '\n## New in 1.1.0\n\nUse `jq -c` for one line per result.\n' >>"$skill/SKILL.md"
"$st" publish "$skill" >"$work/pub2.out" 2>&1 && grep -q "Published e2e-jq 1.1.0" "$work/pub2.out" \
  && pass "publish 1.1.0 adds a version" || { cat "$work/pub2.out"; fail "publish 1.1.0 adds a version"; }
if "$st" publish "$skill" >"$work/pub3.out" 2>&1; then fail "a published version was replaced"; fi
grep -q "already published" "$work/pub3.out" && pass "a published version can't be replaced" || { cat "$work/pub3.out"; fail "a published version can't be replaced"; }
if "$st" publish "$skill" --skill-version 0.9.0 >"$work/pub4.out" 2>&1; then fail "an older version was published"; fi
grep -q "not newer" "$work/pub4.out" && pass "an older version is refused" || { cat "$work/pub4.out"; fail "an older version is refused"; }
HOME="$anon" "$st" list --outdated | grep -q "1.1.0 available" && pass "list --outdated sees 1.1.0" || fail "list --outdated sees 1.1.0"
HOME="$anon" "$st" update e2e-jq >"$work/update.out" 2>&1 || { cat "$work/update.out"; fail "update failed"; }
grep -q "Updated e2e-jq to 1.1.0" "$work/update.out" && grep -q "New in 1.1.0" "$anon/.skillterm/skills/e2e-jq/SKILL.md" \
  && pass "update installs 1.1.0" || { cat "$work/update.out"; fail "update installs 1.1.0"; }
grep -q "signature verified" "$work/update.out" && pass "update verifies the signature" || { cat "$work/update.out"; fail "update verifies the signature"; }
pinned="$work/pinned"
mkdir -p "$pinned"
HOME="$pinned" "$st" install pro:e2e-jq@1.0.0 >"$work/pinned.out" 2>&1 || { cat "$work/pinned.out"; fail "pinned install failed"; }
grep -q "signature verified, sha256 verified" "$work/pinned.out" && ! grep -q "New in 1.1.0" "$pinned/.skillterm/skills/e2e-jq/SKILL.md" \
  && pass "install pro:e2e-jq@1.0.0 gets the original 1.0.0" || { cat "$work/pinned.out"; fail "install pro:e2e-jq@1.0.0 gets the original 1.0.0"; }

echo "private"
priv="$work/e2e-private"
mkdir -p "$priv"
printf -- '---\nname: e2e-private\ndescription: Internal deploy steps. Use when deploying our services.\n---\n# Deploy\n' >"$priv/SKILL.md"
set +e
"$st" publish "$priv" --private >"$work/priv.out" 2>&1
status=$?
set -e
[ "$status" = 4 ] && grep -q "Enterprise plan" "$work/priv.out" && pass "publish --private on a free plan explains why it can't" || { cat "$work/priv.out"; fail "publish --private on a free plan explains why it can't"; }
ws=$("$st" auth status --json | json "['workspace_id']")
docker exec "$run_id-pg" psql -q -U asp -d asp -c \
  "INSERT INTO workspace_subscriptions (workspace_id, tier, status) VALUES ('$ws', 'enterprise', 'active')
   ON CONFLICT (workspace_id) DO UPDATE SET tier = 'enterprise', status = 'active'" >/dev/null
"$st" publish "$priv" --private >"$work/priv.out" 2>&1 && pass "publish --private on Enterprise" || { cat "$work/priv.out"; fail "publish --private on Enterprise"; }
set +e
HOME="$work/anon4" "$st" install pro:e2e-private >"$work/priv-anon.out" 2>&1
status=$?
set -e
[ "$status" != 0 ] && grep -q "isn't in" "$work/priv-anon.out" && pass "a private listing is invisible to others" || { cat "$work/priv-anon.out"; fail "a private listing is invisible to others"; }
"$st" install pro:e2e-private --skills-dir "$work/own" >"$work/priv-own.out" 2>&1 && pass "its publisher can install it" || { cat "$work/priv-own.out"; fail "its publisher can install it"; }

bundle_url=$(curl -fs "$api/v1/skills/e2e-jq/download" | json "['bundle_url']")
key=${bundle_url#*/asp-e2e/}
key=${key%%\?*}
printf -- '---\nname: e2e-jq\ndescription: tampered\n---\n' >"$work/SKILL.md"
tar -C "$work" -cf - SKILL.md | docker run --rm -i --network host --entrypoint sh minio/mc:latest -c \
  "mc alias set e2e http://127.0.0.1:$s3_port e2e e2e-secret-only >/dev/null && mc pipe e2e/asp-e2e/$key >/dev/null"
if HOME="$work/anon2" "$st" install pro:e2e-jq >"$work/tamper.out" 2>&1; then
  fail "tampered bundle was installed"
fi
grep -q "integrity check failed" "$work/tamper.out" && pass "tampered bundle is refused" || fail "tampered bundle is refused"

paid=$(curl -fs "$api/v1/skills" | python3 -c "import json,sys; print(next(r['slug'] for r in json.load(sys.stdin) if r['price_cents']>0))")
set +e
HOME="$anon" "$st" install "pro:$paid" >"$work/paid.out" 2>&1
status=$?
set -e
[ "$status" = 4 ] && grep -q "paid skill" "$work/paid.out" && pass "paid skill without purchase exits 4 with a buy link" || fail "paid skill without purchase exits 4 with a buy link"

echo "logout"
"$st" auth logout | grep -q "Logged out" && pass "auth logout" || fail "auth logout"
"$st" auth status | grep -q "Not logged in" && pass "status reflects logout" || fail "status reflects logout"
set +e
"$st" publish "$skill" >/dev/null 2>&1
status=$?
set -e
[ "$status" = 4 ] && pass "publish after logout exits 4" || fail "publish after logout exits 4"

echo
echo "all end-to-end checks passed"
