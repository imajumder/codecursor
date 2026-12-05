# Builds the CodeCursor release artifacts: frontend bundle, release binary and NSIS installer.
param(
    [switch]$SkipFrontend,
    [switch]$SkipDesktop,
    [string]$NsisPath = "C:\Program Files (x86)\NSIS\makensis.exe"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    if (-not $SkipFrontend) {
        Write-Host "== frontend =="
        Push-Location (Join-Path $root "ui")
        try {
            node scripts/check-contract.mjs
            if ($LASTEXITCODE -ne 0) { throw "frontend/backend contract check failed" }
            npm run typecheck
            if ($LASTEXITCODE -ne 0) { throw "typecheck failed" }
            npm run build
            if ($LASTEXITCODE -ne 0) { throw "frontend build failed" }
        } finally { Pop-Location }
    }

    if (-not $SkipDesktop) {
        Write-Host "== desktop binary =="
        Push-Location (Join-Path $root "src-tauri")
        try {
            cargo build --offline --release --features custom-protocol
            if ($LASTEXITCODE -ne 0) { throw "desktop build failed" }
        } finally { Pop-Location }
    }

    if (-not (Test-Path $NsisPath)) { throw "NSIS not found at $NsisPath" }
    Write-Host "== installer =="
    New-Item -ItemType Directory -Force (Join-Path $root "dist") | Out-Null
    & $NsisPath (Join-Path $root "scripts\installer.nsi")
    if ($LASTEXITCODE -ne 0) { throw "installer build failed" }

    $installer = Join-Path $root "dist\CodeCursor-Setup-x64.exe"
    $hash = (Get-FileHash $installer -Algorithm SHA256).Hash
    $sums = Join-Path $root "dist\SHA256SUMS.txt"
    "SHA256 (CodeCursor-Setup-x64.exe) = $hash" | Set-Content -Encoding ascii $sums
    Write-Host ""
    Write-Host ("artifact: " + $installer)
    Write-Host ("sha256:   " + $hash)
} finally {
    Pop-Location
}
