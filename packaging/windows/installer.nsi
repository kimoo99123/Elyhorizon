!include "MUI2.nsh"

!define LABEL "King Client"
!define VERSION "0.6.32-test.4"
!define DIR "$LOCALAPPDATA\King Client"
!define LAUNCHER "horizon-launcher.exe"
!define CLIENT "horizon-client.exe"
!ifndef SRC
!define SRC "."
!endif
!ifndef OUTFILE
!define OUTFILE "King-Client-0.6.32-test.4-Setup.exe"
!endif

Name "${LABEL} ${VERSION}"
OutFile "${OUTFILE}"
RequestExecutionLevel user
Unicode true
InstallDir "${DIR}"
InstallDirRegKey HKCU "Software\King Client" "InstallDir"

!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

Section "Install" SecMain
  SetShellVarContext current
  SetOutPath "${DIR}"
  File "${SRC}\${LAUNCHER}"
  File "${SRC}\${CLIENT}"
  WriteRegStr HKCU "Software\King Client" "InstallDir" "${DIR}"
  WriteRegStr HKCU "Software\King Client" "Version" "${VERSION}"

  CreateShortcut "$DESKTOP\${LABEL}.lnk" "${DIR}\${LAUNCHER}"
  CreateDirectory "$SMPROGRAMS\${LABEL}"
  CreateShortcut "$SMPROGRAMS\${LABEL}\${LABEL}.lnk" "${DIR}\${LAUNCHER}"
  CreateShortcut "$SMPROGRAMS\${LABEL}\Game.lnk" "${DIR}\${CLIENT}"

  WriteUninstaller "${DIR}\uninstall.exe"
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$DESKTOP\${LABEL}.lnk"
  Delete "$SMPROGRAMS\${LABEL}\${LABEL}.lnk"
  Delete "$SMPROGRAMS\${LABEL}\Game.lnk"
  RMDir /r "$SMPROGRAMS\${LABEL}"
  Delete "${DIR}\${LAUNCHER}"
  Delete "${DIR}\${CLIENT}"
  Delete "${DIR}\uninstall.exe"
  RMDir /r "${DIR}"
  DeleteRegKey HKCU "Software\King Client"
SectionEnd

!insertmacro MUI_LANGUAGE "English"