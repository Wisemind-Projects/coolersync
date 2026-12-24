# SPDX-License-Identifier: MPL-2.0
# Compile only. Neither the installer nor the login launcher runs during packaging.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$release = Join-Path $root 'out\rust\release'
$source = Join-Path $root 'Source'
$inno = Join-Path $root '.cache\inno\tools\ISCC.exe'
$compiler = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$destination = (New-Item -ItemType Directory -Force -Path "$root\out\rust\setup").FullName

foreach ($file in 'coolersync-rust.exe','coolersync-probe.exe','compat\CoolerSync.Sensors.exe','compat\CoolerSync.Sensors.exe.config',
                  'compat\notices\Libraries.txt','THIRD-PARTY.txt','PawnIO-COPYING.txt') {
    if (!(Test-Path -LiteralPath "$release\$file" -PathType Leaf)) {
        throw "Missing $file. Run build\Build-Rust.ps1 first."
    }
}
if (!(Test-Path -LiteralPath $inno)) { & "$PSScriptRoot\Restore.ps1" }
$dashboard = (Get-Item -LiteralPath "$release\coolersync-rust.exe").VersionInfo
if ($dashboard.ProductName -ne 'CoolerSync Rust' -or $dashboard.ProductVersion -ne '0.1.0.0') {
    throw 'Missing Rust dashboard resources. Run build\Build-Rust.ps1 before packaging.'
}

# Reject unexpected assemblies in the wildcarded provider directory.
$manifest = Get-Content -LiteralPath "$PSScriptRoot\dependencies.json" -Raw | ConvertFrom-Json
$expected = foreach ($package in $manifest) {
    foreach ($file in $package.files) { [IO.Path]::GetFileName($file) }
}
$actual = (Get-ChildItem -LiteralPath "$release\compat" -Filter '*.dll' -File -Force).Name
if (!$actual -or (Compare-Object -ReferenceObject $expected -DifferenceObject $actual)) {
    throw 'The sensor provider DLL list differs from build\dependencies.json.'
}

$launcher = Join-Path $release 'CoolerSync.Rust.Startup.exe'
$options = @(
    '/nologo', '/target:winexe', '/platform:x64', '/optimize+', '/codepage:65001',
    '/define:RUST_EDITION', '/reference:Microsoft.CSharp.dll',
    "/win32icon:$source\app\assets\CoolerSync-Icon.ico", "/out:$launcher"
)
& $compiler @options "$source\app\Startup.cs"
if ($LASTEXITCODE) { throw 'Could not compile the Rust edition startup launcher.' }

# Keep the user instructions shared with the C# edition. Describe the extra
# components and the separate Windows registration in the packaged copy.
$guide = [IO.File]::ReadAllText("$source\Guide.txt")
$header = @'
CoolerSync Rust 0.1.0   /   Windows 10 and 11 x64

This experimental edition has its own Start menu folder and startup entry.
Keep only one cooler dashboard enabled in Windows Startup Apps. Exit other
senders from the tray before starting this edition.

The Rust dashboard runs the bundled .NET Framework 4.8 sensor provider for
LibreHardwareMonitor compatibility. Keep the compat folder with the app.
The optional --native mode supports a smaller set of hardware.
See THIRD-PARTY.txt and PawnIO-COPYING.txt for Rust and PawnIO notices.

'@
$guide = $header + [Environment]::NewLine + $guide.Substring($guide.IndexOf('GET STARTED'))
$guide = $guide.Replace('Open CoolerSync from', 'Open CoolerSync Rust from').Replace('Start CoolerSync', 'Start CoolerSync Rust')
$guide = $guide.Replace('register CoolerSync in', 'register CoolerSync Rust in')
[IO.File]::WriteAllText("$release\Guide.txt", $guide)

& $inno '/Q' '/DRustEdition' "/O$destination" "$source\CoolerSync.iss"
if ($LASTEXITCODE) { throw 'Inno Setup failed to compile the Rust edition.' }
$installer = Join-Path $destination 'CoolerSync-Rust-Setup-0.1.0.exe'
foreach ($path in $launcher, $installer) {
    $info = (Get-Item -LiteralPath $path).VersionInfo
    if ($info.ProductName.Trim() -ne 'CoolerSync Rust' -or $info.ProductVersion.Trim() -ne '0.1.0.0') {
        throw "Incorrect product metadata on $path"
    }
}
# Only package explicitly identified files. The live status, user exports,
# benchmarks and installed-edition startup launcher stay out of portable builds.
$portable = Join-Path $destination 'CoolerSync-Rust-Portable-0.1.0-x64.zip'
$files = @('coolersync-rust.exe','coolersync-probe.exe','LICENSE','THIRD-PARTY.txt','PawnIO-COPYING.txt',
           'compat\CoolerSync.Sensors.exe','compat\CoolerSync.Sensors.exe.config')
$files += @($expected | ForEach-Object { "compat\$_" })
$files += @(Get-ChildItem -LiteralPath "$source\notices" -File -Filter '*.txt' | ForEach-Object { "compat\notices\$($_.Name)" })
$staged = "$portable.$([guid]::NewGuid().ToString('N')).tmp"
try {
    $archive = [IO.Compression.ZipFile]::Open($staged,[IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($file in $files) {
            $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, "$release\$file", $file.Replace('\','/'))
        }
        $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, "$root\docs\RUST-EDITION.md", 'README.md')
    } finally { $archive.Dispose() }
    [IO.File]::Move($staged, $portable, $true)
} finally {
    if (Test-Path -LiteralPath $staged) { Remove-Item -LiteralPath $staged }
}
Get-FileHash -LiteralPath $installer,$portable -Algorithm SHA256
