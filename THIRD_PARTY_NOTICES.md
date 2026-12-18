# Avisos de terceros

Fly Hub es software de Fly Labs, con todos los derechos reservados (`licenses/fly-hub-license.txt`). Esa licencia no limita los derechos que te dan las licencias de los componentes de terceros de esta lista.

El instalador incluye el motor **OpenRGB** como un programa aparte, sin modificar, en la carpeta `engine/OpenRGB`. Fly Hub no enlaza su código: lo ejecuta como un proceso independiente y se comunica con él por su protocolo de red local (127.0.0.1). Cada componente conserva su propia licencia.

| Componente | Archivos | Licencia | Código fuente |
|---|---|---|---|
| OpenRGB 0.9+ (1.0rc3.1) | `OpenRGB.exe` | GPL-2.0 (`licenses/gpl-2.0.txt`) | https://gitlab.com/CalcProgrammer1/OpenRGB |
| Qt 5 | `Qt5Core.dll`, `Qt5Gui.dll`, `Qt5Widgets.dll`, `platforms/`, `styles/`, `imageformats/` | LGPL-3.0 (`licenses/lgpl-3.0.txt`, `licenses/gpl-3.0.txt`) | https://download.qt.io/archive/qt/ |
| ANGLE | `libEGL.dll`, `libGLESv2.dll` | BSD-3-Clause | https://chromium.googlesource.com/angle/angle |
| libusb | `libusb-1.0.dll` | LGPL-2.1 (`licenses/lgpl-2.1.txt`) | https://github.com/libusb/libusb |
| hidapi | `hidapi.dll` | BSD-3-Clause (una de sus tres licencias a elección) | https://github.com/libusb/hidapi |
| PawnIO (biblioteca) | `PawnIOLib.dll` | GPL-2.0 o posterior, con excepción de enlace (`licenses/gpl-2.0.txt`) | https://github.com/namazso/PawnIO |
| PawnIO (módulos) | `*.bin` | LGPL-2.1 (`licenses/lgpl-2.1.txt`) | https://github.com/namazso/PawnIO.Modules |

**Oferta de código fuente:** durante al menos tres años desde la publicación de cada versión, entregamos a quien lo pida el código fuente exacto de los componentes GPL y LGPL incluidos (OpenRGB, Qt, libusb, PawnIOLib y los módulos de PawnIO), sin costo. Se solicita en https://github.com/NotKyx/fly-hub/issues.

## Incluidos en la aplicación

| Componente | Licencia | Detalle |
|---|---|---|
| Fuente Commissioner | SIL Open Font License 1.1 | `licenses/ofl-commissioner.txt` |
| Tauri y demás bibliotecas de Rust | MIT, Apache-2.0, BSD, MPL-2.0 y similares | `licenses/rust-dependencies.txt` |

## No incluidos

**El controlador PawnIO no se incluye.** OpenRGB lo usa para leer la memoria RAM y algunas placas, y se instala aparte. Si falta, y solo cuando la persona lo pide, Fly Hub descarga el instalador oficial sin modificar desde https://github.com/namazso/PawnIO.Setup/releases y lo abre para que acepte sus condiciones. Fly Labs no tiene relación con PawnIO ni con su autor. Más información en https://pawnio.eu.
