# SPDX-License-Identifier: MPL-2.0
param([switch]$Previews)
$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try {
    & .\BuildStartup.ps1
    $compiler=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
    $options=@('/nologo','/resource:assets\CoolerSync-Logo-dark.png,CoolerSync-Logo-dark.png','/win32icon:assets\CoolerSync-Icon.ico','/resource:assets\CoolerSync-Icon.ico,CoolerSync-Icon.ico','/platform:x64','/codepage:65001','/optimize+','/reference:LibreHardwareMonitorLib.dll','/reference:System.Drawing.dll','/reference:System.Windows.Forms.dll','/reference:System.Web.Extensions.dll','/reference:System.ServiceProcess.dll','/reference:System.Management.dll')
    & $compiler @options /target:exe /out:Verify.exe /main:CoolerSync.Probe src\*.cs
    if($LASTEXITCODE -ne 0){throw 'Could not compile the sensor verifier.'}
    & .\Verify.exe --test
    if($LASTEXITCODE -ne 0){throw 'Automated tests failed.'}
    & $compiler @options /target:winexe /out:CoolerSync.exe /main:CoolerSync.Start /win32manifest:app.manifest src\*.cs
    if($LASTEXITCODE -ne 0){throw 'Could not compile the dashboard.'}
    if($Previews){
        & $compiler @options /target:exe /out:Preview.exe /main:CoolerSync.Preview src\*.cs ..\Preview.cs
        if($LASTEXITCODE -ne 0){throw 'Could not compile previews.'}
        & .\Preview.exe ..\..\Previews
        if($LASTEXITCODE -ne 0){throw 'Could not render previews.'}
    }
} finally {Pop-Location}
