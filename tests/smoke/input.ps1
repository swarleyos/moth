# Real mouse and keyboard input for official.mjs --input. For about two seconds a
# window covers every screen, so that no click can reach anything else.
#   -Target 0: a plain window, which counts the clicks. Otherwise: the MOTH process to put there.
param([int]$Target = 0, [int]$Presses = 1, [int]$Milliseconds = 1500)
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Windows.Forms;
public class Cover : Form {
  public int Left_, Right_;
  protected override bool ShowWithoutActivation { get { return true; } }
  protected override CreateParams CreateParams { get { var p = base.CreateParams; p.ExStyle |= 0x08000000 | 0x8 | 0x80; return p; } }
  protected override void WndProc(ref Message m) {
    if (m.Msg == 0x201 || m.Msg == 0x203) Left_++;
    if (m.Msg == 0x204 || m.Msg == 0x206) Right_++;
    if (m.Msg == 0x21) { m.Result = (IntPtr)3; return; }
    base.WndProc(ref m);
  }
}
public static class Native {
  [StructLayout(LayoutKind.Sequential)] public struct LastInput { public uint Size; public uint Time; }
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool GetLastInputInfo(ref LastInput i);
  [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr w, IntPtr after, int x, int y, int cx, int cy, uint flags);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr w, out Rect r);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  public static double Idle() { var i = new LastInput { Size = 8 }; GetLastInputInfo(ref i); return ((uint)Environment.TickCount - i.Time) / 1000.0; }
  public static void Shortcut() {
    foreach (byte k in new byte[] { 0x11, 0x12, 0x75 }) keybd_event(k, 0, 0, UIntPtr.Zero);
    foreach (byte k in new byte[] { 0x75, 0x12, 0x11 }) keybd_event(k, 0, 2, UIntPtr.Zero);
  }
}
'@
[void][Native]::SetProcessDPIAware()
# Not while someone is typing or pointing.
$deadline = (Get-Date).AddSeconds(60)
while ([Native]::Idle() -lt 3) {
  if ((Get-Date) -gt $deadline) { Write-Output '{"busy":true}'; exit }
  Start-Sleep -Milliseconds 200
}
$screen = [System.Windows.Forms.SystemInformation]::VirtualScreen
$cover = $null; $window = [IntPtr]::Zero; $old = New-Object Native+Rect
if ($Target -eq 0) {
  $cover = New-Object Cover
  $cover.FormBorderStyle = 'None'; $cover.StartPosition = 'Manual'; $cover.Bounds = $screen
  $cover.BackColor = 'DimGray'; $cover.Text = 'MOTH test'
  $cover.Show()
} else {
  $window = (Get-Process -Id $Target).MainWindowHandle
  [void][Native]::GetWindowRect($window, [ref]$old)
  [void][Native]::SetWindowPos($window, [IntPtr](-1), $screen.X, $screen.Y, $screen.Width, $screen.Height, 0x10)
}
try {
  for ($i = 0; $i -lt $Presses; $i++) {
    [Native]::Shortcut()
    $until = (Get-Date).AddMilliseconds($Milliseconds)
    while ((Get-Date) -lt $until) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 5 }
  }
} finally {
  if ($cover) { $cover.Close() }
  else { [void][Native]::SetWindowPos($window, [IntPtr](-2), $old.L, $old.T, $old.R - $old.L, $old.B - $old.T, 0x10) }
}
if ($cover) { "{""left"":$($cover.Left_),""right"":$($cover.Right_)}" } else { '{}' }
