Get-ChildItem D:\src -Directory | ForEach-Object {
  $d=$_.FullName; if (Test-Path "$d\.git") {
    $dirty=(git -C $d status --porcelain 2>$null | Where-Object { $_ -notmatch '^\?\? (uv.lock|\.venv/)' }).Count
    $br=(git -C $d for-each-ref --format='%(objectname:short=10)' refs/heads 2>$null) -join ','
    "{0}`t{1}`t{2}" -f $_.Name,$dirty,$br }
}
