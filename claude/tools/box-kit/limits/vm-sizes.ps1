Get-PSDrive C,D | % { "{0}: free {1:N1} GB of {2:N1}" -f $_.Name, ($_.Free/1GB), (($_.Used+$_.Free)/1GB) }
Get-ChildItem D:\ -Directory | ? { $_.Name -like 'target*' -or $_.Name -like 'deploy*' } | % {
  $s = (Get-ChildItem $_.FullName -Recurse -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum/1GB
  "{0,-28} {1,6:N1} GB  {2}" -f $_.Name, $s, $_.LastWriteTime.ToString('HH:mm') }
