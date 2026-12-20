Unicode true
!include "MUI2.nsh"

!ifndef VERSION
  !define VERSION "0.5.0"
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
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Spanish"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "ChromaShift"
VIAddVersionKey "FileDescription" "ChromaShift Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "CompanyName" "ChromaShift"
VIAddVersionKey "LegalCopyright" "Copyright © ChromaShift"

Section "ChromaShift" SecMain
  SetOutPath "$INSTDIR"
  File "..\target\release\chromashift.exe"
  File "..\assets\icon.ico"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\ChromaShift"
  CreateShortCut "$SMPROGRAMS\ChromaShift\ChromaShift.lnk" "$INSTDIR\chromashift.exe" "" "$INSTDIR\chromashift.exe" 0
  CreateShortCut "$SMPROGRAMS\ChromaShift\Uninstall.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortCut "$DESKTOP\ChromaShift.lnk" "$INSTDIR\chromashift.exe" "" "$INSTDIR\chromashift.exe" 0

  WriteRegStr HKCU "Software\ChromaShift" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ChromaShift" "DisplayName" "ChromaShift"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ChromaShift" "UninstallString" "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ChromaShift" "DisplayIcon" "$INSTDIR\chromashift.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ChromaShift" "Publisher" "ChromaShift"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ChromaShift" "DisplayVersion" "${VERSION}"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ChromaShift" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ChromaShift" "NoRepair" 1
SectionEnd

Section "Uninstall"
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
