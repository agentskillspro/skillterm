# jq Options Reference (jq 1.7)

Synopsis:

```bash
jq [options] <jq filter> [file...]
jq [options] --args <jq filter> [strings...]
jq [options] --jsonargs <jq filter> [JSON_TEXTS...]
```

With no files, jq reads stdin. Input is parsed as a sequence of whitespace-separated JSON values, each passed through the filter in turn. Outputs are written to stdout as newline-separated JSON.

## Input Options

| Option | Short | Description |
|--------|-------|-------------|
| `--null-input` | `-n` | Read no input; run the filter once with `null` as input. For building JSON or using jq as a calculator. |
| `--raw-input` | `-R` | Don't parse input as JSON; each line is passed as a string. Combined with `--slurp`, the entire input is one string. |
| `--slurp` | `-s` | Read the whole input stream into one array and run the filter once. |
| `--stream` | | Parse in streaming fashion, emitting `[path, leaf]` arrays (leaves are scalars, empty arrays, empty objects). For very large inputs. |
| `--stream-errors` | | Implies `--stream`; invalid JSON yields `[error_message, path]`, e.g. `["a",n]` gives `["Invalid literal at line 1, column 7",[1]]`. Plain `--stream` produces no error values. |
| `--seq` | | Use `application/json-seq`: output an ASCII RS before each value and LF after. On input, unparseable texts are warned about and skipped up to the next RS. Also parses normal jq output. |

## Output Options

| Option | Short | Description |
|--------|-------|-------------|
| `--compact-output` | `-c` | One JSON value per line instead of pretty-printing. |
| `--raw-output` | `-r` | Write string results directly, without JSON quotes/escaping. |
| `--raw-output0` | | Like `-r` but print NUL instead of newline after each output. If an output contains NUL, jq exits non-zero. |
| `--join-output` | `-j` | Like `-r` but no newline after each output. |
| `--ascii-output` | `-a` | Escape all non-ASCII characters (e.g. `"\u03bc"`) instead of emitting UTF-8. |
| `--sort-keys` | `-S` | Output object keys in sorted order. |
| `--color-output` | `-C` | Force color even when not writing to a terminal. |
| `--monochrome-output` | `-M` | Disable color. |
| `--tab` | | Indent with one tab per level instead of two spaces. |
| `--indent n` | | Indent with n spaces (max 7). |
| `--unbuffered` | | Flush after each output (useful when piping a slow source through jq into another program, e.g. `tail -f log | jq --unbuffered ...`). |
| `--binary` | `-b` | Windows only (WSL, MSYS2, Cygwin with native jq.exe): stop jq turning LF into CRLF. Listed in `man jq`, not in `--help`. |

## Program Options

| Option | Short | Description |
|--------|-------|-------------|
| `--from-file file` | `-f` | Read the filter from a file (like `awk -f`). `#` starts a comment. |
| `-L directory` | | Prepend a module search directory. When used, the builtin search list is not used. |
| `--arg name value` | | Bind `$name` to the **string** `value`. `--arg foo 123` gives `"123"`. Also in `$ARGS.named`. |
| `--argjson name JSON-text` | | Bind `$name` to the parsed JSON value. |
| `--slurpfile name file` | | Bind `$name` to an **array** of all JSON values in `file`. |
| `--rawfile name file` | | Bind `$name` to the contents of `file` as a string. |
| `--args` | | Remaining arguments (after the filter) are positional strings in `$ARGS.positional`. |
| `--jsonargs` | | Remaining arguments are positional JSON texts in `$ARGS.positional`. |
| `--` | | Stop option processing; later arguments are not treated as options. |

`$ARGS` is an object: `{"positional": [...], "named": {...}}`.

```bash
jq -n --arg a x --argjson b 1 '$ARGS'
# {"positional":[],"named":{"a":"x","b":1}}
```

## Exit Status Options

| Option | Short | Description |
|--------|-------|-------------|
| `--exit-status` | `-e` | 0 if the last output was neither `false` nor `null`; 1 if it was `false`/`null`; 4 if no valid result was produced. |

Without `-e`: 2 for usage problems or system errors, 3 for program compile errors, 0 if the program ran. `halt_error` / `halt_error(code)` sets the exit status explicitly (default 5). `halt` stops with exit 0.

## Informational Options

| Option | Short | Description |
|--------|-------|-------------|
| `--version` | `-V` | Print version (e.g. `jq-1.7`) and exit 0. |
| `--build-configuration` | | Print build configuration and exit 0. Format is unspecified and may change. Also available as `$JQ_BUILD_CONFIGURATION`. |
| `--help` | `-h` | Print help and exit 0. |
| `--run-tests [filename]` | | Run jq's test-file format from a file or stdin. Must be the last option; may change incompatibly. Not listed in `--help`. |

## Environment

| Variable | Description |
|----------|-------------|
| `NO_COLOR` | Non-empty disables default color; `-C` overrides. |
| `JQ_COLORS` | Configures output colors. |

Programs can read the environment with `$ENV` (snapshot at startup) or `env`. There is no builtin for setting environment variables.

## Option Combinations

```bash
jq -c .                      # minify
jq -S . a.json               # canonical-ish output for diffing (pair with --indent/--tab as needed)
jq -rc '.items[]'            # compact objects, raw strings
jq -nr --arg x "$X" '$x'     # echo a value through jq (no input)
jq -sR .                     # whole stdin as one JSON string (escape a file into JSON)
jq -e . > /dev/null          # validate + check non-null
```
