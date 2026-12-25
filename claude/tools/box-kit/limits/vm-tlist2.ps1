$now = Get-Date
"D: free {0:N1} GB" -f ((Get-PSDrive D).Free/1GB)
foreach ($d in Get-ChildItem D:\ -Directory -Filter 'target-ocpt9') {
  $p = $d.FullName
  $files = Get-ChildItem $p -Recurse -File -ErrorAction SilentlyContinue
  $s = ($files | Measure-Object Length -Sum).Sum/1GB
  $newest = $files | Sort-Object LastWriteTime -Descending | Select-Object -First 1
  $age = if ($newest) { [int]($now - $newest.LastWriteTime).TotalMinutes } else { -1 }
  "{0,-22} {1,6:N1} GB  last write {2} min ago  tag={3}" -f $d.Name, $s, $age, (Test-Path "$p\CACHEDIR.TAG")
}
