; Interfaz propia del instalador de Fly Hub.
;
; - Ventana de 760 x 460 (a la escala de la pantalla), del color de Fly Hub.
; - A la izquierda, cuatro módulos de RAM: se encienden de abajo arriba al abrir el instalador
;   y, al instalar, siguen el avance. Cada cuadro mezcla el panel apagado y el encendido
;   con un borde difuminado. Las imágenes y las letras salen de scripts/installer-art.py.
; - Páginas de bienvenida y final propias; los botones cambian al pasar el ratón.
;   Enter y Esc siguen funcionando porque los botones nativos (ocultos) conservan su papel.
; Solo usa los plugins que trae NSIS (System y nsDialogs).

!include nsDialogs.nsh
!include WinMessages.nsh

!define FLY_INK F3F8FC
!define FLY_MUTED B1C7D0
!define FLY_FAINT 8AA6B1
!define FLY_BG 06181E
!define FLY_RAISE 183B47
!define FLY_TURQ 65DED5
!define FLY_ART_W 300
!define FLY_ART_H 460
!define FLY_WIN_W 760

Var FlyScale      ; 100, 125, 150 o 200
Var FlyFontTitle
Var FlyFontBody
Var FlyFontSmall
Var FlyFontButton
Var FlyPanel      ; control que muestra el panel
Var FlyFrame      ; imagen del cuadro actual
Var FlyDc         ; aquí se dibuja el cuadro
Var FlyDcOff
Var FlyDcOn
Var FlyLevel      ; cuánto está encendido, de 0 a 1000
Var FlyBar        ; barra de NSIS, oculta: solo se lee su avance
Var FlyFill
Var FlyPercent
Var FlyHover      ; botón que está bajo el ratón
Var FlyMain
Var FlySide
Var FlyMainText
Var FlySideText
Var FlyShortcut
Var FlyShortcutBox

; ---------- Ventana ----------

!macro FLY_SKIN_WINDOW
  ; Barra de título oscura (Windows 10 1809+) y del color de Fly Hub (Windows 11).
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 20, *i 1, i 4)'
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 35, *i 0x001E1806, i 4)'
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 36, *i 0x00FCF8F3, i 4)'
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 34, *i 0x002F250C, i 4)'
  SetCtlColors $HWNDPARENT ${FLY_INK} ${FLY_BG}
  ; Sin texto de marca ni líneas separadoras de NSIS.
  !insertmacro FLY_HIDE 1028
  !insertmacro FLY_HIDE 1256
  !insertmacro FLY_HIDE 1035
  !insertmacro FLY_HIDE 1045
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

; Medida de diseño (al 100 %) a píxeles de esta pantalla.
!macro FLY_PX OUT VALUE
  IntOp ${OUT} ${VALUE} * $FlyScale
  IntOp ${OUT} ${OUT} / 100
!macroend

!macro FLY_FONT OUT FACE SIZE
  !insertmacro FLY_PX $R9 ${SIZE}
  System::Call 'gdi32::CreateFontW(i -$R9, i 0, i 0, i 0, i 400, i 0, i 0, i 0, i 1, i 0, i 0, i 5, i 0, w "${FACE}") p .R9'
  StrCpy ${OUT} $R9
!macroend

!macro FLY_ART SCALE
  File "${FLYHUB_UI_DIR}\art\${SCALE}\*.bmp"
!macroend

; Imagen del panel izquierdo; deja el control en $R9.
!macro FLY_PICTURE NAME X Y W H
  !insertmacro FLY_PX $R1 ${X}
  !insertmacro FLY_PX $R2 ${Y}
  !insertmacro FLY_PX $R3 ${W}
  !insertmacro FLY_PX $R4 ${H}
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "", i 0x5400000E, i R1, i R2, i R3, i R4, p $HWNDPARENT, p 0, p 0, p 0) p .R9'
  System::Call 'user32::LoadImageW(p 0, w "$PLUGINSDIR\${NAME}.bmp", i 0, i 0, i 0, i 0x10) p .R8'
  SendMessage $R9 ${STM_SETIMAGE} 0 $R8
!macroend

!macro FLY_SOURCE DC NAME
  System::Call 'gdi32::CreateCompatibleDC(p 0) p .s'
  Pop ${DC}
  System::Call 'user32::LoadImageW(p 0, w "$PLUGINSDIR\${NAME}.bmp", i 0, i 0, i 0, i 0x10) p .R8'
  System::Call 'gdi32::SelectObject(p ${DC}, p R8)'
!macroend

Function FlyGuiInit
  InitPluginsDir
  StrCpy $FlyShortcut 1
  !insertmacro FLY_SKIN_WINDOW
  ; Sin la cabecera de MUI: el contenido ocupa toda la ventana.
  !insertmacro FLY_HIDE 1034
  !insertmacro FLY_HIDE 1036
  !insertmacro FLY_HIDE 1037
  !insertmacro FLY_HIDE 1038
  !insertmacro FLY_HIDE 1039
  !insertmacro FLY_HIDE 1046 ; imagen de cabecera: sin esto asoma el logo de NSIS
  !insertmacro FLY_HIDE_NAV

  ; Escala de la pantalla: se usa la más cercana de las que hay dibujadas, sin pasarse.
  System::Call 'user32::GetDC(p 0) p .r0'
  System::Call 'gdi32::GetDeviceCaps(p r0, i 88) i .r1'
  System::Call 'user32::ReleaseDC(p 0, p r0)'
  SetOutPath $PLUGINSDIR
  ${If} $1 >= 192
    StrCpy $FlyScale 200
    !insertmacro FLY_ART 200
  ${ElseIf} $1 >= 144
    StrCpy $FlyScale 150
    !insertmacro FLY_ART 150
  ${ElseIf} $1 >= 120
    StrCpy $FlyScale 125
    !insertmacro FLY_ART 125
  ${Else}
    StrCpy $FlyScale 100
    !insertmacro FLY_ART 100
  ${EndIf}
  File "${FLYHUB_UI_DIR}\art\*.ttf"
  SetOutPath $TEMP ; la carpeta de trabajo no puede ser la que se borra al salir
  ; Solo para este programa (FR_PRIVATE): no se instala en Windows.
  System::Call 'gdi32::AddFontResourceExW(w "$PLUGINSDIR\texto.ttf", i 0x10, p 0)'
  System::Call 'gdi32::AddFontResourceExW(w "$PLUGINSDIR\titulo.ttf", i 0x10, p 0)'
  !insertmacro FLY_FONT $FlyFontTitle "Fly Hub Titulo" 32
  !insertmacro FLY_FONT $FlyFontBody "Fly Hub Texto" 16
  !insertmacro FLY_FONT $FlyFontSmall "Fly Hub Texto" 14
  !insertmacro FLY_FONT $FlyFontButton "Fly Hub Titulo" 15

  ; Ventana a la medida del diseño y centrada en la pantalla.
  !insertmacro FLY_PX $R1 ${FLY_WIN_W}
  !insertmacro FLY_PX $R2 ${FLY_ART_H}
  System::Call '*(i 0, i 0, i R1, i R2) p .r9'
  System::Call 'user32::GetWindowLongW(p $HWNDPARENT, i -16) i .r3'
  System::Call 'user32::GetWindowLongW(p $HWNDPARENT, i -20) i .r4'
  System::Call 'user32::AdjustWindowRectEx(p r9, i r3, i 0, i r4)'
  System::Call '*$9(i .r5, i .r6, i .r7, i .r8)'
  System::Free $9
  IntOp $7 $7 - $5
  IntOp $8 $8 - $6
  System::Call 'user32::GetSystemMetrics(i 0) i .r5'
  System::Call 'user32::GetSystemMetrics(i 1) i .r6'
  IntOp $5 $5 - $7
  IntOp $5 $5 / 2
  IntOp $6 $6 - $8
  IntOp $6 $6 / 2
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i r5, i r6, i r7, i r8, i 0x14)'

  !insertmacro FLY_PICTURE off 0 0 ${FLY_ART_W} ${FLY_ART_H}
  StrCpy $FlyPanel $R9
  StrCpy $FlyFrame $R8
  System::Call 'gdi32::CreateCompatibleDC(p 0) p .s'
  Pop $FlyDc
  !insertmacro FLY_SOURCE $FlyDcOff off
  !insertmacro FLY_SOURCE $FlyDcOn on
  System::Call 'winmm::timeBeginPeriod(i 1)'
  StrCpy $FlyLevel 0

  ; Las páginas se dibujan a la derecha del panel.
  !insertmacro FLY_PX $R1 ${FLY_ART_W}
  !insertmacro FLY_PX $R2 ${FLY_ART_H}
  !insertmacro FLY_PX $R3 460
  GetDlgItem $0 $HWNDPARENT 1018
  System::Call 'user32::SetWindowPos(p r0, p 0, i R1, i 0, i R3, i R2, i 0x14)'
FunctionEnd

; Dibuja el panel según $FlyLevel: apagado arriba, encendido abajo y, entre los dos, una franja
; de 40 pasos en la que uno se funde con el otro.
Function FlyLight
  Push $R0
  Push $R1
  Push $R2
  Push $R3
  Push $R4
  Push $R5
  Push $R6
  !insertmacro FLY_PX $R1 ${FLY_ART_W}
  !insertmacro FLY_PX $R2 ${FLY_ART_H}
  !insertmacro FLY_PX $R4 3 ; alto de cada paso
  IntOp $R5 $R4 * 40
  ; La franja va de quedar entera por debajo del panel a quedar entera por encima.
  IntOp $R3 1000 - $FlyLevel
  IntOp $R0 $R2 + $R5
  IntOp $R3 $R3 * $R0
  IntOp $R3 $R3 / 1000
  IntOp $R3 $R3 - $R5
  System::Call 'gdi32::SelectObject(p $FlyDc, p $FlyFrame) p .R6'
  System::Call 'gdi32::BitBlt(p $FlyDc, i 0, i 0, i R1, i R2, p $FlyDcOff, i 0, i 0, i 0xCC0020)'
  ${For} $R0 1 40
    ${If} $R3 >= 0
    ${AndIf} $R3 < $R2
      IntOp $R5 $R0 * $R0 ; arranca suave
      IntOp $R5 $R5 * 255
      IntOp $R5 $R5 / 1600
      IntOp $R5 $R5 << 16
      System::Call 'msimg32::AlphaBlend(p $FlyDc, i 0, i R3, i R1, i R4, p $FlyDcOn, i 0, i R3, i R1, i R4, i R5)'
    ${EndIf}
    IntOp $R3 $R3 + $R4
  ${Next}
  ${If} $R3 < 0
    StrCpy $R3 0
  ${EndIf}
  IntOp $R5 $R2 - $R3
  ${If} $R5 > 0
    System::Call 'gdi32::BitBlt(p $FlyDc, i 0, i R3, i R1, i R5, p $FlyDcOn, i 0, i R3, i 0xCC0020)'
  ${EndIf}
  System::Call 'gdi32::SelectObject(p $FlyDc, p R6)'
  System::Call 'user32::InvalidateRect(p $FlyPanel, p 0, i 0)'
  System::Call 'user32::UpdateWindow(p $FlyPanel)'
  Pop $R6
  Pop $R5
  Pop $R4
  Pop $R3
  Pop $R2
  Pop $R1
  Pop $R0
FunctionEnd

; Se llama durante la instalación, después de copiar cada archivo. Si el avance dio un salto,
; lo recorre en unos pocos cuadros en vez de mostrarlo de golpe.
Function FlyAdvance
  ${If} ${Silent}
    Return
  ${EndIf}
  Push $R0
  Push $R1
  Push $R2
  Push $R3
  SendMessage $FlyBar ${PBM_GETPOS} 0 0 $R0
  IntOp $R0 $R0 / 30 ; NSIS cuenta hasta 30000
  ${For} $R3 1 14
    IntOp $R1 $R0 - $FlyLevel
    ${If} $R1 < 6
    ${OrIf} $R0 > 1000
      ${Break}
    ${EndIf}
    IntOp $R1 $R1 / 5
    IntOp $R1 $R1 + 1
    IntOp $FlyLevel $FlyLevel + $R1
    Call FlyLight
    !insertmacro FLY_PX $R1 380
    IntOp $R1 $R1 * $FlyLevel
    IntOp $R1 $R1 / 1000
    !insertmacro FLY_PX $R2 6
    System::Call 'user32::SetWindowPos(p $FlyFill, p 0, i 0, i 0, i R1, i R2, i 0x16)'
    IntOp $R1 $FlyLevel / 10
    SendMessage $FlyPercent ${WM_SETTEXT} 0 "STR:$R1 %"
    Sleep 10
  ${Next}
  Pop $R3
  Pop $R2
  Pop $R1
  Pop $R0
FunctionEnd

; ---------- Piezas de las páginas ----------

; Medidas de diseño dentro de la página (460 x 460).
!macro FLY_LABEL X Y W H TEXT FONT COLOR
  !insertmacro FLY_PX $R1 ${X}
  !insertmacro FLY_PX $R2 ${Y}
  !insertmacro FLY_PX $R3 ${W}
  !insertmacro FLY_PX $R4 ${H}
  ${NSD_CreateLabel} $R1 $R2 $R3 $R4 "${TEXT}"
  Pop $R8
  ; Sin el estilo transparente de nsDialogs: con él, Windows retrasa el texto mientras algo se anima.
  System::Call 'user32::SetWindowLongW(p R8, i -20, i 0)'
  SendMessage $R8 ${WM_SETFONT} ${FONT} 1
  SetCtlColors $R8 ${COLOR} ${FLY_BG}
!macroend

!macro FLY_BUTTON VAR X W CALLBACK
  !insertmacro FLY_PX $R1 ${X}
  !insertmacro FLY_PX $R2 380
  !insertmacro FLY_PX $R3 ${W}
  !insertmacro FLY_PX $R4 44
  ${NSD_CreateBitmap} $R1 $R2 $R3 $R4 ""
  Pop ${VAR}
  ${NSD_OnClick} ${VAR} ${CALLBACK}
!macroend

; Pone en un botón su imagen con el texto encima: imagen, control, texto y color en la pila.
Function FlyFace
  Exch $R4 ; color
  Exch
  Exch $R3 ; texto
  Exch 2
  Exch $R2 ; control
  Exch 3
  Exch $R1 ; imagen
  Push $R5
  Push $R6
  Push $R7
  Push $R8
  System::Call 'user32::LoadImageW(p 0, w "$PLUGINSDIR\$R1.bmp", i 0, i 0, i 0, i 0x10) p .R5'
  System::Call 'gdi32::CreateCompatibleDC(p 0) p .R6'
  System::Call 'gdi32::SelectObject(p R6, p R5) p .R7'
  System::Call 'gdi32::SelectObject(p R6, p $FlyFontButton)'
  System::Call 'gdi32::SetBkMode(p R6, i 1)'
  System::Call 'gdi32::SetTextColor(p R6, i R4)'
  System::Call '*(i, i, i, i) p .R8'
  System::Call 'user32::GetClientRect(p R2, p R8)'
  System::Call 'user32::DrawTextW(p R6, w R3, i -1, p R8, i 0x825)'
  System::Free $R8
  System::Call 'gdi32::SelectObject(p R6, p R7)'
  System::Call 'gdi32::DeleteDC(p R6)'
  SendMessage $R2 ${STM_SETIMAGE} 0 $R5 $R6
  ${If} $R6 <> 0
    System::Call 'gdi32::DeleteObject(p R6)'
  ${EndIf}
  Pop $R8
  Pop $R7
  Pop $R6
  Pop $R5
  Pop $R1
  Pop $R4
  Pop $R3
  Pop $R2
FunctionEnd

Function FlyFaces
  StrCpy $R1 main
  ${If} $FlyHover = $FlyMain
    StrCpy $R1 main-hover
  ${EndIf}
  Push $R1
  Push $FlyMain
  Push $FlyMainText
  Push 0x001E1806
  Call FlyFace
  StrCpy $R1 side
  ${If} $FlyHover = $FlySide
    StrCpy $R1 side-hover
  ${EndIf}
  Push $R1
  Push $FlySide
  Push $FlySideText
  Push 0x00FCF8F3
  Call FlyFace
FunctionEnd

; Mientras hay una página propia: enciende el panel y resalta el botón bajo el ratón.
Function FlyTick
  ${If} $FlyLevel < 1000
    ; Rápido al principio y frenando al llegar: algo más de medio segundo.
    IntOp $1 1000 - $FlyLevel
    IntOp $1 $1 / 8
    IntOp $FlyLevel $FlyLevel + $1
    IntOp $FlyLevel $FlyLevel + 4
    ${If} $FlyLevel > 1000
      StrCpy $FlyLevel 1000
    ${EndIf}
    Call FlyLight
  ${EndIf}
  System::Call '*(i, i) p .r9'
  System::Call 'user32::GetCursorPos(p r9)'
  System::Call '*$9(i .r1, i .r2)'
  System::Free $9
  System::Call 'user32::WindowFromPoint(i r1, i r2) p .r3'
  ${If} $3 <> $FlyMain
  ${AndIf} $3 <> $FlySide
    StrCpy $3 0
  ${EndIf}
  ${If} $3 <> $FlyHover
    StrCpy $FlyHover $3
    Call FlyFaces
  ${EndIf}
FunctionEnd

!macro FLY_PAGE
  !insertmacro FLY_HIDE_NAV
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  SetCtlColors $0 ${FLY_INK} ${FLY_BG}
  ${NSD_CreateBitmap} 0 0 0 0 ""
  Pop $R7
  !insertmacro FLY_PX $R1 36
  !insertmacro FLY_PX $R2 44
  !insertmacro FLY_PX $R3 52
  System::Call 'user32::SetWindowPos(p R7, p 0, i R1, i R2, i R3, i R3, i 0x14)'
  System::Call 'user32::LoadImageW(p 0, w "$PLUGINSDIR\logo.bmp", i 0, i 0, i 0, i 0x10) p .R8'
  SendMessage $R7 ${STM_SETIMAGE} 0 $R8
!macroend

!macro FLY_SHOW MAIN SIDE
  StrCpy $FlyMainText "${MAIN}"
  StrCpy $FlySideText "${SIDE}"
  StrCpy $FlyHover 0
  Call FlyFaces
  ${NSD_CreateTimer} FlyTick 15
  nsDialogs::Show
  ${NSD_KillTimer} FlyTick
!macroend

Function FlyNext
  ${NSD_KillTimer} FlyTick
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
  !insertmacro FLY_LABEL 36 116 400 50 "$(flyWelcomeTitle)" $FlyFontTitle ${FLY_INK}
  !insertmacro FLY_LABEL 36 172 380 50 "$(flyWelcomeBody)" $FlyFontBody ${FLY_MUTED}
  ; Si está Fly Hub 3, se avisa que se reemplaza y que la configuración se conserva.
  SetRegView 64
  ReadRegStr $1 HKLM "${FLYHUB3_KEY}" "UninstallString"
  ${If} $1 != ""
    !insertmacro FLY_LABEL 36 236 380 50 "$(flyWelcomeReplace)" $FlyFontBody ${FLY_TURQ}
  ${EndIf}
  !insertmacro FLY_LABEL 36 312 380 20 "$(flyWelcomeDir)" $FlyFontSmall ${FLY_FAINT}
  !insertmacro FLY_LABEL 36 332 380 20 "$INSTDIR" $FlyFontSmall ${FLY_MUTED}
  ${NSD_AddStyle} $R8 0x8000 ; una ruta larga se corta con puntos suspensivos
  !insertmacro FLY_BUTTON $FlyMain 36 168 FlyClickNext
  !insertmacro FLY_BUTTON $FlySide 216 116 FlyClickCancel
  !insertmacro FLY_SHOW "$(flyInstall)" "$(flyCancel)"
FunctionEnd

; ---------- Instalación ----------

!macro FLY_STATIC Y W H TEXT FONT COLOR
  !insertmacro FLY_PX $R1 36
  !insertmacro FLY_PX $R2 ${Y}
  !insertmacro FLY_PX $R3 ${W}
  !insertmacro FLY_PX $R4 ${H}
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "${TEXT}", i 0x54000000, i R1, i R2, i R3, i R4, p r0, p 0, p 0, p 0) p .R8'
  SendMessage $R8 ${WM_SETFONT} ${FONT} 1
  SetCtlColors $R8 ${COLOR} ${FLY_BG}
!macroend

Function FlyInstShow
  !insertmacro FLY_HIDE_NAV
  FindWindow $0 "#32770" "" $HWNDPARENT
  SetCtlColors $0 ${FLY_INK} ${FLY_BG}
  ; Sin la lista de detalles: título, avance, estado y barra.
  GetDlgItem $1 $0 1016
  ShowWindow $1 ${SW_HIDE}
  GetDlgItem $1 $0 1027
  ShowWindow $1 ${SW_HIDE}
  !insertmacro FLY_PX $R3 460
  !insertmacro FLY_PX $R4 ${FLY_ART_H}
  !insertmacro FLY_PX $R1 ${FLY_ART_W}
  System::Call 'user32::SetWindowPos(p r0, p 0, i R1, i 0, i R3, i R4, i 0x14)'

  !insertmacro FLY_STATIC 116 400 50 "$(flyInstalling)" $FlyFontTitle ${FLY_INK}
  !insertmacro FLY_STATIC 172 380 26 "$(flyInstallingBody)" $FlyFontBody ${FLY_MUTED}
  !insertmacro FLY_STATIC 262 200 50 "0 %" $FlyFontTitle ${FLY_TURQ}
  StrCpy $FlyPercent $R8

  ; Barra propia: la de NSIS avanza a saltos, así que se oculta y solo se lee.
  GetDlgItem $FlyBar $0 1004
  ShowWindow $FlyBar ${SW_HIDE}
  !insertmacro FLY_STATIC 318 380 6 "" $FlyFontSmall ${FLY_INK}
  SetCtlColors $R8 "" 0C252F
  !insertmacro FLY_STATIC 318 0 6 "" $FlyFontSmall ${FLY_INK}
  StrCpy $FlyFill $R8
  SetCtlColors $FlyFill "" ${FLY_TURQ}
  System::Call 'user32::SetWindowPos(p $FlyFill, p 0, i 0, i 0, i 0, i 0, i 0x13)' ; encima del fondo

  GetDlgItem $1 $0 1006
  !insertmacro FLY_PX $R2 336
  !insertmacro FLY_PX $R4 20
  System::Call 'user32::SetWindowPos(p r1, p 0, i R1, i R2, i R3, i R4, i 0x14)'
  SendMessage $1 ${WM_SETFONT} $FlyFontSmall 1
  ; Fondo sólido: con fondo transparente el texto que cambia se superpone.
  SetCtlColors $1 ${FLY_FAINT} ${FLY_BG}

  StrCpy $FlyLevel 0
  Call FlyLight
FunctionEnd

; ---------- Final ----------

Function FlyFinish
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    Abort
  ${EndIf}
  !insertmacro FLY_PAGE
  !insertmacro FLY_LABEL 36 116 400 50 "$(flyDoneTitle)" $FlyFontTitle ${FLY_INK}
  !insertmacro FLY_LABEL 36 172 380 50 "$(flyDoneBody)" $FlyFontBody ${FLY_MUTED}

  ; Casilla del acceso directo: responde en el dibujo y en el texto.
  !insertmacro FLY_PX $R1 36
  !insertmacro FLY_PX $R2 320
  !insertmacro FLY_PX $R3 20
  ${NSD_CreateBitmap} $R1 $R2 $R3 $R3 ""
  Pop $FlyShortcutBox
  ${NSD_OnClick} $FlyShortcutBox FlyToggleShortcut
  !insertmacro FLY_LABEL 66 316 350 28 "$(createDesktop)" $FlyFontBody ${FLY_INK}
  ${NSD_AddStyle} $R8 ${SS_CENTERIMAGE}|${SS_NOTIFY}
  ${NSD_OnClick} $R8 FlyToggleShortcut
  Call FlyPaintShortcut

  !insertmacro FLY_BUTTON $FlyMain 36 168 FlyFinishOpen
  !insertmacro FLY_BUTTON $FlySide 216 116 FlyFinishClose
  !insertmacro FLY_SHOW "$(flyOpen)" "$(flyClose)"
FunctionEnd

Function FlyToggleShortcut
  Pop $R7
  IntOp $FlyShortcut $FlyShortcut ^ 1
  Call FlyPaintShortcut
FunctionEnd

Function FlyPaintShortcut
  StrCpy $R1 check-off
  ${If} $FlyShortcut = 1
    StrCpy $R1 check-on
  ${EndIf}
  System::Call 'user32::LoadImageW(p 0, w "$PLUGINSDIR\$R1.bmp", i 0, i 0, i 0, i 0x10) p .R8'
  SendMessage $FlyShortcutBox ${STM_SETIMAGE} 0 $R8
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
LangString flyWelcomeBody ${LANG_SPANISH} "Las luces de tu memoria, placa base, tarjeta gráfica y teclado, desde un solo lugar."
LangString flyWelcomeBody ${LANG_ENGLISH} "The lights on your memory, motherboard, graphics card and keyboard, from one place."
LangString flyWelcomeReplace ${LANG_SPANISH} "Fly Hub 3 se reemplazará. Tus colores se conservan y podrás importarlos al abrir Fly Hub."
LangString flyWelcomeReplace ${LANG_ENGLISH} "Fly Hub 3 will be replaced. Your colors are kept and you can import them when Fly Hub opens."
LangString flyWelcomeDir ${LANG_SPANISH} "Se instalará en"
LangString flyWelcomeDir ${LANG_ENGLISH} "Installs in"
LangString flyInstall ${LANG_SPANISH} "Instalar"
LangString flyInstall ${LANG_ENGLISH} "Install"
LangString flyCancel ${LANG_SPANISH} "Cancelar"
LangString flyCancel ${LANG_ENGLISH} "Cancel"
LangString flyInstalling ${LANG_SPANISH} "Instalando Fly Hub"
LangString flyInstalling ${LANG_ENGLISH} "Installing Fly Hub"
LangString flyInstallingBody ${LANG_SPANISH} "Suele tardar menos de un minuto."
LangString flyInstallingBody ${LANG_ENGLISH} "This usually takes less than a minute."
LangString flyDoneTitle ${LANG_SPANISH} "Fly Hub está listo"
LangString flyDoneTitle ${LANG_ENGLISH} "Fly Hub is ready"
LangString flyDoneBody ${LANG_SPANISH} "Tus luces se aplicarán solas al encender el PC."
LangString flyDoneBody ${LANG_ENGLISH} "Your lights will turn on by themselves with your PC."
LangString flyOpen ${LANG_SPANISH} "Abrir Fly Hub"
LangString flyOpen ${LANG_ENGLISH} "Open Fly Hub"
LangString flyClose ${LANG_SPANISH} "Cerrar"
LangString flyClose ${LANG_ENGLISH} "Close"
