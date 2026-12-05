; CodeAtlas installer (NSIS 3, Modern UI 2).
; Builds dist\CodeAtlas-Setup-x64.exe from the release binary.

Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"

!define APP_NAME "CodeAtlas"
!define APP_EXE "codeatlas-desktop.exe"
!define APP_VERSION "0.1.0"
!define APP_PUBLISHER "CodeAtlas"
!define APP_TAGLINE "See the architecture behind the code."
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\CodeAtlas"
!define SOURCE_DIR "..\src-tauri"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "..\dist\CodeAtlas-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\CodeAtlas"
InstallDirRegKey HKCU "${UNINST_KEY}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show
BrandingText "${APP_NAME} - ${APP_TAGLINE}"
XPStyle on

VIProductVersion "0.1.0.0"
VIAddVersionKey /LANG=1033 "ProductName" "${APP_NAME}"
VIAddVersionKey /LANG=1033 "ProductVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=1033 "FileDescription" "CodeAtlas installer"
VIAddVersionKey /LANG=1033 "FileVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=1033 "CompanyName" "${APP_PUBLISHER}"
VIAddVersionKey /LANG=1033 "LegalCopyright" "MIT OR Apache-2.0"

!define MUI_ICON "${SOURCE_DIR}\icons\icon.ico"
!define MUI_UNICON "${SOURCE_DIR}\icons\icon.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "${APP_NAME} ${APP_VERSION}"
!define MUI_WELCOMEPAGE_TEXT "This installs ${APP_NAME}, a local-first developer intelligence platform.$\r$\n$\r$\nIt indexes repositories on this machine only. No data leaves the computer unless you enable an AI provider yourself."
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Start ${APP_NAME}"
!define MUI_FINISHPAGE_SHOWREADME "$INSTDIR\README.md"
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Open the readme"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!macro CheckWebView2
  ClearErrors
  ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${If} $0 == ""
    ReadRegStr $0 HKLM "Software\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${EndIf}
  ${If} $0 == ""
    ReadRegStr $0 HKLM "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${EndIf}
  ${If} $0 == ""
    MessageBox MB_ICONSTOP|MB_OK "CodeAtlas needs the Microsoft Edge WebView2 runtime, which is not installed.$\r$\n$\r$\nInstall the Evergreen runtime from https://go.microsoft.com/fwlink/p/?LinkId=2124703 and run this installer again."
    Abort "WebView2 runtime missing"
  ${EndIf}
!macroend

Function .onInit
  !insertmacro CheckWebView2
FunctionEnd

Section "CodeAtlas" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  SetOverwrite on
  File "${SOURCE_DIR}\target\release\${APP_EXE}"
  File "..\README.md"
  File "..\LICENSE"
  File "..\src-tauri\icons\icon.ico"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\CodeAtlas"
  CreateShortCut "$SMPROGRAMS\CodeAtlas\CodeAtlas.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\icon.ico" 0
  CreateShortCut "$SMPROGRAMS\CodeAtlas\Uninstall CodeAtlas.lnk" "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" "$INSTDIR\uninstall.exe /S"
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
SectionEnd

Section "Desktop shortcut" SecDesktop
  CreateShortCut "$DESKTOP\CodeAtlas.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\icon.ico" 0
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\CodeAtlas.lnk"
  Delete "$SMPROGRAMS\CodeAtlas\CodeAtlas.lnk"
  Delete "$SMPROGRAMS\CodeAtlas\Uninstall CodeAtlas.lnk"
  RMDir "$SMPROGRAMS\CodeAtlas"
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINST_KEY}"
  MessageBox MB_ICONINFORMATION|MB_OK "CodeAtlas was removed from this computer. Your index database in %APPDATA% was left untouched."
SectionEnd
