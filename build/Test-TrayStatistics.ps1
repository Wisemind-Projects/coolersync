# SPDX-License-Identifier: MPL-2.0
# No application, USB access or elevation is needed.
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
. "$PSScriptRoot\TrayStatistics.ps1"
$rows=foreach($i in 1..7200) {
    $late=if ($i -gt 6300) {2} else {1}
    [pscustomobject]@{
        seq=$i; elapsedUs=1000000L*$i
        cpu100ns=100000L*$i+100000L*[math]::Max(0,$i-6300)
        cycles=10000000L*$i+10000000L*[math]::Max(0,$i-6300)
        rssBytes=50MB*$late; privateBytes=40MB*$late; handles=200+$late
    }
}
$all=Get-TrayWindow $rows 0 7200 8
$first=Get-TrayWindow $rows 0 900 8
$last=Get-TrayWindow $rows 6300 900 8
$trend=@(Get-TrayTrend $rows 300 8)
if ($all.Seconds -ne 7200 -or $trend.Count -ne 24 -or $all.PeakResidentMiB -ne 100 -or
    $all.ResidentMiB -ne 56.25 -or $all.MaxGapMs -ne 1000 -or $all.GapsOver1500ms -ne 0 -or
    $first.PrivateMiB -ne 40 -or $last.PrivateMiB -ne 80 -or $last.Seconds -ne 900 -or
    $first.CyclesPerUpdate -ne 10000000 -or $last.CyclesPerUpdate -ne 20000000 -or
    $first.CpuPct -ne 0.125 -or $last.CpuPct -ne 0.25 -or $last.StartUpdate -ne 6301) {
    throw 'Window boundary, large counter or normalization error.'
}
$rows[-1].elapsedUs+=5100000L
$tail=Get-TrayWindow $rows 7100 100 8
if ($tail.GapsOver5000ms -ne 1 -or $tail.MaxGapMs -ne 6100) {throw 'Missing gap detection.'}
foreach ($field in 'seq','cycles','cpu100ns','elapsedUs','rssBytes','privateBytes','handles') {
    $prior=$rows[1].$field
    $rows[1].$field=0
    $rejected=$false
    try { [void](Get-TrayWindow $rows 0 5 8) } catch { $rejected=$true }
    if (!$rejected) {throw "Invalid $field accepted."}
    $rows[1].$field=$prior
}
'OK  Cumulative CPU, memory, gaps, sample continuity and 24 trend windows'
