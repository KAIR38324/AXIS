#Requires -Version 7.2
param([Parameter(Mandatory)][string]$Installer)
$ErrorActionPreference = 'Stop'
$target = Get-Item -LiteralPath (Join-Path $PSScriptRoot '../output')
$root = if ($target.LinkType) { $target.ResolveLinkTarget($true).FullName } else { $target.FullName }
$folder = Join-Path $root 'acceptance'
New-Item -ItemType Directory -Force -Path $folder | Out-Null
$work = Join-Path $folder ('离线验收-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
$installerPath = (Resolve-Path -LiteralPath $Installer).Path
if ([IO.Path]::GetExtension($installerPath) -ne '.msi') { throw 'Expected a release MSI' }
$package = Get-FileHash -LiteralPath $installerPath
$source = Join-Path $env:CARGO_TARGET_DIR 'release/axis-desktop.exe'
# Tauri patches exactly one fixed-length marker in its MSI, then restores the loose EXE.
$bytes = [IO.File]::ReadAllBytes($source)
$raw = [Text.Encoding]::Latin1.GetString($bytes)
$marker = '__TAURI_BUNDLE_TYPE_VAR_UNK'
$index = $raw.IndexOf($marker,[StringComparison]::Ordinal)
if ($index -ge 0) {
    if ($raw.LastIndexOf($marker,[StringComparison]::Ordinal) -ne $index) { throw 'Ambiguous bundle identifier' }
    [Text.Encoding]::ASCII.GetBytes('MSI').CopyTo($bytes, $index+$marker.Length-3)
}
$expected = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes))
# Read the cabinet without executing installer actions or writing to HKCU.
Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Runtime.InteropServices;
public static class AxisCabinet {
    [DllImport("msi.dll", CharSet=CharSet.Unicode)] static extern uint MsiOpenDatabaseW(string path, IntPtr mode, out uint db);
    [DllImport("msi.dll", CharSet=CharSet.Unicode)] static extern uint MsiDatabaseOpenViewW(uint db, string query, out uint view);
    [DllImport("msi.dll")] static extern uint MsiViewExecute(uint view, uint record);
    [DllImport("msi.dll")] static extern uint MsiViewFetch(uint view, out uint record);
    [DllImport("msi.dll")] static extern uint MsiRecordReadStream(uint record,uint column,byte[] data,ref uint count);
    [DllImport("msi.dll")] static extern uint MsiCloseHandle(uint handle);
    static void Check(uint code){ if(code!=0)throw new InvalidDataException("MSI error "+code); }
    public static void Read(string path,string file) {
        uint db=0, view=0, row=0;
        try {
            Check(MsiOpenDatabaseW(path,IntPtr.Zero,out db));
            Check(MsiDatabaseOpenViewW(db,"SELECT " + (char)96 + "Data" + (char)96 + " FROM " + (char)96 + "_Streams" + (char)96,out view));
            Check(MsiViewExecute(view,0));
            while(MsiViewFetch(view,out row)==0){
                byte[] data=new byte[65536];uint count=(uint)data.Length;
                Check(MsiRecordReadStream(row,1,data,ref count));
                if(count>=4&&BitConverter.ToUInt32(data,0)==0x4643534d) {
                    using(var dst=File.Open(file,FileMode.CreateNew,FileAccess.Write)) {
                        while(count>0) {
                            dst.Write(data,0,(int)count);
                            count=(uint)data.Length;Check(MsiRecordReadStream(row,1,data,ref count));
                        }
                    }
                    return;
                }
                MsiCloseHandle(row);row=0;
            }
            throw new InvalidDataException("No embedded cabinet");
        } finally {
            if(row!=0) MsiCloseHandle(row);
            if(view!=0) MsiCloseHandle(view);
            if(db!=0) MsiCloseHandle(db);
        }
    }
}
'@
$cab = Join-Path $work 'axis.cab'
[AxisCabinet]::Read($installerPath, $cab)
$payload = Join-Path $work '程序'
New-Item -ItemType Directory -Path $payload | Out-Null
& "$env:SystemRoot/System32/expand.exe" $cab '-F:*' $payload | Out-Null
if ($LASTEXITCODE) { throw 'Failed to unpack the cabinet' }
$files = @(Get-ChildItem -LiteralPath $payload -File | Where-Object { (Get-FileHash -LiteralPath $_.FullName).Hash -eq $expected })
if ($files.Count -ne 1) { throw 'Release binary missing or inconsistent' }
$exe = Join-Path $work 'axis-desktop.exe'
Copy-Item -LiteralPath $files[0].FullName -Destination $exe
& cargo build --locked --offline -p axis-desktop --example acceptance
if ($LASTEXITCODE) { throw 'Fixture build failed' }
& (Join-Path $PSScriptRoot 'native.ps1') -Exe $exe -Root $work
if ($LASTEXITCODE) { throw 'Desktop inspection failed' }
$report = Get-Content -LiteralPath (Join-Path $work 'run.json') -Raw -Encoding utf8 | ConvertFrom-Json -AsHashtable
$report.packageHash = $package.Hash
$report.packageBytes = (Get-Item -LiteralPath $installerPath).Length
$report.executableHash = $expected
$report.profile = $work
$report.installation = 'MSI payload extracted and verified, installer actions not run'
$report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $folder 'offline.json') -Encoding utf8
$report | Select-Object offlineLaunch,writers,afterQuit,reopened,packageBytes
