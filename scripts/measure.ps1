<#
.SYNOPSIS
    Benchmarks GlassMusic RAM (Private Working Set) and CPU usage across renderers (femtovg vs software)
    and writes samples to a CSV file (Section 11 & 15).
.EXAMPLE
    .\scripts\measure.ps1 -DurationSeconds 15 -Renderer femtovg
    .\scripts\measure.ps1 -DurationSeconds 15 -Renderer software
#>
[CmdletBinding()]
param(
    [int]$DurationSeconds = 12,
    [ValidateSet("software", "femtovg")]
    [string]$Renderer = "software",
    [string]$OutCsv = ""
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
$ExePath = Join-Path $RepoRoot "dist\Musik\Musik.exe"
if (-not (Test-Path $ExePath)) {
    $ExePath = Join-Path $RepoRoot "target\release\glassmusic.exe"
}
if (-not (Test-Path $ExePath)) {
    throw "Release binary not found. Run .\scripts\package.ps1 first."
}

if ([string]::IsNullOrWhiteSpace($OutCsv)) {
    $OutCsv = Join-Path $RepoRoot "dist\measure-$Renderer.csv"
}
New-Item -ItemType Directory -Force -Path (Split-Path -Parent $OutCsv) | Out-Null

$env:GLASSMUSIC_RENDERER = $Renderer
$env:GLASSMUSIC_BENCH_SECS = "$DurationSeconds"

$StartTime = Get-Date
$Proc = Start-Process -FilePath $ExePath -WorkingDirectory (Split-Path -Parent $ExePath) -PassThru
$Samples = @()
$PrevCpu = 0.0
$PrevTick = Get-Date

try {
    while (-not $Proc.HasExited) {
        Start-Sleep -Seconds 1
        $Proc.Refresh()
        if ($Proc.HasExited) { break }

        $Now = Get-Date
        $Elapsed = [Math]::Round(($Now - $StartTime).TotalSeconds, 1)
        $PrivateMb = [Math]::Round($Proc.PrivateMemorySize64 / 1MB, 2)
        $WsMb = [Math]::Round($Proc.WorkingSet64 / 1MB, 2)
        $CurCpu = $Proc.TotalProcessorTime.TotalSeconds
        $WallDelta = ($Now - $PrevTick).TotalSeconds
        $CpuPct = if ($WallDelta -gt 0) {
            [Math]::Round((($CurCpu - $PrevCpu) / ($WallDelta * [Environment]::ProcessorCount)) * 100.0, 2)
        } else { 0.0 }

        $PrevCpu = $CurCpu
        $PrevTick = $Now

        $Samples += [PSCustomObject]@{
            ElapsedSec = $Elapsed
            Renderer   = $Renderer
            PrivateMB  = $PrivateMb
            WorkingMB  = $WsMb
            CpuPercent = $CpuPct
            Threads    = $Proc.Threads.Count
        }
    }
}
finally {
    Remove-Item Env:\GLASSMUSIC_RENDERER -ErrorAction SilentlyContinue
    Remove-Item Env:\GLASSMUSIC_BENCH_SECS -ErrorAction SilentlyContinue
}

$Samples | Export-Csv -Path $OutCsv -NoTypeInformation
if ($Samples.Count -gt 0) {
    $AvgPriv = [Math]::Round(($Samples | Measure-Object PrivateMB -Average).Average, 1)
    $MaxPriv = [Math]::Round(($Samples | Measure-Object PrivateMB -Maximum).Maximum, 1)
    $AvgCpu  = [Math]::Round(($Samples | Measure-Object CpuPercent -Average).Average, 2)
    Write-Host "[$Renderer] Avg Private RAM: $AvgPriv MB | Peak Private RAM: $MaxPriv MB | Avg CPU: $AvgCpu% | CSV: $OutCsv" -ForegroundColor Cyan
}
