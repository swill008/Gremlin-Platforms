"D:\target top level: " + ((Get-ChildItem D:\target -Force | % { $_.Name }) -join ', ')
$d='D:\target-cfix-gp\debug'
$s=(Get-ChildItem $d -Recurse -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum/1GB
Remove-Item $d -Recurse -Force -ErrorAction SilentlyContinue
"{0} {1:N1} GB removed={2}" -f $d, $s, (-not (Test-Path $d))
Get-PSDrive D | % { "D free GB: {0:N1}" -f ($_.Free/1GB) }
