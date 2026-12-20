#Requires -Version 7.4
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference='Stop'
$root=Join-Path $env:AXIS_TEST_OUTPUT ('acceptance/示范项目验收-'+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
Write-Output $root
. (Join-Path $PSScriptRoot 'native.ps1') -Root $root -Exe $Exe -ToolsOnly
. (Join-Path $PSScriptRoot 'widths.ps1')
$proc=Start-AxisTestWindow
try{
  Open-AxisWindow $proc
  $null=Get-AxisControl '导入示范项目'
  $null=Get-AxisControl '新建空白项目'
  if(Find-AxisControl '样机交付演练'){throw 'Demo was created implicitly'}
  # UI Automation can see the controls before WebView2 has presented its first frame.
  $null=Wait-AxisResult {
    Start-Sleep -Milliseconds 140
    Save-AxisFrame $window.Current.NativeWindowHandle 'empty'
    $img=[Drawing.Bitmap]::new((Join-Path $root 'empty.png'))
    try {
      $n=0
      for($x=[int]($img.Width*.3);$x -lt $img.Width*.9;$x+=12){
        for($y=[int]($img.Height*.3);$y -lt $img.Height*.8;$y+=8){
          if($img.GetPixel($x,$y).G -lt 200){$n++}
        }
      }
      $n -gt 18
    } finally {$img.Dispose()}
  } 'No painted empty state'
  Invoke-AxisButton '导入示范项目'
  $null=Get-AxisControl '样机交付演练'
  $null=Get-AxisControl '设备选型'
  $null=Get-AxisControl '从「设备选型」条尾拖出依赖'
  $null=Get-AxisControl '从「设备选型」任务行拖出依赖'
  Write-Output 'Both dependency ports visible to UIA'
  Test-AxisWidths
  $report | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $root 'visual.json')
  Invoke-AxisButton '设置'
  Invoke-AxisButton '完全退出'
  if(!$proc.WaitForExit(9000)){throw 'Incomplete exit'}
  $proc=Start-AxisTestWindow
  Open-AxisWindow $proc
  $null=Get-AxisControl '样机交付演练'
  $null=Get-AxisControl '设备选型'
  if(Find-AxisControl '新建空白项目'){throw 'Unexpected welcome surface'}
  Invoke-AxisButton '设置'
  Invoke-AxisButton '完全退出'
  if(!$proc.WaitForExit(9000)){throw 'Incomplete reopen exit'}
  Write-Output "PASS empty > import > both ports > resize > relaunch"
}finally{if(!$proc.HasExited){$proc.Kill();$proc.WaitForExit()}}
