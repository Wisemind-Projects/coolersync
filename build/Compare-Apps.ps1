# SPDX-License-Identifier: MPL-2.0
# The worker runs only the already built monitoring binaries, never a build or installer.
#Requires -Version 7.2
[CmdletBinding()]
param(
    [ValidateRange(5,120)][int] $Samples = 20,
    [ValidateRange(1,5)][int] $Rounds = 2,
    [switch] $Elevate,
    [switch] $Smoke,
    [Parameter(DontShow)][ValidatePattern('^[a-f0-9]{32}$')][string] $RunId
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot
$bench = "$root\out\app-bench"
$rust = "$root\out\rust\release"
$admin = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$worker = [bool]$RunId
if (!$worker) {
    if (!$admin -and !$Smoke -and !$Elevate) { throw 'PawnIO requires administrator access. Use -Elevate for the benchmark worker or -Smoke to check rendering only.' }
    & "$PSScriptRoot\Build-Rust.ps1" | Out-Host
    & "$PSScriptRoot\Build-DashboardBench.ps1" | Out-Host
    $RunId = [Guid]::NewGuid().ToString('N')
}
$run = "$bench\runs\$RunId"
if (!$worker) {
    New-Item -ItemType Directory -Path $run | Out-Null
    git -C $root rev-parse HEAD | Set-Content "$run\revision.txt"
    Write-Host "Results directory $run"
    if (!$admin -and $Elevate -and !$Smoke) {
        $params = @('-NoProfile','-NonInteractive','-File',('"' + $PSCommandPath + '"'),'-Samples',$Samples,'-Rounds',$Rounds,'-RunId',$RunId)
        $job = Start-Process -FilePath "$PSHOME\pwsh.exe" -ArgumentList $params -WindowStyle Hidden -Verb RunAs -Wait -PassThru
        if ($job.ExitCode -ne 0) {
            if (Test-Path "$run\failure.txt") { Get-Content "$run\failure.txt" | Write-Warning }
            throw "Dashboard benchmark failed. See $run"
        }
        Get-Content "$run\summary.json" -Raw
        return
    }
}
if (!$admin -and !$Smoke) { throw 'The worker requires administrator access.' }
. "$PSScriptRoot\ProcessCycles.ps1"

function Get-FrameStats([object[]] $Frames) {
    $times = @($Frames | ForEach-Object { [double]::Parse($_.ms, [cultureinfo]::InvariantCulture) } | Sort-Object)
    $valid = @($Frames | Where-Object { $_.coverage -eq '8' -and $_.packet -eq '1' }).Count
    [pscustomobject]@{
        Frames=$times.Count; Complete=$valid
        P50ms=$times[[Math]::Ceiling($times.Count*0.50)-1]
        P95ms=$times[[Math]::Ceiling($times.Count*0.95)-1]
        MaxMs=$times[-1]
    }
}

function Measure-Dashboard([string]$Name, [int]$Round) {
    $target = (New-Item -ItemType Directory -Path "$run\$Name-$Round").FullName
    if ($Name -eq 'Rust') {
        $program = 'coolersync-app-bench.exe'
        $csv = "$target\RustBench.csv"
        Copy-Item -LiteralPath "$rust\$program" -Destination $target
    } else {
        $program = 'DashboardBench.exe'
        $csv = "$target\DashboardBench.csv"
        $files = @('DashboardBench.exe','DashboardBench.exe.config')
        foreach ($package in (Get-Content "$PSScriptRoot\dependencies.json" -Raw | ConvertFrom-Json)) {
            foreach ($file in $package.files) { $files += [IO.Path]::GetFileName($file) }
        }
        foreach ($file in $files) { Copy-Item -LiteralPath "$bench\csharp\$file" -Destination $target }
    }
    $info=[Diagnostics.ProcessStartInfo]::new("$target\$program")
    $info.WorkingDirectory=$target
    $info.Arguments="$Samples"
    $info.UseShellExecute=$false
    $info.CreateNoWindow=$true
    $info.RedirectStandardError=$true
    $clock=[Diagnostics.Stopwatch]::StartNew()
    $child=[Diagnostics.Process]::Start($info)
    try {
        $stderr=$child.StandardError.ReadToEndAsync()
        $bytes=0
        $count=0
        $memory=[Collections.Generic.List[double]]::new()
        $file=[IO.FileInfo]::new($csv)
        while (!$child.HasExited -and $count -lt $Samples) {
            if ($clock.Elapsed.TotalSeconds -gt (2*$Samples+40)) { throw "$Name timed out." }
            $file.Refresh()
            if ($file.Exists -and $file.Length -gt $bytes) {
                $bytes=$file.Length
                $child.Refresh()
                if ($count -eq 0 -and $memory.Count -eq 0) {
                    # The flushed header marks the end of the third warm-up.
                    $initial=$child.TotalProcessorTime.TotalMilliseconds
                    $initialCycles=[CoolerSyncBench.Cpu]::Read($child.Handle)
                    $startMs=$clock.Elapsed.TotalMilliseconds
                    $memory.Add($child.WorkingSet64 / 1MB)
                } else {
                    $count++
                    $memory.Add($child.WorkingSet64 / 1MB)
                    $cpu=$child.TotalProcessorTime.TotalMilliseconds - $initial
                    $cycles=[CoolerSyncBench.Cpu]::Read($child.Handle) - $initialCycles
                    $wall=$clock.Elapsed.TotalMilliseconds - $startMs
                }
            }
            Start-Sleep -Milliseconds 40
        }
        if (!$child.WaitForExit(5000)) { throw "$Name did not exit." }
        if ($child.ExitCode -ne 0) { throw "$Name exited $($child.ExitCode) $($stderr.Result)" }
        $rows = @(Import-Csv -LiteralPath $csv)
        if ($rows.Count -ne $Samples -or $count -ne $Samples) { throw "$Name frame count mismatch ($count observations, $($rows.Count) rows)." }
        [pscustomobject]@{
            Variant=$Name; Round=$Round; Timing=Get-FrameStats $rows
            Seconds=[math]::Round($wall / 1000,3)
            CpuMs=[math]::Round($cpu,3)
            CpuPct=[math]::Round(100*$cpu/$wall/[Environment]::ProcessorCount,4)
            CyclesPerFrame=[math]::Round($cycles/$Samples)
            ResidentMiB=[math]::Round(($memory|Measure-Object -Average).Average,3)
            HelperBytes=(Get-Item -LiteralPath "$target\$program").Length
        }
    } finally {
        if (!$child.HasExited) { $child.Kill(); $child.WaitForExit() }
        $child.Dispose()
    }
}

try {
    $coverage = & "$rust\coolersync-probe.exe" --native | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Rust coverage probe failed.' }
    $coverage | ConvertTo-Json -Depth 4 | Set-Content "$run\coverage.json"
    if (!$Smoke -and ($coverage.native.Count -ne 8 -or $coverage.shared.Count -or !$coverage.validPacket)) {
        throw "Need eight independent readings. See coverage.json in $run"
    }
    $reports = foreach ($round in 1..$Rounds) {
        $order=@('CSharp','Rust')
        if ($round%2 -eq 0) { [array]::Reverse($order) }
        foreach ($name in $order) {
            $result=Measure-Dashboard $name $round
            $result | ConvertTo-Json | Set-Content "$run\$name-$round\metrics.json"
            $result
        }
    }
    $combined = foreach ($name in 'CSharp','Rust') {
        $frames = foreach ($round in 1..$Rounds) { Import-Csv "$run\$name-$round\*.csv" }
        $subset = @($reports | Where-Object Variant -eq $name)
        $cpu = ($subset.CpuMs|Measure-Object -Sum).Sum
        $seconds = ($subset.Seconds|Measure-Object -Sum).Sum
        [pscustomobject]@{
            Variant=$name; Timing=Get-FrameStats $frames
            CpuPct=[Math]::Round(0.1*$cpu/$seconds/[Environment]::ProcessorCount,4)
            CyclesPerFrame=[Math]::Round(($subset.CyclesPerFrame|Measure-Object -Average).Average)
            ResidentMiB=[Math]::Round(($subset.ResidentMiB|Measure-Object -Average).Average,3)
        }
    }
    $valid = !$Smoke -and !($combined | Where-Object { $_.Timing.Frames -ne $_.Timing.Complete })
    [pscustomobject]@{Comparable=$valid; Results=$combined; Rounds=$reports} |
        ConvertTo-Json -Depth 6 | Tee-Object -FilePath "$run\summary.json"
    if (!$Smoke -and !$valid) { throw 'At least one frame was incomplete. Do not compare latencies.' }
} catch {
    $_.Exception.Message | Set-Content "$run\failure.txt"
    throw
}
