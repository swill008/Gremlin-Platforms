Get-ChildItem D:\tmp\b13 -Recurse -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 6 | % { "{0:HH:mm:ss} {1,10} {2}" -f $_.LastWriteTime, $_.Length, $_.FullName }
if (Test-Path D:\deploy-b13) { "deploy-b13 exists" } else { "no deploy-b13 yet" }
if (Test-Path D:\target-b13\release) { $n = Get-ChildItem D:\target-b13\release -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1; "target-b13 newest: {0:HH:mm:ss} {1}" -f $n.LastWriteTime, $n.Name }
