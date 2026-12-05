# Starts the built CodeAtlas desktop application.
# Safe to call from any directory.
param([switch]$Rebuild)

$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$exe = Join-Path $root "src-tauri\target\release\codeatlas-desktop.exe"
$assets = Join-Path $root "ui\dist\index.html"

if (-not (Test-Path $assets)) {
    Write-Host "The frontend bundle is missing. Build it first:"
    Write-Host "  cd `"$root\ui`"; npm install; npm run build"
    exit 1
}

if ($Rebuild -or -not (Test-Path $exe)) {
    Write-Host "Building the desktop application..."
    Push-Location (Join-Path $root "src-tauri")
    try { cargo build --release --offline } finally { Pop-Location }
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

Write-Host "Starting CodeAtlas"
Start-Process -FilePath $exe
