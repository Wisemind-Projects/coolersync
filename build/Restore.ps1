# SPDX-License-Identifier: MPL-2.0
# Restore the exact Windows runtime assets. No NuGet install scripts are executed.
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$cache = Join-Path $repo '.cache'
$app = Join-Path $repo 'Source\app'
New-Item -ItemType Directory -Force -Path $cache | Out-Null
Add-Type -AssemblyName System.IO.Compression.FileSystem
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
foreach ($dep in (Get-Content "$PSScriptRoot\dependencies.json" -Raw | ConvertFrom-Json)) {
    $id = $dep.name
    $version = $dep.version
    $url = "https://api.nuget.org/v3-flatcontainer/$id/$version/$id.$version.nupkg"
    if ($dep.url) { $url = $dep.url }
    $archive = Join-Path $cache "$id-$version.zip"
    if (!(Test-Path -LiteralPath $archive)) {
        Write-Host "Downloading $id $version"
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile "$archive.tmp" -TimeoutSec 120
        Move-Item -LiteralPath "$archive.tmp" -Destination $archive -Force
    }
    if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $dep.sha256) {
        throw "SHA-256 mismatch for $id $version. Check the archive in .cache."
    }
    if ($id -eq 'tools.innosetup') {
        Expand-Archive -LiteralPath $archive -DestinationPath "$cache\inno" -Force
        continue
    }
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try {
        foreach ($path in $dep.files) {
            $entry = $zip.GetEntry($path)
            if (!$entry) { throw "Missing file $path in $id" }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $app $entry.Name), $true)
        }
    } finally { $zip.Dispose() }
}
