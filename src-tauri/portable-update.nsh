; Preserve an existing portable installation when the signed update is launched
; from its own updates directory. The regular NSIS flow handles other installs.
!macro NSIS_HOOK_PREINSTALL
  ${If} $UpdateMode == 1
  ${AndIf} ${Silent}
    ${GetFileName} "$EXEDIR" $R0
    ${GetParent} "$EXEDIR" $R1
    ${If} $R0 == "updates"
    ${AndIf} ${FileExists} "$R1\portable.txt"
    ${AndIf} ${FileExists} "$R1\${MAINBINARYNAME}.exe"
      System::Call 'kernel32::GetFileAttributesW(w "$EXEDIR") i.r2'
      IntOp $2 $2 & 0x400
      System::Call 'kernel32::GetFileAttributesW(w "$R1") i.r3'
      IntOp $3 $3 & 0x400
      ${If} $2 != 0
      ${OrIf} $3 != 0
        SetErrorLevel 1
        Quit
      ${EndIf}

      ; Stage on the same volume and retain the prior executable.
      SetOutPath "$R1"
      File "/oname=${MAINBINARYNAME}.update-stage" "${MAINBINARYSRCPATH}"
      GetTempFileName $R4 "$R1"
      Delete "$R4"
      StrCpy $R4 "$R4.launcher-rollback"
      StrCpy $R5 0
      retry_portable_launcher:
        ClearErrors
        Rename "$R1\${MAINBINARYNAME}.exe" "$R4"
        ${If} ${Errors}
          IntOp $R5 $R5 + 1
          ${If} $R5 < 40
            Sleep 250
            Goto retry_portable_launcher
          ${EndIf}
          SetErrorLevel 1
          Quit
        ${EndIf}
      ClearErrors
      Rename "$R1\${MAINBINARYNAME}.update-stage" "$R1\${MAINBINARYNAME}.exe"
      ${If} ${Errors}
        Rename "$R4" "$R1\${MAINBINARYNAME}.exe"
        SetErrorLevel 1
        Quit
      ${EndIf}
      ${GetOptions} $InstallerArgs "/R" $R5
      ${IfNot} ${Errors}
        nsis_tauri_utils::RunAsUser "$R1\${MAINBINARYNAME}.exe" ""
      ${EndIf}
      SetErrorLevel 0
      Quit
    ${EndIf}
  ${EndIf}
!macroend
