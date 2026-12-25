$p = Get-CimInstance Win32_Process -Filter "Name='cargo.exe'"
$ids = @{}; $p | % { $ids[$_.ProcessId] = 1 }
$p | ? { -not $ids.ContainsKey($_.ParentProcessId) -and $_.CommandLine -notmatch 'fmt|clippy' } | % { "{0} | {1}" -f $_.ProcessId, ($_.CommandLine -replace '\s+',' ').Substring(0, [Math]::Min(160, ($_.CommandLine).Length)) }
Get-PSDrive D | % { "D free GB: {0:N1}" -f ($_.Free/1GB) }
Get-ChildItem D:\ -Directory -Filter 'target*' | % { $_.Name }
