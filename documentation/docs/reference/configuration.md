# Configuration

Skillterm reads `~/.skillterm/config.toml` for runtime, shell, and registry settings.

## Example

```toml
# ~/.skillterm/config.toml

[agent]
runtime = "claude-code"       # or "codex"
timeout_secs = 300

[agent.claude-code]
binary = "claude"
model = "claude-sonnet-4-20250514"

[agent.permissions]
allow_web_search = true
allow_web_fetch = true
allow_bash = true

[shell]
auto_complete = true
max_completions = 20

[registry]
sources = ["claudeskillspro", "github"]
auto_sync = true
```

## Sections

### `[agent]`

| Key             | Description                                              |
|-----------------|----------------------------------------------------------|
| `runtime`       | Which runtime to use: `claude-code` or `codex`           |
| `timeout_secs`  | Per-task agent timeout in seconds                        |

### `[agent.claude-code]`

| Key      | Description                                                   |
|----------|---------------------------------------------------------------|
| `binary` | Path to the `claude` binary (default: looked up on `$PATH`)   |
| `model`  | Model identifier passed to `--model`                          |

### `[agent.permissions]`

Toggles for which agent tools Skillterm will allow when constructing tasks.

| Key                 | Effect                                          |
|---------------------|-------------------------------------------------|
| `allow_web_search`  | Permit the agent to use WebSearch               |
| `allow_web_fetch`   | Permit the agent to use WebFetch                |
| `allow_bash`        | Permit the agent to run Bash (for man pages etc.) |

### `[shell]`

| Key                | Description                                       |
|--------------------|---------------------------------------------------|
| `auto_complete`    | Enable shell completion integration               |
| `max_completions`  | Maximum number of completions to return          |

### `[registry]`

| Key          | Description                                                 |
|--------------|-------------------------------------------------------------|
| `sources`    | Ordered list of registry sources (`claudeskillspro`, `github`) |
| `auto_sync`  | Sync the local cache automatically                          |

## Environment variables

The agent runtimes themselves rely on their own environment variables:

| Variable             | Used by      |
|----------------------|--------------|
| `ANTHROPIC_API_KEY`  | Claude Code  |
| `OPENAI_API_KEY`     | Codex        |

Skillterm passes the user's environment through to the spawned agent process.
