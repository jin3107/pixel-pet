; Per-user installer for the native build: no administrator prompt, so an update can run silently.
; Built by build.ps1, which passes VERSION, SOURCE (the exe), ICON and OUTPUT.
Unicode True

!define NAME "Pixel Pet Native"
!define EXE "pixel-pet-native.exe"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\PixelPetNative"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define APPROVED "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"

!include "MUI2.nsh"
!include "FileFunc.nsh"

Name "${NAME}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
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
    System::Call 'kernel32::OpenMutexW(i 0x00100000, i 0, w "PixelPetNative.running") p .r0'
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

Section
  Call WaitForPet
  SetOutPath "$INSTDIR"
  File "/oname=${EXE}" "${SOURCE}"
  File "/oname=icon.ico" "${ICON}"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${EXE}" "" "$INSTDIR\icon.ico"
  CreateShortcut "$DESKTOP\${NAME}.lnk" "$INSTDIR\${EXE}" "" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
  ; An update passes /RUN to bring the pet back.
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/RUN" $1
  IfErrors +2
    Exec '"$INSTDIR\${EXE}"'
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
