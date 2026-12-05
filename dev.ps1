# Runs the desktop application against the Vite dev server (hot reload).
# The app is a debug build, so it loads http://localhost:1420 from Vite.
param([int]$Port = 1420)

$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$ui = Join-Path $root "ui"
$shell = Join-Path $root "src-tauri"

if (-not (Test-Path (Join-Path $ui "node_modules"))) {
    Write-Host "Installing frontend dependencies (first run only)..."
    Push-Location $ui
    try { npm install } finally { Pop-Location }
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

Write-Host "Starting Vite on port $Port"
$vite = Start-Process -FilePath "npm.cmd" -ArgumentList "run", "dev" -WorkingDirectory $ui -PassThru -WindowStyle Minimized

try {
    $ready = $false
    for ($attempt = 0; $attempt -lt 60; $attempt++) {
        Start-Sleep -Milliseconds 500
        if (Test-NetConnection -ComputerName 127.0.0.1 -Port $Port -InformationLevel Quiet -WarningAction SilentlyContinue) {
            $ready = $true
            break
        }
    }
    if (-not $ready) { throw "Vite did not start on port $Port" }

    Write-Host "Starting the desktop shell (Ctrl+C stops the shell, Vite is stopped afterwards)"
    Push-Location $shell
    try { cargo run --offline } finally { Pop-Location }
}
finally {
    if ($vite -and -not $vite.HasExited) {
        Write-Host "Stopping Vite"
        Stop-Process -Id $vite.Id -Force -ErrorAction SilentlyContinue
    }
}
