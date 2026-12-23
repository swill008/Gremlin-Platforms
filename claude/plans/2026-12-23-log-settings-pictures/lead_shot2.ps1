# Lead's retry (2026-12-23): the tester on DISPLAY2 (same scaling as the main screen), Logs tab, screen copy of its window.
param([string]$Out = 'E:\RustBuild\mem\impact\pics2\TESTER-SHOT\lead-logs.png')
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes,System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public class W3 {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f);
  [DllImport("user32.dll")] public static extern IntPtr MonitorFromWindow(IntPtr h, uint f);
  [DllImport("user32.dll")] public static extern IntPtr MonitorFromPoint(POINT p, uint f);
  public struct POINT { public int X, Y; }
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
}
"@
# Physical pixels everywhere: per-monitor DPI aware (v2) before any window call.
[void][W3]::SetProcessDpiAwarenessContext([IntPtr](-4))
$B = 'E:\RustBuild\mem\impact\pics2\TESTER-SHOT'
$home2 = "$B\home"
$exe = 'C:\Users\Stacie\AppData\Local\Programs\Gremlin-Platforms\Gremlin Input Tester.exe'
$mover = Start-Process powershell.exe -ArgumentList '-NoLogo','-NoProfile','-ExecutionPolicy','Bypass','-File',"$B\mover2.ps1" -WindowStyle Hidden -PassThru
Start-Sleep -Milliseconds 300
$t = Start-Process $exe -ArgumentList '--test-home',"`"$home2`"",'--gremlin-dir',"`"$home2\Gremlin Platforms`"" -PassThru
"tester pid $($t.Id), mover pid $($mover.Id)"
$deadline = (Get-Date).AddSeconds(30)
while ((Get-Date) -lt $deadline -and $t.MainWindowHandle -eq 0) { Start-Sleep -Milliseconds 200; $t.Refresh() }
$h = $t.MainWindowHandle
Start-Sleep -Seconds 3
$prim = [W3]::MonitorFromPoint((New-Object W3+POINT), 1)
"on main screen: $([W3]::MonitorFromWindow($h,2) -eq $prim)"
# Bring it to the top of DISPLAY2 so a screen copy sees it (topmost only while copying).
[void][W3]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 0x0001 -bor 0x0002 -bor 0x0010)
$root = [System.Windows.Automation.AutomationElement]::FromHandle($h)
$c = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Logs')
$tab = $root.FindFirst('Descendants', $c)
if ($tab) {
  # A click posted to the window itself (no real mouse move): WM_LBUTTONDOWN / WM_LBUTTONUP at the tab's centre.
  $tr = $tab.Current.BoundingRectangle
  $pt = New-Object W3+POINT; $pt.X = [int]($tr.X + $tr.Width / 2); $pt.Y = [int]($tr.Y + $tr.Height / 2)
  [void][W3]::ScreenToClient($h, [ref]$pt)
  $lp = [IntPtr](($pt.Y -shl 16) -bor ($pt.X -band 0xFFFF))
  "Logs tab client point $($pt.X),$($pt.Y)"
  [void][W3]::PostMessage($h, 0x0201, [IntPtr]1, $lp); Start-Sleep -Milliseconds 120; [void][W3]::PostMessage($h, 0x0202, [IntPtr]0, $lp)
} else { "no Logs tab found" }
Start-Sleep -Seconds 3
$r = New-Object W3+RECT; [void][W3]::GetWindowRect($h, [ref]$r)
$w = $r.R - $r.L; $hh = $r.B - $r.T
"window rect $($r.L),$($r.T) ${w}x$hh"
$bmp = New-Object System.Drawing.Bitmap $w, $hh
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($r.L, $r.T, 0, 0, $bmp.Size)
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()
"saved $Out"
$cb = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Open folder')
$btn = $root.FindFirst('Descendants', $cb)
if ($btn) { $br = $btn.Current.BoundingRectangle; "open-folder rect (window coords): $([int]($br.X - $r.L)),$([int]($br.Y - $r.T)),$([int]$br.Width),$([int]$br.Height)" } else { "no Open folder button found" }
[void][W3]::SetWindowPos($h, [IntPtr](-2), 0, 0, 0, 0, 0x0001 -bor 0x0002 -bor 0x0010)
Stop-Process -Id $t.Id -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 500
Stop-Process -Id $mover.Id -ErrorAction SilentlyContinue
"tester left: $([bool](Get-Process -Id $t.Id -ErrorAction SilentlyContinue)); mover left: $([bool](Get-Process -Id $mover.Id -ErrorAction SilentlyContinue))"
