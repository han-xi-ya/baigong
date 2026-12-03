param([Parameter(Mandatory=$true)][int]$ProcId,
      [Parameter(Mandatory=$true)][string]$Out)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public class BaigongCapture {
    public delegate bool Callback(IntPtr hwnd, IntPtr param);
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] public static extern bool EnumWindows(Callback callback, IntPtr param);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out Rect rect);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd, IntPtr dc, uint flags);
    public static IntPtr Find(int pid) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((hwnd, param) => {
            uint owner;
            GetWindowThreadProcessId(hwnd, out owner);
            if (owner != (uint)pid || !IsWindowVisible(hwnd) || IsIconic(hwnd)) return true;
            var title = new StringBuilder(256);
            GetWindowTextW(hwnd, title, title.Capacity);
            if (title.Length == 0) return true;
            found = hwnd;
            return false;
        }, IntPtr.Zero);
        return found;
    }
}
"@
# GetWindowRect and PrintWindow must both use physical pixels at fractional DPI.
$previousDpi = [BaigongCapture]::SetThreadDpiAwarenessContext([IntPtr](-4))
try {
    $hwnd = [BaigongCapture]::Find($ProcId)
    if ($hwnd -eq [IntPtr]::Zero) { throw "No visible, non-minimized window for PID $ProcId" }
    $rect = New-Object BaigongCapture+Rect
    if (-not [BaigongCapture]::GetWindowRect($hwnd, [ref]$rect)) { throw 'GetWindowRect failed' }
    $width = $rect.Right - $rect.Left
    $height = $rect.Bottom - $rect.Top
    $bitmap = New-Object System.Drawing.Bitmap($width, $height)
    try {
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        try {
            $dc = $graphics.GetHdc()
            try {
                if (-not [BaigongCapture]::PrintWindow($hwnd, $dc, 2)) { throw 'PrintWindow failed' }
            } finally { $graphics.ReleaseHdc($dc) }
        } finally { $graphics.Dispose() }
        $bitmap.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
        Write-Output "SHOT ${width}x${height}, DPI $([BaigongCapture]::GetDpiForWindow($hwnd)) -> $Out"
    } finally { $bitmap.Dispose() }
} finally {
    if ($previousDpi -ne [IntPtr]::Zero) {
        [BaigongCapture]::SetThreadDpiAwarenessContext($previousDpi) | Out-Null
    }
}
