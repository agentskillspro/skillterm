Source "/demo/tapes/settings.tape"
Output "/out/assist.gif"
Output "/out/assist.webm"
Output "/out/assist.mp4"

# VHS starts zsh without ~/.zshrc; load the integration off camera.
Hide
Type 'eval "$(skillterm init zsh)" && clear' Enter
Sleep 1s
Show

Type "show pods that are not running in any namespace" Sleep 700ms
Ctrl+G
Sleep 3s
Ctrl+C
Type "convert demo.mov to a 720p mp4 without audio" Sleep 700ms
Ctrl+G
Sleep 3s
Ctrl+C
Type "list my open pull requests that need review" Sleep 700ms
Ctrl+G
Sleep 2.5s
Screenshot "/out/assist.png"
Sleep 2.5s
