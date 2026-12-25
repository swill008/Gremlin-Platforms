$procs = @(Get-CimInstance Win32_Process -Filter "Name='cargo.exe'")
$ids = @{}; Get-CimInstance Win32_Process | ForEach-Object { $ids["$($_.ProcessId)"] = $_.Name }
foreach ($p in $procs) { $cl = [string]$p.CommandLine; $par = $ids["$($p.ParentProcessId)"]; $skip = ($cl -match '\sfmt(\s|$)') -or ($par -eq 'cargo-clippy.exe') -or ($par -eq 'cargo.exe'); '{0} par={1} skip={2} {3}' -f $p.ProcessId, $par, $skip, ($cl -replace '^(.{0,70}).*','$1') }
