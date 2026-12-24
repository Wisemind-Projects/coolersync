# SPDX-License-Identifier: MPL-2.0
#Requires -Version 7.2
# Run after packaging both editions. Only /DSmoke installers are executed.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$inno = "$root\.cache\inno\tools\ISCC.exe"

function Test-RustArchive([string]$Path, [hashtable]$Files) {
    $archive = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        $names = @($archive.Entries.FullName)
        if (Compare-Object @($Files.Keys) $names -CaseSensitive) {
            throw "Unexpected archive contents in $Path"
        }
        foreach ($entry in $archive.Entries) {
            $stream = $entry.Open()
            try {
                $hash = (Get-FileHash -InputStream $stream).Hash
            } finally { $stream.Dispose() }
            if ($hash -ne (Get-FileHash -LiteralPath $Files[$entry.FullName]).Hash) {
                throw "Archive mismatch for $($entry.FullName) in $Path"
            }
        }
    } finally { $archive.Dispose() }
}

function Test-RustSetup([string[]]$Defines, [hashtable]$Files, [string]$Language) {
    $folder = (New-Item -ItemType Directory -Path "$root\out\smoke\$([guid]::NewGuid().ToString('N'))" -Force).FullName
    $target = Join-Path $folder 'Sandbox'
    & $inno '/Q' '/DSmoke' '/DRustEdition' @Defines "/O$folder" "$root\Source\CoolerSync.iss"
    if ($LASTEXITCODE) { throw 'Rust smoke installer compilation failed' }

    $silent = @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART')
    $options = $silent + @("/LANG=$Language",'/TASKS="login,send"',('/LOG="' + $folder + '\install.log"'))
    $process = Start-Process -FilePath "$folder\Test-CoolerSync.exe" -WorkingDirectory $folder -ArgumentList $options -WindowStyle Hidden -Wait -PassThru
    if ($process.ExitCode) {
        Get-Content -LiteralPath "$folder\install.log" -Tail 20
        throw "Rust smoke installation failed ($($process.ExitCode))"
    }
    try {
        $actual = @(Get-ChildItem -LiteralPath $target -File -Recurse -Force | ForEach-Object {
            [IO.Path]::GetRelativePath($target, $_.FullName).Replace('\','/')
        })
        $expected = @($Files.Keys) + @('unins000.exe','unins000.dat')
        if (Compare-Object $expected $actual) { throw "Unexpected installer payload in $target" }
        foreach ($name in $Files.Keys) {
            if ((Get-FileHash -LiteralPath "$target\$name").Hash -ne (Get-FileHash -LiteralPath $Files[$name]).Hash) {
                throw "Installer payload mismatch for $name"
            }
        }
        [xml]$task = Get-Content -LiteralPath "$folder\Check-Login.xml" -Raw
        $action = $task.Task.Actions.Exec
        if ($task.Task.Triggers.LogonTrigger -or $action.Command -ne "$target\coolersync-rust.exe" -or
            $action.WorkingDirectory -ne $target -or $action.Arguments -ne '--send --tray') {
            throw 'Unexpected Rust startup task definition'
        }
    } finally {
        $process = Start-Process -FilePath "$target\unins000.exe" -WorkingDirectory $folder -ArgumentList $silent -WindowStyle Hidden -Wait -PassThru
        if ($process.ExitCode -or (Test-Path -LiteralPath "$target\coolersync-rust.exe")) {
            throw 'Rust smoke uninstall failed'
        }
    }
}

foreach ($native in $false,$true) {
    if ($native) {
        $release = "$root\out\rust-standalone\release"
        $zip = "$root\out\rust-standalone\CoolerSync-Rust-Native-x64.zip"
        $setup = "$root\out\rust-standalone\CoolerSync-Rust-Native-Setup-0.1.0.exe"
        $launcher = 'CoolerSync.Native.Startup.exe'
        $readme = "$root\docs\RUST-NATIVE.md"
        $defines = @('/DNativeEdition')
        $language = 'ptBR'
    } else {
        $release = "$root\out\rust\release"
        $zip = "$root\out\rust\setup\CoolerSync-Rust-Portable-0.1.0-x64.zip"
        $setup = "$root\out\rust\setup\CoolerSync-Rust-Setup-0.1.0.exe"
        $launcher = 'CoolerSync.Rust.Startup.exe'
        $readme = "$root\docs\RUST-EDITION.md"
        $defines = @()
        $language = 'en'
    }
    if (!(Test-Path -LiteralPath $setup -PathType Leaf)) { throw "Missing $setup" }

    $common = @{}
    foreach ($file in 'coolersync-rust.exe','LICENSE','THIRD-PARTY.txt','PawnIO-COPYING.txt') {
        $common[$file] = "$release\$file"
    }
    if (!$native) {
        foreach ($file in 'CoolerSync.Sensors.exe','CoolerSync.Sensors.exe.config') {
            $common["compat/$file"] = "$release\compat\$file"
        }
        $dependencies = Get-Content -LiteralPath "$PSScriptRoot\dependencies.json" -Raw | ConvertFrom-Json
        foreach ($path in $dependencies.files) {
            $name = [IO.Path]::GetFileName($path)
            $common["compat/$name"] = "$release\compat\$name"
        }
    }

    $portable = $common + @{'coolersync-probe.exe' = "$release\coolersync-probe.exe"; 'README.md' = $readme}
    $installed = $common + @{'Guide.txt' = "$release\Guide.txt"; $launcher = "$release\$launcher"}
    foreach ($font in Get-ChildItem -LiteralPath "$root\Source\app\assets" -File -Filter '*-OFL.txt') {
        $installed["Components/Fonts/$($font.Name)"] = $font.FullName
    }
    if (!$native) {
        foreach ($notice in Get-ChildItem -LiteralPath "$root\Source\notices" -File -Filter '*.txt') {
            $portable["compat/notices/$($notice.Name)"] = $notice.FullName
            $installed["Components/Libraries/$($notice.Name)"] = $notice.FullName
        }
    }

    Test-RustArchive -Path $zip -Files $portable
    Test-RustSetup -Defines $defines -Files $installed -Language $language
    Write-Host "Verified $zip and isolated payload for $setup"
}
