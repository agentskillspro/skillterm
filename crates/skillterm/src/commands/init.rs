//! Init command - outputs shell integration scripts

use anyhow::{bail, Result};

/// Run the init command
pub fn run(shell: String) -> Result<()> {
    let script = match shell.to_lowercase().as_str() {
        "zsh" => ZSH_SCRIPT,
        "bash" => BASH_SCRIPT,
        "fish" => FISH_SCRIPT,
        _ => bail!("Unsupported shell: {}. Supported: zsh, bash, fish", shell),
    };

    print!("{}", script);
    Ok(())
}

const ZSH_SCRIPT: &str = r#"
# Skillterm shell integration for Zsh
# Add to ~/.zshrc: eval "$(skillterm init zsh)"

# Ctrl+G: Convert current line to command using AI
function _skillterm_assist() {
    local input="$BUFFER"

    if [[ -z "$input" ]]; then
        return
    fi

    # Show thinking indicator
    zle -M "skillterm: thinking..."

    # Call skillterm assist
    local result
    result=$(skillterm assist "$input" 2>/dev/null)
    local exit_code=$?

    # Clear message
    zle -M ""

    if [[ $exit_code -eq 0 && -n "$result" ]]; then
        # Replace buffer with result
        BUFFER="$result"
        CURSOR=${#BUFFER}
    else
        zle -M "skillterm: failed to generate command"
    fi

    zle redisplay
}

# Register the widget
zle -N _skillterm_assist

# Bind to Ctrl+G
bindkey '^G' _skillterm_assist

# Optional: Also bind to Ctrl+X Ctrl+G for terminals where Ctrl+G is captured
bindkey '^X^G' _skillterm_assist
"#;

const BASH_SCRIPT: &str = r#"
# Skillterm shell integration for Bash
# Add to ~/.bashrc: eval "$(skillterm init bash)"

# Ctrl+G: Convert current line to command using AI
_skillterm_assist() {
    local input="$READLINE_LINE"

    if [[ -z "$input" ]]; then
        return
    fi

    # Show thinking indicator (on stderr so it doesn't affect readline)
    echo -ne "\rskillterm: thinking..." >&2

    # Call skillterm assist
    local result
    result=$(skillterm assist "$input" 2>/dev/null)
    local exit_code=$?

    # Clear the thinking message
    echo -ne "\r\033[K" >&2

    if [[ $exit_code -eq 0 && -n "$result" ]]; then
        # Replace line with result
        READLINE_LINE="$result"
        READLINE_POINT=${#READLINE_LINE}
    else
        echo -e "\rskillterm: failed to generate command" >&2
    fi
}

# Bind to Ctrl+G
bind -x '"\C-g": _skillterm_assist'

# Optional: Also bind to Ctrl+X Ctrl+G
bind -x '"\C-x\C-g": _skillterm_assist'
"#;

const FISH_SCRIPT: &str = r#"
# Skillterm shell integration for Fish
# Add to ~/.config/fish/config.fish: skillterm init fish | source

# Ctrl+G: Convert current line to command using AI
function _skillterm_assist
    set -l input (commandline)

    if test -z "$input"
        return
    end

    # Show thinking indicator
    echo -n "skillterm: thinking..." >&2

    # Call skillterm assist
    set -l result (skillterm assist "$input" 2>/dev/null)
    set -l exit_code $status

    # Clear thinking message
    echo -ne "\r\033[K" >&2

    if test $exit_code -eq 0 -a -n "$result"
        # Replace commandline with result
        commandline -r "$result"
        commandline -f end-of-line
    else
        echo "skillterm: failed to generate command" >&2
    end
end

# Bind to Ctrl+G
bind \cg _skillterm_assist

# Optional: Also bind to Alt+G for terminals where Ctrl+G is captured
bind \eg _skillterm_assist
"#;
