$now = Get-Date
"D: free {0:N1} GB" -f ((Get-PSDrive D).Free/1GB)
foreach ($d in Get-ChildItem D:\ -Directory | Where-Object { $_.Name -like 'target-*' -or $_.Name -like 'deploy-*' }) {
  $files = Get-ChildItem $d.FullName -Recurse -File -ErrorAction SilentlyContinue
  $s = ($files | Measure-Object Length -Sum).Sum/1GB
  $newest = $files | Sort-Object LastWriteTime -Descending | Select-Object -First 1
  $age = if ($newest) { [int]($now - $newest.LastWriteTime).TotalHours } else { -1 }
  if ($s -gt 0.3) { "{0,-24} {1,6:N1} GB  last write {2} h ago" -f $d.Name, $s, $age }
}
