; Registers CrossDeskService, which lets CrossDesk show the sign-in screen and UAC prompts, and
; control every window, during a remote session. It runs as LocalSystem.
; The firewall rule lets the service accept viewers at the sign-in screen, on private and
; work networks only. The service listens only if the owner switched that on (ADR-013).
; Also fetches Cisco's OpenH264 codec from Cisco (Cisco's licence forbids shipping it).

!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec '"$SYSDIR\sc.exe" stop CrossDeskService'
!macroend

!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec '"$SYSDIR\sc.exe" create CrossDeskService binPath= "\"$INSTDIR\crossdesk-service.exe\"" start= auto DisplayName= "CrossDesk Service"'
  nsExec::Exec '"$SYSDIR\sc.exe" config CrossDeskService binPath= "\"$INSTDIR\crossdesk-service.exe\"" start= auto'
  nsExec::Exec '"$SYSDIR\sc.exe" description CrossDeskService "Lets CrossDesk show the sign-in screen and UAC prompts, and control every window, during a remote session you allowed."'
  nsExec::Exec '"$SYSDIR\sc.exe" start CrossDeskService'
  nsExec::Exec '"$SYSDIR\netsh.exe" advfirewall firewall delete rule name="CrossDesk Service"'
  nsExec::Exec '"$SYSDIR\netsh.exe" advfirewall firewall add rule name="CrossDesk Service" dir=in action=allow protocol=UDP program="$INSTDIR\crossdesk-service.exe" profile=private,domain'
  DetailPrint "Downloading the OpenH264 video codec from Cisco..."
  nsExec::Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --fetch-codec "$INSTDIR\codecs"'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec '"$SYSDIR\sc.exe" stop CrossDeskService'
  nsExec::Exec '"$SYSDIR\sc.exe" delete CrossDeskService'
  nsExec::Exec '"$SYSDIR\netsh.exe" advfirewall firewall delete rule name="CrossDesk Service"'
  RMDir /r "$INSTDIR\codecs"
!macroend

; Runs after the files are gone, never during an update ($UpdateMode).
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    ; The service kept copies of this PC's device key and settings for the sign-in screen
    ; (ADR-013). They are no use without CrossDesk, so they always go. Sysnative reaches the
    ; real System32 from a 32-bit uninstaller; the second line covers a 64-bit one.
    RMDir /r "$WINDIR\Sysnative\config\systemprofile\AppData\Roaming\CrossDesk"
    RMDir /r "$WINDIR\Sysnative\config\systemprofile\AppData\Local\CrossDesk"
    RMDir /r "$WINDIR\System32\config\systemprofile\AppData\Roaming\CrossDesk"
    RMDir /r "$WINDIR\System32\config\systemprofile\AppData\Local\CrossDesk"
    ; Tauri removes the Run entry of "Start CrossDesk when I sign in"; this is its Task Manager twin.
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "${PRODUCTNAME}"
  ${EndIf}
  ; "Delete the application data" ticked: Tauri removes its own folders; CrossDesk keeps its
  ; settings, device key, trusted devices and activity log here. Received files are kept.
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    RMDir /r "$APPDATA\CrossDesk"
    RMDir /r "$LOCALAPPDATA\CrossDesk"
  ${EndIf}
!macroend
