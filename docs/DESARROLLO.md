# Guía de desarrollo

El núcleo está en Rust, la interfaz en HTML, CSS y JavaScript sin frameworks, y OpenRGB funciona como motor aparte.

> El código se publica para que se pueda revisar. Antes de reutilizarlo o modificarlo, lee la [licencia](../LICENSE).

## Estructura

| Carpeta | Contenido |
|---|---|
| `ui/` | Interfaz. `bridge.js` es el único contacto con el núcleo; en un navegador usa datos de demostración y nunca toca hardware. |
| `src-tauri/src/` | Núcleo en Rust. |
| `src-tauri/tests/` | Pruebas contra un OpenRGB simulado. |
| `src-tauri/examples/` | Herramientas de diagnóstico. |
| `src-tauri/windows/` | Instalador (NSIS) y manifiesto de administrador. `art/` se genera con `python scripts/installer-art.py`. |
| `scripts/` | Preparar el motor, reunir licencias y publicar versiones. |

Archivos principales del núcleo:

- `engine.rs`: abre OpenRGB en un puerto libre de `127.0.0.1` y lo cierra cuando ya no hace falta.
- `pawnio.rs`: descarga, comprueba y abre el instalador oficial de PawnIO.
- `openrgb/`: cliente del protocolo de OpenRGB y servidor simulado.
- `devices.rs`: lista de componentes y decisión de cuáles aceptan cambios.
- `channels.rs`: cuántos LED hay en cada canal de un controlador ARGB.
- `apply.rs`, `zones.rs`, `asrock.rs`: efectos, animaciones, zonas y particularidades de cada marca.
- `keyboard.rs`: configuración del teclado MADLIONS por USB, sin pasar por OpenRGB.
- `report.rs`: informe de compatibilidad, sin número de serie ni ruta del dispositivo.
- `settings.rs`: configuración en `%APPDATA%\FlyHub`, con escritura atómica y copia de respaldo.
- `legacy.rs`: importa los colores de Fly Hub 3.

## Requisitos

- [Rust](https://rustup.rs) estable
- Visual Studio Build Tools con C++
- Node.js 20 o posterior

```bash
npm install
```

## Interfaz sin hardware

```bash
npm run ui
```

Abre http://127.0.0.1:5199 con componentes de demostración.

## Pruebas

```bash
mkdir -p src-tauri/engine/OpenRGB
cargo test --manifest-path src-tauri/Cargo.toml
```

Nunca tocan hardware real: usan el servidor simulado y muestras anónimas de controladores.

Antes de cambiar la versión de OpenRGB, léela en modo solo lectura (más abajo) y pasa las pruebas sobre esa muestra: `FLYHUB_FIXTURES=<carpeta_anonima> cargo test --manifest-path src-tauri/Cargo.toml --test controllers`. Si cambia la ubicación de un componente, agrégala en `stable_location` (`devices.rs`) o se perderá su configuración guardada.

La descarga de PawnIO usa internet, así que se prueba aparte (comprueba el archivo, no abre el instalador):

```bash
cargo test --manifest-path src-tauri/Cargo.toml --lib -- --ignored
```

En la vista de la interfaz, `?pawnio=falta`, `?pawnio=cancela` y `?pawnio=error` muestran cada caso.

## PawnIO

No se incluye en el instalador: [su autor indica](https://github.com/namazso/PawnIO.Modules/issues/165) que no se puede distribuir combinado con OpenRGB. `src-tauri/src/pawnio.rs` lo descarga cuando la persona lo pide y abre el instalador oficial sin modo silencioso.

Para pasar a una versión nueva, pruébala con OpenRGB y cambia en ese archivo la versión, la dirección, el tamaño y la huella SHA-256.

## Componentes en prueba

`can_try` (`devices.rs`) decide qué componente sin validar se puede probar, y `apply_experimental` (`apply.rs`) es la única vía para escribirle: modo directo y un color, sin guardar. La interfaz recuerda los activados en `settings.experimental`, y el núcleo rechaza los que no cumplan la regla aunque estén en esa lista.

Para validar una familia, reúne informes de varias personas con el mismo modelo, agrégala en `allows_writes` y suma una muestra anónima a las pruebas.

### Componentes que cambian de número

OpenRGB 1.1 renumera la lista al conectar o quitar un USB y avisa con `DEVICE_LIST_UPDATED` (100) sin que se le pida. Antes de escribir, usa `connect_current` (`lib.rs`), que compara la lista; las animaciones buscan de nuevo su componente en cada aviso. Para simularlo, escribe `quitar N` en la ventana de `mock_engine`.

### LED por canal

Muchos controladores ARGB llegan con 0 LED y `can_try` los descarta. `devices::channels` lista los canales cuyo mínimo y máximo son distintos, solo en componentes que cumplen las demás reglas de `can_try`, y `channels::resize` es la única vía para cambiarlos.

Comprobado en el código de OpenRGB 1.1:

- El mensaje es `RESIZEZONE` (1000), con 8 bytes: posición de la zona y cantidad de LED, ambos de 32 bits. Con el protocolo 3 no hay respuesta: las confirmaciones empiezan en el 6.
- OpenRGB no comprueba los límites e ignora en silencio las zonas de tamaño fijo. Por eso se valida antes de enviar y se vuelve a leer después. Esa lectura también confirma que ya guardó su archivo, porque atiende los mensajes en orden.
- Lo guarda en `%APPDATA%\OpenRGB\Configuration.json`, que comparte con cualquier otro OpenRGB del equipo, y lo repite al detectar el componente. Lo olvida si cambian la ubicación, el número de serie, el firmware o los límites.
- La mayoría de los controladores usa el número solo en OpenRGB. Otros también lo reciben por USB (varios Cooler Master, Corsair Commander Core XT, Razer, JGINYUE, Nollie 1 y GaiZhongGai) y alguno puede guardarlo en su memoria.

La interfaz guarda una copia en `settings.channels`. Solo se usa si un canal vuelve a aparecer en 0.

## Teclado

`keyboard.rs` habla con el teclado por su interfaz de configuración (página FF60, uso 61) con mensajes de 32 bytes. El protocolo se dedujo de lo que hace la página del fabricante y no es público:

- Solo se escribe en las versiones de `TESTED`. Para agregar una, ejecuta antes la prueba de abajo en ese teclado.
- Las tablas de actuación (`0D`) y Rapid Trigger (`0E`) se escriben enteras: el primer bloque borra y el último guarda. Por eso se compara, se escribe solo lo que cambia y se vuelve a leer.
- El teclado guarda tono y saturación: al leerlo, el color vuelve oscurecido por el brillo y algo redondeado (`full_color` y `matches`).
- Color por tecla: `08 45 fila columna cantidad` lee, `07 42 fila columna cantidad r g b…` escribe y `03 96 12` guarda. Vuelve pasado por tono y saturación de 8 bits y por la curva CIE 1931 (`shown` lo reproduce y `sent_color` lo deshace).
- Solo admite los efectos de `EFFECTS`: con otro número (se probaron 29, 32 y 37) pasa a color fijo. No combina dos efectos.
- Color de los LED (`ledRgb` en `ui/app.js`): se corrige solo al enviarlo (`buildPlan` y `kbdFxSpec`), nunca en los ajustes guardados. En los colores por tecla del teclado solo se corrige el blanco (`whiteLed`, `isLedWhite` y `is_white` en `keyfx.rs`: la fórmula tiene que ser la misma).
- El teclado solo guarda un efecto suyo o un color por tecla. `kbdAlone` en `ui/app.js` busca lo más parecido a «En reposo» para guardarlo.
- Efecto doble (`keyfx.rs`): 30 cuadros por segundo con el color por tecla, sin guardarlo. `02 96 17` cuenta cuánto baja cada tecla. Los colores de antes quedan en `keyboard-fx.json` hasta devolverlos, y antes de guardar algo en el teclado el efecto se detiene.
- La copia queda en `%APPDATA%\FlyHub\keyboard-backup.json` y nunca se reemplaza.

Las compilaciones de desarrollo no lo tocan, salvo con `FLYHUB_REAL_KEYBOARD=1`. Esta prueba cambia un poco cada ajuste y deja todo como estaba:

```powershell
$env:FLYHUB_REAL_KEYBOARD="1"; $env:RGBHUB_OPENRGB_PATH="<carpeta_de_OpenRGB>"; cargo run --manifest-path src-tauri/Cargo.toml --example keyboard_probe -- key <carpeta_para_la_copia> 59
```

En la vista de la interfaz, `?teclado=no`, `?teclado=version`, `?teclado=vivo` y `?teclado=error` muestran cada caso.

## App completa con motor simulado

Abre el motor simulado y copia la dirección que muestra:

```bash
cargo run --manifest-path src-tauri/Cargo.toml --example mock_engine
```

Luego, en otra ventana de PowerShell:

```powershell
$env:FLYHUB_ENGINE_ADDR="127.0.0.1:<puerto>"; cargo run --manifest-path src-tauri/Cargo.toml
```

Las compilaciones de desarrollo bloquean el hardware real. Las variables de desarrollo no tienen efecto en la versión final.

## Leer un componente sin escribir

Con OpenRGB abierto y su servidor activo, guarda una muestra de cada controlador usando solo mensajes de lectura:

```bash
cargo run --manifest-path src-tauri/Cargo.toml --example read_only_dump -- 127.0.0.1:6742 <carpeta_original> <carpeta_anonima>
```

Comparte solo la segunda carpeta, que no incluye el número de serie. La primera contiene los datos completos.

## Publicar una versión

1. Sube la versión en `package.json`, `src-tauri/tauri.conf.json` y `src-tauri/Cargo.toml`, y anota los cambios en `CHANGELOG.md`.
2. Si cambiaron las dependencias, ejecuta `python scripts/rust-licenses.py`.
3. Compila con la carpeta de OpenRGB portátil:

   ```bash
   npm run release -- <carpeta_de_OpenRGB> --notes "Qué cambió"
   ```

4. Crea la release `v<versión>` y sube los tres archivos de `dist/`: el instalador, su `.sig` y `latest.json`.

Las actualizaciones se firman con una llave privada que no está en el repositorio. Los binarios de OpenRGB tampoco: se copian al compilar.
