# jq Troubleshooting

## Quick Diagnostics

```bash
jq --version                 # e.g. jq-1.7
jq . file.json > /dev/null   # is the input valid JSON?
jq 'type' file.json          # what is the top-level value?
jq 'keys' file.json          # what keys exist?
jq -c 'map(type)' file.json  # element types of an array
```

## Common Issues

### `jq: error: foo/0 is not defined`

**Cause:** jq parsed a bare word as a function call. Typical triggers: running `jq version` (jq has no subcommands), double quotes eaten by the shell (`jq "foo"` becomes `jq foo`), or a missing leading dot (`name` instead of `.name`).

**Fix:** use `jq --version`; single-quote filters; write string literals as `'"foo"'`; write field access as `.foo`.

### Compile/syntax errors (exit 3)

**Cause:** unbalanced brackets/quotes, shell interpolation corrupting the program, or keys with special characters such as `.foo-bar` (parsed as subtraction) or `.foo::bar`.

**Fix:** single-quote the program, use `."foo-bar"` or `.["foo-bar"]`, move long programs to a file with `-f`.

### `parse error: Invalid numeric literal at line 1, column N`

**Cause:** input is not JSON (HTML error page, YAML, a log prefix, an empty curl response).

**Fix:** inspect the raw input (`head -c 300 file`). For mixed text, read with `-R` and use `try fromjson catch empty`.

### "Cannot index ... with ..." / "Cannot iterate over ..."

**Cause:** the filter assumes a shape the data doesn't have (e.g. `.name` on an array, `.[]` on `null`).

**Fix:** check `type` first; iterate before indexing (`.[] | .name`); make access optional (`.name?`, `.items[]?`); filter by type (`.[] | objects | .name`).

### Output strings have quotes around them

**Cause:** default output is JSON. **Fix:** add `-r` (or `-j` without newlines, `--raw-output0` for NUL separation).

### Comparison with a passed argument never matches

**Cause:** `--arg` always binds a string, so `--arg n 5 'select(.count == $n)'` compares `5` with `"5"`.

**Fix:** `--argjson n 5`, or `($n | tonumber)`.

### My file became empty

**Cause:** `jq '...' f.json > f.json`; the shell truncates the file before jq reads it.

**Fix:** write to a temp file, then `mv` on success:

```bash
tmp=$(mktemp) && jq '...' f.json > "$tmp" && mv "$tmp" f.json
```

### Getting many objects instead of one array

**Cause:** generators (`.[]`, `,`) emit separate outputs. **Fix:** wrap in `[...]` or use `map(...)`.

### `-s` with files produces nested arrays

**Cause:** slurp wraps *all inputs* in an array; if each file is itself an array you get `[[...],[...]]`. **Fix:** `jq -s 'add'` or `jq -s 'flatten(1)'`.

### `--args` ignores my input file

**Cause:** with `--args`/`--jsonargs`, every argument after the filter is a positional value, not a filename. **Fix:** pipe input on stdin (`jq --args '...' a b < file.json`) or use `--slurpfile`/`--rawfile`.

### Large numbers change value

**Cause:** arithmetic converts numbers to IEEE754 doubles. **Fix:** don't do math on IDs; convert with `tostring` first; untouched literals print unchanged.

### Colors/escape codes appear in files

**Cause:** `-C` forced color. **Fix:** drop `-C` or add `-M`. Set `NO_COLOR=1` to disable color by default.

### `--raw-output0` exits non-zero

**Cause:** an output value contains a NUL character. **Fix:** filter or transform such values before output.

### Windows: CRLF line endings in output

**Fix:** with native `jq.exe` under WSL, MSYS2 or Cygwin, use `-b` / `--binary`.

### `-e` returns 1 unexpectedly

**Cause:** with `-e` only the **last** output decides: `false`/`null` gives 1, no output gives 4. **Fix:** collapse multiple outputs into one boolean, e.g. `all(.[]; cond)` or `[...] | length > 0`.

## Exit Code Reference

| Code | Meaning |
|------|---------|
| 0 | Success (with `-e`: last output not false/null) |
| 1 | `-e` and last output false/null |
| 2 | Usage or system error |
| 3 | Compile error |
| 4 | `-e` and no valid output |
| 5 | `halt_error` default |

## Getting Help

- `man jq`, `jq --help`
- Manual: https://jqlang.github.io/jq/
