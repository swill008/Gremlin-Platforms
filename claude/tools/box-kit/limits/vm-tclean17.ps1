"before D: free {0:N1} GB" -f ((Get-PSDrive D).Free/1GB)
$now = Get-Date
foreach ($n in 'target-g2-ws','target-p3suite-ws','target-negdrop','target-pausenews','target-nall','target-l-menus','target-g2-ui','target-p3suite-ui','target-n-layout','target-modefilter','target-gaps','target-n-unbound','deploy-nbcore','target-cfix-gp') {
  $root = "D:\$n"
  if (-not (Test-Path "$root\CACHEDIR.TAG")) { "SKIP no tag: $root"; continue }
  $newest = Get-ChildItem $root -Recurse -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
  $age = [int]($now - $newest.LastWriteTime).TotalMinutes
  if ($age -lt 15) { "SKIP written $age min ago: $root"; continue }
  foreach ($s in 'debug','release') { $p = "$root\$s"; if (Test-Path $p) { Remove-Item -LiteralPath $p -Recurse -Force -ErrorAction SilentlyContinue; "removed $p (last write $age min) exists_after=$(Test-Path $p)" } }
}
"after D: free {0:N1} GB" -f ((Get-PSDrive D).Free/1GB)
