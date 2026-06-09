# Shell Setup

`skillterm init <shell>` prints a small integration script. Source it from your shell rc file to get the `Ctrl+G` natural-language-to-command binding and to make generated skills available to completion.

## Zsh

```bash
# ~/.zshrc
eval "$(skillterm init zsh)"
```

## Bash

```bash
# ~/.bashrc
eval "$(skillterm init bash)"
```

## Fish

```fish
# ~/.config/fish/config.fish
skillterm init fish | source
```

## What you get

- A `Ctrl+G` widget that takes whatever you've typed on the prompt line, sends it to `skillterm assist`, and replaces the line with a CLI command suggestion.
- Tab completion that draws on locally installed skills under `~/.skillterm/skills/`.

The `assist` path uses a fast model (haiku by default) so responses come back in a couple of seconds.
