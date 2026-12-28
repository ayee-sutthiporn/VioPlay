; VioPlay's installer: per user, no administrator rights. Build it with scripts\make-installer.ps1.
Unicode true
!include "MUI2.nsh"

!define APP "VioPlay"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP}"

Name "${APP}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\${APP}"
RequestExecutionLevel user
SetCompressor /SOLID lzma

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "FileDescription" "${APP} Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "${APP}"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_FINISHPAGE_RUN "$INSTDIR\vioplay.exe"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Thai"

Section "${APP}" Program
  SectionIn RO
  SetOutPath "$INSTDIR"
  File /r "${STAGE}\*"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\vioplay.exe"

  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "Publisher" "${APP}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\vioplay.exe"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" ${SIZE_KB}
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
SectionEnd

Section "ไอคอนบนเดสก์ท็อป" Desktop
  CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\vioplay.exe"
SectionEnd

; the file associations are the app's (core\src\association.rs); only those that point at this copy are taken away
!macro Forget EXT
  ReadRegStr $0 HKCU "Software\Classes\${APP}.${EXT}\shell\open\command" ""
  ${If} $0 == '"$INSTDIR\vioplay.exe" "%1"'
    DeleteRegKey HKCU "Software\Classes\${APP}.${EXT}"
    DeleteRegValue HKCU "Software\Classes\.${EXT}\OpenWithProgids" "${APP}.${EXT}"
    StrCpy $1 "registered"
  ${EndIf}
!macroend

Section "Uninstall"
  ; a program that is running cannot be deleted: say so instead of leaving half of it behind
  ClearErrors
  Delete "$INSTDIR\vioplay.exe"
  ${If} ${Errors}
    MessageBox MB_ICONEXCLAMATION "ปิด ${APP} ก่อน แล้วถอนการติดตั้งอีกครั้ง" /SD IDOK
    Abort
  ${EndIf}

  StrCpy $1 ""
  !insertmacro Forget mp4
  !insertmacro Forget mkv
  !insertmacro Forget avi
  !insertmacro Forget mov
  ${If} $1 == "registered"
    DeleteRegKey HKCU "Software\${APP}"
    DeleteRegValue HKCU "Software\RegisteredApplications" "${APP}"
    System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  ${EndIf}

  ; only what was installed; settings, history and the secret room are in %APPDATA%\VioPlay and stay
  !include "${REMOVE}"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APP}.lnk"
  Delete "$DESKTOP\${APP}.lnk"
  DeleteRegKey HKCU "${UNINSTALL}"
SectionEnd
