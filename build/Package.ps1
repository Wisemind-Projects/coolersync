# SPDX-License-Identifier: MPL-2.0
param([string]$BinaryDirectory = 'out\bin', [switch]$Signed, [switch]$Smoke)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $repo
$dir = (Resolve-Path -LiteralPath $BinaryDirectory).Path
foreach ($file in 'CoolerSync.exe','CoolerSync.Startup.exe') {
    $path = Join-Path $dir $file
    if ($Signed -and (Get-AuthenticodeSignature -FilePath $path).Status -ne 'Valid') {
        throw "Signature validation failed for $file"
    }
    Copy-Item -LiteralPath $path -Destination 'Source\app' -Force
}
$destination = 'out\setup'
$flags = @('/Q')
if ($Smoke) { $destination = 'out\smoke'; $flags += '/DSmoke' }
$target = New-Item -ItemType Directory -Path $destination -Force
& "$repo\.cache\inno\tools\ISCC.exe" @flags "/O$($target.FullName)" 'Source\CoolerSync.iss'
if ($LASTEXITCODE) { throw 'Inno Setup failed' }
if ($Smoke) { return }
$installer = Get-Item "$destination\CoolerSync-Setup-1.0.0-beta.1.exe"
if ($installer.VersionInfo.ProductName.Trim() -ne 'CoolerSync' -or $installer.VersionInfo.ProductVersion.Trim() -ne '1.0.0.1') {
    throw 'Installer product metadata does not match the application'
}
Get-FileHash $installer.FullName
