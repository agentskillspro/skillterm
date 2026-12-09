//! `skillterm init <shell>`: shell integration.
//!
//! - **Ctrl+G** turns the current line (plain English or a half-written
//!   command) into a command, grounded in your installed skills.
//! - **Tab** completes subcommands and flags for tools that have a skill but
//!   no shell completion of their own. Existing completions are never replaced.

use anyhow::Result;
use clap::{Args, ValueEnum};

#[derive(Clone, Copy, ValueEnum)]
pub enum Shell {
    Zsh,
    Bash,
    Fish,
    #[value(alias = "pwsh")]
    Powershell,
}

#[derive(Args)]
pub struct Opts {
    /// Your shell
    #[arg(value_enum)]
    pub shell: Shell,

    /// Skip skill-powered Tab completion
    #[arg(long)]
    pub no_complete: bool,
}

pub fn run(o: Opts) -> Result<()> {
    print!("{}", script(o.shell, !o.no_complete));
    Ok(())
}

/// The integration script for `shell`.
pub fn script(shell: Shell, complete: bool) -> String {
    let (assist, completion) = match shell {
        Shell::Zsh => (ZSH_ASSIST, ZSH_COMPLETE),
        Shell::Bash => (BASH_ASSIST, BASH_COMPLETE),
        Shell::Fish => (FISH_ASSIST, FISH_COMPLETE),
        Shell::Powershell => (POWERSHELL_ASSIST, ""),
    };
    if complete {
        format!("{assist}{completion}")
    } else {
        assist.to_string()
    }
}

const ZSH_ASSIST: &str = r#"# skillterm shell integration for zsh
# Add to ~/.zshrc (after compinit): eval "$(skillterm init zsh)"

# Ctrl+G: turn the current line into a command.
_skillterm_assist() {
  [[ -z "$BUFFER" ]] && return
  zle -M "skillterm: thinking…"
  local result err errfile rc
  # The command comes from stdout only; diagnostics go to a temp file so
  # they can never end up in your command line.
  errfile=$(mktemp "${TMPDIR:-/tmp}/skillterm.XXXXXX") || return
  result=$(command skillterm assist -- "$BUFFER" 2>"$errfile")
  rc=$?
  err=$(<"$errfile")
  command rm -f -- "$errfile"
  if [[ $rc -eq 0 && -n "$result" ]]; then
    BUFFER="$result"
    CURSOR=${#BUFFER}
    zle -M ""
  else
    err=${err##*error: }
    zle -M "skillterm: ${err%%$'\n'*}"
  fi
  zle redisplay
}
zle -N _skillterm_assist
bindkey '^G' _skillterm_assist
bindkey '^X^G' _skillterm_assist
"#;

const ZSH_COMPLETE: &str = r#"
# Tab: complete from installed skills for tools without their own completion.
_skillterm_skill_complete() {
  local -a candidates
  candidates=("${(@f)$(command skillterm complete -- "${BUFFER[1,CURSOR]}" 2>/dev/null)}")
  (( ${#candidates} )) && [[ -n "${candidates[1]}" ]] && compadd -- "${candidates[@]}"
}
if (( $+functions[compdef] )); then
  for _skillterm_tool in ${(f)"$(command skillterm complete --list-tools 2>/dev/null)"}; do
    (( $+_comps[$_skillterm_tool] )) || compdef _skillterm_skill_complete "$_skillterm_tool"
  done
  unset _skillterm_tool
fi
"#;

const BASH_ASSIST: &str = r#"# skillterm shell integration for bash
# Add to ~/.bashrc: eval "$(skillterm init bash)"

# Ctrl+G: turn the current line into a command.
_skillterm_assist() {
  [[ -z "$READLINE_LINE" ]] && return
  printf '\rskillterm: thinking…' >&2
  local result err errfile rc
  # The command comes from stdout only; diagnostics go to a temp file so
  # they can never end up in your command line.
  errfile=$(mktemp "${TMPDIR:-/tmp}/skillterm.XXXXXX") || return
  result=$(command skillterm assist -- "$READLINE_LINE" 2>"$errfile")
  rc=$?
  err=$(<"$errfile")
  command rm -f -- "$errfile"
  printf '\r\033[K' >&2
  if [[ $rc -eq 0 && -n "$result" ]]; then
    READLINE_LINE="$result"
    READLINE_POINT=${#READLINE_LINE}
  else
    err="${err##*error: }"
    printf 'skillterm: %s\n' "${err%%$'\n'*}" >&2
  fi
}
bind -x '"\C-g": _skillterm_assist'
bind -x '"\C-x\C-g": _skillterm_assist'
"#;

const BASH_COMPLETE: &str = r#"
# Tab: complete from installed skills for tools without their own completion.
_skillterm_skill_complete() {
  local IFS=$'\n'
  COMPREPLY=($(command skillterm complete -- "${COMP_LINE:0:$COMP_POINT}" 2>/dev/null))
}
_skillterm_has_completion() {
  complete -p "$1" &>/dev/null && return 0
  local d
  for d in "${BASH_COMPLETION_USER_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/bash-completion}/completions" \
           /usr/share/bash-completion/completions /usr/local/share/bash-completion/completions \
           /opt/homebrew/share/bash-completion/completions /etc/bash_completion.d; do
    [[ -e "$d/$1" || -e "$d/$1.bash" || -e "$d/_$1" ]] && return 0
  done
  return 1
}
while IFS= read -r _skillterm_tool; do
  [[ -n "$_skillterm_tool" ]] || continue
  _skillterm_has_completion "$_skillterm_tool" || complete -o default -F _skillterm_skill_complete "$_skillterm_tool"
done < <(command skillterm complete --list-tools 2>/dev/null)
unset _skillterm_tool
"#;

const FISH_ASSIST: &str = r#"# skillterm shell integration for fish
# Add to ~/.config/fish/config.fish: skillterm init fish | source

# Ctrl+G: turn the current line into a command.
function _skillterm_assist
    set -l input (commandline)
    test -z "$input"; and return
    echo -n "skillterm: thinking…" >&2
    # The command comes from stdout only; diagnostics go to a temp file.
    set -l errfile (mktemp)
    set -l result (command skillterm assist -- "$input" 2>$errfile)
    set -l code $status
    set -l err (cat $errfile)
    rm -f -- $errfile
    echo -ne "\r\033[K" >&2
    if test $code -eq 0 -a -n "$result"
        commandline -r -- (string join \n -- $result)
        commandline -f end-of-line
    else
        echo "skillterm: "(string replace -r '.*error: ' '' -- $err[-1]) >&2
        commandline -f repaint
    end
end
bind \cg _skillterm_assist
bind \eg _skillterm_assist
"#;

const FISH_COMPLETE: &str = r#"
# Tab: complete from installed skills for tools without their own completion.
function __skillterm_skill_complete
    command skillterm complete -- (commandline -cp) 2>/dev/null
end
for _skillterm_tool in (command skillterm complete --list-tools 2>/dev/null)
    set -l _skillterm_has 0
    for _skillterm_dir in $fish_complete_path
        test -e $_skillterm_dir/$_skillterm_tool.fish; and set _skillterm_has 1
    end
    if test $_skillterm_has -eq 0
        complete -c $_skillterm_tool -f -a '(__skillterm_skill_complete)'
    end
end
set -e _skillterm_tool
"#;

const POWERSHELL_ASSIST: &str = r#"# skillterm shell integration for PowerShell (PSReadLine)
# Add to $PROFILE: Invoke-Expression (& skillterm init powershell | Out-String)

# Ctrl+G: turn the current line into a command.
Set-PSReadLineKeyHandler -Chord 'Ctrl+g' -BriefDescription 'skillterm assist' -ScriptBlock {
    $line = $null; $cursor = $null
    [Microsoft.PowerShell.PSConsoleReadLine]::GetBufferState([ref]$line, [ref]$cursor)
    if ([string]::IsNullOrWhiteSpace($line)) { return }
    # The command comes from stdout only; diagnostics go to a temp file.
    $errFile = New-TemporaryFile
    $result = & skillterm assist -- $line 2>$errFile
    $err = Get-Content $errFile -ErrorAction SilentlyContinue
    Remove-Item $errFile -ErrorAction SilentlyContinue
    if ($LASTEXITCODE -eq 0 -and $result) {
        [Microsoft.PowerShell.PSConsoleReadLine]::Replace(0, $line.Length, (($result | Out-String).TrimEnd()))
    } else {
        Write-Host "`nskillterm: $(($err | Select-Object -Last 1) -replace '.*error: ', '')" -ForegroundColor Yellow
        [Microsoft.PowerShell.PSConsoleReadLine]::InvokePrompt()
    }
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn check(shell: &str, flag: &str, script: &str) {
        let Ok(bin) = which::which(shell) else { return };
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("init");
        std::fs::write(&file, script).unwrap();
        let out = std::process::Command::new(bin)
            .arg(flag)
            .arg(&file)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{shell} syntax error: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[test]
    fn scripts_are_valid_syntax() {
        check("bash", "-n", &script(Shell::Bash, true));
        check("zsh", "-n", &script(Shell::Zsh, true));
        check("fish", "--no-execute", &script(Shell::Fish, true));
    }

    #[test]
    fn complete_is_optional() {
        assert!(script(Shell::Zsh, true).contains("compdef"));
        assert!(!script(Shell::Zsh, false).contains("compdef"));
        assert!(script(Shell::Powershell, true).contains("Ctrl+g"));
    }

    #[test]
    fn widgets_never_mix_diagnostics_into_the_command() {
        for s in [Shell::Zsh, Shell::Bash, Shell::Fish, Shell::Powershell] {
            let script = script(s, false);
            assert!(!script.contains("assist -- \"$BUFFER\" 2>&1"));
            assert!(
                !script.contains("2>&1"),
                "stderr must not be merged into the command"
            );
        }
    }

    /// Run the real bash widget against a fake skillterm that prints the
    /// command on stdout and a log line on stderr.
    #[cfg(unix)]
    #[test]
    fn bash_widget_inserts_only_stdout() {
        use std::os::unix::fs::PermissionsExt;
        let Ok(bash) = which::which("bash") else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let fake = dir.path().join("skillterm");
        std::fs::write(
            &fake,
            "#!/bin/sh\necho 'INFO noisy log' >&2\necho 'ls -la'\n",
        )
        .unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let widget = BASH_ASSIST.replace("bind -x", ": bind -x");
        let test = format!(
            "{widget}\nREADLINE_LINE='list files'\n_skillterm_assist 2>/dev/null\nprintf '%s' \"$READLINE_LINE\""
        );
        let out = std::process::Command::new(bash)
            .arg("-c")
            .arg(test)
            .env("PATH", format!("{}:/usr/bin:/bin", dir.path().display()))
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), "ls -la");
    }

    /// Same check for zsh, where some names (like `status`) are read-only.
    #[cfg(unix)]
    #[test]
    fn zsh_widget_inserts_only_stdout() {
        use std::os::unix::fs::PermissionsExt;
        let Ok(zsh) = which::which("zsh") else { return };
        let dir = tempfile::tempdir().unwrap();
        let fake = dir.path().join("skillterm");
        std::fs::write(
            &fake,
            "#!/bin/sh\necho 'INFO noisy log' >&2\necho 'ls -la'\n",
        )
        .unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        // Stub the line-editor builtins so the widget body runs outside ZLE.
        let widget = ZSH_ASSIST
            .replace("zle -N", ": zle -N")
            .replace("bindkey", ": bindkey");
        let test = format!(
            "zle() {{ :; }}\n{widget}\nBUFFER='list files'\n_skillterm_assist\nprintf '%s' \"$BUFFER\""
        );
        let out = std::process::Command::new(zsh)
            .arg("-fc")
            .arg(test)
            .env("PATH", format!("{}:/usr/bin:/bin", dir.path().display()))
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "ls -la",
            "stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[test]
    fn scripts_pass_input_after_double_dash() {
        for s in [Shell::Zsh, Shell::Bash, Shell::Fish, Shell::Powershell] {
            assert!(
                script(s, false).contains("assist -- "),
                "flag-like input must not be parsed as options"
            );
        }
    }
}
