# The caller controls the evidence location, never the test assertions.
$path = if ($env:AXIS_OFFLINE_REPORT) { $env:AXIS_OFFLINE_REPORT } else { Join-Path $PSScriptRoot '../output/acceptance/offline.json' }
Describe 'AXIS Windows offline lifecycle' {
    $report = Get-Content -LiteralPath $path -Raw -Encoding UTF8 | ConvertFrom-Json
    It 'starts the packaged UI in the isolated local profile' { $report.offlineLaunch | Should Be $true }
    It 'keeps one writer after a second launch' { $report.writers | Should Be 1 }
    It 'stops desktop and rendering processes' { $report.afterQuit | Should Be 0 }
    It 'opens a second time without a new workspace' { $report.reopened | Should Be $true }
    It 'does not activate login or install an update' { $report.login | Should Be $false; $report.installed | Should Be $false }
    It 'keeps the timer and MCP available without waking the window' { $report.trayTimer | Should Be 'running'; $report.trayMcp | Should Be $true }
}
