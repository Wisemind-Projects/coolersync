# SPDX-License-Identifier: MPL-2.0
$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try {
    $compiler=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
    & $compiler /nologo /target:winexe /platform:x64 /optimize+ /codepage:65001 /reference:Microsoft.CSharp.dll /win32icon:assets\CoolerSync-Icon.ico /out:CoolerSync.Startup.exe Startup.cs
    if($LASTEXITCODE -ne 0){throw 'Could not compile the Windows startup launcher.'}
} finally {Pop-Location}
