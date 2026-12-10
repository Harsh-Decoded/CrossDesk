; Registers CrossDeskService, which lets CrossDesk show and control the sign-in screen
; and UAC prompts during a remote session. It runs as LocalSystem.
; Also fetches Cisco's OpenH264 codec from Cisco (Cisco's licence forbids shipping it).

!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec '"$SYSDIR\sc.exe" stop CrossDeskService'
!macroend

!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec '"$SYSDIR\sc.exe" create CrossDeskService binPath= "\"$INSTDIR\crossdesk-service.exe\"" start= auto DisplayName= "CrossDesk Service"'
  nsExec::Exec '"$SYSDIR\sc.exe" config CrossDeskService binPath= "\"$INSTDIR\crossdesk-service.exe\"" start= auto'
  nsExec::Exec '"$SYSDIR\sc.exe" description CrossDeskService "Lets CrossDesk show and control the sign-in screen and UAC prompts during a remote session you allowed."'
  nsExec::Exec '"$SYSDIR\sc.exe" start CrossDeskService'
  DetailPrint "Downloading the OpenH264 video codec from Cisco..."
  nsExec::Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --fetch-codec "$INSTDIR\codecs"'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec '"$SYSDIR\sc.exe" stop CrossDeskService'
  nsExec::Exec '"$SYSDIR\sc.exe" delete CrossDeskService'
  RMDir /r "$INSTDIR\codecs"
!macroend
