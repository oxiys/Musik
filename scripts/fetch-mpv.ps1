<#
.SYNOPSIS
    Downloads shinchiro's mpv-dev-x86_64 release with SHA-256 verification and extracts libmpv-2.dll.
#>
[CmdletBinding()]
param(
    [switch]$Force
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
$VendorDir = Join-Path $RepoRoot "vendor\mpv"
$DllPath = Join-Path $VendorDir "libmpv-2.dll"

$ReleaseUrl = "https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261111/mpv-dev-x86_64-20261111-git-bcde6b93cc.7z"
$ExpectedSha256 = "273C079B11EA5575822F972756F4C9A71149A5C10130353ABEB8586738938452"

New-Item -ItemType Directory -Force -Path $VendorDir | Out-Null

if ((Test-Path $DllPath) -and -not $Force) {
    Write-Host "libmpv-2.dll already present at $DllPath (use -Force to re-download)." -ForegroundColor Green
    exit 0
}

$ArchivePath = Join-Path $env:TEMP "glassmusic-mpv-dev.7z"
try {
    Write-Host "Downloading shinchiro mpv-dev archive..." -ForegroundColor Cyan
    & curl.exe -fL --retry 3 -o $ArchivePath $ReleaseUrl
    if ($LASTEXITCODE -ne 0) {
        throw "curl.exe failed with exit code $LASTEXITCODE"
    }

    Write-Host "Verifying SHA-256 checksum..." -ForegroundColor Cyan
    $ActualHash = (Get-FileHash -Path $ArchivePath -Algorithm SHA256).Hash.ToUpperInvariant()
    if ($ActualHash -ne $ExpectedSha256) {
        throw "SHA-256 mismatch! Expected: $ExpectedSha256, Actual: $ActualHash"
    }
    Write-Host "SHA-256 verified: $ActualHash" -ForegroundColor Green

    $SevenZip = Get-Command 7z -ErrorAction SilentlyContinue
    if (-not $SevenZip) {
        $SevenZipPath = "C:\Program Files\7-Zip\7z.exe"
        if (-not (Test-Path $SevenZipPath)) {
            throw "7-Zip (7z.exe) is required to extract mpv-dev archive. Install via 'winget install 7zip.7zip' or 'scoop install 7zip'."
        }
    } else {
        $SevenZipPath = $SevenZip.Source
    }

    Write-Host "Extracting libmpv-2.dll to $VendorDir..." -ForegroundColor Cyan
    & $SevenZipPath e $ArchivePath "-o$VendorDir" "libmpv-2.dll" -y | Out-Null
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $DllPath)) {
        throw "Failed to extract libmpv-2.dll from archive."
    }

    $SizeMb = [Math]::Round((Get-Item $DllPath).Length / 1MB, 2)
    Write-Host "Ready: $DllPath ($SizeMb MB)" -ForegroundColor Green
}
finally {
    if (Test-Path $ArchivePath) {
        Remove-Item $ArchivePath -Force -ErrorAction SilentlyContinue
    }
}
