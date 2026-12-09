Source "/demo/tapes/settings.tape"
Output "/out/hero.gif"
Output "/out/hero.webm"
Output "/out/hero.mp4"

# VHS starts zsh without ~/.zshrc; load the integration off camera.
Hide
Type 'eval "$(skillterm init zsh)" && clear' Enter
Sleep 1s
Show

Type "skillterm generate jq" Sleep 400ms Enter
Sleep 10s
Type "ls ~/.claude/skills/jq/references" Sleep 300ms Enter
Sleep 1.5s
Type "show pods that are not running in any namespace" Sleep 600ms
Ctrl+G
Sleep 3s
Screenshot "/out/hero.png"
Sleep 2s
