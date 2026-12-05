# Installs CodeAtlas for the current user without the NSIS setup.
# Useful for development machines and for shells where the setup cannot write to
# %LOCALAPPDATA%. Mirrors the layout the setup creates: program files plus a Start
# Menu entry and an entry under Add or remove programs.
param(
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA "Programs\CodeAtlas"),
    [string]$SourceDir = (Split-Path $PSScriptRoot -Parent),
    [switch]$Uninstall,
    [switch]$NoShortcuts
)

$ErrorActionPreference = "Stop"
$appName = "CodeAtlas"
$appExe = "codeatlas-desktop.exe"
$appVersion = "0.1.0"
$uninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\CodeAtlas"
$startMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\CodeAtlas"
$desktopLink = Join-Path ([Environment]::GetFolderPath("Desktop")) "CodeAtlas.lnk"

function New-Shortcut([string]$Path, [string]$Target, [string]$Arguments, [string]$Icon) {
    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut($Path)
    $link.TargetPath = $Target
    $link.Arguments = $Arguments
    if (Test-Path $Icon) { $link.IconLocation = $Icon }
    $link.WorkingDirectory = Split-Path $Target -Parent
    $link.Save()
}

if ($Uninstall) {
    if (Test-Path $uninstallKey) { Remove-Item $uninstallKey -Recurse -Force }
    Remove-Item $desktopLink -Force -ErrorAction SilentlyContinue
    Remove-Item $startMenuDir -Recurse -Force -ErrorAction SilentlyContinue
    Get-ChildItem $InstallDir -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item $InstallDir -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host "$appName was removed from $InstallDir. The index database was left untouched."
    return
}

$exeSource = Join-Path $SourceDir "src-tauri\target\release\$appExe"
$iconSource = Join-Path $SourceDir "src-tauri\icons\icon.ico"
if (-not (Test-Path $exeSource)) {
    throw "The release build is missing: $exeSource. Build it with: cd src-tauri; cargo build --offline --release --features custom-protocol"
}

Get-Process -Name "codeatlas-desktop" -ErrorAction SilentlyContinue | ForEach-Object {
    Write-Host "Stopping the running CodeAtlas (process $($_.Id))"
    Stop-Process -Id $_.Id -Force
}

New-Item -ItemType Directory -Force $InstallDir | Out-Null
if (Test-Path $exeSource) { Copy-Item $exeSource (Join-Path $InstallDir $appExe) -Force }
foreach ($extra in @("README.md", "LICENSE")) {
    $from = Join-Path $SourceDir $extra
    if (Test-Path $from) { Copy-Item $from (Join-Path $InstallDir $extra) -Force }
}
if (Test-Path $iconSource) { Copy-Item $iconSource (Join-Path $InstallDir "icon.ico") -Force }
Copy-Item $PSCommandPath (Join-Path $InstallDir "uninstall.ps1") -Force

$installedExe = Join-Path $InstallDir $appExe
$installedIcon = Join-Path $InstallDir "icon.ico"

if (-not $NoShortcuts) {
    try {
        New-Item -ItemType Directory -Force $startMenuDir | Out-Null
        New-Shortcut (Join-Path $startMenuDir "$appName.lnk") $installedExe "" $installedIcon
        New-Shortcut (Join-Path $startMenuDir "Uninstall $appName.lnk") "powershell.exe" (("-NoProfile -ExecutionPolicy Bypass -File `"$(Join-Path $InstallDir `"uninstall.ps1`")`" -Uninstall")) $installedIcon
    } catch {
        Write-Host "The Start Menu shortcut could not be created: $($_.Exception.Message)"
    }
}

New-Item -Path $uninstallKey -Force | Out-Null
Set-ItemProperty $uninstallKey "DisplayName" $appName
Set-ItemProperty $uninstallKey "DisplayVersion" $appVersion
Set-ItemProperty $uninstallKey "Publisher" $appName
Set-ItemProperty $uninstallKey "DisplayIcon" $installedIcon
Set-ItemProperty $uninstallKey "InstallLocation" $InstallDir
Set-ItemProperty $uninstallKey "UninstallString" ("powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"" + (Join-Path $InstallDir "uninstall.ps1") + "`" -Uninstall")
Set-ItemProperty $uninstallKey "QuietUninstallString" ("powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"" + (Join-Path $InstallDir "uninstall.ps1") + "`" -Uninstall")
New-ItemProperty -Path $uninstallKey -Name "NoModify" -Value 1 -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $uninstallKey -Name "NoRepair" -Value 1 -PropertyType DWord -Force | Out-Null

Write-Host "$appName $appVersion installed in $InstallDir"
Write-Host "Start it from the Start Menu, or run:"
Write-Host "  & `"$installedExe`""