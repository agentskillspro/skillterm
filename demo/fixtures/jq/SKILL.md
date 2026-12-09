---
name: jq
description: |
  Command-line JSON processor (jq 1.7). Use to pretty-print and validate JSON, extract fields, filter arrays by condition, reshape and build objects, map/sort/group/dedupe arrays, count and sum values, delete or rename keys, merge JSON files, turn JSON into plain text for shell scripts, read raw text lines into JSON, safely inject shell variables with --arg/--argjson, and make scripts branch on JSON content using -e exit codes. Triggers on: jq, parse JSON, query JSON, filter JSON, pretty print JSON, format/validate JSON, extract a field from JSON, JSON in bash or a shell script, NDJSON/JSON lines, jq select, jq map, jq -r, jq --arg, transform the JSON output of curl, kubectl, gh, aws, docker or terraform.
metadata:
  version: "1.0.0"
  tool-version: "1.7"
  generated: "2026-12-09"
  generator: "skillterm 0.1.0"
  argument-hint: "[options] '<filter>' [file...]"
  tags:
    - json
    - text-processing
    - shell
    - cli
---

# jq

jq is a filter language and CLI for JSON: it reads a stream of JSON values (from stdin or files), runs a program (a "filter") over each value, and writes the results as JSON to stdout. Think `sed`/`awk` for JSON.

## Overview: the mental model

- A jq program is a **filter**: input in, zero or more outputs out. `.` is the current input.
- Filters compose with `|` (pipe) and `,` (emit both). If the left side emits several values, the right side runs once per value.
- `.[]` is a **generator**: it emits each array element (or object value) as a separate output. Wrap in `[...]` to collect outputs back into one array.
- Input is a *sequence* of JSON values (whitespace separated). The filter runs once per input value unless you use `-s` (slurp into one array) or `-n` (no input; run once on `null`).
- jq has **no subcommands**. `jq version` is parsed as a filter and fails with `jq: error: version/0 is not defined`. Use `jq --version`.

## Invocation

```bash
jq [options] '<filter>' [file...]                 # normal form; stdin if no files
jq [options] --args '<filter>' [strings...]        # remaining args -> $ARGS.positional (strings)
jq [options] --jsonargs '<filter>' [JSON_TEXTS...] # remaining args -> $ARGS.positional (JSON)
```

### Quoting (get this right first)

Always put the filter in **single quotes** on Unix shells. Many jq characters (`|`, `$`, `[`, `"`, `*`, `?`) are shell metacharacters.

```bash
jq '.["foo"]' file.json          # Unix shells
jq '.[\"foo\"]' file.json        # PowerShell / pwsh
jq ".[\"foo\"]" file.json        # Windows cmd.exe
```

`jq "foo"` fails on Unix: the shell strips the quotes, jq sees `foo` and reports it is not defined. Never splice shell variables into the filter string; pass them with `--arg` (see below). For long programs, put them in a file and use `-f prog.jq` (supports `#` comments).

## Common Operations

### Pretty-print, validate, compact

```bash
curl -s https://api.example.com/items | jq .     # pretty-print
jq . config.json > /dev/null && echo valid       # validate (non-zero exit on parse error)
jq -c . data.json                                # compact, one value per line
jq -S . data.json                                # sort object keys (stable diffs)
jq --indent 4 . data.json                        # 4-space indent (max 7)
jq --tab . data.json                             # tab indentation
jq -M . data.json | less                         # force no color
jq -C . data.json | less -R                      # force color through a pipe
```

### Extract fields

```bash
jq '.name' user.json                  # field (null if missing)
jq '.owner.login' repo.json           # nested; same as .owner | .login
jq '."content-type"' resp.json        # key with special chars: quote it
jq '.["foo.bar"]' data.json           # or bracket form
jq '.items[0]' data.json              # first element
jq '.items[-1]' data.json             # last element
jq '.items[2:4]' data.json            # slice (index 2 inclusive to 4 exclusive)
jq '.user, .id' data.json             # two separate outputs
jq '{name, id}' data.json             # new object with just those keys
jq 'pick(.a, .b.c)' data.json         # keep only these paths, preserving structure
```

`.foo-bar` is parsed as `.foo - bar`. Keys that are not identifier-like (letters, digits, `_`, not starting with a digit) must be written `."foo-bar"` or `.["foo-bar"]`.

### Raw output for shell scripts

```bash
jq -r '.name' user.json                       # no JSON quotes/escapes
jq -r '.items[].id' data.json                 # one id per line
jq -j '.a, " ", .b, "\n"' data.json           # -r without trailing newlines
jq -r '.[] | "\(.name)\t\(.id)"' list.json    # string interpolation -> TSV-ish
jq -r '.[] | [.name, .age] | join(",")' list.json

# NUL-separated output: safe when values contain newlines/spaces
jq --raw-output0 '.[].path' files.json | xargs -0 ls -l
```

Without `-r`, strings print with quotes (`"abc"`), which breaks `$(...)` captures and comparisons.

### Iterate and filter

```bash
jq '.items[]' data.json                                  # each element
jq '.items[] | .name' data.json                          # field of each element
jq '.items[] | select(.status == "active")' data.json    # keep matching elements
jq '[.items[] | select(.price > 100)]' data.json         # ...collected into an array
jq '.items | map(select(.tags | contains(["prod"])))' data.json
jq '.[] | select(.name | startswith("web-")) | .id' hosts.json
jq '.[] | select(has("error"))' results.json
```

### Transform

```bash
jq 'map(.price * 2)' prices.json                    # map over array
jq 'map({id, label: .name})' items.json             # reshape each element
jq 'map_values(. + 1)' counters.json                # map over object values
jq '.version |= . + 1' state.json                   # update a value in place
jq '.items |= map(.price = .price * 2)' cart.json   # update nested array
jq '.meta.updated = true' doc.json                  # set (creates path if missing)
jq 'del(.password, .token)' user.json               # delete keys
jq 'del(.[] | select(.disabled == true))' list.json # delete matching elements
jq 'with_entries(.key |= ascii_upcase)' obj.json    # rewrite keys
jq '.new = .old | del(.old)' obj.json               # rename a key
jq 'to_entries | map("\(.key)=\(.value)") | .[]' -r env.json   # object -> KEY=VALUE lines
```

### Sort, group, dedupe, aggregate

```bash
jq 'sort_by(.created_at)' items.json
jq 'sort_by(.created_at) | reverse' items.json        # descending
jq 'sort_by(.team, .name)' people.json                # multi-key sort
jq 'group_by(.status) | map({status: .[0].status, count: length})' items.json
jq 'unique_by(.email)' users.json
jq '[.[].tag] | unique' items.json
jq 'max_by(.score)' results.json
jq 'length' list.json                                 # count elements / keys
jq '[.[] | select(.ok)] | length' results.json        # count matches
jq 'map(.amount) | add' payments.json                 # sum (null if empty)
jq 'map(.ms) | add / length' timings.json             # average
jq 'any(.[]; .status == "failed")' jobs.json          # boolean test
```

### Pass shell values into the filter (never string-splice)

```bash
jq --arg name "$NAME" '.[] | select(.name == $name)' users.json     # $name is a STRING
jq --argjson min 10 '.[] | select(.count >= $min)' data.json        # $min is a NUMBER
jq --argjson cfg '{"debug":true}' '. + $cfg' app.json               # JSON value
jq --slurpfile extra extra.json '.extra = $extra[0]' app.json       # file -> ARRAY of its values
jq -n --rawfile body README.md '{text: $body}'                      # file -> string
jq -n '$ENV.HOME'                                                   # environment variable
jq -n --arg a 1 --argjson b 2 '$ARGS.named'                         # {"a":"1","b":2}
jq -n --args '$ARGS.positional' one two three                       # ["one","two","three"]
jq -n --jsonargs '$ARGS.positional' 1 '{"x":2}'                     # [1,{"x":2}]
```

`--arg n 123` binds the string `"123"`; comparing it with a number is false. Use `--argjson` (or `$n | tonumber`) for numbers/booleans. `--slurpfile` always yields an array, so index it (`$extra[0]`).

### Build JSON from scratch (`-n`)

```bash
jq -n --arg user "$USER" --argjson n 3 '{user: $user, count: $n, tags: ["a","b"]}'
jq -n --arg k "$KEY" --arg v "$VAL" '{($k): $v}'      # dynamic key
jq -n '[range(5)]'                                    # [0,1,2,3,4]
jq -n '2 * (3 + 4)'                                   # calculator
```

Building request bodies this way guarantees correct escaping, unlike `"{\"name\":\"$NAME\"}"`.

### Multiple inputs, NDJSON, merging files

```bash
jq -c '.[]' array.json > lines.ndjson        # array -> JSON lines
jq -s '.' lines.ndjson > array.json          # JSON lines -> array
jq -s 'length' events.ndjson                 # count records
jq 'select(.level == "error")' app.ndjson    # filter JSON lines (runs per line)
jq -s '.[0] * .[1]' base.json override.json  # deep merge two objects
jq -s 'add' a.json b.json                    # concat arrays / shallow-merge objects
```

`+` on objects is shallow (right side wins per key); `*` merges nested objects recursively.

### Raw text input (`-R`)

```bash
printf 'a\nb\n' | jq -R .                              # each line -> "a", "b"
jq -R 'split(",")' data.csv                            # naive CSV line split
jq -R -s 'split("\n") | map(select(length > 0))' list.txt   # whole file -> array of lines
cat ids.txt | jq -R . | jq -s '{ids: .}'               # lines -> {"ids":[...]}
```

### Errors, defaults and optional access

```bash
jq '.[] | .name?' mixed.json                     # ? suppresses "cannot index" errors
jq '.items[]?' maybe.json                        # don't fail if .items isn't iterable
jq '.name // "unknown"' user.json                # default when null/false/missing
jq 'map_values(. // empty)' obj.json             # drop null/false values
jq '.[] | try (.port | tonumber) catch "bad port"' svc.json
jq 'if .count > 0 then "some" else "none" end' x.json
```

### Use jq as a test in scripts (`-e`)

```bash
if jq -e '.enabled == true' cfg.json > /dev/null; then echo enabled; fi
jq -e '.data' resp.json > /dev/null || echo "no data"       # null/false -> exit 1
jq -e 'any(.checks[]; .status != "pass") | not' report.json   # see note below
jq -r 'if .error then "failed: \(.error)\n" | halt_error(1) else .result end' resp.json
```

With `-e`: exit 0 if the last output is neither `false` nor `null`, 1 if it is, 4 if no output was produced. `halt_error(code)` prints its input raw to stderr and exits with `code` (default 5). (`not` is a standard jq builtin; if unsure, write `.status == "pass"` style conditions with `all(...)` instead.)

### Search anywhere in a document

```bash
jq '[.. | .id? | select(. != null)]' doc.json            # every "id" at any depth
jq '[paths(type == "number")]' doc.json                  # paths to all numbers
jq 'path(.a[0].b)' -n                                    # ["a",0,"b"]
jq 'getpath(["spec","replicas"])' deploy.json
jq 'walk(if type == "object" then del(.secret) else . end)' doc.json   # scrub key everywhere
```

`..a` is invalid; write `.. | .a?`.

### Edit a file "in place" (safely)

jq has no in-place flag. `jq ... f.json > f.json` truncates the file **before** jq reads it, destroying it. Use a temp file and only replace on success:

```bash
tmp=$(mktemp) && jq '.version = "2.0.0"' package.json > "$tmp" && mv "$tmp" package.json
```

Preview the change first: `jq '.version = "2.0.0"' package.json | diff package.json -`.

### Very large inputs (`--stream`)

```bash
jq -c --stream . big.json | head     # emits [path, leaf] events instead of loading the whole doc
```

`"a"` becomes `[[],"a"]`; `[[],"a",["b"]]` becomes `[[0],[]]`, `[[1],"a"]`, `[[2,0],"b"]`. Combine with `reduce`/`foreach` (see `man jq`) to aggregate incrementally. `--stream-errors` additionally reports invalid JSON as `[error, path]` arrays.

## Options Quick Reference

| Option | Short | Effect |
|--------|-------|--------|
| `--null-input` | `-n` | Don't read input; run filter once with `null` |
| `--raw-input` | `-R` | Each input line is a string (with `-s`: whole input as one string) |
| `--slurp` | `-s` | Read all inputs into one array, run filter once |
| `--compact-output` | `-c` | One line per output |
| `--raw-output` | `-r` | Print strings without quotes/escapes |
| `--raw-output0` | | Like `-r`, NUL after each output (non-zero exit if a value contains NUL) |
| `--join-output` | `-j` | Like `-r`, no newline after outputs |
| `--sort-keys` | `-S` | Sort object keys on output |
| `--exit-status` | `-e` | Exit code reflects last output |
| `--arg name value` | | `$name` = string |
| `--argjson name json` | | `$name` = parsed JSON |
| `--slurpfile name file` | | `$name` = array of JSON values in file |
| `--rawfile name file` | | `$name` = file contents as string |
| `--from-file file` | `-f` | Read filter from file |
| `--tab` / `--indent n` | | Indentation control (n ≤ 7) |
| `--color-output` / `--monochrome-output` | `-C` / `-M` | Force / disable color |

Full list including `--seq`, `--stream`, `-L`, `--ascii-output`, `--unbuffered`, `--binary`: [references/options.md](references/options.md).

## Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Program ran (with `-e`: last output not false/null) |
| 1 | With `-e`: last output was `false` or `null` |
| 2 | Usage problem or system error (bad option, unreadable file) |
| 3 | Filter compile error (syntax error, undefined function) |
| 4 | With `-e`: no valid result produced |
| 5 | Default `halt_error` exit code |

Invalid input JSON and runtime errors (e.g. indexing a number) are reported on stderr as `jq: error ...` / `parse error ...`; treat any non-zero exit as failure.

## Environment Variables

| Variable | Effect |
|----------|--------|
| `NO_COLOR` | When non-empty, color is off by default (`-C` re-enables) |
| `JQ_COLORS` | Customize output colors |
| any | Readable inside programs via `$ENV.NAME` or `env.NAME` |

## Pitfalls Checklist

- Quote the filter with single quotes; pass data via `--arg`/`--argjson`, not shell interpolation.
- Use `-r` whenever the output feeds another command or a shell variable.
- `.[] | .foo` errors on non-object elements; use `.foo?` or `select(type == "object")`.
- Missing keys yield `null`, not an error; `-e` turns that into exit 1 when you need a check.
- `--arg` values are always strings. `--slurpfile` values are always arrays.
- With `--args`/`--jsonargs`, every argument after the filter is a value, not a file; feed input on stdin or use `-n`.
- `keys` sorts; use `keys_unsorted` to keep insertion order.
- `add` on `[]` returns `null`; `length` on a boolean is an error; `length` on a number is its absolute value.
- `map(f)` collects all outputs of `f`; `map_values(f)` keeps only the first and drops keys where `f` is empty.
- `{a: .x[]}` produces one object per element (a cartesian product), not an array.
- Arithmetic converts numbers to IEEE754 doubles; huge integers/IDs lose precision once you do math on them. Untouched literals print unchanged.
- Never redirect output onto the input file; use the temp-file pattern.
- `-L dir` replaces the builtin module search list rather than adding to it.

## References

- [references/options.md](references/options.md): every command-line option, exit codes, `--seq`/`--stream` details
- [references/filters.md](references/filters.md): language syntax and builtin function catalogue with examples
- [references/examples.md](references/examples.md): end-to-end recipes (APIs, NDJSON logs, config editing, shell loops)
- [references/troubleshooting.md](references/troubleshooting.md): common errors and fixes
- Official manual: `man jq` and https://jqlang.github.io/jq/
