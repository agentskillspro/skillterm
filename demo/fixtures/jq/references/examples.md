# jq Examples and Recipes

## Working with API Responses

```bash
# Pretty-print an API response
curl -s https://api.github.com/repos/jqlang/jq | jq .

# Pull a few fields into a compact summary
curl -s https://api.github.com/repos/jqlang/jq | jq '{name, stars: .stargazers_count, lang: .language}'

# List names from a paginated array response
curl -s "$URL" | jq -r '.items[].name'

# Fail the script if the response carries an error
curl -s "$URL" | jq -e '.error == null' > /dev/null || { echo "API error"; exit 1; }

# Capture a single value into a shell variable
id=$(curl -s "$URL" | jq -r '.data.id')
```

## Building Request Bodies

```bash
# Safe JSON body from shell variables (handles quotes/newlines in values)
body=$(jq -n --arg title "$TITLE" --arg text "$TEXT" --argjson draft false \
  '{title: $title, body: $text, draft: $draft}')
curl -s -X POST -H 'Content-Type: application/json' -d "$body" "$URL"

# Embed a whole file as a JSON string field
jq -n --rawfile script deploy.sh '{name: "deploy", script: $script}'

# Turn a list of args into a JSON array
jq -n --args '$ARGS.positional' alpha beta gamma
```

## Reporting and Aggregation

```bash
# Count items per status
jq 'group_by(.status) | map({status: .[0].status, count: length})' jobs.json

# Same, as an object {"done": 3, "failed": 1}
jq 'group_by(.status) | map({(.[0].status): length}) | add' jobs.json

# Top 5 by score
jq 'sort_by(.score) | reverse | .[:5]' results.json

# Sum and average
jq 'map(.bytes) | {total: add, avg: (add / length)}' files.json

# Distinct values of a field
jq '[.[].region] | unique' instances.json

# Table-like output for a terminal
jq -r '.[] | "\(.name)\t\(.status)\t\(.updated)"' services.json | column -t -s $'\t'
```

## JSON Lines / Logs

```bash
# Filter error-level records from NDJSON
jq -c 'select(.level == "error")' app.log

# Show only selected fields
jq -r '"\(.ts) \(.level) \(.msg)"' app.log

# Follow a growing log
tail -f app.log | jq --unbuffered -c 'select(.status >= 500)'

# Aggregate a whole file at once
jq -s 'group_by(.path) | map({path: .[0].path, hits: length}) | sort_by(.hits) | reverse' access.log

# Skip non-JSON lines mixed into a log: read raw, try to parse
jq -R 'try fromjson catch empty' mixed.log
```

## Config File Editing

```bash
# Set a nested value (creates intermediate objects)
tmp=$(mktemp) && jq '.server.port = 8080' config.json > "$tmp" && mv "$tmp" config.json

# Set from a variable, preserving type
tmp=$(mktemp) && jq --argjson p "$PORT" '.server.port = $p' config.json > "$tmp" && mv "$tmp" config.json

# Append to an array
jq --arg h "$HOST" '.hosts += [$h]' config.json

# Remove an entry from an array by field
jq --arg n "$NAME" 'del(.users[] | select(.name == $n))' config.json

# Overlay environment-specific settings (deep merge)
jq -s '.[0] * .[1]' base.json prod.json > merged.json

# Bump a version number
jq '.build |= . + 1' state.json

# Preview before writing
jq '.server.port = 8080' config.json | diff config.json -
```

## Shell Integration

```bash
# Loop over values safely (handles spaces; newlines need the NUL variant below)
jq -r '.[].name' list.json | while IFS= read -r name; do
  echo "processing $name"
done

# NUL-delimited for arbitrary content
jq --raw-output0 '.[].path' files.json | while IFS= read -r -d '' p; do
  printf 'file: %s\n' "$p"
done

# Loop over objects, one compact JSON per iteration
jq -c '.items[]' data.json | while IFS= read -r item; do
  id=$(jq -r '.id' <<< "$item")
  echo "$id"
done

# Export object as shell-style KEY=VALUE lines
jq -r 'to_entries[] | "\(.key)=\(.value)"' env.json

# Read an env var inside the program
jq -n '$ENV.HOME'
```

## Transforming Structure

```bash
# Array of objects -> lookup object keyed by id
jq 'map({(.id|tostring): .}) | add' items.json

# Object -> array of {name, value}
jq 'to_entries | map({name: .key, value})' obj.json

# Rename keys everywhere in a document
jq 'walk(if type == "object" then with_entries(.key |= ascii_downcase) else . end)' doc.json

# Remove all nulls from an object
jq 'map_values(select(. != null))' obj.json

# Strip a sensitive key at any depth
jq 'walk(if type == "object" then del(.password) else . end)' dump.json

# Flatten nested arrays
jq 'flatten' nested.json

# Parse a JSON string embedded in a field
jq '.payload | fromjson' event.json

# Re-encode a value as a JSON string field
jq '.payload |= tojson' event.json
```

## Text to JSON

```bash
# Lines -> JSON array
jq -R -s 'split("\n") | map(select(length > 0))' hosts.txt

# "key=value" lines -> object
jq -R -s 'split("\n") | map(select(length > 0) | split("=") | {key: .[0], value: .[1]}) | from_entries' app.env

# Escape an entire file as one JSON string
jq -R -s . notes.txt
```

## Validation and Inspection

```bash
# Validate a file
jq empty data.json && echo "valid JSON"

# Show top-level keys
jq 'keys' data.json

# Show the type of each top-level value
jq 'map_values(type)' data.json

# Find every path to a given key
jq '[paths | select(.[-1] == "id")]' data.json

# Check that every item has a field
jq -e 'all(.[]; has("id"))' items.json
```
