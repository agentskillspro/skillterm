Source "/demo/tapes/settings.tape"
Output "/out/install.gif"
Output "/out/install.webm"
Output "/out/install.mp4"

Type "skillterm install kubectl" Sleep 400ms Enter
Sleep 2s
Type "skillterm install gh" Sleep 400ms Enter
Sleep 2s
Type "skillterm list" Sleep 400ms Enter
Sleep 2s
Screenshot "/out/install.png"
Sleep 3s
