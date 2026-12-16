# SPDX-License-Identifier: MPL-2.0
param([switch]$TestDownload, [ValidateSet('en','ptBR')][string]$Language = 'en')
# Smoke mode has no [Run], [Icons], driver, registry writes or scheduled task registration.
$ErrorActionPreference = 'Stop'
& "$PSScriptRoot\Package.ps1" -Smoke
$dir = (Resolve-Path 'out\smoke').Path
$test = New-Item -ItemType Directory -Path (Join-Path $dir ([guid]::NewGuid().ToString('N')))
Copy-Item -LiteralPath "$dir\Test-CoolerSync.exe" -Destination $test.FullName
$root = $test.FullName
$target = "$root\Sandbox"
$argsSetup = @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART',"/LANG=$Language",'/TASKS="login,send"',('/LOG="'+$root+'\install.log"'))
if ($TestDownload) { $argsSetup += '/TestDownload=1' }
$p = Start-Process -FilePath "$root\Test-CoolerSync.exe" -WorkingDirectory $root -ArgumentList $argsSetup -PassThru -Wait -WindowStyle Hidden
if ($p.ExitCode) {
    Get-Content "$root\install.log" -Tail 20
    throw "Smoke install failed ($($p.ExitCode))"
}
try {
    foreach ($item in 'CoolerSync.exe','CoolerSync.Startup.exe','CoolerSync.exe.config','LibreHardwareMonitorLib.dll','HidSharp.dll') {
        if ((Get-FileHash "$target\$item").Hash -ne (Get-FileHash "Source\app\$item").Hash) { throw "Payload mismatch for $item" }
    }
    [xml]$definition = Get-Content "$root\Check-Login.xml" -Raw
    $action = $definition.Task.Actions.Exec
    if ($definition.Task.Triggers.LogonTrigger -or $action.Command -ne "$target\CoolerSync.exe" -or $action.Arguments -ne '--send --tray') {
        throw 'Unexpected login definition'
    }
    if (Test-Path "$target\PawnIO_setup.exe") { throw 'Temporary driver setup leaked into the app folder' }
    $log = Get-Content -LiteralPath "$root\install.log" -Raw
    if (!$log.Contains('QA: Legacy checks and restart guidance passed')) { throw 'Missing legacy checks' }
    if (!$log.Contains('QA: PawnIO consent and integrity checks passed')) { throw 'Missing PawnIO checks' }
    if ($TestDownload -and !$log.Contains('QA: Verified official PawnIO download without execution')) { throw 'Missing download check' }
    Write-Host 'Verified setup files, PawnIO checks and on-demand task definition'
} finally {
    $p = Start-Process -FilePath "$target\unins000.exe" -WorkingDirectory $root -ArgumentList '/VERYSILENT','/NORESTART','/SUPPRESSMSGBOXES' -PassThru -Wait -WindowStyle Hidden
    if ($p.ExitCode -or (Test-Path "$target\CoolerSync.exe")) { throw 'Smoke uninstall failed' }
}
