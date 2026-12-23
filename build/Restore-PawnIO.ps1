# SPDX-License-Identifier: MPL-2.0
# Official release assets. Never install or start the driver from a build.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$modules = (New-Item -ItemType Directory -Path "$root\.cache\pawnio" -Force).FullName
$archive = "$modules\release_0_2_2.zip"
$source = 'https://github.com/namazso/PawnIO.Modules/releases/download/0.2.2/release_0_2_2.zip'
$digest = 'b9e05e52c07fd76b7f9db3da0f542b710d55511dc995d4f4ca08e9179b4c4032'
if (!(Test-Path -LiteralPath $archive)) {
    Invoke-WebRequest -Uri $source -OutFile "$archive.tmp" -TimeoutSec 90
    if ((Get-FileHash -LiteralPath "$archive.tmp").Hash -ne $digest) { throw 'Unexpected PawnIO archive.' }
    Move-Item -LiteralPath "$archive.tmp" -Destination $archive
}
if ((Get-FileHash -LiteralPath $archive).Hash -ne $digest) { throw 'Unexpected PawnIO archive.' }
$zip = [IO.Compression.ZipFile]::OpenRead($archive)
try {
    foreach ($name in 'IntelMSR.bin','LpcIO.bin','COPYING') {
        $entry = $zip.GetEntry($name)
        if (!$entry) { throw "Missing PawnIO asset $name." }
        $stream = $entry.Open()
        try {
            $buffer = [IO.MemoryStream]::new()
            $stream.CopyTo($buffer)
            $bytes = $buffer.ToArray()
            $path = Join-Path $modules $name
            $hash = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes))
            if (!(Test-Path -LiteralPath $path) -or (Get-FileHash -LiteralPath $path).Hash -ne $hash) {
                [IO.File]::WriteAllBytes($path, $bytes)
            }
        } finally { $stream.Dispose() }
    }
} finally { $zip.Dispose() }
