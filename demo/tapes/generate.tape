Source "/demo/tapes/settings.tape"
Output "/out/generate.gif"
Output "/out/generate.webm"
Output "/out/generate.mp4"

Type "skillterm generate jq" Sleep 400ms Enter
Sleep 10s
Type "skillterm show jq" Sleep 300ms Enter
Sleep 2.5s
Screenshot "/out/generate.png"
Sleep 3s
