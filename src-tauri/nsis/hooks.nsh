!macro NSIS_HOOK_PREINSTALL
  ; Keep existing shortcuts during an update. The launcher recreates and
  ; verifies them at runtime; deleting them here would remove the user's
  ; launcher shortcut on every update.
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  DetailPrint "Nettoyage des raccourcis utilisateur obsolètes..."
  nsExec::ExecToLog 'powershell -NoProfile -ExecutionPolicy Bypass -File "$INSTDIR\_up_\shortcut-cleanup.ps1" "$INSTDIR"'
!macroend
