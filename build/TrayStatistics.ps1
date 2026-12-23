# SPDX-License-Identifier: MPL-2.0
# Compute deltas from the child's own monotonic clock and cumulative counters.
# Offset is the number of measurements that precede this interval.
function Get-TrayWindow {
    param(
        [object[]] $Rows, [int] $Offset, [int] $Count,
        [int] $Processors = [Environment]::ProcessorCount
    )
    if ($Offset -lt 0 -or $Count -lt 1 -or $Offset+$Count -gt $Rows.Count -or $Processors -lt 1) {
        throw 'Invalid window.'
    }
    $startUs=$startCpu=$startCycles=0L
    if ($Offset) {
        $previous=$Rows[$Offset-1]
        $startUs=[long]$previous.elapsedUs
        $startCpu=[long]$previous.cpu100ns
        $startCycles=[long]$previous.cycles
    }
    $us=$startUs
    $cpu=$startCpu
    $cycles=$startCycles
    $rss=$privateBytes=$maxRss=$maxPrivate=$maxHandles=$maxGap=0L
    $gaps=$stalls=0
    for ($i=$Offset; $i -lt $Offset+$Count; $i++) {
        $r=$Rows[$i]
        $gap=[long]$r.elapsedUs-$us
        if ([int]$r.seq -ne $i+1 -or $gap -le 0 -or [long]$r.cpu100ns -lt $cpu -or
            [long]$r.cycles -le $cycles -or [long]$r.rssBytes -le 0 -or [long]$r.privateBytes -le 0 -or
            [int]$r.handles -le 0 -or $r.cpu100ns -notmatch '^\d+$') {
            throw "Missing or invalid counters at sample $($i+1)."
        }
        $us=[long]$r.elapsedUs
        $cpu=[long]$r.cpu100ns
        $cycles=[long]$r.cycles
        $rss+=[long]$r.rssBytes
        $privateBytes+=[long]$r.privateBytes
        $maxRss=[math]::Max($maxRss,[long]$r.rssBytes)
        $maxPrivate=[math]::Max($maxPrivate,[long]$r.privateBytes)
        $maxHandles=[math]::Max($maxHandles,[long]$r.handles)
        $maxGap=[math]::Max($maxGap,$gap)
        if ($gap -gt 1500000) {$gaps++}
        if ($gap -gt 5000000) {$stalls++}
    }
    $duration=$us-$startUs
    [pscustomobject]@{
        StartUpdate=$Offset+1; EndUpdate=$Offset+$Count
        StartSeconds=[math]::Round($startUs/1e6,3)
        Seconds=[math]::Round($duration/1e6,3)
        CpuMs=[math]::Round(($cpu-$startCpu)/10000,4)
        CpuPct=[math]::Round(10*($cpu-$startCpu)/$duration/$Processors,5)
        CyclesPerUpdate=[math]::Round(($cycles-$startCycles)/$Count)
        ResidentMiB=[math]::Round($rss/1MB/$Count,3)
        PrivateMiB=[math]::Round($privateBytes/1MB/$Count,3)
        PeakResidentMiB=[math]::Round($maxRss/1MB,3)
        PeakPrivateMiB=[math]::Round($maxPrivate/1MB,3)
        StartHandles=[int]$Rows[$Offset].handles; EndHandles=[int]$r.handles; PeakHandles=$maxHandles
        MaxGapMs=[math]::Round($maxGap/1000,3)
        GapsOver1500ms=$gaps; GapsOver5000ms=$stalls
    }
}

function Get-TrayTrend {
    param([object[]] $Rows, [int] $Size=300, [int] $Processors=[Environment]::ProcessorCount)
    if ($Size -lt 1) {throw 'Invalid block length.'}
    for ($i=0; $i -lt $Rows.Count; $i+=$Size) {
        Get-TrayWindow $Rows $i ([math]::Min($Size,$Rows.Count-$i)) $Processors
    }
}
