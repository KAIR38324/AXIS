# Operate only on a window obtained by process id from our isolated installation.
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class AxisSize {
 public static int Ink(byte[] pixels,int stride,int width) {
   int n=0;
   for(int row=0;row<pixels.Length;row+=stride)
     for(int x=0;x<width*3;x+=3)
       if(pixels[row+x+1]<180)n++;
   return n;
 }
 [StructLayout(LayoutKind.Sequential)] public struct Rect {public int Left,Top,Right,Bottom;}
 [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr z, int x,int y,int w,int height,uint flags);
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr mode);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint options);
}
'@
function Save-AxisFrame([IntPtr]$Handle,[string]$Name) {
  $area=New-Object AxisSize+Rect
  if(![AxisSize]::GetClientRect($Handle,[ref]$area)){throw 'Client size missing'}
  $img=[Drawing.Bitmap]::new($area.Right,$area.Bottom)
  $ctx=[Drawing.Graphics]::FromImage($img)
  try {
    $dc=$ctx.GetHdc()
    try {if(![AxisSize]::PrintWindow($Handle,$dc,3)){throw 'Window unavailable'}}
    finally {$ctx.ReleaseHdc($dc)}
    $img.Save((Join-Path $Root "$Name.png"),[Drawing.Imaging.ImageFormat]::Png)
  } finally {$ctx.Dispose();$img.Dispose()}
}
function Test-AxisWidths {
  $h=[IntPtr]$window.Current.NativeWindowHandle
  $previous=[AxisSize]::SetThreadDpiAwarenessContext(-4)
  try {
    $scale=[AxisSize]::GetDpiForWindow($h)/96
    $a=New-Object AxisSize+Rect
    $c=New-Object AxisSize+Rect
    $null=[AxisSize]::GetWindowRect($h,[ref]$a)
    $null=[AxisSize]::GetClientRect($h,[ref]$c)
    $dw=$a.Right-$a.Left-$c.Right
    $dh=$a.Bottom-$a.Top-$c.Bottom
    $actual=@()
    foreach($size in @(@(390,844),@(985,889),@(1280,800),@(1440,900),@(1120,740))){
      $width=[math]::Round($size[0]*$scale)
      $height=[math]::Round($size[1]*$scale)
      if(![AxisSize]::SetWindowPos($h,0,0,0,($width+$dw),($height+$dh),22)){throw 'Resize failed'}
      Start-Sleep -Milliseconds 320
      $null=[AxisSize]::GetClientRect($h,[ref]$c)
      if([math]::Abs($c.Right-$width) -gt 1 -or [math]::Abs($c.Bottom-$height) -gt 1){
        throw "Wanted $width x $height pixels, got $($c.Right) x $($c.Bottom)"
      }
      if ($size[0] -le 900) {
        Invoke-AxisButton '展开侧栏'
        $null=Get-AxisControl '任务表格'
        Invoke-AxisButton '任务表格'
        $null=Get-AxisControl '任务表格' 'Text'
      } else {
        Invoke-AxisButton '甘特图'
        $null=Get-AxisControl '甘特图' 'Text'
      }
      Start-Sleep -Milliseconds 260
      Save-AxisFrame $h "native-$($size[0])"
      $actual+=@($size[0])
    }
    $report.widths=$actual
    $report.deviceScale=$scale
    # Read only this process's client surface. Sampling the first task name
    # catches a blank body even when the chrome / title remain on screen.
    $samples=@()
    foreach($view in '任务表格','甘特图','任务表格','甘特图') {
      $button=Get-AxisControl $view
      $pattern=$button.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
      $pattern.Toggle()
      $clock=[Diagnostics.Stopwatch]::StartNew()
      do {
        $bmp=[Drawing.Bitmap]::new([int](500*$scale),[int](240*$scale))
        $ctx=[Drawing.Graphics]::FromImage($bmp)
        try {
          $dc=$ctx.GetHdc()
          try {if(![AxisSize]::PrintWindow($h,$dc,3)){throw 'Unable to sample AXIS'}}
          finally {$ctx.ReleaseHdc($dc)}
          $region=$bmp.Clone([Drawing.Rectangle]::new([int](312*$scale),[int](193*$scale),[int](110*$scale),[int](35*$scale)),[Drawing.Imaging.PixelFormat]::Format24bppRgb)
          try {
            $pixels=$region.LockBits([Drawing.Rectangle]::new(0,0,$region.Width,$region.Height),[Drawing.Imaging.ImageLockMode]::ReadOnly,$region.PixelFormat)
            try {
              $bytes=[byte[]]::new($pixels.Stride*$pixels.Height)
              [Runtime.InteropServices.Marshal]::Copy($pixels.Scan0,$bytes,0,$bytes.Length)
              $ink=[AxisSize]::Ink($bytes,$pixels.Stride,$region.Width)
            } finally {$region.UnlockBits($pixels)}
          } finally {$region.Dispose()}
          $samples+=@(@{view=$view;ms=$clock.ElapsedMilliseconds;ink=$ink;pixels=[int](110*$scale)*[int](35*$scale)})
        } finally {$ctx.Dispose();$bmp.Dispose()}
      } while ($clock.ElapsedMilliseconds -lt 360)
      $null=Get-AxisControl $view 'Text'
    }
    $samples | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Root 'motion.json')
    $report.motionSamples=$samples.Count
    $report.blankSamples=@($samples | Where-Object {$_.ink -lt 40 -or $_.ink -gt .75*$_.pixels}).Count
    if($report.blankSamples -or $samples.Count -lt 4){throw 'Check sampled content in motion.json'}
  } finally {$null=[AxisSize]::SetThreadDpiAwarenessContext($previous)}
}
