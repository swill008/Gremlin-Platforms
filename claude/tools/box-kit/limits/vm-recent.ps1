"D: free {0:N1} GB" -f ((Get-PSDrive D).Free/1GB)
Get-ChildItem D:\ -Directory | Sort-Object LastWriteTime -Descending | Select-Object -First 8 | ForEach-Object { "{0,-28} {1}" -f $_.Name, $_.LastWriteTime.ToString('HH:mm') }
Get-Process | Sort-Object IO -Descending -ErrorAction SilentlyContinue | Select-Object -First 1 | Out-Null
Get-CimInstance Win32_Process | Where-Object { $_.Name -match 'python|gremlin|cargo|rustc|link|qmltest|robocopy' } | ForEach-Object { "{0,-18} {1,6} {2}" -f $_.Name, $_.ProcessId, ($_.CommandLine -replace '\s+',' ').Substring(0, [Math]::Min(110, ($_.CommandLine -replace '\s+',' ').Length)) }
