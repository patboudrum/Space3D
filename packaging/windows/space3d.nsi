; Space3D — Windows installer (NSIS 3, Unicode). Built by `packaging/windows/build.ps1`.
;
; Defines (all passed by the build script):
;   VERSION   semantic version, "0.0.1"                      (required)
;   EXE       path of space3d.exe                            (required)
;   ROOT      repository root (LICENSE, NOTICE)              (required)
;   OUTFILE   installer to write                             (required)
;   NOTICES   third-party licence notices (out\THIRD_PARTY_LICENSES.txt), optional (required by release builds)
;   OIDN_DIR  folder with the Intel OIDN DLLs, optional (ADR-0053: loaded at run time, next to the exe)
;
; Per-user install (no administrator rights, %LOCALAPPDATA%\Programs\Space3D). User data
; (%LOCALAPPDATA%\Space3D: settings, layouts, logs, autosave) is never touched by the uninstaller.

Unicode true
!ifndef VERSION
  !error "VERSION must be defined"
!endif
!ifndef EXE
  !error "EXE must be defined"
!endif
!ifndef ROOT
  !error "ROOT must be defined"
!endif
!ifndef OUTFILE
  !error "OUTFILE must be defined"
!endif

!define APP "Space3D"
!define PUBLISHER "Space3D contributors"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP}"

Name "${APP} ${VERSION}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP}"
InstallDirRegKey HKCU "${UNINST_KEY}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "${APP} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "FileDescription" "${APP} installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "PolyForm Noncommercial 1.0.0"

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!insertmacro GetSize

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\space3d.exe"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${ROOT}\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "French"
!insertmacro MUI_LANGUAGE "English"

LangString SecAppName ${LANG_FRENCH} "Space3D (obligatoire)"
LangString SecAppName ${LANG_ENGLISH} "Space3D (required)"
LangString SecDesktopName ${LANG_FRENCH} "Raccourci sur le Bureau"
LangString SecDesktopName ${LANG_ENGLISH} "Desktop shortcut"
LangString SecOidnName ${LANG_FRENCH} "Débruitage Intel OIDN"
LangString SecOidnName ${LANG_ENGLISH} "Intel OIDN denoiser"
LangString DescApp ${LANG_FRENCH} "L'application, la licence et les mentions légales."
LangString DescApp ${LANG_ENGLISH} "The application, the licence and the legal notices."
LangString DescDesktop ${LANG_FRENCH} "Ajoute un raccourci Space3D sur le Bureau."
LangString DescDesktop ${LANG_ENGLISH} "Adds a Space3D shortcut on the desktop."
LangString DescOidn ${LANG_FRENCH} "Bibliothèque Intel Open Image Denoise (Apache-2.0) : débruitage de meilleure qualité du rendu par chemins. Sans elle, un filtre intégré est utilisé."
LangString DescOidn ${LANG_ENGLISH} "Intel Open Image Denoise library (Apache-2.0): better denoising of path-traced renders. Without it a built-in filter is used."

Section "!$(SecAppName)" SecApp
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "${EXE}"
  File "${ROOT}\LICENSE"
  File "${ROOT}\NOTICE"
  !ifdef NOTICES
    File "${NOTICES}"
  !endif
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\${APP}"
  CreateShortcut "$SMPROGRAMS\${APP}\${APP}.lnk" "$INSTDIR\space3d.exe"
  CreateShortcut "$SMPROGRAMS\${APP}\Uninstall ${APP}.lnk" "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\space3d.exe"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINST_KEY}" "EstimatedSize" "$0"
SectionEnd

Section /o "$(SecDesktopName)" SecDesktop
  CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\space3d.exe"
SectionEnd

!ifdef OIDN_DIR
Section "$(SecOidnName)" SecOidn
  SetOutPath "$INSTDIR"
  File "${OIDN_DIR}\*.dll"
SectionEnd
!endif

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecApp} "$(DescApp)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "$(DescDesktop)"
  !ifdef OIDN_DIR
    !insertmacro MUI_DESCRIPTION_TEXT ${SecOidn} "$(DescOidn)"
  !endif
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  Delete "$INSTDIR\space3d.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\NOTICE"
  Delete "$INSTDIR\THIRD_PARTY_LICENSES.txt"
  Delete "$INSTDIR\*.dll"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"   ; only if empty: files the user added there stay
  Delete "$SMPROGRAMS\${APP}\${APP}.lnk"
  Delete "$SMPROGRAMS\${APP}\Uninstall ${APP}.lnk"
  RMDir "$SMPROGRAMS\${APP}"
  Delete "$DESKTOP\${APP}.lnk"
  DeleteRegKey HKCU "${UNINST_KEY}"
SectionEnd
