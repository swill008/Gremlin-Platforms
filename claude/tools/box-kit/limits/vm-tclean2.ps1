foreach ($d in 'D:\target\debug','D:\target\release') {
  $s=(Get-ChildItem $d -Recurse -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum/1GB
  Remove-Item $d -Recurse -Force -ErrorAction SilentlyContinue
  "{0} {1:N1} GB removed={2}" -f $d, $s, (-not (Test-Path $d)) }
Get-PSDrive D | % { "D free GB: {0:N1}" -f ($_.Free/1GB) }
