# jq Language and Builtins (jq 1.7)

Catalogue of the language features and builtins documented in `man jq`. Examples show `filter` / input => output.

## Basic Filters

| Syntax | Meaning | Example |
|--------|---------|---------|
| `.` | Identity | pretty-prints input |
| `.foo`, `.foo.bar` | Object field (null if missing) | `.foo` / `{"foo":42}` => `42` |
| `."foo$"`, `.["foo"]` | Field with non-identifier key | `.["foo.bar"]` |
| `.foo?` | Field, no error if `.` isn't an object | `[.foo?]` / `[1,2]` => `[]` |
| `.[n]` | Array index, negative from end | `.[-2]` / `[1,2,3]` => `2` |
| `.[m:n]` | Slice of array or string (end exclusive) | `.[2:4]` / `"abcdefghi"` => `"cd"` |
| `.[]` | Emit every array element / object value | `.foo[]` / `{"foo":[1,2,3]}` => `1,2,3` |
| `.[]?` | Same, no error if not iterable | |
| `a, b` | Emit outputs of a then b | `.[4,2]` => `"e","c"` |
| `a \| b` | Feed each output of a into b | `.[] \| .name` |
| `( )` | Grouping | `(. + 2) * 5` / `1` => `15` |
| `..` | Recursive descent (every value) | `.. \| .a?` |

## Constructors

- Arrays: `[expr]` collects *all* outputs of expr. `[.items[].name]`, `[.[] | . * 2]`.
- Objects: `{a: 1}`, `{"a b": .x}`, shorthand `{user, title}` = `{user: .user, title: .title}`.
- Computed key: `{(.user): .titles}`; non-literal keys must be parenthesized: `{("a"+"b"): 59}`.
- Variable key: `{$foo}` gives `{"foo": $foo}`; `{$bar: 1}` uses the *value* of `$bar` as key.
- Multiple outputs in a value create multiple objects: `{user, title: .titles[]}` emits one object per title.
- String interpolation: `"total: \(.a + .b)"`.

## Variables, Conditionals, Errors

These appear throughout the manual's examples:

```jq
. as $x | ...                                  # bind a variable
if type == "array" then sort else . end         # conditional
try error("bad: \(.)") catch .                 # catch errors
(1 / .)?                                        # suppress errors from expr
.a // "default"                                 # alternative (used when left is null/false/empty)
.key |= "KEY_" + .                              # update-assign
.[0] = 4                                        # assign
```

`reduce` and `foreach` exist for incremental aggregation (see `man jq` for syntax).

## Operators

| Op | Numbers | Arrays | Strings | Objects |
|----|---------|--------|---------|---------|
| `+` | add | concatenate | concatenate | shallow merge (right wins) |
| `-` | subtract | remove all occurrences of right's elements | | |
| `*` | multiply | | `"x" * n` repeats (`* 0` = `""`) | recursive merge |
| `/` | divide (by zero = error) | | split by separator | |
| `%` | modulo | | | |

`null + x` returns `x`. No implicit type conversion: `"a" + {}` is an error.

```jq
{a: 1} + {b: 2} + {a: 42}                         # {"a":42,"b":2}
{"k": {"a": 1, "b": 2}} * {"k": {"a": 0,"c": 3}}  # {"k":{"a":0,"b":2,"c":3}}
. - ["xml", "yaml"]                               # remove elements
. / ", "                                          # "a, b,c" => ["a","b,c"]
```

## Types and Conversion

| Builtin | Description |
|---------|-------------|
| `type` | `"null"`, `"boolean"`, `"number"`, `"string"`, `"array"`, `"object"` |
| `arrays`, `objects`, `iterables`, `booleans`, `numbers`, `normals`, `finites`, `strings`, `nulls`, `values`, `scalars` | Pass through only inputs of that kind (`values` = non-null) |
| `tonumber` | Parse string to number; numbers unchanged; error otherwise |
| `tostring` | Strings unchanged; others JSON-encoded |
| `tojson` / `fromjson` | Encode to JSON text / parse JSON text (`tojson` quotes strings) |
| `infinite`, `nan`, `isinfinite`, `isnan`, `isnormal` | Special float handling |
| `abs`, `floor`, `sqrt` | Math (`abs` is `if . < 0 then -. else . end`) |

## Length and Keys

| Builtin | Description |
|---------|-------------|
| `length` | string: codepoints; number: absolute value; array: elements; object: pairs; null: 0; boolean: error |
| `utf8bytelength` | Bytes in UTF-8 encoding |
| `keys` | Sorted keys (object) or indices (array) |
| `keys_unsorted` | Keys in insertion order |
| `has(key)` | Object has key / array has index |
| `in(obj)` | Inverse of `has`: `"foo" \| in({"foo":1})` |

## Arrays

| Builtin | Description | Example |
|---------|-------------|---------|
| `map(f)` | `[.[] \| f]` | `map(.+1)` |
| `map_values(f)` | `.[] \|= f`; keeps first output; drops keys/elements with no output | `map_values(. // empty)` |
| `select(cond)` | Pass input if cond is true | `map(select(. >= 2))` |
| `add` | Sum/concat/merge elements; `[]` => `null` | `[1,2,3] \| add` => `6` |
| `any`, `any(cond)`, `any(gen; cond)` | Any true (`[]` => false) | |
| `all`, `all(cond)`, `all(gen; cond)` | All true (`[]` => true) | |
| `flatten`, `flatten(depth)` | Flatten nested arrays | `flatten(1)` |
| `range(n)`, `range(a;b)`, `range(a;b;step)` | Generate numbers (end exclusive) | `[range(0;10;3)]` => `[0,3,6,9]` |
| `sort`, `sort_by(f)` | Sort; `sort_by(.a, .b)` multi-key | |
| `group_by(f)` | Array of groups, sorted by f | |
| `unique`, `unique_by(f)` | Dedupe (result is sorted) | |
| `min`, `max`, `min_by(f)`, `max_by(f)` | Extremes | |
| `reverse` | Reverse array | |
| `contains(x)` | Recursive containment (substring for strings) | |
| `inside(x)` | Inverse of contains | |
| `indices(s)`, `index(s)`, `rindex(s)` | Positions of value/sub-array/substring | |
| `combinations`, `combinations(n)` | Cartesian products | |
| `transpose` | Transpose jagged matrix (pads with null) | |
| `bsearch(x)` | Binary search in sorted array; `-1 - insertion_point` if absent | |

Sort order: `null` < `false` < `true` < numbers < strings (codepoint order) < arrays (lexical) < objects.

## Objects and Paths

| Builtin | Description |
|---------|-------------|
| `to_entries` | `{"a":1}` => `[{"key":"a","value":1}]` |
| `from_entries` | Inverse; accepts `key`/`Key`/`name`/`Name` and `value`/`Value` |
| `with_entries(f)` | `to_entries \| map(f) \| from_entries` |
| `del(path)` | Delete paths: `del(.foo)`, `del(.[1, 2])` |
| `pick(pathexps)` | Project input onto paths (no negative indices or slices) |
| `path(expr)` | Array form of a path: `path(.a[0].b)` => `["a",0,"b"]` |
| `paths`, `paths(f)` | All paths (or those whose value satisfies f) |
| `getpath(p)`, `setpath(p; v)`, `delpaths([p...])` | Path-array access |
| `recurse`, `recurse(f)`, `recurse(f; cond)` | Recursive traversal; `recurse(.children[]) \| .name` |
| `walk(f)` | Apply f bottom-up to every value |

## Strings

| Builtin | Description |
|---------|-------------|
| `startswith(s)`, `endswith(s)` | Prefix/suffix test |
| `ltrimstr(s)`, `rtrimstr(s)` | Remove prefix/suffix if present |
| `split(s)` | Split on literal separator (2-arg form uses regex; see man page) |
| `join(s)` | Join array; numbers/booleans stringified, null => empty, arrays/objects unsupported |
| `ascii_downcase`, `ascii_upcase` | ASCII-only case change |
| `explode`, `implode` | String <-> codepoint array |
| `sub(regex; replacement)` | Regex replace (used in the manual's `walk` example; full regex docs in man page) |

## Format Strings

`@name` used as a filter formats/escapes its input:

| Format | Effect |
|--------|--------|
| `@text` | `tostring` |
| `@json` | Serialize as JSON |
| `@html` | Escape `< > & ' "` as `&lt; &gt; &amp; &apos; &quot;` |

The manual lists more formats after these; check `man jq` ("Format strings and escaping") before relying on others.

## Control and Environment

| Builtin | Description |
|---------|-------------|
| `empty` | Produce no output |
| `error`, `error(msg)` | Raise error (catch with `try ... catch`) |
| `halt` | Stop, exit 0 |
| `halt_error`, `halt_error(code)` | Print input raw to stderr, exit with code (default 5) |
| `while(cond; update)`, `until(cond; next)`, `repeat(f)` | Loops |
| `$ENV`, `env` | Environment variables as object |
| `$__loc__` | `{"file":..., "line":...}` of current location |
| `$JQ_BUILD_CONFIGURATION` | Build configuration string |
| `$ARGS` | `{"positional": [...], "named": {...}}` from command-line args |

## Numbers and Precision

jq keeps the original text of number literals it never modifies, so `12345678909876543212345 | .` prints unchanged. Any arithmetic (and a leading minus in a program) converts to IEEE754 double, so large IDs can be silently altered. Convert IDs to strings with `tostring` before doing anything else, or avoid arithmetic on them.
