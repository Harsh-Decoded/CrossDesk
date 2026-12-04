; Registers CrossDeskService, which lets CrossDesk show and control the sign-in screen
; and UAC prompts during a remote session. It runs as LocalSystem.

!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec '"$SYSDIR\sc.exe" stop CrossDeskService'
!macroend

!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec '"$SYSDIR\sc.exe" create CrossDeskService binPath= "\"$INSTDIR\crossdesk-service.exe\"" start= auto DisplayName= "CrossDesk Service"'
  nsExec::Exec '"$SYSDIR\sc.exe" config CrossDeskService binPath= "\"$INSTDIR\crossdesk-service.exe\"" start= auto'
  nsExec::Exec '"$SYSDIR\sc.exe" description CrossDeskService "Lets CrossDesk show and control the sign-in screen and UAC prompts during a remote session you allowed."'
  nsExec::Exec '"$SYSDIR\sc.exe" start CrossDeskService'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec '"$SYSDIR\sc.exe" stop CrossDeskService'
  nsExec::Exec '"$SYSDIR\sc.exe" delete CrossDeskService'
!macroend
