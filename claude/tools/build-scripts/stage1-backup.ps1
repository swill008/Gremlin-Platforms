# BINDING-FLOW Stage 1: back up the user's data folder before the overnight install (answer 10 a).
# Copies C:\Users\Stacie\Gremlin Platforms (every file, the _Old and backup folders included) to
# E:\RustBuild\backup\gremlin-data-<yyyyMMdd-HHmm>\ and checks the copy's file count and byte total.
# Run only with the user's program closed (gremlin-ctl program exit save first). Reads the source only.
$ErrorActionPreference = 'Stop'
$src = 'C:\Users\Stacie\Gremlin Platforms'
$dst = 'E:\RustBuild\backup\gremlin-data-' + (Get-Date -Format 'yyyyMMdd-HHmm')
if (Get-Process -Name gremlin_platforms -ErrorAction SilentlyContinue) { throw 'Gremlin-Platforms is running: close it first' }
robocopy $src $dst /E /COPY:DAT /DCOPY:T /R:1 /W:1 /NP /NFL /NDL /LOG:"$dst.log" | Out-Null
if ($LASTEXITCODE -ge 8) { throw "robocopy failed ($LASTEXITCODE), see $dst.log" }
$a = Get-ChildItem -LiteralPath $src -Recurse -File -Force | Measure-Object -Property Length -Sum
$b = Get-ChildItem -LiteralPath $dst -Recurse -File -Force | Measure-Object -Property Length -Sum
"source: $($a.Count) files, $($a.Sum) bytes"
"backup: $($b.Count) files, $($b.Sum) bytes  ->  $dst"
if ($a.Count -ne $b.Count -or $a.Sum -ne $b.Sum) { throw 'BACKUP DIFFERS: do not install' }
'BACKUP OK'
