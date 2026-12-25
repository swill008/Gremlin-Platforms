$hits = Get-ChildItem D:\src -Directory | % { Join-Path $_.FullName '.cargo' } | ? { Test-Path $_ } | % { Get-ChildItem $_ -File } | Select-String -Pattern 'target-dir' -SimpleMatch
"config hits: " + (($hits | % { "$($_.Path): $($_.Line)" }) -join ' | ')
"user env CARGO_TARGET_DIR: " + [Environment]::GetEnvironmentVariable('CARGO_TARGET_DIR','User') + " / machine: " + [Environment]::GetEnvironmentVariable('CARGO_TARGET_DIR','Machine')
foreach ($d in 'D:\target','D:\target-cfix-gp') {
  $n = Get-ChildItem $d -Recurse -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
  "{0} newest file {1}  cargo-tag={2}" -f $d, $n.LastWriteTime.ToString('MM-dd HH:mm'), (Test-Path (Join-Path $d 'CACHEDIR.TAG')) }
