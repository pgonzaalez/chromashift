Unicode true
!include "MUI2.nsh"

!ifndef VERSION
  !define VERSION "0.10.0"
!endif

Name "ChromaShift"
OutFile "..\dist\ChromaShift_${VERSION}_x64-setup.exe"
InstallDir "$LOCALAPPDATA\ChromaShift"
InstallDirRegKey HKCU "Software\ChromaShift" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_ABORTWARNING

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\chromashift.exe"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Spanish"

!macro CloseRunningChromaShift
  DetailPrint "Closing any running ChromaShift instance..."
  nsExec::ExecToLog 'taskkill /IM chromashift.exe /T'
  Pop $0
  Sleep 800
  nsExec::ExecToLog 'taskkill /IM chromashift.exe /T /F'
  Pop $0
  Sleep 400
  ; v0.5.0/v0.6.0 left this file behind after taskkill; delete it so upgrades launch.
  Delete "$APPDATA\com.chromashift.app\chromashift.lock"
!macroend

Function .onInit
  !insertmacro CloseRunningChromaShift
FunctionEnd

Function un.onInit
  !insertmacro CloseRunningChromaShift
FunctionEnd

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "ChromaShift"
VIAddVersionKey "FileDescription" "ChromaShift Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "CompanyName" "ChromaShift"
VIAddVersionKey "LegalCopyright" "Copyright © ChromaShift"

Section "ChromaShift" SecMain
  !insertmacro CloseRunningChromaShift
  SetOutPath "$INSTDIR"
  File "..\target\release\chromashift.exe"
  File "..\assets\icon.ico"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\ChromaShift"
  CreateShortCut "$SMPROGRAMS\ChromaShift\ChromaShift.lnk" "$INSTDIR\chromashift.exe" "" "$INSTDIR\icon.ico" 0
  CreateShortCut "$SMPROGRAMS\ChromaShift\Uninstall.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\icon.ico" 0
  CreateShortCut "$DESKTOP\ChromaShift.lnk" "$INSTDIR\chromashift.exe" "" "$INSTDIR\icon.ico" 0

  WriteRegStr HKCU "Software\ChromaShift" "InstallDir" "$INSTDIR"

  ; Stock Windows rejects wide SetDeviceGammaRamp curves unless this ICM value is 256.
  ; The write is best-effort: a per-user installer may lack HKLM privileges.
  ClearErrors
  WriteRegDWORD HKLM "SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM" "GdiIcmGammaRange" 256
  IfErrors 0 +2
    DetailPrint "Could not write GdiIcmGammaRange (administrator rights required)."
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ChromaShift" "DisplayName" "ChromaShift"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ChromaShift" "UninstallString" "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ChromaShift" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ChromaShift" "Publisher" "ChromaShift"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ChromaShift" "DisplayVersion" "${VERSION}"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ChromaShift" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ChromaShift" "NoRepair" 1

  ; Drop cached Explorer/taskbar icons so the new logo shows up immediately.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, i 0, i 0)'

  ; Silent installs (in-app update after the user confirms Restart) relaunch
  ; the freshly installed app. Interactive installs use the Finish page checkbox.
  IfSilent relaunch_silent
  Goto relaunch_done
relaunch_silent:
  Exec '"$INSTDIR\chromashift.exe"'
relaunch_done:
SectionEnd

Section "Uninstall"
  !insertmacro CloseRunningChromaShift
  Delete "$DESKTOP\ChromaShift.lnk"
  Delete "$SMPROGRAMS\ChromaShift\ChromaShift.lnk"
  Delete "$SMPROGRAMS\ChromaShift\Uninstall.lnk"
  RMDir "$SMPROGRAMS\ChromaShift"
  Delete "$INSTDIR\chromashift.exe"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ChromaShift"
  DeleteRegKey HKCU "Software\ChromaShift"
SectionEnd
