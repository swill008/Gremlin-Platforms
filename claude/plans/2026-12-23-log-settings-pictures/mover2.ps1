Add-Type @"
using System; using System.Runtime.InteropServices; using System.Collections.Generic;
public class HB2 {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc p, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern IntPtr MonitorFromWindow(IntPtr h, uint f);
  [DllImport("user32.dll")] public static extern IntPtr MonitorFromPoint(POINT p, uint f);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f);
  public struct POINT { public int X, Y; }
  // Moves every visible window of these processes that sits on the main screen to a lower side screen (logical 2700,1800).
  public static int MoveOff(HashSet<uint> pids) {
    int n = 0; var prim = MonitorFromPoint(new POINT(), 1);
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p);
      if (pids.Contains(p) && IsWindowVisible(h) && !IsIconic(h) && MonitorFromWindow(h, 2) == prim) { SetWindowPos(h, IntPtr.Zero, -3000, 40, 0, 0, 0x0001 | 0x0004 | 0x0010); n++; }
      return true; }, IntPtr.Zero);
    return n; }
  public static List<uint> OnPrimary(HashSet<uint> pids) {
    var r = new List<uint>(); var prim = MonitorFromPoint(new POINT(), 1);
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p);
      if (pids.Contains(p) && IsWindowVisible(h) && !IsIconic(h) && MonitorFromWindow(h, 2) == prim) r.Add(p); return true; }, IntPtr.Zero);
    return r; }
}
"@
# Fast mover (2026-12-22 15:08): every 1 s, moves any visible window of a test copy (gremlin_app.exe, qml.exe) off the main screen. Never the user's gremlin_platforms.exe.
while ($true) {
  $tests = @(Get-Process -Name "Gremlin Input Tester" -ErrorAction SilentlyContinue)
  if ($tests.Count -gt 0) {
    $set = New-Object 'System.Collections.Generic.HashSet[uint32]'
    foreach ($t in $tests) { [void]$set.Add([uint32]$t.Id) }
    $n = [HB2]::MoveOff($set)
    if ($n -gt 0) { "$(Get-Date -Format HH:mm:ss) moved $n test window(s) off the main screen (pids $(($tests | ForEach-Object Id) -join ','))" }
  }
  Start-Sleep -Milliseconds 50
}
