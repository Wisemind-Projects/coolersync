# SPDX-License-Identifier: MPL-2.0
# Run separately from Compare.ps1. This deliberately synchronizes two providers.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$compiler = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$dir = (New-Item -ItemType Directory -Path "$root\out\compare" -Force).FullName
$sources = @("$root\Source\app\src\Windows.cs", "$root\Source\app\src\PowerCounter.cs", "$root\experimental\bench\PowerCheck.cs")
& $compiler /nologo /optimize+ /platform:x64 /codepage:65001 /target:exe "/out:$dir\PowerCheck.exe" /reference:System.Management.dll @sources
if ($LASTEXITCODE) { throw 'Could not compile PowerCheck.' }
$result = & "$dir\PowerCheck.exe"
if ($LASTEXITCODE) { throw 'Power provider comparison failed.' }
$result | ConvertFrom-Json | ConvertTo-Json -Compress
