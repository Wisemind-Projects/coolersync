# SPDX-License-Identifier: MPL-2.0
[CmdletBinding()]
param([switch]$Standalone)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
& "$PSScriptRoot\Restore-PawnIO.ps1"
if (!$Standalone) { & "$PSScriptRoot\Build-Compat.ps1" }
$manifest = "$root\experimental\rust\Cargo.toml"
$artifacts = if ($Standalone) { "$root\out\rust-standalone" } else { "$root\out\rust" }
$local = "$root\.cache\rust"
$originalPath = $env:PATH
$originalCargo = $env:CARGO_HOME
try {
    if (!(Get-Command cargo -ErrorAction SilentlyContinue) -and (Test-Path "$local\bin\cargo.exe")) {
        $env:PATH = "$local\bin;$local\lib\rustlib\x86_64-pc-windows-gnu\bin;$originalPath"
        $env:CARGO_HOME = "$root\.cache\cargo"
    }
    $options = @('--manifest-path', $manifest, '--locked', '--target-dir', $artifacts)
    if ($Standalone) { $options += @('--features','standalone') }
    & cargo test @options
    if ($LASTEXITCODE) { throw 'Rust tests failed.' }
    $binaries = @('--bins')
    if ($Standalone) { $binaries = @('--bin','coolersync-rust','--bin','coolersync-probe','--bin','coolersync-native-startup') }
    & cargo build @options --release @binaries
    if ($LASTEXITCODE) { throw 'Rust build failed.' }
    & "$PSScriptRoot\Set-RustResources.ps1" -Standalone:$Standalone
    Copy-Item -LiteralPath "$root\experimental\rust\THIRD-PARTY.txt","$root\LICENSE" -Destination "$artifacts\release" -Force
    Copy-Item -LiteralPath "$root\.cache\pawnio\COPYING" -Destination "$artifacts\release\PawnIO-COPYING.txt" -Force
    Write-Host "Dashboard built at $artifacts\release\coolersync-rust.exe"
} finally {
    $env:PATH = $originalPath
    $env:CARGO_HOME = $originalCargo
}
