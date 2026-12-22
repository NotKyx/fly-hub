<div align="center">

<img src="src-tauri/icons/128x128.png" width="96" height="96" alt="Logo de Fly Hub">

# Fly Hub

**Toda la iluminación RGB de tu PC en una sola aplicación.**

Placa base, tarjeta gráfica y memoria RAM, sin instalar un programa por cada marca.

[![Descargar](https://img.shields.io/github/v/release/NotKyx/fly-hub?label=descargar&color=00b8a5)](https://github.com/NotKyx/fly-hub/releases/latest)
[![Pruebas](https://github.com/NotKyx/fly-hub/actions/workflows/ci.yml/badge.svg)](https://github.com/NotKyx/fly-hub/actions/workflows/ci.yml)
![Windows 10 y 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078d4)
![Estado: en pruebas](https://img.shields.io/badge/estado-en%20pruebas-f5a623)

[**Descargar Fly Hub**](https://github.com/NotKyx/fly-hub/releases/latest) · [Compatibilidad](#compatibilidad) · [Preguntas frecuentes](#preguntas-frecuentes) · [Reportar un problema](https://github.com/NotKyx/fly-hub/issues/new/choose)

<img src="docs/img/inicio.png" width="880" alt="Pantalla principal de Fly Hub, con la vista previa del PC, los efectos, los colores y la lista de componentes">

</div>

> [!IMPORTANT]
> **Fly Hub está en pruebas y mejora constante.** Ya se puede usar a diario, pero no está 100 % terminado: puedes encontrar errores o componentes que todavía no funcionan. Si algo falla, [cuéntanos](https://github.com/NotKyx/fly-hub/issues/new/choose) y lo revisamos.

## Qué puedes hacer

- **Controlar todo junto o por separado.** Un color para todo el PC, o un estilo distinto en cada componente.
- **Elegir efectos.** Fijo, respiración, ciclo de color, ola y lluvia, además de los efectos propios de cada fabricante.
- **Iluminar la placa por zonas.** Cada zona y cada conector puede tener su propio efecto y color.
- **Ver los cambios antes de mirar el gabinete.** La vista previa se mueve igual que tus luces.
- **Guardar escenas** y cambiar de una a otra con un clic.
- **Olvidarte de que existe.** Aplica tus luces al encender el PC y se queda en la bandeja solo si hace falta.

| Cada memoria con su efecto | La placa, zona por zona |
|---|---|
| <img src="docs/img/componente.png" alt="Efecto Lluvia con dos colores en memorias vinculadas"> | <img src="docs/img/zonas.png" alt="Zonas de la placa base con un efecto distinto en cada una"> |

## Compatibilidad

| Marca | Componente | Estado |
|---|---|---|
| **ASRock** | Placas base con Polychrome | ✅ Compatible, con efectos por zona |
| **Gigabyte** | Tarjetas gráficas con RGB Fusion | ✅ Compatible |
| **Corsair** | Memoria RAM Vengeance RGB | ✅ Compatible |
| **XPG / ADATA** | Memoria RAM RGB | ✅ Compatible |
| **MADLIONS** | Teclado de 68 teclas con interruptores magnéticos | 🧪 Un modelo probado: actuación, Rapid Trigger, zonas muertas y luces. Los demás no aparecen |
| **ASUS, Cooler Master, Corsair y otras** | Lo que OpenRGB detecte por USB con modo directo | 🧪 Se puede probar: color fijo |
| Otras marcas | Memorias y gráficas sin validar, y todo lo de MSI | 👁️ Solo lectura por ahora |

Los ventiladores y tiras LED conectados a la placa se controlan como zonas de la placa.

Dentro de una misma marca hay modelos muy distintos, así que alguno puede no responder bien. Lo que Fly Hub no reconoce como compatible se muestra en **solo lectura**: aparece en la lista, pero no se le envían cambios.

### Probar un componente que no está validado

Si Fly Hub muestra **Probar este componente**, puedes hacer una prueba de tres colores. Si responde bien, tú decides si lo activas. Mientras está en prueba:

- Solo usa un color fijo, en modo directo. Fly Hub nunca pide guardarlo en la memoria del componente.
- Fly Hub debe quedar en los iconos ocultos para mantener el color.
- Al final puedes copiar un **informe de compatibilidad** sin números de serie. Fly Hub no lo envía: tú decides si lo [compartes](https://github.com/NotKyx/fly-hub/issues/new?template=compat_report.yml).

Muchos controladores de ventiladores y tiras no saben cuántos LED tienen conectados. En ese caso Fly Hub muestra **Indicar LED por canal**: escribe el número de cada canal y después podrás hacer la prueba. El ajuste se recuerda al reiniciar, y algunos controladores también lo guardan en su propia memoria.

Los componentes MSI quedan fuera porque [OpenRGB advierte](https://gitlab.com/CalcProgrammer1/OpenRGB) que su código dañó el controlador de luces de algunas de sus placas.

¿Falta el tuyo? [Pídelo aquí](https://github.com/NotKyx/fly-hub/issues/new?template=feature_request.yml).

## Instalación

1. Descarga `FlyHub-<versión>-Setup.exe` desde la [última versión](https://github.com/NotKyx/fly-hub/releases/latest).
2. Ejecútalo y sigue los pasos. Si tienes Fly Hub 3, lo reemplaza y te ofrece importar tus colores.
3. Para la memoria RAM y algunas placas hace falta [PawnIO](https://pawnio.eu). Si no lo tienes, Fly Hub muestra el botón **Instalar PawnIO**, que lo descarga de su publicación oficial y abre su instalador.

**Requisitos:** Windows 10 u 11 de 64 bits y permisos de administrador.

> [!NOTE]
> El instalador todavía no tiene firma digital de Windows, por lo que puede aparecer el aviso de SmartScreen. Descárgalo solo desde este repositorio; para continuar, elige **Más información** y luego **Ejecutar de todas formas**.

**Cierra antes iCUE, Polychrome, RGB Fusion u otro OpenRGB.** Si dos programas controlan las mismas luces, se pisan entre sí.

### Actualizaciones

- **Al encender el PC o abrir Fly Hub**, la versión nueva se instala sola y tus luces vuelven como estaban.
- **Si ya está abierto**, aparece un botón y tú eliges cuándo actualizar.

Puedes desactivar la instalación automática en **Ajustes → Actualizar automáticamente**. Solo admite actualizaciones firmadas por Fly Labs.

## Preguntas frecuentes

<details>
<summary><b>¿Por qué pide permisos de administrador?</b></summary>

Windows los exige para llegar a la iluminación de la memoria RAM y de algunas placas. Sin ellos, esos componentes no aparecen.
</details>

<details>
<summary><b>¿Envía datos a internet?</b></summary>

No hay cuentas, nube ni telemetría. Solo se conecta a GitHub: para buscar y descargar versiones nuevas, y para descargar PawnIO si tú lo pides. Tu configuración se guarda en tu PC, en `%APPDATA%\FlyHub`.
</details>

<details>
<summary><b>¿Mi memoria RAM no aparece?</b></summary>

Abre **Ajustes** y revisa en **Diagnóstico** que PawnIO esté instalado; si falta, ahí mismo está el botón para instalarlo. Comprueba también que no haya otro programa RGB abierto. Después pulsa **Ajustes → Buscar componentes de nuevo**.
</details>

<details>
<summary><b>¿Tiene que quedar abierto?</b></summary>

Solo con efectos que dibuja Fly Hub, como la lluvia en memorias XPG. Los demás funcionan dentro del propio componente, y Fly Hub te lo indica al elegirlos.
</details>

<details>
<summary><b>¿Puede dañar mis componentes?</b></summary>

Fly Hub no escribe firmware y solo envía cambios a los componentes compatibles y a los que tú decidas probar. Probar uno sin validar tiene más riesgo: puede no responder o quedar con un color raro hasta reiniciar el PC. Es un programa en pruebas que se entrega sin garantía.
</details>

## Cómo funciona

La interfaz y el núcleo son propios, hechos en [Rust](https://www.rust-lang.org) con [Tauri](https://tauri.app). Para hablar con el hardware usa [OpenRGB](https://openrgb.org), que viene incluido, se ejecuta aparte y solo acepta conexiones de tu propio PC.

¿Quieres ver el código por dentro o compilarlo? Está en la [guía de desarrollo](docs/DESARROLLO.md).

## Ayuda y novedades

- [Historial de cambios](CHANGELOG.md)
- [Reportar un error o pedir un componente](https://github.com/NotKyx/fly-hub/issues/new/choose)
- [Cómo colaborar](CONTRIBUTING.md)
- [Reportar un problema de seguridad](SECURITY.md)

## Cómo se hizo

> [!NOTE]
> Este programa fue trabajado a detalle, combinando conocimientos de programación y *vibe coding* (desarrollo con ayuda de inteligencia artificial).

## Licencia

Fly Hub es gratis, para uso personal o comercial. El código se puede leer, pero no es de código abierto: © 2026 Fly Labs, todos los derechos reservados. Los detalles están en [LICENSE](LICENSE).

OpenRGB y los demás componentes incluidos conservan sus propias licencias, listadas en [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Fly Hub no está afiliado a OpenRGB ni a ninguna de las marcas mencionadas. Las marcas pertenecen a sus dueños.

<div align="center">

Hecho por [Fly Labs](https://flylabs.cl)

</div>
