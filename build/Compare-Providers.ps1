# SPDX-License-Identifier: MPL-2.0
#Requires -Version 7.2
# Read-only sensor probe. Run after building the probe for this revision.
[CmdletBinding()]
param(
    [ValidateSet('Compatible','Native')][string]$Mode = 'Compatible',
    [switch]$Elevate,
    [ValidatePattern('^[a-f0-9]{32}$')][string]$Reference,
    [Parameter(DontShow)][ValidatePattern('^[a-f0-9]{32}$')][string]$RunId
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$root=Split-Path -Parent $PSScriptRoot
$base=Join-Path $root 'out\providers'
$admin=[Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$worker=[bool]$RunId
if (!$worker) {
    $RunId=[guid]::NewGuid().ToString('N')
    $folder=New-Item -ItemType Directory -Path "$base\$RunId" -Force
    git -C $root rev-parse HEAD | Set-Content "$folder\revision.txt"
    Write-Host "Provider measurement $RunId"
    if ($Elevate -and !$admin) {
        $arguments=@('-NoProfile','-NonInteractive','-File',('"' + $PSCommandPath + '"'),'-RunId',$RunId,'-Mode',$Mode)
        if ($Reference) { $arguments+=@('-Reference',$Reference) }
        $job=Start-Process -FilePath "$PSHOME\pwsh.exe" -ArgumentList $arguments -WindowStyle Hidden -Verb RunAs -PassThru -Wait
        if ($job.ExitCode) {
            if (Test-Path "$folder\failure.txt") { Write-Warning (Get-Content "$folder\failure.txt" -Raw) }
            throw "Probe failed. See $folder"
        }
        Get-Content "$folder\summary.json" -Raw
        return
    }
}
$run=Join-Path $base $RunId
$proc=$null
try {
    . "$PSScriptRoot\ProcessCycles.ps1"
    function Measure-ProviderTree([int]$RootId) {
        $ids=[Collections.Generic.List[int]]::new()
        $ids.Add($RootId)
        for ($i=0; $i -lt $ids.Count; $i++) {
            $children=Get-CimInstance Win32_Process -Filter "ParentProcessId=$($ids[$i])" -Property ProcessId
            foreach($child in $children) {
                if (!$ids.Contains($child.ProcessId)) { $ids.Add($child.ProcessId) }
            }
        }
        $names=@(); $rss=0L; $privateBytes=0L; $cpu=0L; $cycles=0L; $clr=0
        foreach ($id in $ids) {
            $target=[Diagnostics.Process]::GetProcessById($id)
            try {
                $names+=$target.ProcessName
                if ($target.Modules.ModuleName -match '^(clr|coreclr|mscorwks)\.dll$') { $clr++ }
                $rss+=$target.WorkingSet64
                $privateBytes+=$target.PrivateMemorySize64
                $cpu+=$target.TotalProcessorTime.Ticks
                $cycles+=[CoolerSyncBench.Cpu]::Read($target.Handle)
            } finally {$target.Dispose()}
        }
        [pscustomobject]@{Ids=$ids -join ','; Names=$names -join ','; Aux=@($names | Where-Object {$_ -ne 'conhost'}).Count-1; Clr=$clr; Rss=$rss; Private=$privateBytes; Cpu=$cpu; Cycles=$cycles; T=[Diagnostics.Stopwatch]::GetTimestamp()}
    }
    $release=if ($Mode -eq 'Native') { "$root\out\rust-standalone\release" } else { "$root\out\rust\release" }
    $exe=Join-Path $release 'coolersync-probe.exe'
    $arg='--measure-compat'
    if ($Mode -eq 'Native') {
        # Only the native binary in a fresh directory, with no compat folder.
        $arg='--measure-native'
        Copy-Item -LiteralPath $exe -Destination $run
        $exe=Join-Path $run 'coolersync-probe.exe'
    }
    $info=[Diagnostics.ProcessStartInfo]::new($exe,$arg)
    $info.WorkingDirectory=Split-Path -Parent $exe
    $info.UseShellExecute=$false
    $info.CreateNoWindow=$true
    $info.RedirectStandardOutput=$true
    $info.RedirectStandardError=$true
    $info.StandardOutputEncoding=[Text.Encoding]::UTF8
    $null=Get-CimInstance Win32_Process -Filter "ProcessId=$PID" -Property ProcessId
    $proc=[Diagnostics.Process]::Start($info)
    $errorText=$proc.StandardError.ReadToEndAsync()
    $frames=@()
    $usage=@()
    for ($i=0;$i -lt 9;$i++) {
        $line=$proc.StandardOutput.ReadLineAsync()
        if (!$line.Wait($(if ($i) {8000} else {30000}))) {throw 'Poll timeout'}
        if (!$line.Result){throw "Probe stopped $($errorText.Result)"}
        $usage+=Measure-ProviderTree $proc.Id
        $frame=$line.Result | ConvertFrom-Json -AsHashtable
        if ($frame.index -ne $i) {throw 'Out of order provider sample'}
        $frames+=$frame
        $line.Result | Add-Content -LiteralPath "$run\frames.jsonl" -Encoding utf8
    }
    if (!$proc.WaitForExit(5000) -or $proc.ExitCode) {throw 'Provider did not exit cleanly'}
    if (@($usage.Ids | Sort-Object -Unique).Count -ne 1) {throw 'Process tree changed during the measurement'}
    $usage | Export-Csv "$run\usage.csv"
    $rows=$frames[1..8]
    $wall=($usage[-1].T-$usage[0].T)/[double][Diagnostics.Stopwatch]::Frequency
    $catalog=[Collections.Generic.Dictionary[string,int]]::new([StringComparer]::Ordinal)
    foreach($frame in $rows) {
        foreach($r in $frame.rows) {
            # Some distinct GPU load sensors intentionally share an ID.
            $key=@($r.Kind,$r.Device,$r.Id,$r.Name,$r.Model) -join '|'
            if (!$catalog.ContainsKey($key)) {$catalog[$key]=0}
            if ($null -ne $r.Value) {$catalog[$key]++}
        }
    }
    $sourceKeys=@($rows | ForEach-Object { $_.sources | ConvertTo-Json -Compress } | Sort-Object -Unique)
    $catalog | ConvertTo-Json | Set-Content "$run\catalog.json"
    $intermittent=@(); $lost=@(); $extra=@(); $lostValues=@(); $sourceMatch=$null
    if ($Reference) {
        $before=Get-Content "$base\$Reference\catalog.json" -Raw | ConvertFrom-Json -AsHashtable
        $previous=Get-Content "$base\$Reference\summary.json" -Raw | ConvertFrom-Json
        if ($previous.Admin -ne $admin) {throw 'Use matching privilege levels'}
        $lost=@($before.Keys | Where-Object { $_ -cnotin $catalog.Keys })
        $extra=@($catalog.Keys | Where-Object { $_ -cnotin $before.Keys })
        $lostValues=@($before.Keys | Where-Object { $before[$_] -gt 0 -and (!$catalog.ContainsKey($_) -or !$catalog[$_]) })
        $intermittent=@($before.Keys | Where-Object { $before[$_] -eq $previous.Samples -and $catalog.ContainsKey($_) -and $catalog[$_] -lt $rows.Count })
        $sourceMatch=($previous.Sources -join '|') -ceq ($sourceKeys -join '|')
    }
    $times=@($rows.us | Sort-Object)
    $summary=[ordered]@{
        Run=$RunId; Mode=$Mode; Admin=$admin; Samples=$rows.Count
        ProcessNames=$usage[0].Names; AuxProcesses=($usage.Aux | Measure-Object -Maximum).Maximum
        ClrProcesses=($usage.Clr | Measure-Object -Maximum).Maximum
        ResidentMiB=[Math]::Round(($usage[1..8].Rss | Measure-Object -Average).Average/1MB,3)
        PrivateMiB=[Math]::Round(($usage[1..8].Private | Measure-Object -Average).Average/1MB,3)
        CpuPct=[Math]::Round(($usage[-1].Cpu-$usage[0].Cpu)/1e5/$wall/[Environment]::ProcessorCount,4)
        CyclesPerPoll=[Math]::Round(($usage[-1].Cycles-$usage[0].Cycles)/8)
        PollP95ms=$times[[Math]::Ceiling(.95*$times.Count)-1]/1000
        MinimumCoverage=($rows.coverage | Measure-Object -Minimum).Minimum
        Complete=@($rows | Where-Object { $_.valid -and $_.fresh }).Count
        Catalog=$catalog.Count; Available=@($catalog.Values | Where-Object {$_ -gt 0}).Count
        MinRows=($rows | ForEach-Object { $_.rows.Count } | Measure-Object -Minimum).Minimum
        Lost=$lost; Extra=$extra; LostReadings=$lostValues; Interrupted=$intermittent; SourcesMatch=$sourceMatch; Sources=$sourceKeys
        ProbeHash=(Get-FileHash -LiteralPath $exe).Hash
    }
    $summary | ConvertTo-Json -Depth 5 | Set-Content "$run\summary.json"
    Get-Content "$run\summary.json" -Raw
} catch {
    ($_ | Out-String) | Set-Content "$run\failure.txt"
    throw
} finally {
    if ($proc) {
        if (!$proc.HasExited) {$proc.Kill($true)}
        $proc.Dispose()
    }
}
