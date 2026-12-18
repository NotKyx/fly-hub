; Pasos propios del instalador de Fly Hub 4 (NSIS, Tauri 2).

; Estética de flylabs.cl: fondo teal oscuro y texto claro en la cabecera y en las páginas de
; bienvenida y final (las imágenes del marco Stacia se generan con scripts/installer-art.py).
!define MUI_BGCOLOR 06181E
!define MUI_TEXTCOLOR F3F8FC
!define MUI_HEADER_TRANSPARENT_TEXT
!define MUI_WELCOMEFINISHPAGE_BITMAP_NOSTRETCH

; Carpeta de este archivo: ahí están la interfaz propia del instalador y sus imágenes.
!define FLYHUB_UI_DIR "${__FILEDIR__}"

!define FLYHUB3_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\{B72AC5BE-0C6C-4B82-A195-89BE8FD529CC}_is1"

!macro FLYHUB_STOP_OWN_ENGINE
  ; Cierra Fly Hub y solo el OpenRGB que vive dentro de su carpeta (nunca otro OpenRGB del usuario).
  nsExec::Exec '"$SYSDIR\taskkill.exe" /F /IM FlyHub.exe'
  Pop $1
  ; El instalador es de 32 bits: su PowerShell no ve la ruta de procesos de 64 bits con
  ; Get-Process, así que se usa CIM (ExecutablePath), que sí la entrega.
  nsExec::Exec `"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Command "Get-CimInstance Win32_Process -Filter \"Name='OpenRGB.exe'\" | Where-Object { $$_.ExecutablePath -and $$_.ExecutablePath.StartsWith('$INSTDIR\engine\', 'OrdinalIgnoreCase') } | ForEach-Object { Stop-Process -Id $$_.ProcessId -Force }"`
  Pop $1
  Sleep 500
!macroend

; Archivos del motor OpenRGB 1.0rc3.1 (hasta Fly Hub 4.2.7) que la 1.1 ya no usa. El instalador solo
; copia encima, así que sin esto quedarían sueltos en la carpeta y ni el desinstalador los quitaría.
!macro FLYHUB_REMOVE_OLD_ENGINE_FILES
  Delete "$INSTDIR\engine\OpenRGB\Qt5Core.dll"
  Delete "$INSTDIR\engine\OpenRGB\Qt5Gui.dll"
  Delete "$INSTDIR\engine\OpenRGB\Qt5Widgets.dll"
  Delete "$INSTDIR\engine\OpenRGB\hidapi.dll"
  Delete "$INSTDIR\engine\OpenRGB\libEGL.dll"
  Delete "$INSTDIR\engine\OpenRGB\libGLESv2.dll"
  Delete "$INSTDIR\engine\OpenRGB\styles\qwindowsvistastyle.dll"
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro FLYHUB_STOP_OWN_ENGINE
  !insertmacro FLYHUB_REMOVE_OLD_ENGINE_FILES
  ; Lo que hay en esta carpeta se ejecuta como administrador. Fuera de Archivos de programa (por
  ; ejemplo F:\Fly Hub) Windows deja que cualquier usuario la modifique: se cierra antes de copiar.
  ; SYSTEM y Administradores: control total. Usuarios: leer y ejecutar. (SID: sirven en todo idioma.)
  ; Solo si es la carpeta propia de Fly Hub: nunca se cambian los permisos de una carpeta ajena.
  ${GetFileName} "$INSTDIR" $0
  ${If} $0 == "${PRODUCTNAME}"
    nsExec::Exec '"$SYSDIR\icacls.exe" "$INSTDIR" /inheritance:r /grant:r *S-1-5-18:(OI)(CI)F *S-1-5-32-544:(OI)(CI)F *S-1-5-32-545:(OI)(CI)RX /remove:g *S-1-5-11 *S-1-1-0 /Q'
    Pop $1
    ${If} $1 != 0
      DetailPrint "No se pudieron proteger los permisos de la carpeta ($1)."
    ${EndIf}
  ${EndIf}
  ; Fly Hub 3 y Fly Hub 4 no pueden controlar las luces a la vez: se cierra Fly Hub 3, se quita
  ; su tarea de inicio y se desinstala. Su configuración (%APPDATA%\RgbHub) no se borra, para
  ; que Fly Hub 4 pueda importarla.
  SetRegView 64
  ReadRegStr $0 HKLM "${FLYHUB3_KEY}" "UninstallString"
  ${If} $0 != ""
    DetailPrint "Cerrando y desinstalando Fly Hub 3..."
    nsExec::Exec '"$SYSDIR\taskkill.exe" /F /IM RGBHub.exe'
    Pop $1
    ; Fly Hub 3 abre su propio OpenRGB como servidor y este sigue vivo aunque se cierre la app.
    ; Solo se cierra ese (lanzado con --server-host), nunca un OpenRGB que el usuario abrió a mano.
    nsExec::Exec `"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Command "Get-CimInstance Win32_Process | Where-Object { $$_.Name -eq 'OpenRGB.exe' -and $$_.CommandLine -like '*--server-host*' } | ForEach-Object { Stop-Process -Id $$_.ProcessId -Force }"`
    Pop $1
    nsExec::Exec '"$SYSDIR\schtasks.exe" /Delete /TN "RGB Hub" /F'
    Pop $1
    ExecWait '$0 /VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
    ; El desinstalador de Inno Setup sigue en segundo plano: se espera hasta 60 s a que termine.
    StrCpy $2 0
    ${Do}
      ReadRegStr $1 HKLM "${FLYHUB3_KEY}" "UninstallString"
      ${If} $1 == ""
        ${Break}
      ${EndIf}
      IntOp $2 $2 + 1
      ${If} $2 > 60
        ${Break}
      ${EndIf}
      Sleep 1000
    ${Loop}
  ${EndIf}
  ; Fly Hub 4.0.0 se registró por error en la vista de 32 bits del registro. Se borra ese registro
  ; viejo: la instalación actual escribe el correcto (64 bits) en la misma carpeta.
  SetRegView 32
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}"
  DeleteRegKey HKLM "Software\${MANUFACTURER}\${PRODUCTNAME}"
  ; La plantilla de Tauri trabaja en la vista de 64 bits: se restaura antes de seguir.
  SetRegView 64
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Aplica las luces al iniciar sesión, con permisos de administrador y sin aviso de Windows.
  ; Fly Hub se cierra solo después, salvo que el efecto "Ola" necesite seguir animando.
  ; Al actualizar solo se renueva si ya existía: si la persona apagó "Iniciar con Windows", se respeta.
  StrCpy $1 0
  ${If} $UpdateMode = 1
    nsExec::Exec '"$SYSDIR\schtasks.exe" /Query /TN "Fly Hub"'
    Pop $1
  ${EndIf}
  ${If} $1 == 0
  nsExec::Exec '"$SYSDIR\schtasks.exe" /Create /TN "Fly Hub" /SC ONLOGON /DELAY 0000:10 /RL HIGHEST /TR "\"$INSTDIR\FlyHub.exe\" --boot" /F'
  Pop $1
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec '"$SYSDIR\schtasks.exe" /Delete /TN "Fly Hub" /F'
  Pop $1
  !insertmacro FLYHUB_STOP_OWN_ENGINE
  ; Instalador de PawnIO que pudo quedar de un intento interrumpido. PawnIO no se desinstala:
  ; otros programas pueden estar usándolo.
  RMDir /r "$INSTDIR\pawnio-setup"
!macroend
