# Starts the built CodeCursor desktop application.
# Safe to call from any directory.
param([switch]$Rebuild)

$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$exe = Join-Path $root "src-tauri\target\release\codecursor-desktop.exe"
$assets = Join-Path $root "ui\dist\index.html"

if (-not (Test-Path $assets)) {
    Write-Host "The frontend bundle is missing. Build it first:"
    Write-Host "  cd `"$root\ui`"; npm install; npm run build"
    exit 1
}

if ($Rebuild -or -not (Test-Path $exe)) {
    Write-Host "Building the desktop application..."
    Push-Location (Join-Path $root "src-tauri")
    try { cargo build --release --offline --features custom-protocol } finally { Pop-Location }
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

# The release build is a GUI binary: its output goes to these files so a
# startup failure is readable instead of silent.
$logDirectory = Join-Path $env:TEMP "CodeCursor"
New-Item -ItemType Directory -Force $logDirectory | Out-Null
$stdout = Join-Path $logDirectory "stdout.log"
$stderr = Join-Path $logDirectory "stderr.log"
Remove-Item $stdout, $stderr -ErrorAction SilentlyContinue

Write-Host "Starting CodeCursor"
$process = Start-Process -FilePath $exe -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr

Start-Sleep -Seconds 4
$process.Refresh()
if ($process.HasExited) {
    Write-Host "CodeCursor exited immediately (exit code $($process.ExitCode))."
    if (Test-Path $stderr) {
        $detail = Get-Content $stderr -Raw
        if ($detail) { Write-Host $detail }
    }
    $crash = Join-Path $env:TEMP "codecursor-crash.log"
    if (Test-Path $crash) {
        Write-Host "Last startup failure recorded in ${crash}:"
        Get-Content $crash -Tail 5
    }
    exit 1
}

Write-Host "CodeCursor is running (process $($process.Id)). Diagnostics: $logDirectory"
