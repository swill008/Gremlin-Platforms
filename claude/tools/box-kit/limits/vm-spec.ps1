$cs = Get-CimInstance Win32_ComputerSystem
$cpu = Get-CimInstance Win32_Processor
"CPU: {0} | sockets {1} | cores {2} | logical {3} | max {4} MHz" -f ($cpu | Select-Object -First 1).Name, @($cpu).Count, ($cpu | Measure-Object NumberOfCores -Sum).Sum, ($cpu | Measure-Object NumberOfLogicalProcessors -Sum).Sum, ($cpu | Select-Object -First 1).MaxClockSpeed
"RAM: {0:N1} GB total" -f ($cs.TotalPhysicalMemory/1GB)
$os = Get-CimInstance Win32_OperatingSystem
"RAM free now: {0:N1} GB" -f ($os.FreePhysicalMemory/1MB)
"OS: {0} {1}" -f $os.Caption, $os.Version
