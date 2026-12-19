; Create a desktop shortcut in addition to the Start Menu entry.
!macro NSIS_HOOK_POSTINSTALL
  CreateShortCut "$DESKTOP\ChromaShift.lnk" "$INSTDIR\${MAINBINARYNAME}.exe" "" "$INSTDIR\${MAINBINARYNAME}.exe" 0
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$DESKTOP\ChromaShift.lnk"
!macroend
