# SPDX-License-Identifier: MPL-2.0
param([switch]$Previews, [switch]$SkipRestore)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $repo
if (!$SkipRestore) { & "$PSScriptRoot\Restore.ps1" }
& "$repo\Source\app\build.ps1" -Previews:$Previews
if ($LASTEXITCODE) { throw 'Build failed' }
$bin = New-Item -ItemType Directory -Path "$repo\out\bin" -Force
foreach ($file in 'CoolerSync.exe','CoolerSync.Startup.exe') {
    $source = Get-Item "Source\app\$file"
    if ($source.VersionInfo.ProductName -ne 'CoolerSync' -or $source.VersionInfo.ProductVersion -ne '1.0.0.1') {
        throw "Check version resources on $file"
    }
    Copy-Item -LiteralPath $source.FullName -Destination $bin.FullName
}
