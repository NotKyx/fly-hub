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
| `src-tauri/windows/` | Instalador (NSIS) y manifiesto de administrador. |
| `scripts/` | Preparar el motor, reunir licencias y publicar versiones. |

Archivos principales del núcleo:

- `engine.rs`: abre OpenRGB en un puerto libre de `127.0.0.1` y lo cierra cuando ya no hace falta.
- `pawnio.rs`: descarga, comprueba y abre el instalador oficial de PawnIO.
- `openrgb/`: cliente del protocolo de OpenRGB y servidor simulado.
- `devices.rs`: lista de componentes y decisión de cuáles aceptan cambios.
- `apply.rs`, `zones.rs`, `asrock.rs`: efectos, animaciones, zonas y particularidades de cada marca.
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
