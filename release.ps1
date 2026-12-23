# Writes latest.json for the Tauri updater from the signed NSIS build.
# Upload latest.json and the setup exe to the URL configured in
# src-tauri/tauri.conf.json (plugins.updater.endpoints).
param(
    [string]$BaseUrl = "https://redline.example.com",
    [string]$Notes = "Bug fixes and improvements."
)
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$Version = (Get-Content "src-tauri\tauri.conf.json" -Raw | ConvertFrom-Json).version
$ExeName = "Redline_${Version}_x64-setup.exe"
$Setup = "src-tauri\target\release\bundle\nsis\$ExeName"
$Sig = "$Setup.sig"

if (-not (Test-Path $Setup)) { throw "Missing $Setup - run 'npm run tauri build' first." }
if (-not (Test-Path $Sig)) { throw "Missing $Sig - the build was not signed (see build.ps1)." }

$manifest = [ordered]@{
    version  = $Version
    notes    = $Notes
    pub_date = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    platforms = @{
        "windows-x86_64" = @{
            signature = (Get-Content $Sig -Raw).Trim()
            url       = "$BaseUrl/$ExeName"
        }
    }
}
$json = $manifest | ConvertTo-Json -Depth 6
[System.IO.File]::WriteAllText(
    (Join-Path $PSScriptRoot "latest.json"),
    $json,
    (New-Object System.Text.UTF8Encoding($false))
)
Write-Host "Wrote latest.json for v$Version"
Write-Host "Upload to ${BaseUrl}:"
Write-Host "  $ExeName"
Write-Host "  latest.json"
