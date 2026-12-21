#Requires -Version 7.4
# Run only against an extracted package. A fresh profile owns the disposable MCP
# grant. The credential stays in the child environment and is never logged.
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference='Stop'
if(!$env:AXIS_TEST_OUTPUT -or ![IO.Path]::GetFullPath($env:AXIS_TEST_OUTPUT).StartsWith('D:\',[StringComparison]::OrdinalIgnoreCase)){
 throw 'An isolated D: test directory is required'
}
$expectedExe=(Resolve-Path -LiteralPath $Exe).Path
if(!$expectedExe.StartsWith('D:\',[StringComparison]::OrdinalIgnoreCase)){throw 'Use the test binary on D:'}
$rev=$env:AXIS_TEST_OUTPUT
$root=Join-Path $rev ('native-daily-'+[Guid]::NewGuid().ToString('N').Substring(0,7))
$env:AXIS_TEST_OUTPUT=$root
$null=New-Item -ItemType Directory -Path $root
$root
. (Join-Path $PSScriptRoot 'native.ps1') -Root $root -Exe $expectedExe -ToolsOnly
. (Join-Path $PSScriptRoot 'widths.ps1')
function Set-DailyTestValue($control,$value){
 $control.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($value)
}
function Invoke-DailyRpc($method,$params){
 $script:seq=$script:seq+1
 $req=@{id=$script:seq;jsonrpc='2.0';method=$method;params=$params}|ConvertTo-Json -Depth 15 -Compress
 $helper.StandardInput.WriteLine($req)
 $helper.StandardInput.Flush()
 $pending=$helper.StandardOutput.ReadLineAsync()
 if(!$pending.Wait(7000)){throw "MCP timeout $method"}
 if(!$pending.Result){throw "MCP stopped $method"}
 $obj=$pending.Result|ConvertFrom-Json -Depth 30
 if($obj.error){throw "MCP error $($obj.error.code)"}
 return $obj.result
}
function Invoke-DailyTool($tool,$payload){
 $reply=Invoke-DailyRpc 'tools/call' @{name=$tool;arguments=$payload}
 if($reply.isError){throw "$tool failed: $($reply.structuredContent.code) $($reply.structuredContent.message)"}
 return $reply.structuredContent
}
$script:seq=0
$proc=Start-AxisTestWindow
$helper=$null
try{
 Open-AxisWindow $proc
 Invoke-AxisButton '从参考样式开始'
 $null=Get-AxisControl '切换项目'
 Invoke-AxisButton '我的一天'
 $null=Get-AxisControl '每日大纲'
 foreach($task in '性能测试','资料核对','外观复查','确认照明布局','校对项目文案'){
  $null=Get-AxisControl "当日完成 $task" 'CheckBox'
 }
 $null=Get-AxisControl '3 小时 15 分' 'Text'
 Start-Sleep -Milliseconds 420
 Save-AxisFrame $window.Current.NativeWindowHandle 'daily'
 'PASS native daily 5 tasks / 195 minutes'
 Invoke-AxisButton '月历'
 Start-Sleep -Milliseconds 450
 Save-AxisFrame $window.Current.NativeWindowHandle 'month'
 Invoke-AxisButton '每日大纲'
 Invoke-AxisButton '设置'
 Invoke-AxisButton '连接助手'
 Set-DailyTestValue (Get-AxisControl '客户端名称' 'Edit') 'Axis daily isolated test'
 foreach($scope in '全部及今后新建的项目','编辑任务与文档','个人日历','窗口定位'){
  $option=Get-AxisControl $scope 'CheckBox'
  $option.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
 }
 Invoke-AxisButton '生成配置'
 $field=Get-AxisControl 'MCP 配置' 'Edit'
 $conf=$field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value|ConvertFrom-Json
 if($conf.command -ne $Exe -or !$conf.env.AXIS_TOKEN){throw 'Unexpected isolated client configuration'}
 Invoke-AxisButton '已保存，隐藏配置'
 Invoke-AxisButton '关闭设置'
 $psi=[Diagnostics.ProcessStartInfo]::new($Exe,'--mcp')
 $psi.UseShellExecute=$false
 $psi.CreateNoWindow=$true
 $psi.RedirectStandardInput=$true
 $psi.RedirectStandardOutput=$true
 $psi.StandardInputEncoding=[Text.UTF8Encoding]::new($false)
 $psi.StandardOutputEncoding=[Text.UTF8Encoding]::new($false)
 foreach($kv in $launchEnv.GetEnumerator()){$psi.Environment[$kv.Key]=$kv.Value}
 $psi.Environment['AXIS_TOKEN']=$conf.env.AXIS_TOKEN
 $psi.Environment['AXIS_CHANNEL']=$conf.env.AXIS_CHANNEL
 $helper=[Diagnostics.Process]::Start($psi)
 $null=Invoke-DailyRpc 'initialize' @{protocolVersion='2025-06-18';capabilities=@{};clientInfo=@{name='axis isolated';version='1'}}
 $list=Invoke-DailyRpc 'tools/list' @{}
 foreach($t in 'agenda','outline_get','outline_save','outline_promote','navigate'){
  if($list.tools.name -notcontains $t){throw "Missing tool $t"}
 }
 $day=Get-Date -Format 'yyyy-MM-dd'
 $week=Invoke-DailyTool 'agenda' @{date=$day;count=7}
 if($week.days.Count -ne 7 -or $week.days[0].total -ne 195 -or $week.days[0].items.Count -ne 5){throw 'wrong daily agenda'}
 $project=$week.days[0].items[0].project
 $v=Invoke-DailyTool 'outline_get' @{date=$day;project=''}
 $put=Invoke-DailyTool 'outline_save' @{date=$day;project='';key='isolated-note-1';revision=$v.revision;rows=@(
  @{id='one';depth=0;kind='todo';text='联调待办';min=25;done=$false},
  @{id='two';depth=1;kind='bullet';text='标注 **校对结果**'}
 )}
 $null=Get-AxisControl '大纲行 联调待办' 'Edit'
 'PASS stdio MCP agenda and write reflected in WebView2'
 $check=Get-AxisControl '当日完成 联调待办' 'CheckBox'
 $check.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
 $get=Wait-AxisResult {
   $doc=Invoke-DailyTool 'outline_get' @{date=$day;project=''}
   if($doc.groups[0].rows[0].done){$doc}
 } 'MCP did not see native check'
 $promoted=Invoke-DailyTool 'outline_promote' @{date=$day;project='';rowId='one';target=$project;revision=$get.revision;key='isolated-promote-1'}
 $null=Get-AxisControl '项目任务 联调待办' 'Edit'
 $null=Get-AxisControl '大纲行 标注 **校对结果**' 'Edit'
 $post=Invoke-DailyTool 'agenda' @{date=$day;count=1}
 if($post.days[0].total -ne 220 -or $post.days[0].items.Count -ne 6){throw 'promotion totals'}
 $null=Invoke-DailyTool 'navigate' @{date=$day;view='month'}
 $null=Get-AxisControl '上月'
 Start-Sleep -Milliseconds 260
 Invoke-AxisButton '每日大纲'
 $null=Get-AxisControl '项目任务 联调待办' 'Edit'
 Start-Sleep -Milliseconds 300
 Save-AxisFrame $window.Current.NativeWindowHandle 'joint'
 'PASS native checkbox to MCP, promote retained nested note, month navigation and 220 minutes'
 $helper.StandardInput.Close()
 $null=$helper.WaitForExit(3000)
 Invoke-AxisButton '设置'
 Invoke-AxisButton '完全退出'
 if(!$proc.WaitForExit(9000)){throw 'Native did not exit'}
 $proc=Start-AxisTestWindow
 Open-AxisWindow $proc
 Invoke-AxisButton '我的一天'
 $null=Get-AxisControl '项目任务 联调待办' 'Edit'
 $null=Get-AxisControl '大纲行 标注 **校对结果**' 'Edit'
 Invoke-AxisButton '设置'
 Invoke-AxisButton '完全退出'
 if(!$proc.WaitForExit(9000)){throw 'Native restart did not exit'}
 'PASS restart persistence'
} finally {
 if($helper -and !$helper.HasExited){$helper.Kill();$null=$helper.WaitForExit(4000)}
 if(!$proc.HasExited -and $proc.Path -eq $expectedExe){$proc.Kill();$null=$proc.WaitForExit(4000)}
}
