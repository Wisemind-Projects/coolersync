# SPDX-License-Identifier: MPL-2.0
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
& "$PSScriptRoot\Restore-PawnIO.ps1"
& "$PSScriptRoot\Build-Compat.ps1"
$manifest = "$root\experimental\rust\Cargo.toml"
$artifacts = "$root\out\rust"
$local = "$root\.cache\rust"
$originalPath = $env:PATH
$originalCargo = $env:CARGO_HOME
try {
    if (!(Get-Command cargo -ErrorAction SilentlyContinue) -and (Test-Path "$local\bin\cargo.exe")) {
        $env:PATH = "$local\bin;$local\lib\rustlib\x86_64-pc-windows-gnu\bin;$originalPath"
        $env:CARGO_HOME = "$root\.cache\cargo"
    }
    $options = @('--manifest-path', $manifest, '--locked', '--target-dir', $artifacts)
    & cargo test @options
    if ($LASTEXITCODE) { throw 'Rust tests failed.' }
    & cargo build @options --release --bins
    if ($LASTEXITCODE) { throw 'Rust build failed.' }
    & "$PSScriptRoot\Set-RustResources.ps1"
    Copy-Item -LiteralPath "$root\experimental\rust\THIRD-PARTY.txt","$root\LICENSE" -Destination "$artifacts\release" -Force
    Copy-Item -LiteralPath "$root\.cache\pawnio\COPYING" -Destination "$artifacts\release\PawnIO-COPYING.txt" -Force
    Write-Host "Dashboard built at $artifacts\release\coolersync-rust.exe"
} finally {
    $env:PATH = $originalPath
    $env:CARGO_HOME = $originalCargo
}
