//! Informe de compatibilidad que la persona puede copiar y enviar si quiere. Fly Hub nunca lo envía.
//! Sin número de serie ni ruta del dispositivo: de la conexión solo queda el tipo y el VID/PID,
//! que identifican al modelo y no a la persona.

use serde::Deserialize;

use crate::devices;
use crate::openrgb::parser::Controller;

/// Lo que la persona vio con cada color de la prueba guiada.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Answer {
    Ok,
    Other,
    None,
}

const KINDS: &[&str] = &[
    "Placa base", "Memoria RAM", "Tarjeta gráfica", "Ventiladores o refrigeración", "Tira LED", "Teclado", "Mouse",
    "Alfombrilla", "Audífonos", "Soporte de audífonos", "Mando", "Luz", "Parlante", "Virtual", "Almacenamiento",
    "Gabinete", "Micrófono", "Accesorio", "Teclado numérico",
];

/// "HID: \\?\hid#vid_1234&pid_5678#..." -> "HID 1234:5678".
fn connection(location: &str) -> String {
    let bus: String = location.split(':').next().unwrap_or("").chars().filter(char::is_ascii_alphanumeric).take(8).collect();
    let low = location.to_lowercase();
    let id = |key: &str| {
        let hex: String = low.split_once(key)?.1.chars().take_while(char::is_ascii_hexdigit).take(4).collect();
        (hex.len() == 4).then_some(hex)
    };
    match (id("vid_"), id("pid_")) {
        (Some(v), Some(p)) => format!("{bus} {v}:{p}"),
        _ if bus.is_empty() => "No reportada".into(),
        _ => bus,
    }
}

pub fn build(c: &Controller, answers: &[Answer]) -> String {
    let or_none = |s: &str| if s.trim().is_empty() { "No reportado".to_string() } else { s.trim().to_string() };
    let modes: Vec<String> = c.modes.iter().map(|m| format!("{} ({:#x}/{})", m.name, m.flags, m.color_mode)).collect();
    let zones: Vec<String> = c.zones.iter().map(|z| {
        let range = if z.leds_min < z.leds_max { format!(", admite {} a {}", z.leds_min, z.leds_max) } else { String::new() };
        format!("{} ({} LED{range})", z.name, z.leds)
    }).collect();
    let mut out = vec![
        format!("Informe de compatibilidad de Fly Hub {}", env!("CARGO_PKG_VERSION")),
        format!("Componente: {}", or_none(&c.name)),
        format!("Marca: {}", devices::manufacturer(c)),
        format!("Tipo: {}", KINDS.get(c.kind as usize).unwrap_or(&"Otro")),
        format!("Conexión: {}", connection(&c.location)),
        format!("Firmware: {}", or_none(&c.version)),
        format!("LED: {}", c.colors.len()),
        format!("Zonas: {}", or_none(&zones.join(", "))),
        format!("Modos: {}", or_none(&modes.join(", "))),
        format!("Se puede probar: {}", if devices::can_try(c) { "sí" } else { "no" }),
    ];
    if answers.is_empty() {
        out.push("Prueba: no realizada".into());
    }
    for (color, a) in ["Rojo", "Verde", "Azul"].iter().zip(answers) {
        out.push(format!("{color}: {}", match a {
            Answer::Ok => "se vio bien",
            Answer::Other => "se vio otro color",
            Answer::None => "no cambió",
        }));
    }
    let text = out.join("\n");
    // Algunos componentes repiten su número de serie en el nombre.
    match c.serial.trim() {
        "" => text,
        serial => text.replace(serial, "[serie]"),
    }
}
