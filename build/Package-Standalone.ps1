# SPDX-License-Identifier: MPL-2.0
#Requires -Version 7.2
# No installer, login launcher, provider folder, status file or user settings.
[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
& "$PSScriptRoot\Build-Rust.ps1" -Standalone
$release=Join-Path $root 'out\rust-standalone\release'
$zip=Join-Path $root 'out\rust-standalone\CoolerSync-Rust-Native-x64.zip'
$apps='coolersync-rust.exe','coolersync-probe.exe'
foreach ($app in $apps) {
    $file=[IO.File]::OpenRead("$release\$app")
    try {
        $pe=[Reflection.PortableExecutable.PEReader]::new($file)
        try {
            if ($pe.HasMetadata -or $pe.PEHeaders.CorHeader) { throw "Managed binary in native package ($app)" }
        } finally { $pe.Dispose() }
    } finally { $file.Dispose() }
    $bytes=[Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes("$release\$app"))
    if ($bytes -match 'CoolerSync\.Sensors\.exe|mscoree\.dll|coreclr\.dll|hostfxr\.dll') {
        throw "Unexpected managed dependency in $app"
    }
}
$tmp="$zip.$([guid]::NewGuid().ToString('N')).tmp"
try {
    $archive=[IO.Compression.ZipFile]::Open($tmp,[IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($name in ($apps + @('LICENSE','THIRD-PARTY.txt','PawnIO-COPYING.txt'))) {
            $null=[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,"$release\$name",$name)
        }
        $null=[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,"$root\docs\RUST-NATIVE.md",'README.md')
    } finally { $archive.Dispose() }
    [IO.File]::Move($tmp,$zip,$true)
} finally {
    if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp }
}
Get-FileHash -LiteralPath $zip
