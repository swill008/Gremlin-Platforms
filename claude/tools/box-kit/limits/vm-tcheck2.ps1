$now = Get-Date
foreach ($n in 'target-s2-libwin','target-b13','target-s2-ddrag','target-s2-pagenote') {
  $p = "D:\$n"
  $tag = Test-Path "$p\CACHEDIR.TAG"
  $newest = Get-ChildItem $p -Recurse -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
  $age = [int]($now - $newest.LastWriteTime).TotalMinutes
  $subs = (Get-ChildItem $p -Directory | % { $_.Name }) -join ','
  $dr = @(Get-ChildItem $p -Directory -Recurse -Depth 1 -ErrorAction SilentlyContinue | ? { $_.Name -in 'debug','release' } | % { $_.FullName }) -join ' ; '
  "{0} tag={1} newest_min_ago={2} subdirs=[{3}] del=[{4}]" -f $n, $tag, $age, $subs, $dr
}
