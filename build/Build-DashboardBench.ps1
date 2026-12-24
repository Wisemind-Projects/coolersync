# SPDX-License-Identifier: MPL-2.0
# Compile only. The helper uses the caller's token and never starts the sender.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$app = Join-Path $root 'Source\app'
$bin = (New-Item -ItemType Directory -Force -Path "$root\out\app-bench\csharp").FullName
$compiler = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$exe = Join-Path $bin 'DashboardBench.exe'
$dependencies = Get-Content -LiteralPath "$PSScriptRoot\dependencies.json" -Raw | ConvertFrom-Json
$dlls = foreach ($package in $dependencies) {
    foreach ($file in $package.files) {
        Join-Path $app ([IO.Path]::GetFileName($file))
    }
}
if ($dlls | Where-Object { !(Test-Path -LiteralPath $_) }) {
    & "$PSScriptRoot\Restore.ps1"
}
Push-Location -LiteralPath $app
try {
    # Do not include app.manifest, which requests elevation for the installed UI.
    $options = @(
        '/nologo', '/target:winexe', '/platform:x64', '/optimize+', '/codepage:65001',
        '/main:CoolerSync.DashboardBench', "/out:$exe",
        '/win32icon:assets\CoolerSync-Icon.ico',
        '/resource:assets\CoolerSync-Logo-dark.png,CoolerSync-Logo-dark.png',
        '/resource:assets\CoolerSync-Icon.ico,CoolerSync-Icon.ico',
        '/reference:LibreHardwareMonitorLib.dll', '/reference:System.Drawing.dll',
        '/reference:System.Windows.Forms.dll', '/reference:System.Web.Extensions.dll',
        '/reference:System.ServiceProcess.dll', '/reference:System.Management.dll'
    )
    & $compiler @options 'src\*.cs' "$root\experimental\bench\DashboardBench.cs"
    if ($LASTEXITCODE) { throw 'Could not compile the dashboard benchmark.' }
    Copy-Item -LiteralPath $dlls -Destination $bin -Force
    Copy-Item -LiteralPath "$app\Verify.exe.config" -Destination "$exe.config" -Force
    Write-Host "Dashboard benchmark built at $exe"
} finally { Pop-Location }
