$s = Get-Counter -Counter '\Processor(_Total)\% Processor Time','\Memory\Available MBytes' -SampleInterval 1 -MaxSamples 60
$cpu = @(); $mem = @()
foreach ($x in $s) { foreach ($c in $x.CounterSamples) { if ($c.Path -like '*processor*') { $cpu += $c.CookedValue } else { $mem += $c.CookedValue } } }
$avg = ($cpu | Measure-Object -Average).Average
$min = ($mem | Measure-Object -Minimum).Minimum / 1024
$last = $mem[-1] / 1024
$first = $mem[0] / 1024
$procs = @(Get-CimInstance Win32_Process -Filter "Name='cargo.exe'")
$ids = @{}; Get-CimInstance Win32_Process | ForEach-Object { $ids["$($_.ProcessId)"] = $_.Name }
$n = 0
foreach ($p in $procs) { $cl = [string]$p.CommandLine; $par = $ids["$($p.ParentProcessId)"]; if ($cl -match '\sfmt(\s|$)') { continue }; if ($par -eq 'cargo-clippy.exe') { continue }; if ($par -eq 'cargo.exe') { continue }; $n++ }
$d = (Get-PSDrive D).Free / 1GB
'{0:N1} {1:N2} {2:N2} {3:N2} {4} {5:N1}' -f $avg, $min, $first, $last, $n, $d
