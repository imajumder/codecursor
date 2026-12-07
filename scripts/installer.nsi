; CodeCursor installer (NSIS 3, Modern UI 2).
; Builds dist\CodeCursor-Setup-x64.exe from the release binary.

Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"

!define APP_NAME "CodeCursor"
!define APP_EXE "codecursor-desktop.exe"
!define APP_VERSION "0.4.0"
!define APP_PUBLISHER "CodeCursor"
!define APP_TAGLINE "See the architecture behind the code."
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\CodeCursor"
!define SOURCE_DIR "..\src-tauri"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "..\dist\CodeCursor-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\CodeCursor"
InstallDirRegKey HKCU "${UNINST_KEY}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show
BrandingText "${APP_NAME} - ${APP_TAGLINE}"
XPStyle on

; Every installer run appends to a small log so a failed install can be explained
; without a console. Writes are optional: a locked down temp directory is ignored.
!macro InstallLog text
  ClearErrors
  FileOpen $9 "$TEMP\codecursor-install.log" a
  ${IfNot} ${Errors}
    FileWrite $9 "${text}$\r$\n"
    FileClose $9
  ${EndIf}
!macroend

; Fail with an explanation instead of NSIS' bare "Error opening file for writing".
!macro EnsureWritableInstallDirectory
  !insertmacro InstallLog "install directory: $INSTDIR"
  ClearErrors
  CreateDirectory "$INSTDIR"
  write_retry:
  ClearErrors
  FileOpen $0 "$INSTDIR\.codecursor-write-test" w
  ${If} ${Errors}
    !insertmacro InstallLog "failure: cannot create a file in $INSTDIR"
    MessageBox MB_RETRYCANCEL|MB_ICONSTOP "CodeCursor cannot write to:$\r$\n$\r$\n$INSTDIR$\r$\n$\r$\nClose CodeCursor if it is running, then choose Retry. If this installer was started from a sandboxed or restricted terminal, run it directly from File Explorer instead.$\r$\n$\r$\nA log of the attempt is kept in $TEMP\codecursor-install.log." IDRETRY write_retry
    !insertmacro InstallLog "abort: the install directory is not writable"
    Abort "CodeCursor cannot write to $INSTDIR"
  ${EndIf}
  FileClose $0
  Delete "$INSTDIR\.codecursor-write-test"
  !insertmacro InstallLog "write test: ok"
  ${If} ${FileExists} "$INSTDIR\${APP_EXE}"
    ClearErrors
    FileOpen $0 "$INSTDIR\${APP_EXE}" a
    ${If} ${Errors}
      exe_retry:
      !insertmacro InstallLog "failure: $INSTDIR\${APP_EXE} is in use"
      MessageBox MB_RETRYCANCEL|MB_ICONSTOP "$INSTDIR\${APP_EXE} is being used by another program, most likely a running CodeCursor.$\r$\n$\r$\nClose CodeCursor, then choose Retry." IDRETRY exe_retry
      !insertmacro InstallLog "abort: the executable is in use"
      Abort "CodeCursor is still running"
    ${EndIf}
    FileClose $0
    !insertmacro InstallLog "existing executable: replaceable"
  ${EndIf}
!macroend

VIProductVersion "0.4.0.0"
VIAddVersionKey /LANG=1033 "ProductName" "${APP_NAME}"
VIAddVersionKey /LANG=1033 "ProductVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=1033 "FileDescription" "CodeCursor installer"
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
    MessageBox MB_ICONSTOP|MB_OK "CodeCursor needs the Microsoft Edge WebView2 runtime, which is not installed.$\r$\n$\r$\nInstall the Evergreen runtime from https://go.microsoft.com/fwlink/p/?LinkId=2124703 and run this installer again."
    Abort "WebView2 runtime missing"
  ${EndIf}
!macroend

Function .onInit
  !insertmacro InstallLog "--- CodeCursor ${APP_VERSION} installer ---"
  !insertmacro InstallLog "localappdata=$LOCALAPPDATA temp=$TEMP"
  !insertmacro CheckWebView2
  !insertmacro InstallLog "webview2 runtime: present"
FunctionEnd

Section "CodeCursor" SecMain
  SectionIn RO
  !insertmacro EnsureWritableInstallDirectory
  SetOutPath "$INSTDIR"
  SetOverwrite on
  File "${SOURCE_DIR}\target\release\${APP_EXE}"
  !insertmacro InstallLog "copied ${APP_EXE}"
  File "..\README.md"
  File "..\LICENSE"
  File "..\src-tauri\icons\icon.ico"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\CodeCursor"
  CreateShortCut "$SMPROGRAMS\CodeCursor\CodeCursor.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\icon.ico" 0
  CreateShortCut "$SMPROGRAMS\CodeCursor\Uninstall CodeCursor.lnk" "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" "$INSTDIR\uninstall.exe /S"
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
  !insertmacro InstallLog "install complete: $INSTDIR"
SectionEnd

Section "Desktop shortcut" SecDesktop
  CreateShortCut "$DESKTOP\CodeCursor.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\icon.ico" 0
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\CodeCursor.lnk"
  Delete "$SMPROGRAMS\CodeCursor\CodeCursor.lnk"
  Delete "$SMPROGRAMS\CodeCursor\Uninstall CodeCursor.lnk"
  RMDir "$SMPROGRAMS\CodeCursor"
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINST_KEY}"
  MessageBox MB_ICONINFORMATION|MB_OK "CodeCursor was removed from this computer. Your index database in %APPDATA% was left untouched."
SectionEnd
