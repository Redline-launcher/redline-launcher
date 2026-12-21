# Starts Redline in development mode (Vite dev server + Tauri window).
$ErrorActionPreference = "Stop"
$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if ($env:Path -notlike "*$cargoBin*") { $env:Path = "$cargoBin;$env:Path" }
Set-Location $PSScriptRoot

if (-not (Test-Path "node_modules")) {
    & npm.cmd install --no-fund --no-audit
    if ($LASTEXITCODE -ne 0) { Write-Host "npm install failed" -ForegroundColor Red; exit 1 }
}

& npm.cmd run tauri dev
exit $LASTEXITCODE
