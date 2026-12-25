Get-ChildItem D:\ -Directory -Filter 'target*' | % { $_.Name }
foreach ($d in 'D:\target-pc-display','D:\target-s2-dedit') {
  if (Test-Path $d) { $s = (Get-ChildItem $d -Recurse -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum/1GB; Remove-Item $d -Recurse -Force -ErrorAction SilentlyContinue; "{0} {1:N1} GB removed={2}" -f $d, $s, (-not (Test-Path $d)) }
}
Get-PSDrive D | % { "D free GB: {0:N1}" -f ($_.Free/1GB) }
