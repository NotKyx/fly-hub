# Historial de cambios

Fly Hub está en pruebas y mejora constante. Aquí se anota lo que cambia en cada versión.

## 4.5.1 · 22 de diciembre de 2026

- Teclado: las luces en reposo del **Efecto doble** se pueden guardar en la memoria del teclado. Así salen al encender el PC, antes de que abra Fly Hub, y también en otros PC. El efecto al pulsar sigue necesitando Fly Hub abierto.

## 4.5.0 · 22 de diciembre de 2026

- Teclado MADLIONS por USB: cambia el punto de actuación, Rapid Trigger, las zonas muertas y las luces sin abrir su página web. Eliges las teclas en pantalla y nada se escribe hasta que pulsas **Guardar en el teclado**.
- La pantalla del teclado se divide en **Teclas**, **Luces** y **Zonas muertas**. Cada tecla muestra su actuación, su Rapid Trigger y cuánto hay que moverla para repetir y para soltar, y hay ajustes rápidos para escribir, jugar o usarlo para todo. El teclado en pantalla tiene la forma del real y es el mismo en todas las pestañas.
- Al pulsar una tecla de verdad, se ve en pantalla cuánto baja, también en el dibujo del interruptor.
- En **Luces** puedes elegir teclas y dar a cada grupo su propio color.
- **Efecto doble** para el teclado: uno en reposo y otro al pulsar, con doce efectos en reposo, seis al pulsar y ocho combinaciones listas. Cada uno tiene su color, su brillo y su velocidad, y lo que cambies en uno no afecta al otro. Al pulsar puedes elegir también el alcance y un color distinto en cada pulsación. Las teclas que elijas pueden tener sus propios ajustes. Lo dibuja Fly Hub, así que tiene que seguir abierto. No lee las teclas de Windows ni guarda la animación en el teclado.
- Antes del primer cambio se guarda una copia de la configuración del teclado, y **Restaurar copia** la recupera. Después de cada cambio se vuelve a leer el teclado para comprobar que quedó bien.
- Rojos más rojos: los LED muestran las mezclas más pálidas que la pantalla, así que Fly Hub corrige el color al enviarlo a los componentes y al efecto doble. Tus colores guardados no cambian. En el efecto doble, el rojo ya no se mezcla con el color en reposo.
- Blanco corregido: los LED lo muestran celeste, así que Fly Hub le quita algo de verde y azul al enviarlo. Se afina en **Ajustes** para el PC y en **Luces** para el teclado.
- Instalador nuevo: cuatro módulos de memoria se encienden a medida que avanza la instalación.
- En versiones del teclado sin probar, Fly Hub solo muestra la configuración.
- Placas ASRock: los efectos por zona vuelven a funcionar dentro de la propia placa. Desde la 4.2.8, Fly Hub los animaba por software y tenía que quedar abierto.

## 4.4.0 · 19 de diciembre de 2026

- Los controladores de ventiladores y tiras que aparecían con 0 LED ya se pueden configurar: indica cuántos hay en cada canal y después haz la prueba de tres colores. El ajuste se recuerda al reiniciar.
- El informe de compatibilidad indica cuántos LED admite cada canal.
- Al conectar o quitar un componente USB con Fly Hub abierto, cada luz recibe siempre su propio cambio. Antes Fly Hub podía confundir un componente con otro o dejar de controlarlo.

## 4.3.0 · 19 de diciembre de 2026

- Más marcas: los componentes USB sin validar (ventiladores, placas ASUS, Cooler Master y otros) se pueden probar con tres colores y activar con un color fijo. Fly Hub nunca pide guardar nada en su memoria.
- Informe de compatibilidad sin números de serie, para copiar y enviar solo si quieres.
- Las memorias y gráficas sin validar, y los componentes MSI, siguen en solo lectura.
- Ajustes ya no muestra la palabra «null» junto a tus colores favoritos.
- Los nombres largos de componentes ya no se montan sobre su estado en ventanas pequeñas.

## 4.2.8 · 18 de diciembre de 2026

- Motor de luces actualizado a OpenRGB 1.1, con mejoras para memorias XPG y tarjetas gráficas Gigabyte.
- Tus colores y efectos guardados se conservan, aunque el motor nuevo nombre distinto la conexión de la memoria.

## 4.2.7 · 18 de diciembre de 2026

- Si falta PawnIO, Fly Hub ofrece instalarlo con un botón: lo descarga de su publicación oficial, comprueba el archivo y abre su instalador. Al terminar, busca los componentes de nuevo sin tener que reiniciar Fly Hub.
- Ajustes muestra qué versión de PawnIO está instalada y avisa si es anterior a la que probamos.

## 4.2.6 · 18 de diciembre de 2026

- Al encender el PC o abrir Fly Hub, las versiones nuevas se instalan solas. Se puede desactivar en Ajustes.
- Con Fly Hub abierto, el botón de actualización aparece sin tener que reiniciarlo: revisa cada 15 minutos y al volver a la ventana.
- Al actualizar se respeta si tenías apagado "Iniciar con Windows".

## 4.2.5 · 18 de diciembre de 2026

Primera versión pública.

- Se agregaron los avisos de licencia de la tipografía y de las bibliotecas incluidas.
- El programa ya no contiene rutas del equipo donde se compiló.

## 4.2.4

- Las animaciones de Fly Hub, como la lluvia en memorias XPG, se retoman solas al abrir la app o después de actualizar.

## 4.2.3

- La carpeta de instalación queda protegida contra cambios de usuarios sin permisos de administrador.
- El motor de luces se cierra siempre junto con Fly Hub.
- Si falla una actualización, ahora se puede reintentar.
- Si falla la búsqueda de componentes, se conserva la lista anterior.

## 4.2.0 a 4.2.2

- Colores puros y selector de color completo.
- Memorias iguales vinculadas y sincronizadas.
- Ventana de actualización con progreso.
- Animaciones más suaves, mejor manejo con teclado y respeto por la opción de reducir movimiento.

## 4.1

- Efectos por zona en placas ASRock y efectos propios de cada fabricante.
- Efecto Lluvia con dos colores.
- Favoritos, ajustes, pantalla de carga e instalador propio.
- Menor consumo: la ventana deja de dibujar cuando está oculta.

## 4.0

- Fly Hub rehecho desde cero con Rust y Tauri.
- Asistente de inicio, escenas, deshacer e importación desde Fly Hub 3.
- Actualizaciones firmadas.
