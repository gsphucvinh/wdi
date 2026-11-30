# Chụp vùng island ở giữa mép trên màn hình chính (px vật lý), tuỳ chọn rê chuột lên để giãn.
# Dùng: tools\dev\shot.ps1 -Out shot.png [-Toggle] [-Hover] [-Width 640] [-Height 160] [-DelayMs 900]
#   -Toggle: mở/thu viên thuốc qua event Local\WindyPill.DebugToggle (không đụng chuột).
#   -Hover:  rê chuột thật lên viên thuốc (cần người dùng không cầm chuột).
param([string]$Out = "shot.png", [switch]$Toggle, [switch]$Hover, [int]$Width = 640, [int]$Height = 160, [int]$DelayMs = 900, [int]$ParkY = 600)
$Out = Join-Path (Get-Location).Path $Out
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class WpShot {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
  [StructLayout(LayoutKind.Sequential)] public struct MOUSEINPUT { public int dx, dy; public uint data, flags, time; public IntPtr extra; }
  [StructLayout(LayoutKind.Sequential)] public struct INPUT { public uint type; public MOUSEINPUT mi; public long pad; }
  [DllImport("user32.dll")] public static extern uint SendInput(uint n, INPUT[] i, int size);
  public static void Move(int x, int y) {
    int w = GetSystemMetrics(0), h = GetSystemMetrics(1);
    var i = new INPUT[1]; i[0].type = 0;
    i[0].mi.dx = (int)((x * 65535L) / (w - 1)); i[0].mi.dy = (int)((y * 65535L) / (h - 1));
    i[0].mi.flags = 0x0001 | 0x8000;
    SendInput(1, i, Marshal.SizeOf(typeof(INPUT)));
  }
}
"@
[void][WpShot]::SetProcessDpiAwarenessContext([IntPtr]-4)
$sw = [WpShot]::GetSystemMetrics(0)
$left = [int](($sw - $Width) / 2)
if ($Toggle) { [System.Threading.EventWaitHandle]::OpenExisting('Local\WindyPill.DebugToggle').Set() | Out-Null }
if ($Hover) {
  [WpShot]::Move([int]($sw / 2) - 40, 60); Start-Sleep -Milliseconds 60
  foreach ($k in 0..8) { [WpShot]::Move([int]($sw / 2) - 40 + 5 * $k, 30 - 3 * $k); Start-Sleep -Milliseconds 25 }
}
Start-Sleep -Milliseconds $DelayMs
$bmp = New-Object System.Drawing.Bitmap $Width, $Height
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($left, 0, 0, 0, (New-Object System.Drawing.Size $Width, $Height))
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()
if ($Hover) { [WpShot]::Move([int]($sw / 2), $ParkY) }
"saved $Out ${Width}x$Height at x=$left"
