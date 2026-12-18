; Interfaz propia del instalador de Fly Hub, con la estética de flylabs.cl.
;
; - Ventana oscura (#06181E): barra de título del mismo color en Windows 11, sin la franja
;   blanca de botones ni el texto de marca de NSIS.
; - Panel izquierdo con el arte del marco Stacia en todas las páginas.
; - Páginas de bienvenida y final propias, con botones dibujados por Fly Hub.
; - Barra de progreso turquesa.
; Solo usa los plugins que trae NSIS (System y nsDialogs).

!include nsDialogs.nsh
!include WinMessages.nsh

!define FLY_INK F3F8FC
!define FLY_MUTED B1C7D0
!define FLY_FAINT 8AA6B1
!define FLY_BG 06181E
!define FLY_RAISE 183B47
!define FLY_TURQ 65DED5

Var FlyFontTitle
Var FlyFontBody
Var FlyFontSmall
Var FlyFontButton
Var FlyArtWidth
Var FlyPanelWidth
Var FlyPanelHeight
Var FlyShortcut
Var FlyShortcutBox

; ---------- Ventana ----------

!macro FLY_SKIN_WINDOW
  ; Barra de título oscura (Windows 10 1809+) y del color de Fly Labs (Windows 11).
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 20, *i 1, i 4)'
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 35, *i 0x001E1806, i 4)'
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 36, *i 0x00FCF8F3, i 4)'
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 34, *i 0x00D5DE65, i 4)'
  SetCtlColors $HWNDPARENT ${FLY_INK} ${FLY_BG}
  ; Sin texto de marca ni líneas separadoras de NSIS.
  !insertmacro FLY_HIDE 1028
  !insertmacro FLY_HIDE 1256
  !insertmacro FLY_HIDE 1035
  !insertmacro FLY_HIDE 1045
  CreateFont $FlyFontTitle "Segoe UI Semibold" 20 600
  CreateFont $FlyFontBody "Segoe UI" 10 400
  CreateFont $FlyFontSmall "Segoe UI" 9 400
  CreateFont $FlyFontButton "Segoe UI Semibold" 10 600
!macroend

!macro FLY_HIDE ID
  GetDlgItem $R9 $HWNDPARENT ${ID}
  ShowWindow $R9 ${SW_HIDE}
!macroend

!macro FLY_HIDE_NAV
  !insertmacro FLY_HIDE 1
  !insertmacro FLY_HIDE 2
  !insertmacro FLY_HIDE 3
!macroend

; Botones nativos en modo oscuro (uninstaller), tema "DarkMode_Explorer" de Windows.
!macro FLY_DARK_BUTTON ID
  GetDlgItem $R9 $HWNDPARENT ${ID}
  System::Call 'uxtheme::SetWindowTheme(p R9, w "DarkMode_Explorer", p 0)'
!macroend

Function FlyGuiInit
  InitPluginsDir
  !insertmacro FLY_SKIN_WINDOW
  StrCpy $FlyShortcut 1
  ; Sin la cabecera de MUI: el contenido ocupa toda la ventana.
  !insertmacro FLY_HIDE 1034
  !insertmacro FLY_HIDE 1037
  !insertmacro FLY_HIDE 1038
  !insertmacro FLY_HIDE 1039
  !insertmacro FLY_HIDE_NAV

  ; Tamaño útil de la ventana.
  System::Call '*(i,i,i,i) p .r9'
  System::Call 'user32::GetClientRect(p $HWNDPARENT, p r9)'
  System::Call '*$9(i,i,i .r7,i .r8)'
  System::Free $9
  ; Panel izquierdo con el arte (proporción 164:314), del tamaño exacto de la ventana.
  IntOp $FlyArtWidth $8 * 164
  IntOp $FlyArtWidth $FlyArtWidth / 314
  ${If} $8 > 600
    File "/oname=$PLUGINSDIR\flyhub-panel.bmp" "${FLYHUB_UI_DIR}\panel-l.bmp"
  ${ElseIf} $8 > 420
    File "/oname=$PLUGINSDIR\flyhub-panel.bmp" "${FLYHUB_UI_DIR}\panel-m.bmp"
  ${Else}
    File "/oname=$PLUGINSDIR\flyhub-panel.bmp" "${FLYHUB_UI_DIR}\panel-s.bmp"
  ${EndIf}
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "", i 0x5000000E, i 0, i 0, i $FlyArtWidth, i r8, p $HWNDPARENT, p 0, p 0, p 0) p .r5'
  System::Call 'user32::LoadImageW(p 0, w "$PLUGINSDIR\flyhub-panel.bmp", i 0, i $FlyArtWidth, i r8, i 0x2010) p .r4'
  SendMessage $5 0x172 0 $4

  ; Todas las páginas se dibujan a la derecha del arte.
  IntOp $FlyPanelWidth $7 - $FlyArtWidth
  StrCpy $FlyPanelHeight $8
  GetDlgItem $0 $HWNDPARENT 1018
  System::Call 'user32::SetWindowPos(p r0, p 0, i $FlyArtWidth, i 0, i $FlyPanelWidth, i $FlyPanelHeight, i 0x14)'
FunctionEnd

; ---------- Piezas de las páginas ----------

!macro FLY_TEXT X Y W H TEXT FONT COLOR
  ${NSD_CreateLabel} ${X} ${Y} ${W} ${H} "${TEXT}"
  Pop $R8
  SendMessage $R8 ${WM_SETFONT} ${FONT} 1
  SetCtlColors $R8 ${COLOR} transparent
!macroend

; Botón propio: texto centrado sobre un bloque de color. Enter y Esc siguen funcionando
; porque los botones nativos (ocultos) conservan su papel.
!macro FLY_BUTTON X Y W H TEXT FG BG CALLBACK
  ${NSD_CreateLabel} ${X} ${Y} ${W} ${H} "${TEXT}"
  Pop $R8
  ${NSD_AddStyle} $R8 ${SS_CENTER}|${SS_CENTERIMAGE}|${SS_NOTIFY}
  SendMessage $R8 ${WM_SETFONT} $FlyFontButton 1
  SetCtlColors $R8 ${FG} ${BG}
  ${NSD_OnClick} $R8 ${CALLBACK}
!macroend

!macro FLY_PAGE
  !insertmacro FLY_HIDE_NAV
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  SetCtlColors $0 ${FLY_INK} ${FLY_BG}
  ; Línea de acento turquesa y violeta, como en la web.
  ${NSD_CreateLabel} 8% 7% 14% 2u ""
  Pop $R8
  SetCtlColors $R8 "" ${FLY_TURQ}
  ${NSD_CreateLabel} 23% 7% 5% 2u ""
  Pop $R8
  SetCtlColors $R8 "" D4C6FF
!macroend

Function FlyNext
  SendMessage $HWNDPARENT 0x408 1 0
FunctionEnd

; Los clics de nsDialogs dejan el control en la pila: se saca antes de seguir.
Function FlyClickNext
  Pop $R7
  Call FlyNext
FunctionEnd

Function FlyClickCancel
  Pop $R7
  SendMessage $HWNDPARENT ${WM_COMMAND} 2 0
FunctionEnd

; ---------- Bienvenida ----------

Function FlyWelcome
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    Abort
  ${EndIf}
  !insertmacro FLY_PAGE
  !insertmacro FLY_TEXT 8% 12% 86% 22% "$(flyWelcomeTitle)" $FlyFontTitle ${FLY_INK}
  !insertmacro FLY_TEXT 8% 33% 84% 24% "$(flyWelcomeBody)" $FlyFontBody ${FLY_MUTED}
  ; Si está Fly Hub 3, se avisa que se reemplaza y que la configuración se conserva.
  SetRegView 64
  ReadRegStr $1 HKLM "${FLYHUB3_KEY}" "UninstallString"
  ${If} $1 != ""
    !insertmacro FLY_TEXT 8% 56% 84% 16% "$(flyWelcomeReplace)" $FlyFontBody ${FLY_TURQ}
  ${EndIf}
  !insertmacro FLY_TEXT 8% 74% 84% 8% "$(flyWelcomeDir) $INSTDIR" $FlyFontSmall ${FLY_FAINT}
  !insertmacro FLY_BUTTON 30% 86% 26% 9% "$(flyCancel)" ${FLY_INK} ${FLY_RAISE} FlyClickCancel
  !insertmacro FLY_BUTTON 59% 86% 33% 9% "$(flyInstall)" ${FLY_BG} ${FLY_TURQ} FlyClickNext
  nsDialogs::Show
FunctionEnd

; ---------- Instalación ----------

Function FlyInstShow
  !insertmacro FLY_HIDE_NAV
  FindWindow $0 "#32770" "" $HWNDPARENT
  SetCtlColors $0 ${FLY_INK} ${FLY_BG}
  ; Sin la lista de detalles: título, estado y barra de progreso.
  GetDlgItem $1 $0 1016
  ShowWindow $1 ${SW_HIDE}
  GetDlgItem $1 $0 1027
  ShowWindow $1 ${SW_HIDE}

  IntOp $2 $FlyPanelWidth * 8
  IntOp $2 $2 / 100
  IntOp $3 $FlyPanelWidth * 84
  IntOp $3 $3 / 100
  IntOp $4 $FlyPanelHeight * 12
  IntOp $4 $4 / 100
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "$(flyInstalling)", i 0x50000000, i r2, i r4, i r3, i 60, p r0, p 0, p 0, p 0) p .r5'
  SendMessage $5 ${WM_SETFONT} $FlyFontTitle 1
  SetCtlColors $5 ${FLY_INK} ${FLY_BG}

  GetDlgItem $1 $0 1006
  IntOp $4 $FlyPanelHeight * 48
  IntOp $4 $4 / 100
  System::Call 'user32::SetWindowPos(p r1, p 0, i r2, i r4, i r3, i 22, i 0x14)'
  SendMessage $1 ${WM_SETFONT} $FlyFontSmall 1
  ; Fondo sólido: con fondo transparente el texto que cambia se superpone.
  SetCtlColors $1 ${FLY_MUTED} ${FLY_BG}

  GetDlgItem $1 $0 1004
  IntOp $4 $FlyPanelHeight * 56
  IntOp $4 $4 / 100
  System::Call 'user32::SetWindowPos(p r1, p 0, i r2, i r4, i r3, i 6, i 0x14)'
  ; Sin tema de Windows para poder pintarla: turquesa sobre la superficie oscura, continua.
  System::Call 'uxtheme::SetWindowTheme(p r1, w "", w "")'
  System::Call 'user32::GetWindowLongW(p r1, i -16) i .r6'
  IntOp $6 $6 | 1
  System::Call 'user32::SetWindowLongW(p r1, i -16, i r6)'
  SendMessage $1 0x409 0 0x00D5DE65
  SendMessage $1 0x2001 0 0x002F250C
FunctionEnd

; ---------- Final ----------

Function FlyFinish
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    Abort
  ${EndIf}
  !insertmacro FLY_PAGE
  !insertmacro FLY_TEXT 8% 12% 86% 22% "$(flyDoneTitle)" $FlyFontTitle ${FLY_INK}
  !insertmacro FLY_TEXT 8% 33% 84% 24% "$(flyDoneBody)" $FlyFontBody ${FLY_MUTED}

  ; Interruptor propio para el acceso directo del escritorio.
  ${NSD_CreateLabel} 8% 62% 12u 12u ""
  Pop $FlyShortcutBox
  ${NSD_AddStyle} $FlyShortcutBox ${SS_CENTER}|${SS_CENTERIMAGE}|${SS_NOTIFY}
  SendMessage $FlyShortcutBox ${WM_SETFONT} $FlyFontButton 1
  ${NSD_OnClick} $FlyShortcutBox FlyToggleShortcut
  ${NSD_CreateLabel} 15% 62% 78% 12u "$(createDesktop)"
  Pop $R8
  ${NSD_AddStyle} $R8 ${SS_CENTERIMAGE}|${SS_NOTIFY}
  SendMessage $R8 ${WM_SETFONT} $FlyFontBody 1
  SetCtlColors $R8 ${FLY_INK} transparent
  ${NSD_OnClick} $R8 FlyToggleShortcut
  Call FlyPaintShortcut

  !insertmacro FLY_BUTTON 30% 86% 26% 9% "$(flyClose)" ${FLY_INK} ${FLY_RAISE} FlyFinishClose
  !insertmacro FLY_BUTTON 59% 86% 33% 9% "$(flyOpen)" ${FLY_BG} ${FLY_TURQ} FlyFinishOpen
  nsDialogs::Show
FunctionEnd

Function FlyToggleShortcut
  Pop $R7
  IntOp $FlyShortcut $FlyShortcut ^ 1
  Call FlyPaintShortcut
FunctionEnd

Function FlyPaintShortcut
  ${If} $FlyShortcut = 1
    SetCtlColors $FlyShortcutBox ${FLY_BG} ${FLY_TURQ}
    SendMessage $FlyShortcutBox ${WM_SETTEXT} 0 "STR:✓"
  ${Else}
    SetCtlColors $FlyShortcutBox ${FLY_INK} ${FLY_RAISE}
    SendMessage $FlyShortcutBox ${WM_SETTEXT} 0 "STR:"
  ${EndIf}
  System::Call 'user32::InvalidateRect(p $FlyShortcutBox, p 0, i 1)'
FunctionEnd

Function FlyFinishOpen
  Pop $R7
  ${If} $FlyShortcut = 1
    Call CreateOrUpdateDesktopShortcut
  ${EndIf}
  Call RunMainBinary
  Call FlyNext
FunctionEnd

Function FlyFinishClose
  Pop $R7
  ${If} $FlyShortcut = 1
    Call CreateOrUpdateDesktopShortcut
  ${EndIf}
  Call FlyNext
FunctionEnd

; ---------- Desinstalador: mismas páginas de MUI, con la piel oscura ----------

; Pinta un diálogo y sus controles con los colores de Fly Labs.
!macro FLY_SKIN_CHILDREN UN
Function ${UN}FlySkinChildren
  Exch $0
  Push $1
  Push $2
  SetCtlColors $0 ${FLY_INK} ${FLY_BG}
  StrCpy $1 0
  ${Do}
    FindWindow $1 "" "" $0 $1
    ${If} $1 = 0
      ${Break}
    ${EndIf}
    System::Call 'user32::GetClassNameW(p r1, w .r2, i 64)'
    ${If} $2 == "Button"
      ; Casillas: sin tema, para que el texto use el color claro.
      System::Call 'uxtheme::SetWindowTheme(p r1, w "", w "")'
      SetCtlColors $1 ${FLY_INK} ${FLY_BG}
    ${ElseIf} $2 == "Edit"
      SetCtlColors $1 ${FLY_INK} 0C252F
    ${ElseIf} $2 == "SysListView32"
      SendMessage $1 0x1001 0 0x002F250C
      SendMessage $1 0x1026 0 0x002F250C
      SendMessage $1 0x1024 0 0x00FCF8F3
    ${ElseIf} $2 == "msctls_progress32"
      System::Call 'uxtheme::SetWindowTheme(p r1, w "", w "")'
      SendMessage $1 0x409 0 0x00D5DE65
      SendMessage $1 0x2001 0 0x002F250C
    ${Else}
      SetCtlColors $1 ${FLY_INK} transparent
    ${EndIf}
  ${Loop}
  Pop $2
  Pop $1
  Pop $0
FunctionEnd
!macroend
!insertmacro FLY_SKIN_CHILDREN "un."

Function un.FlyGuiInit
  !insertmacro FLY_SKIN_WINDOW
  !insertmacro FLY_DARK_BUTTON 1
  !insertmacro FLY_DARK_BUTTON 2
  !insertmacro FLY_DARK_BUTTON 3
FunctionEnd

Function un.FlyConfirmShow
  Call un.ConfirmShow
  FindWindow $0 "#32770" "" $HWNDPARENT
  Push $0
  Call un.FlySkinChildren
FunctionEnd

Function un.FlyInstShow
  FindWindow $0 "#32770" "" $HWNDPARENT
  Push $0
  Call un.FlySkinChildren
FunctionEnd

; ---------- Textos ----------

LangString flyWelcomeTitle ${LANG_SPANISH} "Instalar Fly Hub"
LangString flyWelcomeTitle ${LANG_ENGLISH} "Install Fly Hub"
LangString flyWelcomeBody ${LANG_SPANISH} "Controla la iluminación RGB de tu PC desde un solo lugar: memoria, placa base y tarjeta gráfica."
LangString flyWelcomeBody ${LANG_ENGLISH} "Control your PC's RGB lighting from one place: memory, motherboard and graphics card."
LangString flyWelcomeReplace ${LANG_SPANISH} "Fly Hub 3 se reemplazará. Tus colores se conservan y podrás importarlos al abrir Fly Hub."
LangString flyWelcomeReplace ${LANG_ENGLISH} "Fly Hub 3 will be replaced. Your colors are kept and you can import them when Fly Hub opens."
LangString flyWelcomeDir ${LANG_SPANISH} "Se instalará en"
LangString flyWelcomeDir ${LANG_ENGLISH} "Install location:"
LangString flyInstall ${LANG_SPANISH} "Instalar"
LangString flyInstall ${LANG_ENGLISH} "Install"
LangString flyCancel ${LANG_SPANISH} "Cancelar"
LangString flyCancel ${LANG_ENGLISH} "Cancel"
LangString flyInstalling ${LANG_SPANISH} "Instalando Fly Hub"
LangString flyInstalling ${LANG_ENGLISH} "Installing Fly Hub"
LangString flyDoneTitle ${LANG_SPANISH} "Fly Hub está listo"
LangString flyDoneTitle ${LANG_ENGLISH} "Fly Hub is ready"
LangString flyDoneBody ${LANG_SPANISH} "Tus luces se aplicarán solas cada vez que enciendas el PC."
LangString flyDoneBody ${LANG_ENGLISH} "Your lighting will be applied automatically every time you start your PC."
LangString flyOpen ${LANG_SPANISH} "Abrir Fly Hub"
LangString flyOpen ${LANG_ENGLISH} "Open Fly Hub"
LangString flyClose ${LANG_SPANISH} "Cerrar"
LangString flyClose ${LANG_ENGLISH} "Close"
