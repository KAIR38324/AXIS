#Requires -Version 7.2
param([Parameter(Mandatory)][ValidateSet('offline','perf')][string]$Suite)
$ErrorActionPreference = 'Stop'
$test = Join-Path $PSScriptRoot "$Suite.Tests.ps1"
$r = Invoke-Pester -Path $test -PassThru
if ($r.FailedCount -or !$r.PassedCount -or $r.SkippedCount) { exit 1 }
exit 0
