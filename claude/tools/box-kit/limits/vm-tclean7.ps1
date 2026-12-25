"before D: free {0:N1} GB" -f ((Get-PSDrive D).Free/1GB)
foreach ($p in 'D:\target-s2-libwin\debug','D:\target-b13\debug','D:\target-b13\release','D:\target-s2-ddrag\debug','D:\target-s2-pagenote\debug') {
  $root = Split-Path $p -Parent
  if (-not (Test-Path "$root\CACHEDIR.TAG")) { "SKIP no tag: $p"; continue }
  if (Test-Path $p) { Remove-Item -LiteralPath $p -Recurse -Force -ErrorAction SilentlyContinue; "removed $p exists_after=$(Test-Path $p)" } else { "missing $p" }
}
"after D: free {0:N1} GB" -f ((Get-PSDrive D).Free/1GB)
