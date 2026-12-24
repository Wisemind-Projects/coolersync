# SPDX-License-Identifier: MPL-2.0
# Package the optional LibreHardwareMonitor provider alongside the Rust app.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$app = Join-Path $root 'Source\app'
$bin = (New-Item -ItemType Directory -Force -Path "$root\out\rust\release\compat").FullName
$compiler = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$exe = Join-Path $bin 'CoolerSync.Sensors.exe'

# Extract only the pinned runtime assemblies. Never pick up an unrelated DLL
# from an earlier build in Source\app or the user's PATH.
$packages = Get-Content -LiteralPath "$PSScriptRoot\dependencies.json" -Raw | ConvertFrom-Json
$runtime = $packages | Where-Object { $_.files }
if ($runtime | Where-Object { !(Test-Path -LiteralPath "$root\.cache\$($_.name)-$($_.version).zip") }) {
    & "$PSScriptRoot\Restore.ps1"
}
foreach ($package in $runtime) {
    $archive = "$root\.cache\$($package.name)-$($package.version).zip"
    if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $package.sha256) {
        throw "SHA-256 mismatch for $($package.name) $($package.version)."
    }
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try {
        foreach ($file in $package.files) {
            $entry = $zip.GetEntry($file)
            if (!$entry) { throw "Missing assembly $file" }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $bin $entry.Name), $true)
        }
    } finally { $zip.Dispose() }
}
Copy-Item -LiteralPath "$app\Verify.exe.config" -Destination "$exe.config" -Force
$notices = (New-Item -ItemType Directory -Force -Path "$bin\notices").FullName
Get-ChildItem -LiteralPath "$root\Source\notices" -File | Copy-Item -Destination $notices -Force

$options = @(
    '/nologo', '/target:exe', '/platform:x64', '/optimize+', '/codepage:65001',
    "/out:$exe", "/reference:$bin\LibreHardwareMonitorLib.dll",
    '/reference:System.Management.dll', '/reference:System.Web.Extensions.dll'
)
& $compiler @options "$app\src\English.cs" "$app\src\Windows.cs" "$app\src\PowerCounter.cs" "$root\experimental\compat\SensorHost.cs"
if ($LASTEXITCODE) { throw 'Could not compile the sensor provider.' }

# Send only health requests. No hardware access, elevation or driver required.
$child = [Diagnostics.Process]::new()
try {
    $child.StartInfo = [Diagnostics.ProcessStartInfo]::new($exe, '--pipe')
    $child.StartInfo.WorkingDirectory = $bin
    $child.StartInfo.UseShellExecute = $false
    $child.StartInfo.CreateNoWindow = $true
    $child.StartInfo.RedirectStandardInput = $true
    $child.StartInfo.RedirectStandardOutput = $true
    if (!$child.Start()) { throw 'Could not start the sensor provider.' }
    try {
        $child.StandardInput.Write("0`n0`n")
        $child.StandardInput.Close()
        if (!$child.WaitForExit(5000) -or $child.ExitCode -ne 0) {
            throw 'The sensor provider failed the startup or EOF check.'
        }
        foreach ($number in 1,2) {
            $reply = $child.StandardOutput.ReadLine() | ConvertFrom-Json
            if ($reply.sequence -ne $number -or $reply.library -ne 'LibreHardwareMonitorLib') {
                throw 'Unexpected response from the sensor provider.'
            }
        }
    } finally {
        if (!$child.HasExited) { $child.Kill() }
    }
} finally { $child.Dispose() }
Write-Host "Sensor provider built and checked at $exe"
