# SPDX-License-Identifier: MPL-2.0
#Requires -Version 7.2
[CmdletBinding()]
param(
    [ValidateRange(5,21600)][int] $Samples = 20,
    [ValidateRange(1,5)][int] $Rounds = 2,
    [switch] $Smoke,
    [switch] $Send,
    [switch] $PauseInstalled,
    [switch] $KeepAwake,
    [switch] $Elevate,
    [ValidatePattern('^[a-f0-9]{32}$')][string] $ResumeFrom,
    [Parameter(DontShow)][ValidatePattern('^[a-f0-9]{32}$')][string] $RunId
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
if ([bool]$Smoke -eq [bool]$Send -or ($PauseInstalled -and !$Send)) {
    throw 'Choose -Smoke for monitoring only or -Send for real USB writes. Only -Send supports -PauseInstalled.'
}
if ($Samples -gt 120 -and $Rounds -ne 1) {throw 'Use -Rounds 1 for a continuous stability run.'}
if ($ResumeFrom -and (!$Send -or !$PauseInstalled -or $Rounds -ne 1)) {
    throw 'A shortened C# measurement requires -Send -PauseInstalled -Rounds 1.'
}
$root=Split-Path -Parent $PSScriptRoot
$bench="$root\out\tray-bench"
$rust="$root\out\rust\release"
$admin=[Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$worker=[bool]$RunId
if (!$worker) {
    if ($Send -and !$admin -and !$Elevate) {throw 'Use -Elevate for the USB worker.'}
    & "$PSScriptRoot\Build-Rust.ps1" | Out-Host
    & "$PSScriptRoot\Build-TrayBench.ps1" | Out-Host
    $RunId=[guid]::NewGuid().ToString('N')
}
$run="$bench\runs\$RunId"
if (!$worker) {
    New-Item -ItemType Directory -Path $run | Out-Null
    git -C $root rev-parse HEAD | Set-Content "$run\revision.txt"
    Write-Host "Results directory $run"
    if ($Send -and !$admin) {
        $arguments=@('-NoProfile','-NonInteractive','-File',('"' + $PSCommandPath + '"'),'-Samples',$Samples,'-Rounds',$Rounds,'-RunId',$RunId,'-Send')
        if ($PauseInstalled) {$arguments+='-PauseInstalled'}
        if ($KeepAwake) {$arguments+='-KeepAwake'}
        if ($ResumeFrom) {$arguments+=@('-ResumeFrom',$ResumeFrom)}
        $job=Start-Process -FilePath "$PSHOME\pwsh.exe" -ArgumentList $arguments -WindowStyle Hidden -Verb RunAs -PassThru
        $job.WaitForExit()
        if ($job.ExitCode) {
            if (Test-Path "$run\failure.txt") {Get-Content "$run\failure.txt" | Write-Warning}
            throw "Tray benchmark failed. Check $run"
        }
        Get-Content "$run\summary.json" -Raw
        return
    }
}
if ($Send -and !$admin) {throw 'USB measurement requires an administrator for PawnIO.'}
. "$PSScriptRoot\TrayStatistics.ps1"
if ($KeepAwake -and !('CoolerSyncBench.Power' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace CoolerSyncBench {
    public static class Power {
        [DllImport("kernel32.dll")]
        static extern uint SetThreadExecutionState(uint flags);
        public static uint Request() {
            // ES_CONTINUOUS | ES_SYSTEM_REQUIRED. The screen can still turn off.
            uint prior = SetThreadExecutionState(0x80000001);
            if (prior == 0) throw new InvalidOperationException("Unable to request system availability.");
            return prior;
        }
        public static void Restore(uint prior) {
            if (SetThreadExecutionState(prior | 0x80000000) == 0)
                throw new InvalidOperationException("Could not restore the thread's power request.");
        }
    }
}
'@
}
$taskName='CoolerSync - Dashboard (F377B481)'
$installedPath=Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'CoolerSync'
$installedExe="$installedPath\CoolerSync.exe"
$installedStatus="$installedPath\status.json"

function Get-InstalledSender {
    $task=Get-ScheduledTask -TaskName $taskName -TaskPath '\'
    if ($task.Description -ne 'CoolerSync / F377B481-945D-4FBD-8C9E-3BFDC8399B9D' -or
        @($task.Actions).Count -ne 1 -or $task.Actions[0].Execute -ne $installedExe -or
        $task.Actions[0].Arguments -ne '--send --tray' -or $task.State -ne 'Running') {
        throw 'Expected the installed CoolerSync tray task with automatic sending.'
    }
    $p=@(Get-Process -Name CoolerSync)
    if ($p.Count -ne 1 -or $p[0].Path -ne $installedExe -or $p[0].SessionId -ne [Diagnostics.Process]::GetCurrentProcess().SessionId) {
        throw 'Expected one installed CoolerSync in this Windows session.'
    }
    $prefs=[Microsoft.Win32.Registry]::GetValue('HKEY_CURRENT_USER\Software\CoolerSync','Options','{}') | ConvertFrom-Json -AsHashtable
    if ($prefs['AutoSend'] -eq $false) {throw 'Cannot restore sending with the saved preferences.'}
    $state=Get-Content $installedStatus -Raw|ConvertFrom-Json
    if (!$state.inTray -or !$state.active -or !$state.sample.Complete -or
        [math]::Abs(([datetimeoffset]::Now-[datetimeoffset]$state.timestamp).TotalSeconds) -gt 5) {
        throw 'Expected an active, healthy sender already in the tray.'
    }
    return $p[0]
}

function Restore-InstalledSender {
    $since=[datetime]::UtcNow
    try {
        for ($i=0; $i -lt 20 -and (Get-ScheduledTask -TaskName $taskName -TaskPath '\').State -eq 'Running'; $i++) {
            Start-Sleep -Milliseconds 250
        }
        if (!(Get-Process -Name CoolerSync -ErrorAction SilentlyContinue)) {
            Start-ScheduledTask -TaskName $taskName -TaskPath '\'
        }
    } catch {
        # The already verified installation can still be launched directly.
        Write-Warning 'Task Scheduler unavailable. Checking the installed process.'
    }
    $prior=$null
    for ($i=0; $i -lt 50; $i++) {
        Start-Sleep -Milliseconds 500
        if ($i -eq 10 -and !(Get-Process -Name CoolerSync -ErrorAction SilentlyContinue)) {
            Start-Process -FilePath $installedExe -WorkingDirectory $installedPath -ArgumentList '--tray','--send' -WindowStyle Hidden
        }
        try {
            $state=Get-Content $installedStatus -Raw|ConvertFrom-Json
            if ($state.active -and $state.inTray -and $state.sample.Complete -and
                ([datetimeoffset]$state.timestamp).UtcDateTime -ge $since) {
                if ($null -ne $prior -and $state.updates -gt $prior) {
                    'Installed tray sender restored, updates advancing.' | Set-Content "$run\restored.txt"
                    return
                }
                $prior=$state.updates
            }
        } catch [System.IO.IOException] {continue}
    }
    throw 'Could not verify that the installed tray sender resumed.'
}

function Get-TrayTiming([object[]] $Rows) {
    $ms=@($Rows | ForEach-Object { [double]::Parse($_.ms,[cultureinfo]::InvariantCulture) } | Sort-Object)
    $complete=@($Rows|Where-Object { $_.coverage -eq '8' -and $_.packet -eq '1' }).Count
    $sent=@($Rows|Where-Object sent -eq '1').Count
    $hidden=@($Rows|Where-Object tray -eq '1').Count
    if ($hidden -ne $Rows.Count -or ($Smoke -and $sent) -or ($Send -and ($complete -ne $Rows.Count -or $sent -ne $Rows.Count))) {
        throw "Invalid tray samples ($hidden hidden, $complete complete, $sent sent)."
    }
    [pscustomobject]@{
        Updates=$ms.Count; Complete=$complete; Sent=$sent; InTray=$hidden
        P50ms=$ms[[math]::Ceiling($ms.Count*0.5)-1]
        P95ms=$ms[[math]::Ceiling($ms.Count*0.95)-1]
        MaxMs=$ms[-1]
    }
}

function Copy-TrayApp([string]$Name,[int]$Round) {
    $target=(New-Item -ItemType Directory -Path "$run\$Name-$Round").FullName
    if ($Name -eq 'Rust') {
        $program='coolersync-tray-bench.exe'
        Copy-Item -LiteralPath "$rust\$program" -Destination $target
    } else {
        $program='TrayBench.exe'
        $files=@($program,"$program.config")
        foreach ($package in (Get-Content "$PSScriptRoot\dependencies.json" -Raw|ConvertFrom-Json)) {
            foreach ($file in $package.files) { $files+=[IO.Path]::GetFileName($file) }
        }
        foreach ($file in $files) { Copy-Item -LiteralPath "$bench\csharp\$file" -Destination $target }
    }
}

function Read-TrayMetrics([string]$Name,[int]$Round) {
    $target="$run\$Name-$Round"
    $rows=@(Import-Csv -LiteralPath "$target\TrayBench.csv")
    if ($rows.Count -ne $Samples) {throw "$Name incomplete resource samples."}
    $all=Get-TrayWindow $rows 0 $Samples
    if ([math]::Abs($all.Seconds/$Samples-1) -gt 0.1) {throw "$Name polling interval outside tolerance."}
    Get-TrayTrend $rows | Export-Csv "$target\trend.csv"
    $span=[math]::Min(900,[int][math]::Floor($Samples/2))
    [pscustomobject]@{
        Variant=$Name; Round=$Round; Timing=Get-TrayTiming $rows
        Seconds=$all.Seconds; CpuMs=$all.CpuMs; CpuPct=$all.CpuPct
        CyclesPerUpdate=$all.CyclesPerUpdate; ResidentMiB=$all.ResidentMiB; PrivateMiB=$all.PrivateMiB
        Full=$all; First=Get-TrayWindow $rows 0 $span; Last=Get-TrayWindow $rows ($Samples-$span) $span
    }
}

function Import-ShortenedTrayRun {
    # An existing long C# run can end early at a smaller requested sample count.
    # Never change the earlier worker's CSV or launch an executable from that run.
    $source="$bench\runs\$ResumeFrom"
    $start=Get-Content "$source\CSharp-1\start.json" -Raw | ConvertFrom-Json
    if (!$start.USB -or $start.Variant -ne 'CSharp' -or $start.Expected -le $Samples -or
        $start.Processors -ne [Environment]::ProcessorCount -or !(Test-Path "$source\paused.txt")) {
        throw 'Expected an existing longer C# USB run on this host.'
    }
    if ((Get-FileHash "$source\Rust-1\coolersync-tray-bench.exe").Hash -ne
        (Get-FileHash "$run\Rust-1\coolersync-tray-bench.exe").Hash) {
        throw 'The Rust helper changed since the first run.'
    }
    $ResumeFrom | Set-Content "$run\source-run.txt"
    $clock=[Diagnostics.Stopwatch]::StartNew()
    while (!(Test-Path "$source\restored.txt")) {
        if ((Test-Path "$run\stop.request") -or (Test-Path "$source\failure.txt") -or
            $clock.Elapsed.TotalSeconds -gt 1.1*$Samples+120) {
            throw 'Previous sender did not restore normally or the continuation was canceled.'
        }
        Start-Sleep -Seconds 1
    }
    if (!(Test-Path "$source\CSharp-1\stop.request") -or (Test-Path "$source\Rust-1\start.json")) {
        throw 'Only an intentionally shortened C# run may be continued.'
    }
    $rows=@(Get-Content "$source\CSharp-1\TrayBench.csv" -TotalCount ($Samples+1))
    if ($rows.Count -ne $Samples+1) {throw 'Insufficient recorded C# samples.'}
    $rows | Set-Content "$run\CSharp-1\TrayBench.csv"
    Copy-Item -LiteralPath "$source\CSharp-1\start.json" -Destination "$run\CSharp-1"
    Read-TrayMetrics 'CSharp' 1
}

function Measure-TrayApp([string]$Name,[int]$Round) {
    $target="$run\$Name-$Round"
    $program=if ($Name -eq 'Rust') {'coolersync-tray-bench.exe'} else {'TrayBench.exe'}
    $csv="$target\TrayBench.csv"
    if (Test-Path -LiteralPath "$run\stop.request") {throw 'Stop requested.'}
    $info=[Diagnostics.ProcessStartInfo]::new("$target\$program")
    $info.WorkingDirectory=$target
    $info.Arguments=if ($Send) {"$Samples --send"} else {"$Samples --smoke"}
    $info.UseShellExecute=$false
    $info.CreateNoWindow=$true
    $info.RedirectStandardError=$true
    $clock=[Diagnostics.Stopwatch]::StartNew()
    $child=[Diagnostics.Process]::Start($info)
    try {
        $stderr=$child.StandardError.ReadToEndAsync()
        [pscustomobject]@{
            Variant=$Name; Round=$Round; Pid=$child.Id; Started=$child.StartTime.ToUniversalTime().ToString('o')
            Processors=[Environment]::ProcessorCount; Expected=$Samples; USB=[bool]$Send
        } | ConvertTo-Json | Set-Content "$target\start.json"
        $file=[IO.FileInfo]::new($csv)
        $bytes=0
        $lastChange=0
        # File growth is a liveness check only. The child timestamps every update.
        while (!$child.WaitForExit(1000)) {
            if (Test-Path -LiteralPath "$run\stop.request") {
                if ($Samples -gt 120) {
                    New-Item -ItemType File -Path "$target\stop.request" -Force | Out-Null
                    [void]$child.WaitForExit(5000)
                }
                throw 'Stop requested.'
            }
            if ($clock.Elapsed.TotalSeconds -gt 2*$Samples+35) {throw "$Name timed out."}
            $file.Refresh()
            if ($file.Exists -and $file.Length -gt $bytes) {
                $bytes=$file.Length
                $lastChange=$clock.Elapsed.TotalSeconds
            }
            if ($clock.Elapsed.TotalSeconds-$lastChange -gt 30) {throw "$Name stopped reporting."}
        }
        if ($child.ExitCode) {throw "$Name exited $($child.ExitCode) $($stderr.Result)"}
        Read-TrayMetrics $Name $Round
    } finally {
        if (!$child.HasExited) { $child.Kill(); $child.WaitForExit() }
        $child.Dispose()
    }
}

$priorPower=$null
try {
    for ($round=1; $round -le $Rounds; $round++) {
        foreach ($name in 'CSharp','Rust') {Copy-TrayApp $name $round}
    }
    if ($PauseInstalled) {
        if (!('CoolerSyncBench.InstalledTray' -as [type])) {Add-Type -Path "$root\experimental\bench\InstalledTray.cs"}
    }
    if ($ResumeFrom) { $recorded=Import-ShortenedTrayRun }
    if ($Send) {
        # Allow a monitor-only run to finish before reserving the display.
        $quiet=0
        for ($i=0; $i -lt 180 -and $quiet -lt 6; $i++) {
            if (Get-Process -Name TrayBench,coolersync-tray-bench -ErrorAction SilentlyContinue) {
                $quiet=0
            } else { $quiet++ }
            Start-Sleep -Milliseconds 500
        }
        if ($quiet -lt 6) {throw 'Another tray measurement is still active.'}
        $probe=& "$rust\coolersync-probe.exe" --native | ConvertFrom-Json
        if ($LASTEXITCODE -or $probe.native.Count -ne 8 -or $probe.shared.Count -or !$probe.validPacket) {
            throw 'Eight independent readings are required before handoff.'
        }
        $probe|ConvertTo-Json -Depth 4|Set-Content "$run\coverage.json"
        & "$rust\coolersync-probe.exe" --check-usb | Out-Host
        if ($LASTEXITCODE) {throw 'USB metadata or conflict check failed before handoff.'}
    }
    $original=$null
    try {
        if ($KeepAwake) {
            $priorPower=[CoolerSyncBench.Power]::Request()
            'System required, display power unaffected.' | Set-Content "$run\power.txt"
        }
        if (Test-Path -LiteralPath "$run\stop.request") {throw 'Stop requested.'}
        if ($PauseInstalled) {
            $original=Get-InstalledSender
            [CoolerSyncBench.InstalledTray]::Close($original)
            'Installed instance closed normally.' | Set-Content "$run\paused.txt"
        }
        if ($Send -and (Get-Process -Name CoolerSync -ErrorAction SilentlyContinue)) {
            throw 'Quit the installed app or explicitly use -PauseInstalled.'
        }
        $reports=foreach ($round in 1..$Rounds) {
            $order=@('CSharp','Rust')
            if ($round%2 -eq 0) {[array]::Reverse($order)}
            foreach ($name in $order) {
                $record=if ($ResumeFrom -and $name -eq 'CSharp') {$recorded} else {Measure-TrayApp $name $round}
                $record | ConvertTo-Json -Depth 4 | Set-Content "$run\$name-$round\metrics.json"
                $record
            }
        }
    } finally {
        if ($null -ne $original -and $original.WaitForExit(5000)) {Restore-InstalledSender}
    }
    $combined=foreach ($name in 'CSharp','Rust') {
        $frames=foreach ($round in 1..$Rounds) {Import-Csv "$run\$name-$round\TrayBench.csv"}
        $subset=@($reports|Where-Object Variant -eq $name)
        $cpu=($subset.CpuMs|Measure-Object -Sum).Sum
        $seconds=($subset.Seconds|Measure-Object -Sum).Sum
        [pscustomobject]@{
            Variant=$name; Timing=Get-TrayTiming $frames
            CpuPct=[math]::Round(0.1*$cpu/$seconds/[Environment]::ProcessorCount,5)
            CyclesPerUpdate=[math]::Round(($subset.CyclesPerUpdate|Measure-Object -Average).Average)
            ResidentMiB=[math]::Round(($subset.ResidentMiB|Measure-Object -Average).Average,3)
            PrivateMiB=[math]::Round(($subset.PrivateMiB|Measure-Object -Average).Average,3)
        }
    }
    [pscustomobject]@{Comparable=[bool]$Send; Results=$combined; Rounds=$reports} |
        ConvertTo-Json -Depth 6 | Tee-Object -FilePath "$run\summary.json"
} catch {
    "$($_.Exception.Message) at $($_.InvocationInfo.ScriptLineNumber)" | Set-Content "$run\failure.txt"
    throw
} finally {
    if ($null -ne $priorPower) {
        [CoolerSyncBench.Power]::Restore($priorPower)
        'Power request released.' | Add-Content "$run\power.txt"
    }
}
