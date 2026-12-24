# SPDX-License-Identifier: MPL-2.0
#Requires -Version 7.2
# Only setup includes the standard-user login launcher.
[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
& "$PSScriptRoot\Build-Rust.ps1" -Standalone
$release=Join-Path $root 'out\rust-standalone\release'
$zip=Join-Path $root 'out\rust-standalone\CoolerSync-Rust-Native-x64.zip'
$apps='coolersync-rust.exe','coolersync-probe.exe'
$launcher = 'CoolerSync.Native.Startup.exe'
Copy-Item -LiteralPath "$release\coolersync-native-startup.exe" -Destination "$release\$launcher" -Force
Copy-Item -LiteralPath "$root\docs\RUST-NATIVE.md" -Destination "$release\Guide.txt" -Force
foreach ($app in ($apps + $launcher)) {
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
$inno = "$root\.cache\inno\tools\ISCC.exe"
if (!(Test-Path -LiteralPath $inno)) { & "$PSScriptRoot\Restore.ps1" }
& $inno '/Q' '/DRustEdition' '/DNativeEdition' "/O$root\out\rust-standalone" "$root\Source\CoolerSync.iss"
if ($LASTEXITCODE) { throw 'Could not package native setup.' }
$setup = "$root\out\rust-standalone\CoolerSync-Rust-Native-Setup-0.1.0.exe"
$version = (Get-Item -LiteralPath $setup).VersionInfo
if ($version.ProductName.Trim() -ne 'CoolerSync Rust Native' -or $version.ProductVersion.Trim() -ne '0.1.0.0') {
    throw 'Unexpected native installer identity.'
}
Get-FileHash -LiteralPath $zip,$setup
