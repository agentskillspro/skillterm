# Shell Setup

Skillterm integrates with your shell's completion system to provide intelligent assistance when you press tab.

## Quick Setup

Run the init command and add the output to your shell config:

### Zsh

```bash
# Add to ~/.zshrc
eval "$(skillterm init zsh)"
```

### Bash

```bash
# Add to ~/.bashrc
eval "$(skillterm init bash)"
```

### Fish

```fish
# Add to ~/.config/fish/config.fish
skillterm init fish | source
```

## Manual Setup

If you prefer to see what's being added, use `--stdout`:

```bash
skillterm init zsh --stdout
```

This outputs the shell script so you can review and customize it.

## How It Works

### Zsh Integration

The zsh integration hooks into the completion system:

```zsh
# Skillterm ZSH Integration
_skillterm_complete() {
    local completions
    completions=(${(f)"$(skillterm complete --shell zsh "$BUFFER" "$CURSOR")"})
    if [[ ${#completions[@]} -gt 0 ]]; then
        _describe 'skillterm' completions
    fi
}

# Register with completion system
zstyle ':completion:*' completer _complete _skillterm_hook _ignored
```

### Bash Integration

The bash integration uses the programmable completion:

```bash
# Skillterm Bash Integration
_skillterm_complete() {
    local cur="${COMP_WORDS[COMP_CWORD]}"
    local line="${COMP_LINE}"
    local completions
    completions=$(skillterm complete --shell bash "$line" "$COMP_POINT")
    COMPREPLY=($(compgen -W "$completions" -- "$cur"))
}

complete -D -F _skillterm_complete
```

### Fish Integration

Fish uses its native completion system:

```fish
# Skillterm Fish Integration
function __skillterm_complete
    set -l line (commandline -cp)
    set -l cursor (commandline -C)
    skillterm complete --shell fish "$line" "$cursor"
end

complete -f -c '*' -a '(__skillterm_complete)'
```

## Verification

After adding the integration and restarting your shell:

```bash
# Test the integration
skillterm complete "git sta" 15
# Should output: status, stash, stage
```

## Keybindings

By default, skillterm hooks into tab completion. You can also add explicit keybindings:

### Zsh - Ctrl+X Ctrl+S

```zsh
bindkey '^X^S' _skillterm_complete
```

### Bash - Ctrl+X Ctrl+S

```bash
bind -x '"\C-x\C-s": _skillterm_complete'
```

## Configuration Options

Control shell behavior in `~/.skillterm/config.toml`:

```toml
[shell]
# Enable/disable auto-completion
auto_complete = true

# Maximum completions to show
max_completions = 20

# Enable skill suggestions
suggest_skills = true
```

## Troubleshooting

### Completions not appearing

1. Ensure shell integration is loaded:
   ```bash
   type _skillterm_complete  # Should show function definition
   ```

2. Check if skillterm is working:
   ```bash
   skillterm complete "git " 4
   ```

3. Reload your shell:
   ```bash
   exec $SHELL
   ```

### Slow completions

If completions are slow, check:

1. Network connectivity (for registry lookups)
2. LLM provider response time
3. Enable caching in config

### Conflicts with other completions

If skillterm conflicts with existing completions:

```zsh
# Lower priority for skillterm
zstyle ':completion:*' completer _complete _ignored _skillterm_hook
```

## Next Steps

- [First Skill](first-skill.md) - Generate your first skill
- [Configuration](../reference/config.md) - Advanced configuration
