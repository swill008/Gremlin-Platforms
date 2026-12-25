"before D: free {0:N1} GB" -f ((Get-PSDrive D).Free/1GB)
$busy = Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -match 'r-names-base' }
if ($busy) { "SKIP: in use by " + ($busy | ForEach-Object { $_.ProcessId }) -join ','; exit }
foreach ($p in 'D:\src\r-names-base','D:\target-r-names-base','D:\deploy-r-names-base') {
  if (Test-Path $p) { Remove-Item -LiteralPath $p -Recurse -Force -ErrorAction SilentlyContinue; "removed $p exists_after=$(Test-Path $p)" } else { "absent $p" }
}
"after D: free {0:N1} GB" -f ((Get-PSDrive D).Free/1GB)
