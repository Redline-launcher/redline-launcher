# Builds Redline end to end: frontend type-check + bundle, Rust tests, release exe.
# Fails if the release exe is missing or larger than 30 MB.
$ErrorActionPreference = "Stop"
$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if ($env:Path -notlike "*$cargoBin*") { $env:Path = "$cargoBin;$env:Path" }
Set-Location $PSScriptRoot

# Updater signing: the private key never lives in the repo. When it is
# installed on this machine, releases are signed automatically.
$updaterKey = Join-Path $env:USERPROFILE ".redline-updater\updater.key"
$updaterPassword = Join-Path $env:USERPROFILE ".redline-updater\updater.password"
if (Test-Path $updaterKey) {
    $env:TAURI_SIGNING_PRIVATE_KEY = $updaterKey
    if (Test-Path $updaterPassword) {
        $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = Get-Content $updaterPassword -Raw
    }
}

function Fail([string]$message) {
    Write-Host "BUILD FAILED: $message" -ForegroundColor Red
    exit 1
}

if (-not (Get-Command node -ErrorAction SilentlyContinue)) { Fail "Node.js was not found on PATH." }
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { Fail "cargo was not found. Install Rust (https://rustup.rs) and reopen the terminal." }

# Toolchain sanity: GNU toolchain needs gcc; MSVC toolchain needs the VC linker via Build Tools.
$toolchain = ""
try { $toolchain = (& rustup show active-toolchain 2>$null | Out-String) } catch { }
if ($toolchain -match "gnu") {
    if (-not (Get-Command gcc -ErrorAction SilentlyContinue)) {
        $selfContained = Join-Path $env:USERPROFILE ".rustup\toolchains"
        $gcc = Get-ChildItem $selfContained -Recurse -Filter "gcc.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
        if (-not $gcc) { Fail "GNU toolchain is active but gcc was not found." }
    }
} else {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
    $vcPath = $null
    if (Test-Path $vswhere) {
        $vcPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null
    }
    if (-not $vcPath) {
        Fail "No MSVC C++ build tools found. Install 'Visual Studio Build Tools' with the 'Desktop development with C++' workload, then run build.ps1 again."
    }
}

if (Test-Path "package-lock.json") {
    & npm.cmd ci --no-fund --no-audit
} else {
    & npm.cmd install --no-fund --no-audit
}
if ($LASTEXITCODE -ne 0) { Fail "npm install failed." }

& npm.cmd test
if ($LASTEXITCODE -ne 0) { Fail "frontend tests failed." }

& npm.cmd run build
if ($LASTEXITCODE -ne 0) { Fail "frontend type-check or bundle failed." }

& cargo test --manifest-path src-tauri\Cargo.toml
if ($LASTEXITCODE -ne 0) { Fail "cargo test failed." }

& npm.cmd run tauri build -- --no-bundle
if ($LASTEXITCODE -ne 0) { Fail "tauri build failed." }

$exe = "src-tauri\target\release\redline.exe"
if (-not (Test-Path $exe)) { Fail "release exe missing at $exe" }
$size = (Get-Item $exe).Length
Write-Host ("Built {0}" -f (Resolve-Path $exe))
Write-Host ("Size:  {0:N2} MB" -f ($size / 1MB))
if ($size -gt 30MB) { Fail ("exe is {0:N2} MB, over the 30 MB budget." -f ($size / 1MB)) }
Write-Host "BUILD OK" -ForegroundColor Green
