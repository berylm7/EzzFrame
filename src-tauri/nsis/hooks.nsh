; FrameShift custom NSIS hooks
; - Places the 150x57 header logo neatly on the opposite edge of the header text
; - Automatically closes any running FrameShift instance before uninstalling or upgrading

!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP_NOSTRETCH
!define MUI_HEADERIMAGE_UNBITMAP_NOSTRETCH

Function CloseFrameShiftBeforeUpgrade
  nsExec::Exec 'taskkill /F /IM frameshift.exe'
  Sleep 450
FunctionEnd

!define MUI_PAGE_CUSTOMFUNCTION_LEAVE CloseFrameShiftBeforeUpgrade

!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec 'taskkill /F /IM frameshift.exe'
  Sleep 450
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /IM frameshift.exe'
  Sleep 450
!macroend
