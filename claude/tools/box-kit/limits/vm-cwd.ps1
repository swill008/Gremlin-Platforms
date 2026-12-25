Get-CimInstance Win32_Process -Filter "Name='cargo.exe'" | % { $p=$_; $par = Get-CimInstance Win32_Process -Filter "ProcessId=$($p.ParentProcessId)"; "{0} parent {1} {2}" -f $p.ProcessId, $par.Name, (($par.CommandLine -replace '\s+',' ') -replace '^(.{0,110}).*','$1') }
Get-ChildItem Env: | ? Name -eq 'X' | Out-Null
Get-CimInstance Win32_Process -Filter "Name='cargo.exe'" | % { (Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue) } | Out-Null
