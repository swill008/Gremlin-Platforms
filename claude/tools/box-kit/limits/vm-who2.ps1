$p = Get-CimInstance Win32_Process -Filter "Name='cargo.exe'"
$ids = @{}; $p | % { $ids[$_.ProcessId] = 1 }
$p | ? { -not $ids.ContainsKey($_.ParentProcessId) -and $_.CommandLine -notmatch ' fmt' } | % {
  $t = ''; if ($_.CommandLine -match 'target-dir[ =]"?([^" ]+)') { $t = $matches[1] }
  $env = (Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue).StartTime
  "{0} start {1:HH:mm:ss} | {2}" -f $_.ProcessId, $env, (($_.CommandLine -replace '\s+',' ') -replace '^.*cargo(\.exe)?"? ','').Substring(0,[Math]::Min(90,(($_.CommandLine -replace '\s+',' ') -replace '^.*cargo(\.exe)?"? ','').Length))
}
Get-CimInstance Win32_Process -Filter "Name='rustc.exe'" | Group-Object { $_.CommandLine -replace '.*--out-dir "?([A-Z]:\\[^\\]+).*','$1' } | % { "rustc in {0}: {1}" -f $_.Name, $_.Count }
