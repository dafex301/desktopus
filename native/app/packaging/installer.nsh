; What Desktopus adds to the Windows installer that Tauri's packing tool makes. See installerHooks in ../tauri.conf.json.
; An update runs the installer with /UPDATE and must keep everything. These steps look at $UpdateMode for that.
!include WinVer.nsh

; Rust itself needs Windows 10, and the program is for 64 bit. Without this, Windows shows only a puzzling error at the first start.
!macro NeedsWindows10
  ${IfNot} ${AtLeastWin10}
  ${OrIfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "Desktopus needs Windows 10 or Windows 11, 64 bit. Nothing was installed." /SD IDOK
    SetOutPath $TEMP
    RMDir "$INSTDIR" ; Only when it is empty.
    SetErrorLevel 2
    Quit
  ${EndIf}
!macroend

; Runs when the window of the installer opens, before its first page.
!define MUI_CUSTOMFUNCTION_GUIINIT WhenWindowOpens

; The only place for a function: before it, the variables of the page about an earlier version do not exist yet.
!macro NSIS_HOOK_PREFINISHPAGE
  Function WhenWindowOpens
    !insertmacro NeedsWindows10
    ; Over another version, offer first to install over it. Uninstalling before would forget the start at login.
    ReadRegStr $ExistingVersion SHCTX "${UNINSTKEY}" "DisplayVersion"
    ${If} $ExistingVersion != "${VERSION}"
      StrCpy $ReinstallPageCheck 2
    ${EndIf}
  FunctionEnd
!macroend

; Also without a window.
!macro NSIS_HOOK_PREINSTALL
  !insertmacro NeedsWindows10
!macroend

; Tauri's part already removed the program, its shortcuts and its entry in the Run key.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    ; What Task Manager remembers about the start at login, the name for notifications, and the folder of this installation.
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Desktopus"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "Desktopus"
    DeleteRegKey HKCU "Software\Classes\AppUserModelId\${BUNDLEID}"
    DeleteRegKey HKCU "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKCU "${MANUKEY}"

    ; Settings, added devices and the backups of device settings. Only when the box was ticked, or with /DELETEAPPDATA.
    ${If} $DeleteAppDataCheckboxState = 1
      SetShellVarContext current
      RMDir /r "$APPDATA\Desktopus"
      RMDir /r "$LOCALAPPDATA\${BUNDLEID}"
    ${EndIf}
  ${EndIf}
!macroend
