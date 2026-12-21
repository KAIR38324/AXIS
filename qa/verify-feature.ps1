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
  $null=Get-AxisControl '从参考样式开始'
  $null=Get-AxisControl '新建项目'
  if(Find-AxisControl '切换项目'){throw 'Expected the independent start page'}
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
  Invoke-AxisButton '从参考样式开始'
  $null=Get-AxisControl '样机交付演练'
  $null=Get-AxisControl '工作室改造'
  $null=Get-AxisControl '作品集上线'
  $null=Get-AxisControl '切换项目'
  $null=Get-AxisControl '展开 需求与选型'
  Start-Sleep -Milliseconds 340
  Save-AxisFrame $window.Current.NativeWindowHandle 'overview'
  Invoke-AxisButton '我的一天'
  $null=Get-AxisControl '当日完成 性能测试' 'CheckBox'
  $null=Get-AxisControl '当日完成 确认照明布局' 'CheckBox'
  $null=Get-AxisControl '当日完成 校对项目文案' 'CheckBox'
  $null=Get-AxisControl '3 小时 15 分' 'Text'
  Start-Sleep -Milliseconds 300
  Save-AxisFrame $window.Current.NativeWindowHandle 'daily'
  Invoke-AxisButton '甘特图'
  $null=Get-AxisControl '展开 需求与选型'
  Invoke-AxisButton '切换项目'
  # The rail, switcher and task grid share the same text. Only the rail
  # and the open switcher expose a pressed state. Select the latter.
  $choice=Wait-AxisResult {
    $options=@(Get-AxisElements | Where-Object {
      $_.Current.Name -eq '样机交付演练' -and $_.GetSupportedPatterns() -contains [System.Windows.Automation.TogglePattern]::Pattern
    })
    if($options.Count -eq 2){$options[1]}
  } 'Project picker entry missing'
  $choice.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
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
  $null=Get-AxisControl '从参考样式开始'
  if(Find-AxisControl '切换项目'){throw 'Workspace appeared on relaunch'}
  $null=Get-AxisControl '我的工作区' 'Text'
  Start-Sleep -Milliseconds 350
  Save-AxisFrame $window.Current.NativeWindowHandle 'start'
  Invoke-AxisButton '工作室改造'
  $null=Get-AxisControl '切换项目'
  $null=Get-AxisControl '灯具安装'
  $handle=[IntPtr]$window.Current.NativeWindowHandle
  if(![AxisWindow]::PostMessage($handle,16,0,0)){throw 'Close failed'}
  $null=Wait-AxisResult { ![AxisWindow]::IsWindowVisible($handle) } 'Tray was not entered'
  $duplicate=Start-AxisTestWindow
  try {
    if(!$duplicate.WaitForExit(10000) -or $duplicate.ExitCode){throw 'Reactivation failed'}
  } finally {if(!$duplicate.HasExited){$duplicate.Kill()}}
  Open-AxisWindow $proc
  $null=Get-AxisControl '从参考样式开始'
  if(Find-AxisControl '切换项目'){throw 'Restored the workbench instead of the start page'}
  Invoke-AxisButton '项目总览'
  $null=Get-AxisControl '展开 需求与选型'
  $null=Get-AxisControl '展开 空间与照明'
  $null=Get-AxisControl '展开 内容与发布'
  Invoke-AxisButton '我的一天'
  $null=Get-AxisControl '3 小时 15 分' 'Text'
  if(Find-AxisControl '新建空白项目'){throw 'Unexpected welcome surface'}
  Invoke-AxisButton '设置'
  Invoke-AxisButton '完全退出'
  if(!$proc.WaitForExit(9000)){throw 'Incomplete reopen exit'}
  Write-Output "PASS start > import > portfolio > daily > both ports > resize > relaunch > project > tray > start > overview > daily"
}finally{if(!$proc.HasExited){$proc.Kill();$proc.WaitForExit()}}
