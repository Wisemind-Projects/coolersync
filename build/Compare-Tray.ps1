# SPDX-License-Identifier: MPL-2.0
#Requires -Version 7.2
[CmdletBinding()]
param(
    [ValidateRange(5,120)][int] $Samples = 20,
    [ValidateRange(1,5)][int] $Rounds = 2,
    [switch] $Smoke,
    [switch] $Send,
    [switch] $PauseInstalled,
    [switch] $Elevate,
    [Parameter(DontShow)][ValidatePattern('^[a-f0-9]{32}$')][string] $RunId
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
if ([bool]$Smoke -eq [bool]$Send -or ($PauseInstalled -and !$Send)) {
    throw 'Choose -Smoke for monitoring only or -Send for real USB writes. Only -Send supports -PauseInstalled.'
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
        $job=Start-Process -FilePath "$PSHOME\pwsh.exe" -ArgumentList $arguments -WindowStyle Hidden -Verb RunAs -Wait -PassThru
        if ($job.ExitCode) {
            if (Test-Path "$run\failure.txt") {Get-Content "$run\failure.txt" | Write-Warning}
            throw "Tray benchmark failed. Check $run"
        }
        Get-Content "$run\summary.json" -Raw
        return
    }
}
if ($Send -and !$admin) {throw 'USB measurement requires an administrator for PawnIO.'}
. "$PSScriptRoot\ProcessCycles.ps1"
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

function Measure-TrayApp([string]$Name,[int]$Round) {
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
    $csv="$target\TrayBench.csv"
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
        $observed=-1
        $memory=[Collections.Generic.List[double]]::new()
        $private=[Collections.Generic.List[double]]::new()
        $file=[IO.FileInfo]::new($csv)
        $bytes=0
        while (!$child.HasExited -and $observed -lt $Samples) {
            if ($clock.Elapsed.TotalSeconds -gt 2*$Samples+35) {throw "$Name timed out."}
            $file.Refresh()
            if ($file.Exists -and $file.Length -gt $bytes) {
                $bytes=$file.Length
                $child.Refresh()
                $observed++
                $memory.Add($child.WorkingSet64/1MB)
                $private.Add($child.PrivateMemorySize64/1MB)
                if ($observed -eq 0) {
                    # Both apps flush the CSV header immediately after four warm-ups.
                    $initial=$child.TotalProcessorTime.TotalMilliseconds
                    $initialCycles=[CoolerSyncBench.Cpu]::Read($child.Handle)
                    $startMs=$clock.Elapsed.TotalMilliseconds
                } else {
                    $cpu=$child.TotalProcessorTime.TotalMilliseconds-$initial
                    $cycles=[CoolerSyncBench.Cpu]::Read($child.Handle)-$initialCycles
                    $wall=$clock.Elapsed.TotalMilliseconds-$startMs
                }
            }
            Start-Sleep -Milliseconds 40
        }
        if (!$child.WaitForExit(5500)) {throw "$Name did not exit."}
        if ($child.ExitCode) {throw "$Name exited $($child.ExitCode) $($stderr.Result)"}
        $rows=@(Import-Csv -LiteralPath $csv)
        if ($rows.Count -ne $Samples -or $observed -ne $Samples) {throw "$Name incomplete resource samples."}
        if ([math]::Abs($wall/$Samples-1000) -gt 100) {throw "$Name polling interval outside tolerance."}
        [pscustomobject]@{
            Variant=$Name; Round=$Round; Timing=Get-TrayTiming $rows
            Seconds=[math]::Round($wall/1000,3)
            CpuMs=[math]::Round($cpu,3)
            CpuPct=[math]::Round(100*$cpu/$wall/[Environment]::ProcessorCount,4)
            CyclesPerUpdate=[math]::Round($cycles/$Samples)
            ResidentMiB=[math]::Round(($memory|Measure-Object -Average).Average,3)
            PrivateMiB=[math]::Round(($private|Measure-Object -Average).Average,3)
        }
    } finally {
        if (!$child.HasExited) { $child.Kill(); $child.WaitForExit() }
        $child.Dispose()
    }
}

try {
    if ($PauseInstalled) {
        if (!('CoolerSyncBench.InstalledTray' -as [type])) {Add-Type -Path "$root\experimental\bench\InstalledTray.cs"}
    }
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
                $record=Measure-TrayApp $name $round
                $record | ConvertTo-Json -Depth 4 | Set-Content "$run\$name-$round\metrics.json"
                $record
            }
        }
    } finally {
        if ($null -ne $original -and $original.HasExited) {Restore-InstalledSender}
    }
    $combined=foreach ($name in 'CSharp','Rust') {
        $frames=foreach ($round in 1..$Rounds) {Import-Csv "$run\$name-$round\TrayBench.csv"}
        $subset=@($reports|Where-Object Variant -eq $name)
        $cpu=($subset.CpuMs|Measure-Object -Sum).Sum
        $seconds=($subset.Seconds|Measure-Object -Sum).Sum
        [pscustomobject]@{
            Variant=$name; Timing=Get-TrayTiming $frames
            CpuPct=[math]::Round(0.1*$cpu/$seconds/[Environment]::ProcessorCount,4)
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
}
