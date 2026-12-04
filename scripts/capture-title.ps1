param([int]$ProcId,[string]$Title,[string]$Out)
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;using System.Runtime.InteropServices;using System.Text;
public class Cap2{
 public delegate bool CB(IntPtr h,IntPtr p);
 [StructLayout(LayoutKind.Sequential)] public struct Rect{public int L,T,R,B;}
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
 [DllImport("user32.dll")] public static extern bool EnumWindows(CB f,IntPtr p);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h,StringBuilder s,int n);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h,IntPtr d,uint f);
 public static IntPtr Find(int pid,string t){IntPtr f=IntPtr.Zero;EnumWindows((h,p)=>{uint o;GetWindowThreadProcessId(h,out o);if(o!=(uint)pid||!IsWindowVisible(h))return true;var s=new StringBuilder(256);GetWindowTextW(h,s,s.Capacity);if(s.ToString()!=t)return true;f=h;return false;},IntPtr.Zero);return f;}
}
"@
$prev=[Cap2]::SetThreadDpiAwarenessContext([IntPtr](-4))
try{
 $h=[Cap2]::Find($ProcId,$Title)
 if($h -eq [IntPtr]::Zero){ "NO_WINDOW:$Title"; exit }
 $r=New-Object Cap2+Rect; [void][Cap2]::GetWindowRect($h,[ref]$r)
 $w=$r.R-$r.L; $ht=$r.B-$r.T
 $b=New-Object System.Drawing.Bitmap($w,$ht)
 $g=[System.Drawing.Graphics]::FromImage($b); $dc=$g.GetHdc()
 if(-not [Cap2]::PrintWindow($h,$dc,2)){"PRINTWINDOW_FAILED";exit}
 $g.ReleaseHdc($dc); $g.Dispose()
 $b.Save($Out,[System.Drawing.Imaging.ImageFormat]::Png); $b.Dispose()
 "SHOT ${w}x${ht} -> $Out"
}finally{ if($prev -ne [IntPtr]::Zero){[void][Cap2]::SetThreadDpiAwarenessContext($prev)} }
