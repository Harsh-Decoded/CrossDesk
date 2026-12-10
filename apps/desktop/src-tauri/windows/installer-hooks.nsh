; Registers CrossDeskService, which lets CrossDesk show and control the sign-in screen
; and UAC prompts during a remote session. It runs as LocalSystem.
; The firewall rule lets the service accept viewers at the sign-in screen, on private and
; work networks only. The service listens only if the owner switched that on (ADR-013).
; Also fetches Cisco's OpenH264 codec from Cisco (Cisco's licence forbids shipping it).

!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec '"$SYSDIR\sc.exe" stop CrossDeskService'
!macroend

!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec '"$SYSDIR\sc.exe" create CrossDeskService binPath= "\"$INSTDIR\crossdesk-service.exe\"" start= auto DisplayName= "CrossDesk Service"'
  nsExec::Exec '"$SYSDIR\sc.exe" config CrossDeskService binPath= "\"$INSTDIR\crossdesk-service.exe\"" start= auto'
  nsExec::Exec '"$SYSDIR\sc.exe" description CrossDeskService "Lets CrossDesk show and control the sign-in screen and UAC prompts during a remote session you allowed."'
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
