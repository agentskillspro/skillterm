# CLI Reference

```text
skillterm [--verbose] <command> [options]
```

`--verbose` / `-v` enables debug logging for any command.

## Commands

| Command                                 | Description                                            |
|-----------------------------------------|--------------------------------------------------------|
| [`generate`](#generate)                 | Generate a skill for a CLI tool or SaaS                |
| [`assist`](#assist)                     | Convert natural language to a CLI command              |
| [`init`](#init)                         | Output shell integration script                        |
| [`list`](#list)                         | List installed skills                                  |
| [`show`](#show)                         | Show details of a skill                                |
| [`remove`](#remove)                     | Remove an installed skill                              |
| [`migrate`](#migrate)                   | Migrate skills to the Agent Skills spec format         |

---

### `generate`

Generate a skill via a headless agent run.

```bash
skillterm generate <tool> [-o <dir>] [-m <model>] [--skills-dir <dir>] [--detect-only]
```

| Flag                  | Default                  | Description                                              |
|-----------------------|--------------------------|----------------------------------------------------------|
| `<tool>`              | -                        | Name of the tool (`curl`, `jq`, `kubectl`, `stripe`, ...) |
| `-o, --output`        | `~/.skillterm/skills`    | Output directory for the generated skill                 |
| `-m, --model`         | `opus`                   | Model (`opus`, `sonnet`)                                 |
| `--skills-dir`        | bundled bootstrap skills | Directory to load bootstrap skills from                  |
| `--detect-only`       | off                      | Only run the SaaS/CLI classification step                |

Examples:

```bash
skillterm generate curl
skillterm generate stripe
skillterm generate stripe --detect-only
skillterm generate kubectl -m sonnet
```

---

### `assist`

Convert natural language (or a partial command) into a CLI command. Designed to be invoked from shell integration on `Ctrl+G`.

```bash
skillterm assist "<input>" [-m <model>] [--skills-dir <dir>]
```

| Flag             | Default                  | Description                                |
|------------------|--------------------------|--------------------------------------------|
| `<input>`        | -                        | Natural language description or partial    |
| `-m, --model`    | `haiku`                  | Model (`opus`, `sonnet`, `haiku`)          |
| `--skills-dir`   | bundled bootstrap skills | Skills directory for additional context    |

Output is the command only, with no log noise, so the shell widget can capture it.

---

### `init`

Print shell integration code for the requested shell.

```bash
skillterm init <shell>
```

`<shell>` is `zsh`, `bash`, or `fish`. See [Shell Setup](../getting-started/shell-setup.md) for how to source the output.

---

### `list`

List installed skills.

```bash
skillterm list [--tag <tag>] [--json] [--skills-dir <dir>]
```

| Flag             | Default                  | Description                       |
|------------------|--------------------------|-----------------------------------|
| `--tag`          | -                        | Filter by tag                     |
| `--json`         | off                      | JSON output for scripting         |
| `--skills-dir`   | `~/.skillterm/skills`    | Skills directory                  |

Default columns: `NAME`, `VERSION`, `TOOL-VER`, `GENERATED`, `TAGS`.

---

### `show`

Show details of a single skill.

```bash
skillterm show <name> [--content] [--json] [--skills-dir <dir>]
```

| Flag             | Default                  | Description                                |
|------------------|--------------------------|--------------------------------------------|
| `<name>`         | -                        | Skill name                                 |
| `--content`      | off                      | Also print the body of `SKILL.md`          |
| `--json`         | off                      | JSON output                                |
| `--skills-dir`   | `~/.skillterm/skills`    | Skills directory                           |

---

### `remove`

Delete an installed skill.

```bash
skillterm remove <name> [--force] [--dry-run] [--skills-dir <dir>]
```

| Flag             | Default                  | Description                                |
|------------------|--------------------------|--------------------------------------------|
| `<name>`         | -                        | Skill name                                 |
| `--force`        | off                      | Skip confirmation prompt                   |
| `--dry-run`      | off                      | Show what would be removed without deleting|
| `--skills-dir`   | `~/.skillterm/skills`    | Skills directory                           |

---

### `migrate`

Migrate skills to the Agent Skills specification format. Converts legacy skillterm-specific fields (`version`, `author`, `tags`, ...) into the standard `metadata` object described at <https://agentskills.io/specification>.

```bash
skillterm migrate [<skill>] [--dry-run] [--skills-dir <dir>]
```

| Flag             | Default                  | Description                                |
|------------------|--------------------------|--------------------------------------------|
| `<skill>`        | all                      | Migrate a single skill by name             |
| `--dry-run`      | off                      | Preview the migration without writing      |
| `--skills-dir`   | `~/.skillterm/skills`    | Skills directory                           |
