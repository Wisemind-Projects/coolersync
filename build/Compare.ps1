# SPDX-License-Identifier: MPL-2.0
[CmdletBinding()]
param(
    [ValidateSet('Original','Optimized','Rust')][string[]] $Variant = @('Original','Optimized','Rust'),
    [ValidateRange(5, 600)][int] $Samples = 30,
    [ValidateRange(1, 10)][int] $Rounds = 1
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot
$bin = (New-Item -ItemType Directory -Path "$root\out\compare" -Force).FullName
$run = (New-Item -ItemType Directory -Path (Join-Path $bin (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))).FullName
$revision = git -C $root rev-parse --short HEAD
if (git -C $root status --porcelain --untracked-files=no) { $revision += '-modified' }
$invariant = [Globalization.CultureInfo]::InvariantCulture
if (!('CoolerSyncBench.Cpu' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace CoolerSyncBench {
    public static class Cpu {
        [DllImport("kernel32.dll",SetLastError=true)]
        static extern bool QueryProcessCycleTime(IntPtr process,out ulong cycles);
        public static ulong Read(IntPtr process) {
            ulong n;
            if(!QueryProcessCycleTime(process,out n))throw new System.ComponentModel.Win32Exception();
            return n;
        }
    }
}
'@
}

function Build-CounterProbe([string] $Name) {
    if ($Name -eq 'Rust') {
        & "$PSScriptRoot\Build-Rust.ps1" | Out-Host
        return "$root\out\rust\release\coolersync-bench.exe"
    }
    $compiler = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
    $exe = Join-Path $bin "$Name.exe"
    $sources = @("$root\Source\app\src\Windows.cs", "$root\Source\app\src\PowerCounter.cs", "$root\experimental\bench\Measure.cs")
    & $compiler /nologo /optimize+ /platform:x64 /codepage:65001 /target:exe "/out:$exe" /reference:System.Management.dll @sources | Out-Host
    if ($LASTEXITCODE) { throw "Could not compile $Name." }
    return $exe
}

# Each probe measures only the three Windows calls. Exclude startup, two
# warm-up polls, console I/O and the inter-sample delay from its stopwatch.
function Measure-CounterProbe([string] $Name, [string] $Exe, [int] $Round) {
    $start = [Diagnostics.ProcessStartInfo]::new($Exe)
    if ($Name -eq 'Original') { $start.Arguments = '--wmi' }
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $child = [Diagnostics.Process]::Start($start)
    try {
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $measurements = foreach ($i in -2..($Samples - 1)) {
            if ($i -gt -2) {
                $sleep = 1050 - $clock.ElapsedMilliseconds
                if ($sleep -gt 0) { Start-Sleep -Milliseconds $sleep }
            }
            if ($i -eq 0) {
                $child.Refresh()
                $initialCpu = $child.TotalProcessorTime.TotalMilliseconds
                $initialCycles = [CoolerSyncBench.Cpu]::Read($child.Handle)
                $window = [Diagnostics.Stopwatch]::StartNew()
            }
            $clock.Restart()
            $child.StandardInput.WriteLine('poll')
            $line = $child.StandardOutput.ReadLineAsync()
            if (!$line.Wait(10000)) { throw "$Name timed out on sample $i." }
            if ($line.Result -notmatch '^([0-9]+\.[0-9]+) ([0-9]+|-) ([0-9]+|-) ([0-9]+|-) (PDH|WMI)$') {
                throw "Invalid response from $Name on sample $i."
            }
            if ($i -lt 0) { continue }
            $elapsed = [double]::Parse($Matches[1], $invariant)
            $provider = $Matches[5]
            if (($Name -eq 'Original') -ne ($provider -eq 'WMI')) {
                throw "Unexpected power provider $provider in $Name at sample $i. Refusing to mix measurements."
            }
            for ($k=2; $k -le 4; $k++) {
                if ($Matches[$k] -eq '-' -or [int]$Matches[$k] -gt @(0,0,100,100,1000)[$k]) {
                    throw "$Name has a missing or invalid counter on sample $i. Need CPU, memory and RAPL package 0."
                }
            }
            $child.Refresh()
            [pscustomobject]@{ Milliseconds=$elapsed; ResidentMiB=$child.WorkingSet64 / 1MB; PowerSource=$provider }
        }
        $cycles = [CoolerSyncBench.Cpu]::Read($child.Handle) - $initialCycles
        $cpuMs = $child.TotalProcessorTime.TotalMilliseconds - $initialCpu
        $wallMs = $window.Elapsed.TotalMilliseconds
        $child.StandardInput.Close()
        if (!$child.WaitForExit(5000) -or $child.ExitCode -ne 0) { throw "$Name did not exit cleanly." }
        $sorted = @($measurements.Milliseconds | Sort-Object)
        $measurements | ConvertTo-Json -AsArray | Set-Content -LiteralPath "$run\$Name-$Round.json"
        [pscustomobject]@{
            Commit=$revision; Variant=$Name; Round=$Round; Samples=$Samples; Coverage='3/3'; PowerSource=$provider
            P50ms=$sorted[[math]::Ceiling($Samples * 0.5) - 1]
            P95ms=$sorted[[math]::Ceiling($Samples * 0.95) - 1]
            CpuMs=[math]::Round($cpuMs,3)
            CpuPct=[math]::Round(100 * $cpuMs / $wallMs / [Environment]::ProcessorCount,4)
            CyclesPerPoll=[math]::Round($cycles / $Samples)
            ResidentMiB=[math]::Round(($measurements.ResidentMiB | Measure-Object -Average).Average,2)
            ExeBytes=(Get-Item -LiteralPath $Exe).Length
        }
    } finally {
        if (!$child.HasExited) { $child.Kill(); $child.WaitForExit() }
        $child.Dispose()
    }
}

$probes = @{}
foreach ($name in $Variant) { $probes[$name] = Build-CounterProbe $name }
$summary = foreach ($round in 1..$Rounds) {
    $order = [string[]]$Variant.Clone()
    if ($round % 2 -eq 0) { [array]::Reverse($order) }
    foreach ($name in $order) { Measure-CounterProbe $name $probes[$name] $round }
}
if ($Variant -contains 'Rust') {
    $probe = "$root\out\rust\release\coolersync-probe.exe"
    $native = & $probe --native | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Native sensor probe failed.' }
    $combined = & $probe | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Shared sensor probe failed.' }
    @{NativeOnly=$native; WithSharing=$combined} | ConvertTo-Json -Depth 4 | Set-Content "$run\coverage.json"
}
$summary | Export-Csv -LiteralPath "$run\summary.csv"
$summary | ConvertTo-Json -AsArray | Tee-Object -FilePath "$run\summary.json"
Write-Host "Measurements saved to $run"
