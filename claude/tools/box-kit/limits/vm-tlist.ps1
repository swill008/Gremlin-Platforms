$now = Get-Date
"D: free {0:N1} GB" -f ((Get-PSDrive D).Free/1GB)
foreach ($n in 'target-s2b-int','target-tm9','target-lights','target-c') {
  $p = "D:\$n"; if (-not (Test-Path $p)) { "$n missing"; continue }
  $s = (Get-ChildItem $p -Recurse -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum/1GB
  $newest = Get-ChildItem $p -Recurse -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
  "{0,-18} {1,6:N1} GB  last write {2} min ago  tag={3}" -f $n, $s, [int]($now - $newest.LastWriteTime).TotalMinutes, (Test-Path "$p\CACHEDIR.TAG")
}
