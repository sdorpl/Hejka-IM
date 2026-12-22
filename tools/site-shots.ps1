# Zrzuty okien na witrynę w Windows (docs/ZRZUTY-WITRYNY.md). Wczytać w PowerShell: . .\site-shots.ps1
# Katalog skryptu musi zawierać: hejka-im.exe (z paczki wydania), py\ (przenośny Python i hejka-xmpp-testserver.exe),
# demo-data.py i rysunki\ (demo-data.py --draw). Wszystko – dane, WebView2, zrzuty – zostaje w tym katalogu.
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class W {
  public delegate bool P(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(P p, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("kernel32.dll")] public static extern IntPtr GetConsoleWindow();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, IntPtr e);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int s);
  public struct R { public int L, T, Rt, B; }
  public static List<string> Of(uint pid) { var o = new List<string>(); EnumWindows((h,l)=>{ uint p; GetWindowThreadProcessId(h,out p);
    if (p==pid && IsWindowVisible(h)) { var s=new StringBuilder(300); GetWindowText(h,s,300); if (s.Length>0) o.Add(h+"|"+s); } return true; }, IntPtr.Zero); return o; }
}
'@
[void][W]::SetProcessDPIAware()

# Dane pokazowe: serwer i rozmówcy; `say rozmowa` / `say marta` / `say pokoj`.
function Start-Demo {
  $i = New-Object Diagnostics.ProcessStartInfo "$here\py\python.exe", "`"$here\demo-data.py`" `"$here\dane`" --server `"$here\py\hejka-xmpp-testserver.exe`" --file-host pliki.localhost"
  $i.UseShellExecute = $false; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true; $i.CreateNoWindow = $true
  $script:demo = [Diagnostics.Process]::Start($i); $script:demo.StandardOutput.ReadLine()
}
function say($c) { $demo.StandardInput.WriteLine($c); $demo.StandardInput.Flush(); $demo.StandardOutput.ReadLine() }

# Program na własnym katalogu danych i własnym profilu WebView2 – obok zwykłej instalacji użytkownika.
function Start-App($settings = '{}') {
  [IO.File]::WriteAllText("$here\dane\settings.json", $settings)
  $env:HEJKA_DATA_DIR = "$here\dane"; $env:HEJKA_TEST_OWN_POPUPS = '1'; $env:HEJKA_TEST_WINDOW_SCALE = '1'; $env:WEBVIEW2_USER_DATA_FOLDER = "$here\webview"
  $script:app = Start-Process "$here\hejka-im.exe" -PassThru; Start-Sleep 6; wins
}
function wins { [W]::Of($app.Id) }
function win($t) { $w = wins | Where-Object { $_.Split('|',2)[1] -like "*$t*" } | Select-Object -First 1; if (!$w) { throw "nie ma okna $t" }; [IntPtr][long]$w.Split('|')[0] }
# Na wierzch i aktywne (samo SetForegroundWindow Windows ignoruje, gdy konsola nie jest aktywna).
function front($h) { [void][W]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 0x43); [void][W]::SetWindowPos($h, [IntPtr](-2), 0, 0, 0, 0, 0x43); [void][W]::SetForegroundWindow($h); Start-Sleep -m 300 }
function tap($x, $y) { [void][W]::SetCursorPos($x, $y); Start-Sleep -m 80; [W]::mouse_event(2,0,0,0,[IntPtr]::Zero); [W]::mouse_event(4,0,0,0,[IntPtr]::Zero); Start-Sleep -m 500 }
function console { $h = [W]::GetConsoleWindow(); [void][W]::SetWindowPos($h, [IntPtr]::Zero, 1060, 640, 840, 390, 0x40); front $h; tap 1300 655 }
function rect($h) { $r = New-Object W+R; [void][W]::DwmGetWindowAttribute($h, 9, [ref]$r, 16); $r }
function place($t, $x, $y, $w = 0, $h = 0) { [void][W]::SetWindowPos((win $t), [IntPtr]::Zero, $x, $y, $w, $h, $(if ($w) { 0x40 } else { 0x41 })) }
function click($t, $x, $y) { $h = win $t; front $h; $r = rect $h; tap ($r.L + $x) ($r.T + $y) }
function keys($k) { [Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -m 500 }

# Tło pod oknami: zasłania pulpit użytkownika bez zmiany tapety. `jasne` – barwne, żeby było widać Acrylic.
function Start-Backdrop($kind = 'granat') {
  if ($script:tlo) { Stop-Process $tlo -ErrorAction SilentlyContinue }
  $code = "Add-Type -A System.Windows.Forms,System.Drawing; `$f=New-Object Windows.Forms.Form; `$f.FormBorderStyle='None'; `$f.ShowInTaskbar=`$false; `$f.StartPosition='Manual'; `$f.Bounds=[Windows.Forms.Screen]::PrimaryScreen.Bounds; `$f.BackColor='#1c2135';"
  if ($kind -eq 'jasne') { $code += "`$f.add_Paint({ `$b=New-Object Drawing.Drawing2D.LinearGradientBrush(`$f.ClientRectangle,[Drawing.Color]::FromArgb(70,130,220),[Drawing.Color]::FromArgb(240,150,110),35); `$_.Graphics.FillRectangle(`$b,`$f.ClientRectangle) });" }
  $code += "[void]`$f.ShowDialog()"
  $script:tlo = Start-Process powershell -WindowStyle Hidden -PassThru -ArgumentList '-NoProfile','-EncodedCommand',([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code))); Start-Sleep 3
}
# Zrzut wspólnego prostokąta podanych okien (z marginesem) z ekranu.
function shot($name, $titles, $margin = 0) {
  [void][W]::SetWindowPos([W]::GetConsoleWindow(), [IntPtr]1, 0, 0, 0, 0, 0x13)   # konsola na spód
  $rs = @($titles | ForEach-Object { $h = win $_; front $h; Start-Sleep -m 500; rect $h })
  $l = ($rs.L | Measure-Object -Min).Minimum - $margin; $t = ($rs.T | Measure-Object -Min).Minimum - $margin
  $w = ($rs.Rt | Measure-Object -Max).Maximum + $margin - $l; $h = ($rs.B | Measure-Object -Max).Maximum + $margin - $t
  [void][W]::SetCursorPos(1900, 1060); Start-Sleep -m 600
  $b = New-Object Drawing.Bitmap ([int]$w), ([int]$h); $g = [Drawing.Graphics]::FromImage($b)
  $g.CopyFromScreen([int]$l, [int]$t, 0, 0, $b.Size); $b.Save("$here\$name.png"); $g.Dispose(); $b.Dispose(); "$name ${w}x$h"
}
function send($name) { curl.exe -fs -T "$here\$name.png" "$env:HEJKA_SITE_UPLOAD/$name.png" }
function Stop-All { foreach ($p in $app, $tlo) { if ($p) { Stop-Process $p -ErrorAction SilentlyContinue } }; if ($demo -and !$demo.HasExited) { say koniec; Start-Sleep 1 } }
