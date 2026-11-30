param(
    [switch]$Release,
    [switch]$Install
)

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path "$PSScriptRoot\.."
Set-Location $RepoRoot

Write-Host "1/2 Building shared Rust core (libmusik_core.so arm64-v8a)..." -ForegroundColor Cyan
& "$PSScriptRoot\build-android-rust.ps1"

Write-Host "2/2 Building Android APK..." -ForegroundColor Cyan
Set-Location (Join-Path $RepoRoot "android")
if ($Release) {
    .\gradlew.bat testDebugUnitTest assembleRelease --no-daemon
    $SrcApk = Join-Path $RepoRoot "android\app\build\outputs\apk\release\app-release-unsigned.apk"
    $OutName = "Musik-arm64-release-unsigned.apk"
} else {
    .\gradlew.bat testDebugUnitTest assembleDebug --no-daemon
    $SrcApk = Join-Path $RepoRoot "android\app\build\outputs\apk\debug\app-debug.apk"
    $OutName = "Musik-arm64.apk"
}

if ($LASTEXITCODE -ne 0 -or -not (Test-Path $SrcApk)) {
    throw "Android APK build failed"
}

$DistDir = Join-Path $RepoRoot "dist\Musik-Android"
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
$DestApk = Join-Path $DistDir $OutName
Copy-Item -Force $SrcApk $DestApk

$SizeMb = [math]::Round((Get-Item $DestApk).Length / 1MB, 2)
Write-Host "Android APK ready: $DestApk ($SizeMb MB)" -ForegroundColor Green

if ($Install) {
    Write-Host "Installing APK on connected Android device via adb..." -ForegroundColor Cyan
    adb install -r $DestApk
}
