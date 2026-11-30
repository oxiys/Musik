<#
.SYNOPSIS
    Builds Musik in release mode, creates a portable dist\Musik bundle,
    and optionally installs per-user into %LocalAppData%\Programs\Musik with Start Menu shortcut.
.EXAMPLE
    .\scripts\package.ps1
    .\scripts\package.ps1 -Install
    .\scripts\package.ps1 -Install -RegisterProtocol
#>
[CmdletBinding()]
param(
    [switch]$Install,
    [switch]$RegisterProtocol,
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
$MpvDll = Join-Path $RepoRoot "vendor\mpv\libmpv-2.dll"
$DistDir = Join-Path $RepoRoot "dist\Musik"

if (-not (Test-Path $MpvDll)) {
    Write-Host "libmpv-2.dll missing — running fetch-mpv.ps1..." -ForegroundColor Yellow
    & (Join-Path $PSScriptRoot "fetch-mpv.ps1")
}

if (-not $SkipBuild) {
    Write-Host "Building Musik (release)..." -ForegroundColor Cyan
    Push-Location $RepoRoot
    try {
        & cargo build --release -p glassmusic
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release failed with exit code $LASTEXITCODE"
        }
    }
    finally {
        Pop-Location
    }
}

$ExeSrc = Join-Path $RepoRoot "target\release\glassmusic.exe"
if (-not (Test-Path $ExeSrc)) {
    throw "Release binary not found at $ExeSrc"
}

# Stop any running instance gracefully before overwriting dist binary
Get-Process -Name "Musik", "glassmusic" -ErrorAction SilentlyContinue | Stop-Process -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
Copy-Item $ExeSrc (Join-Path $DistDir "Musik.exe") -Force
Copy-Item $MpvDll (Join-Path $DistDir "libmpv-2.dll") -Force

$ExeMb = [Math]::Round((Get-Item (Join-Path $DistDir "Musik.exe")).Length / 1MB, 2)
$DllMb = [Math]::Round((Get-Item (Join-Path $DistDir "libmpv-2.dll")).Length / 1MB, 2)
Write-Host "Portable bundle ready at $DistDir (Musik.exe: $ExeMb MB, libmpv-2.dll: $DllMb MB)" -ForegroundColor Green

if ($Install) {
    $InstallDir = Join-Path $env:LocalAppData "Programs\Musik"
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

    Copy-Item (Join-Path $DistDir "Musik.exe") (Join-Path $InstallDir "Musik.exe") -Force
    Copy-Item (Join-Path $DistDir "libmpv-2.dll") (Join-Path $InstallDir "libmpv-2.dll") -Force

    $InstalledExe = Join-Path $InstallDir "Musik.exe"

    # Create Start Menu shortcut (per-user, no admin required)
    $StartMenu = Join-Path $env:AppData "Microsoft\Windows\Start Menu\Programs"
    $ShortcutPath = Join-Path $StartMenu "Musik.lnk"
    $WshShell = New-Object -ComObject WScript.Shell
    $Shortcut = $WshShell.CreateShortcut($ShortcutPath)
    $Shortcut.TargetPath = $InstalledExe
    $Shortcut.WorkingDirectory = $InstallDir
    $Shortcut.IconLocation = "$InstalledExe,0"
    $Shortcut.Description = "Musik — Client YouTube Music leggero per Windows 11"
    $Shortcut.Save()

    Write-Host "Installed to $InstallDir and created Start Menu shortcut." -ForegroundColor Green

    if ($RegisterProtocol) {
        $BaseKey = "HKCU:\Software\Classes\musik"
        New-Item -Path $BaseKey -Force | Out-Null
        Set-ItemProperty -Path $BaseKey -Name "(Default)" -Value "URL:Musik Protocol"
        Set-ItemProperty -Path $BaseKey -Name "URL Protocol" -Value ""
        New-Item -Path "$BaseKey\DefaultIcon" -Force | Out-Null
        Set-ItemProperty -Path "$BaseKey\DefaultIcon" -Name "(Default)" -Value "`"$InstalledExe`",0"
        New-Item -Path "$BaseKey\shell\open\command" -Force | Out-Null
        Set-ItemProperty -Path "$BaseKey\shell\open\command" -Name "(Default)" -Value "`"$InstalledExe`" `"%1`""
        Write-Host "Registered musik:// protocol in HKCU\Software\Classes." -ForegroundColor Green
    }
}
