; Per-user installer for the native build: no administrator prompt, so an update can run silently.
; Built by build.ps1, which passes VERSION, SOURCE (the exe), ICON and OUTPUT.
Unicode True

; The names can be overridden to try the installer without touching a real installation.
!ifndef NAME
  !define NAME "Pixel Pet"
  !define FOLDER "PixelPet"
  !define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\PixelPetNative"
  !define MUTEX "PixelPetNative.running"
  ; The Electron app: installed for all users, so removing it needs an administrator.
  !define OLD_ROOT HKLM
  !define OLD_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\b2005aa5-24cb-5d7f-aa83-eec2875a953c"
  !define VERB "runas"
!endif
!define EXE "pixel-pet-native.exe"
; What 0.1.0 called its shortcuts.
!define FORMER "Pixel Pet Native"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define APPROVED "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"

!include "MUI2.nsh"
!include "FileFunc.nsh"

Name "${NAME}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\${FOLDER}"
; A later install, the silent update included, goes where the first one did.
InstallDirRegKey HKCU "${UNINSTALL}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; The pet holds this mutex while it runs (src/instance.rs). An update starts us just before the pet leaves,
; so give it a while before asking.
!macro WaitForPet un
Function ${un}WaitForPet
  StrCpy $1 0
  again:
    System::Call 'kernel32::OpenMutexW(i 0x00100000, i 0, w "${MUTEX}") p .r0'
    StrCmp $0 0 gone
    System::Call 'kernel32::CloseHandle(p r0)'
    IntOp $1 $1 + 1
    IntCmp $1 30 ask wait ask
  wait:
    Sleep 500
    Goto again
  ask:
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Pixel Pet đang chạy. Thoát pet (menu ở khay hệ thống) rồi bấm Retry.$\n$\nPixel Pet is running. Quit it from its tray menu, then press Retry." /SD IDCANCEL IDRETRY retry
    Abort
  retry:
    StrCpy $1 0
    Goto again
  gone:
FunctionEnd
!macroend
!insertmacro WaitForPet ""
!insertmacro WaitForPet "un."

; The Electron updater runs us with --updated, without /S: install without pages and bring the pet back.
Function .onInit
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "--updated" $1
  IfErrors +2
    SetSilent silent
FunctionEnd

; Removes the Electron pet. Its own uninstaller does the work, after Windows asks for permission.
Function RemoveOld
  SetRegView 64
  ReadRegStr $0 ${OLD_ROOT} "${OLD_KEY}" "UninstallString"
  SetRegView 32
  ; "C:\...\Uninstall Pixel Pet.exe" /allusers
  StrCpy $1 $0 "" -11
  StrCmp $1 '" /allusers' 0 done
  StrCpy $2 $0 -11 1
  IfFileExists "$2" 0 done
  ClearErrors
  ExecShell "${VERB}" "$2" "/allusers /S"
  IfErrors 0 done
    MessageBox MB_OK|MB_ICONINFORMATION "Bản Pixel Pet cũ vẫn còn. Gỡ nó trong Windows Settings > Apps.$\n$\nThe old Pixel Pet is still installed. Remove it in Windows Settings > Apps." /SD IDOK
  done:
FunctionEnd

Section
  Call WaitForPet
  SetOutPath "$INSTDIR"
  File "/oname=${EXE}" "${SOURCE}"
  File "/oname=icon.ico" "${ICON}"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  ; First the old app's choices, then the old app.
  ExecWait '"$INSTDIR\${EXE}" --migrate'
  Call RemoveOld
  Delete "$SMPROGRAMS\${FORMER}.lnk"
  Delete "$DESKTOP\${FORMER}.lnk"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${EXE}" "" "$INSTDIR\icon.ico"
  CreateShortcut "$DESKTOP\${NAME}.lnk" "$INSTDIR\${EXE}" "" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
  ; Our updater passes /RUN to bring the pet back, the Electron one --force-run.
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/RUN" $1
  IfErrors 0 start
  ClearErrors
  ${GetOptions} $0 "--force-run" $1
  IfErrors done
  start:
    Exec '"$INSTDIR\${EXE}"'
  done:
SectionEnd

; Settings in %APPDATA%\pixel-pet-native are left in place.
Section "Uninstall"
  Call un.WaitForPet
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$DESKTOP\${NAME}.lnk"
  DeleteRegValue HKCU "${RUN}" "PixelPetNative"
  DeleteRegValue HKCU "${APPROVED}" "PixelPetNative"
  DeleteRegKey HKCU "${UNINSTALL}"
SectionEnd
