param(
    [switch]$Debug
)

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path "$PSScriptRoot\.."
Set-Location $RepoRoot

$SdkRoot = if ($env:ANDROID_HOME) { $env:ANDROID_HOME }
    elseif ($env:ANDROID_SDK_ROOT) { $env:ANDROID_SDK_ROOT }
    else { Join-Path $env:LOCALAPPDATA "Android\Sdk" }

$NdkBase = Join-Path $SdkRoot "ndk"
if (-not (Test-Path $NdkBase)) {
    throw "Android NDK not found under $NdkBase. Install via: android sdk install ndk/29.0.14206865"
}
$NdkDir = Get-ChildItem $NdkBase -Directory | Sort-Object Name -Descending | Select-Object -First 1
if (-not $NdkDir) {
    throw "No NDK version directory found under $NdkBase"
}

$ToolchainDir = Join-Path $NdkDir.FullName "toolchains\llvm\prebuilt\windows-x86_64"
$ToolchainBin = Join-Path $ToolchainDir "bin"
$SysrootDir = Join-Path $ToolchainDir "sysroot"
$ClangCmd = Join-Path $ToolchainBin "aarch64-linux-android26-clang.cmd"
$ArExe = Join-Path $ToolchainBin "llvm-ar.exe"
$RanlibExe = Join-Path $ToolchainBin "llvm-ranlib.exe"

if (-not (Test-Path $ClangCmd)) {
    throw "NDK clang wrapper not found: $ClangCmd"
}

$env:CC_aarch64_linux_android = $ClangCmd
$env:AR_aarch64_linux_android = $ArExe
$env:RANLIB_aarch64_linux_android = $RanlibExe
$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = $ClangCmd
$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_AR = $ArExe
# Enable bindgen for rquickjs-sys (RustyPipe JS deobfuscator) using NDK libclang + sysroot
$env:PATH = "$ToolchainBin;$env:PATH"
$env:LIBCLANG_PATH = $ToolchainBin
$SysrootFwd = $SysrootDir -replace '\\', '/'
$env:BINDGEN_EXTRA_CLANG_ARGS_aarch64_linux_android = "--sysroot=$SysrootFwd --target=aarch64-linux-android26"
# Android 15/16 16 KB page-size alignment compliance
$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS = "-C link-arg=-Wl,-z,max-page-size=16384"

Write-Host "Building musik-android-ffi (arm64-v8a) using NDK $($NdkDir.Name)..." -ForegroundColor Cyan

if ($Debug) {
    cargo build -p musik-android-ffi --target aarch64-linux-android
    $OutSo = Join-Path $RepoRoot "target\aarch64-linux-android\debug\libmusik_core.so"
} else {
    cargo build -p musik-android-ffi --target aarch64-linux-android --profile android
    $OutSo = Join-Path $RepoRoot "target\aarch64-linux-android\android\libmusik_core.so"
}

if ($LASTEXITCODE -ne 0 -or -not (Test-Path $OutSo)) {
    throw "Failed to build libmusik_core.so"
}

$DestDir = Join-Path $RepoRoot "android\app\src\main\jniLibs\arm64-v8a"
New-Item -ItemType Directory -Force -Path $DestDir | Out-Null
$DestSo = Join-Path $DestDir "libmusik_core.so"
Copy-Item -Force $OutSo $DestSo

$SizeMb = [math]::Round((Get-Item $DestSo).Length / 1MB, 2)
Write-Host "Ready: $DestSo ($SizeMb MB)" -ForegroundColor Green
