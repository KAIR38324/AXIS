param([Parameter(Mandatory)][string]$Exe,[Parameter(Mandatory)][string]$Root,[switch]$ToolsOnly)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
$Root = (Resolve-Path -LiteralPath $Root).Path
$Exe = (Resolve-Path -LiteralPath $Exe).Path
if (!$Root.StartsWith('D:\') -or !(Test-Path -LiteralPath $Exe -PathType Leaf)) {throw 'Isolated D: workspace required'}
$profileDir = Join-Path $Root '本机数据'
$webDir = Join-Path $Root '渲染'
foreach($dir in $profileDir,$webDir){New-Item -Path $dir -ItemType Directory -Force | Out-Null}
$launchEnv=@{
  LOCALAPPDATA=$profileDir; APPDATA=$profileDir; HOME=$profileDir; USERPROFILE=$profileDir
  WEBVIEW2_USER_DATA_FOLDER=$webDir
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--force-renderer-accessibility --disable-background-networking --disable-component-update --disable-sync --no-first-run --proxy-server=http://127.0.0.1:9'
}
function Start-AxisTestWindow {
  Start-Process -FilePath $Exe -WorkingDirectory $Root -Environment $launchEnv -PassThru -WindowStyle Hidden
}
function Wait-AxisResult([scriptblock]$Read,[string]$Failure,[int]$Seconds=10) {
  $end=[DateTime]::UtcNow.AddSeconds($Seconds)
  do {
    $result=& $Read
    if ($result) {return $result}
    Start-Sleep -Milliseconds 80
  } while ([DateTime]::UtcNow -lt $end)
  if($script:window){
    $items=@(Get-AxisElements | Where-Object {$_.Current.ControlType.ProgrammaticName -eq 'ControlType.Button'} | ForEach-Object {$_.Current.Name})
    Write-Host ($items -join ' ')
  }
  throw $Failure
}
function Get-AxisElements {
  $script:window.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
}
function Find-AxisControl([string]$Name,[string]$Type='Button') {
  $match=[System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty,$Name)
  $window.FindAll([System.Windows.Automation.TreeScope]::Descendants,$match) | Where-Object {
    !$Type -or $_.Current.ControlType.ProgrammaticName -eq ('ControlType.'+$Type)
  } | Select-Object -Last 1
}
function Get-AxisControl([string]$Name,[string]$Type='Button') {
  Wait-AxisResult {Find-AxisControl $Name $Type} "AXIS missing $Type $Name"
}
function Invoke-AxisButton([string]$Name) {
  $control=Wait-AxisResult {
    $b=Find-AxisControl $Name
    if($b -and $b.Current.IsEnabled -and ($b.GetSupportedPatterns().ProgrammaticName -match '^(Invoke|Toggle|ExpandCollapse)Pattern')){$b}
  } "Button unavailable: $Name"
  if($control.GetSupportedPatterns() -contains [System.Windows.Automation.ExpandCollapsePattern]::Pattern){
    $control.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern).Expand()
    return
  }
  if($control.GetSupportedPatterns() -contains [System.Windows.Automation.TogglePattern]::Pattern){
    $control.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
    return
  }
  $control.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
}
function Open-AxisWindow($proc) {
  $mine=[System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ProcessIdProperty,[int]$proc.Id)
  $script:window=Wait-AxisResult {
    [System.Windows.Automation.AutomationElement]::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children,$mine) | Where-Object {$_.Current.Name -eq 'AXIS' -and !$_.Current.IsOffscreen} | Select-Object -First 1
  } 'No AXIS window'
  $null=Get-AxisControl '设置'
}
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class AxisWindow {
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
}
'@
function Get-AxisTree([int]$ParentId){
  $all=Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,Name,WorkingSetSize
  $ids=@($ParentId)
  do {
    $more=@($all | Where-Object {$_.ParentProcessId -in $ids -and $_.ProcessId -notin $ids})
    if(!$more.Count){break}
    $ids+=@($more.ProcessId)
  } while($true)
  $all | Where-Object {$_.ProcessId -in $ids}
}
$report=@{isolatedProfile=$true;newWindowsAccount=$false;physicalNetworkDisconnected=$false
  network='WebView2 HTTP proxy set to unused loopback, background networking disabled'
  automation='Windows UI Automation, production MSI payload'}
if($ToolsOnly){return}
$proc=Start-AxisTestWindow
try {
  Open-AxisWindow $proc
  Invoke-AxisButton '新建项目'
  $field=Get-AxisControl '项目名称' 'Edit'
  $field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue('隔离首启')
  $null=Wait-AxisResult {(Find-AxisControl '放弃输入').Current.IsEnabled} 'New project dialog unavailable'
  Start-Sleep -Milliseconds 220
  Invoke-AxisButton '新建项目'
  $null=Get-AxisControl '隔离首启'
  Invoke-AxisButton '设置'
  $null=Get-AxisControl '检查更新'
  Invoke-AxisButton '检查更新'
  $null=Get-AxisControl '尚未配置更新源，可继续离线使用。' ''
  $null=Get-AxisControl (Join-Path $profileDir 'AXIS/workspace') 'Text'
  $switch=Wait-AxisResult {
    $b=Find-AxisControl '登录 Windows 时启动'
    if($b -and $b.GetSupportedPatterns() -contains [System.Windows.Automation.TogglePattern]::Pattern){$b}
  } 'Login switch is not ready'
  $login=$switch.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
  $report.login=$login.Current.ToggleState -ne [System.Windows.Automation.ToggleState]::Off
  $report.offlineLaunch=$true
  Invoke-AxisButton '完全退出'
  if(!$proc.WaitForExit(10000) -or $proc.ExitCode){throw 'First clean exit failed'}
  $seed=& (Join-Path $env:CARGO_TARGET_DIR 'debug/examples/acceptance.exe') $Root (Get-Date -Format 'yyyy-MM-dd')
  if ($LASTEXITCODE){throw 'Seed failed'}
  $report.installed=($seed | ConvertFrom-Json).update.installed
  $proc=Start-AxisTestWindow
  Open-AxisWindow $proc
  $null=Get-AxisControl '隔离首启'
  $report.reopened=$true
  Invoke-AxisButton '项目总览'
  $null=Get-AxisControl '切换项目'
  . (Join-Path $PSScriptRoot 'widths.ps1')
  Test-AxisWidths
  foreach($view in '任务表格','里程碑','甘特图','我的一天'){
    Invoke-AxisButton $view
    if($view -ne '我的一天'){$null=Get-AxisControl $view 'Text'}
  }
  Invoke-AxisButton '开始计时 计时检查'
  $null=Get-AxisControl '停止计时 计时检查'
  $handle=[IntPtr]$window.Current.NativeWindowHandle
  if(![AxisWindow]::PostMessage($handle,16,0,0)){throw 'Close failed'}
  $null=Wait-AxisResult { ![AxisWindow]::IsWindowVisible($handle) } 'Tray was not entered'
  $reply=$seed | & node (Join-Path $PSScriptRoot 'offline.mjs') $Exe $profileDir
  if($LASTEXITCODE){throw 'Tray MCP failed'}
  $answer=$reply | ConvertFrom-Json
  $report.trayTimer=$answer.state
  $report.trayMcp=$answer.read -and ![AxisWindow]::IsWindowVisible($handle)
  $duplicate=Start-AxisTestWindow
  try {
    if(!$duplicate.WaitForExit(10000) -or $duplicate.ExitCode){throw 'Duplicate launch failed'}
  } finally {if(!$duplicate.HasExited){$duplicate.Kill()}}
  Open-AxisWindow $proc
  Invoke-AxisButton '我的一天'
  Invoke-AxisButton '停止计时 计时检查'
  $null=Get-AxisControl '开始计时 计时检查'
  $report.writers=@(Get-Process -Name axis-desktop | Where-Object Path -eq $Exe).Count
  $tree=Get-AxisTree $proc.Id
  if(!($tree.Name -contains 'msedgewebview2.exe')){throw 'Missing renderer'}
  Invoke-AxisButton '设置'
  Invoke-AxisButton '完全退出'
  if(!$proc.WaitForExit(10000) -or $proc.ExitCode){throw 'Final exit failed'}
  $null=Wait-AxisResult {!(Get-Process -Id $tree.ProcessId -ErrorAction SilentlyContinue)} 'Residual processes'
  $report.afterQuit=@(Get-Process -Id $tree.ProcessId -ErrorAction SilentlyContinue).Count
  $report | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Root 'run.json') -Encoding utf8
} finally {if(!$proc.HasExited){$proc.Kill();$proc.WaitForExit()}}
