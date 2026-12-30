; VioPlay's installer: per user, no administrator rights. Build it with scripts\make-installer.ps1.
Unicode true
!include "MUI2.nsh"

!include "FileFunc.nsh"

; another name lets an update be tried out without touching the real installation
!ifndef APP
  !define APP "VioPlay"
!endif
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

; the app updating itself passes /P /R /UPDATE: no questions, only the progress, then the app again
Var Passive
Var Updating
Var Restart

!macro Flag NAME VAR
  ClearErrors
  ${GetOptions} $R0 "${NAME}" $R1
  ${IfNot} ${Errors}
    StrCpy ${VAR} "1"
  ${EndIf}
!macroend

Function SkipWhenPassive
  ${If} $Passive == "1"
    Abort
  ${EndIf}
FunctionEnd

!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipWhenPassive
!insertmacro MUI_PAGE_WELCOME
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipWhenPassive
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipWhenPassive
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
; the first is used when Windows speaks none of them
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "Thai"

LangString DesktopIcon ${LANG_ENGLISH} "Desktop icon"
LangString DesktopIcon ${LANG_SIMPCHINESE} "桌面快捷方式"
LangString DesktopIcon ${LANG_THAI} "ไอคอนบนเดสก์ท็อป"
LangString CloseFirst ${LANG_ENGLISH} "Close ${APP} first, then uninstall again"
LangString CloseFirst ${LANG_SIMPCHINESE} "请先关闭 ${APP}，然后重新卸载"
LangString CloseFirst ${LANG_THAI} "ปิด ${APP} ก่อน แล้วถอนการติดตั้งอีกครั้ง"

Section "${APP}" Program
  SectionIn RO
  ; the app that asked for the update takes a moment to end, and its files cannot be replaced until then
  ${If} $Updating == "1"
    StrCpy $2 0
    ${Do}
      ClearErrors
      Delete "$INSTDIR\vioplay.exe"
      ${IfNot} ${Errors}
        ${Break}
      ${EndIf}
      Sleep 500
      IntOp $2 $2 + 1
    ${LoopUntil} $2 >= 30
  ${EndIf}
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

Section "$(DesktopIcon)" Desktop
  ; an update leaves a shortcut that was never wanted, or was thrown away, gone
  ${If} $Updating != "1"
  ${OrIf} ${FileExists} "$DESKTOP\${APP}.lnk"
    CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\vioplay.exe"
  ${EndIf}
SectionEnd

Function .onInit
  ${GetParameters} $R0
  !insertmacro Flag "/P" $Passive
  !insertmacro Flag "/UPDATE" $Updating
  !insertmacro Flag "/R" $Restart
  ${If} $Passive == "1"
    SetAutoClose true
  ${EndIf}
FunctionEnd

Function .onInstSuccess
  ${If} $Restart == "1"
    Exec '"$INSTDIR\vioplay.exe"'
  ${EndIf}
FunctionEnd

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
    MessageBox MB_ICONEXCLAMATION "$(CloseFirst)" /SD IDOK
    Abort
  ${EndIf}

  StrCpy $1 ""
  !insertmacro Forget mp4
  !insertmacro Forget mkv
  !insertmacro Forget avi
  !insertmacro Forget mov
  !insertmacro Forget mp3
  !insertmacro Forget flac
  !insertmacro Forget m4a
  !insertmacro Forget aac
  !insertmacro Forget wav
  !insertmacro Forget ogg
  !insertmacro Forget opus
  !insertmacro Forget wma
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
