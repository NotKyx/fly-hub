//! Efectos oficiales por zona de las placas ASRock Polychrome USB (VID 26CE), portado de
//! `AsrockPolychromeUsbReader.cs` de Fly Hub 3.13, validado en hardware real.
//!
//! OpenRGB solo permite un modo para toda la placa. El controlador, en cambio, acepta un modo
//! de hardware por zona (Escáner, Pila, Neón...), que corre en la propia placa. Fly Hub 3 lo
//! escribía por HID con hidapi (la biblioteca que trae OpenRGB), mientras OpenRGB seguía abierto.
//!
//! Comandos: 0x11 lee una zona, 0x10 escribe una zona, 0x12 guarda en la memoria del
//! controlador. Paquetes de 65 bytes (el primero es el identificador de reporte, 0).

use std::ffi::{c_char, c_int, c_void, CString};
use std::path::Path;
use std::time::{Duration, Instant};

const READ_ZONE: u8 = 0x11;
const WRITE_ZONE: u8 = 0x10;
const COMMIT: u8 = 0x12;
const TIMEOUT_MS: c_int = 800;
const REPLY_WAIT: Duration = Duration::from_millis(250);
/// El controlador tiene como máximo 8 zonas.
pub const MAX_ZONES: usize = 8;

/// Modo de hardware de cada efecto (los mismos identificadores de Fly Hub 3).
pub fn mode_of(effect: &str) -> Option<u8> {
    Some(match effect {
        "off" => 0,
        "solid" => 1,
        "breathing" => 2,
        "strobe" => 3,
        "cycling" => 4,
        "random" => 5,
        "music" => 6,
        "wave" => 7,
        "spring" => 8,
        "stack" => 9,
        "cram" => 10,
        "scan" => 11,
        "neon" => 12,
        "water" => 13,
        "rainbow" => 14,
        _ => return None,
    })
}

/// Velocidad del controlador: 0 es la más rápida y 255 la más lenta.
pub fn speed_byte(percent: u8) -> u8 {
    (255.0 - f64::from(percent.min(100)) * 2.55).round().clamp(0.0, 255.0) as u8
}

pub fn hid_path(location: &str) -> Option<String> {
    let v = location.trim();
    let v = v.strip_prefix("HID:").unwrap_or(v).trim();
    v.to_ascii_uppercase().contains("VID_26CE").then(|| v.to_string())
}

/// Algunas zonas esperan verde-rojo-azul. Se deduce comparando lo que la zona guarda con el color
/// que reporta OpenRGB; la tapa I/O usa siempre rojo-verde-azul. Si no se distingue (en modo directo
/// la placa siempre devuelve blanco), vale el orden que OpenRGB tiene configurado.
pub fn infer_rgb_order(zone_name: &str, raw: [u8; 3], expected: [u8; 3], configured: Option<bool>) -> bool {
    if zone_name.eq_ignore_ascii_case("IO Cover") {
        return true;
    }
    let d = |a: [u8; 3]| -> i32 { (0..3).map(|i| (i32::from(a[i]) - i32::from(expected[i])).pow(2)).sum() };
    let (same, swapped) = (d(raw), d([raw[1], raw[0], raw[2]]));
    if same == swapped { configured.unwrap_or(true) } else { same < swapped }
}

/// Orden de una zona en la configuración de OpenRGB (`RGSwap`: verdadero = rojo-verde-azul).
fn order_in(config: &str, zone_name: &str) -> Option<bool> {
    let v: serde_json::Value = serde_json::from_str(config).ok()?;
    v.get("ASRock Polychrome USB")?.get("RGSwap")?.get(zone_name)?.as_bool()
}

/// La placa envía sin parar mensajes vacíos con el número de la última zona; la respuesta de
/// verdad llega entre ellos y trae datos.
fn is_zone_reply(r: &[u8], zone: u8) -> bool {
    r.len() >= 9 && r[3] == zone && r[4..].iter().any(|b| *b != 0)
}

pub fn read_packet(zone: u8) -> [u8; 65] {
    let mut p = [0u8; 65];
    p[1] = READ_ZONE;
    p[3] = zone;
    p
}

pub fn zone_packet(zone: u8, mode: u8, rgb: [u8; 3], speed: u8, rgb_order: bool) -> [u8; 65] {
    let mut p = [0u8; 65];
    p[1] = WRITE_ZONE;
    p[3] = zone;
    p[4] = mode;
    let [r, g, b] = rgb;
    (p[5], p[6], p[7]) = if rgb_order { (r, g, b) } else { (g, r, b) };
    p[8] = speed;
    p[9] = 0xFF;
    p
}

pub fn commit_packet() -> [u8; 65] {
    let mut p = [0u8; 65];
    p[1] = COMMIT;
    p
}

/// Lo que una zona tiene guardado ahora.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZoneState {
    pub mode: u8,
    /// Bytes de color tal como los entrega el controlador (antes de corregir el orden).
    pub raw: [u8; 3],
    pub speed: u8,
}

pub struct ZoneWrite {
    pub zone: u8,
    pub mode: u8,
    pub rgb: [u8; 3],
    pub speed: u8,
    pub rgb_order: bool,
}

type OpenPath = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type Write = unsafe extern "C" fn(*mut c_void, *const u8, usize) -> c_int;
type ReadTimeout = unsafe extern "C" fn(*mut c_void, *mut u8, usize, c_int) -> c_int;
type Close = unsafe extern "C" fn(*mut c_void);

/// Conexión abierta con el controlador. Se cierra sola.
pub struct Device {
    lib: libloading::Library,
    handle: *mut c_void,
}

impl Device {
    pub fn open(dll: &Path, path: &str) -> Result<Device, String> {
        // SAFETY: es la biblioteca que acompaña a OpenRGB; se usan sus funciones públicas.
        let lib = unsafe { libloading::Library::new(dll) }.map_err(|e| format!("No se pudo cargar la biblioteca USB: {e}"))?;
        let c = CString::new(path).map_err(|_| "Ruta USB inválida.".to_string())?;
        let handle = unsafe {
            let open: libloading::Symbol<OpenPath> = lib.get(b"hid_open_path\0").map_err(|e| e.to_string())?;
            open(c.as_ptr())
        };
        if handle.is_null() {
            return Err("El controlador ASRock está ocupado por otra aplicación.".into());
        }
        Ok(Device { lib, handle })
    }

    fn transfer(&mut self, packet: &[u8; 65]) -> Result<Vec<u8>, String> {
        unsafe {
            let write: libloading::Symbol<Write> = self.lib.get(b"hid_write\0").map_err(|e| e.to_string())?;
            if write(self.handle, packet.as_ptr(), packet.len()) < 0 {
                return Err("No se pudo enviar el mensaje al controlador ASRock.".into());
            }
        }
        self.receive(TIMEOUT_MS)
    }

    fn receive(&mut self, timeout_ms: c_int) -> Result<Vec<u8>, String> {
        unsafe {
            let read: libloading::Symbol<ReadTimeout> = self.lib.get(b"hid_read_timeout\0").map_err(|e| e.to_string())?;
            let mut buf = [0u8; 64];
            let n = read(self.handle, buf.as_mut_ptr(), buf.len(), timeout_ms);
            if n < 0 {
                return Err("El controlador ASRock no respondió.".into());
            }
            Ok(buf[..n as usize].to_vec())
        }
    }

    pub fn read_zone(&mut self, zone: u8) -> Result<ZoneState, String> {
        let mut r = self.transfer(&read_packet(zone))?;
        let end = Instant::now() + REPLY_WAIT;
        while !is_zone_reply(&r, zone) && Instant::now() < end {
            let next = self.receive(REPLY_WAIT.as_millis() as c_int)?;
            if next.is_empty() {
                break;
            }
            r = next;
        }
        if r.len() < 9 {
            return Err(format!("La zona {} no respondió con datos completos.", zone + 1));
        }
        let mode = if r[4] == 0xE2 || r[4] == 0xE3 || r[4] >= 0x0F { 0x0F } else { r[4] };
        Ok(ZoneState { mode, raw: [r[5], r[6], r[7]], speed: r[8] })
    }

    pub fn write_zone(&mut self, w: &ZoneWrite) -> Result<(), String> {
        self.transfer(&zone_packet(w.zone, w.mode, w.rgb, w.speed, w.rgb_order)).map(|_| ())
    }

    pub fn commit(&mut self) -> Result<(), String> {
        self.transfer(&commit_packet()).map(|_| ())
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            if let Ok(close) = self.lib.get::<Close>(b"hid_close\0") {
                close(self.handle);
            }
        }
    }
}

/// Lo escrito en cada placa durante esta sesión: solo se reescriben las zonas que cambian
/// (cada escritura se guarda en la memoria del controlador).
#[derive(Default)]
pub struct HwState {
    written: std::collections::HashMap<String, (u8, [u8; 3], u8)>,
    order: std::collections::HashMap<u8, bool>,
}

/// Color más repetido de una zona según OpenRGB (para deducir el orden de color).
fn dominant(c: &crate::openrgb::parser::Controller, z: &crate::openrgb::parser::Zone) -> [u8; 3] {
    let end = (z.start + z.leds).min(c.colors.len());
    let mut counts: Vec<([u8; 3], usize)> = Vec::new();
    for x in c.colors.get(z.start..end).unwrap_or(&[]) {
        let k = [x.r, x.g, x.b];
        match counts.iter_mut().find(|(c, _)| *c == k) {
            Some(e) => e.1 += 1,
            None => counts.push((k, 1)),
        }
    }
    counts.into_iter().max_by_key(|e| e.1).map(|e| e.0).unwrap_or([0, 0, 0])
}

/// Qué escribir en cada zona (índice del controlador, modo, color con brillo, velocidad).
pub fn plan(c: &crate::openrgb::parser::Controller, looks: &[crate::zones::ZoneLook]) -> Vec<(u8, String, (u8, [u8; 3], u8))> {
    use crate::openrgb::parser::Rgb;
    c.zones.iter().enumerate().take(MAX_ZONES).filter_map(|(i, z)| {
        let l = looks.iter().find(|l| l.name == z.name)?;
        let rgb = Rgb::from_hex(&l.color).unwrap_or(Rgb { r: 255, g: 255, b: 255 }).scaled(l.brightness);
        Some((i as u8, z.name.clone(), (mode_of(&l.effect).unwrap_or(1), [rgb.r, rgb.g, rgb.b], speed_byte(l.speed))))
    }).collect()
}

/// Escribe por USB los efectos de hardware de cada zona, como Fly Hub 3. Devuelve cuántas zonas
/// cambió. Error = el canal USB no está disponible (se usa entonces el motor por software).
pub fn apply_zones(c: &crate::openrgb::parser::Controller, looks: &[crate::zones::ZoneLook], st: &mut HwState) -> Result<usize, String> {
    let todo: Vec<_> = plan(c, looks).into_iter().filter(|(_, name, k)| st.written.get(name) != Some(k)).collect();
    if todo.is_empty() {
        return Ok(0);
    }
    if !crate::engine::usb_allowed() {
        return Err("Versión de desarrollo: el hardware real está bloqueado.".into());
    }
    let dll = crate::engine::usb_library().ok_or("No se encontró la biblioteca USB junto al motor.")?;
    let path = hid_path(&c.location).ok_or("La placa no publicó una ruta USB Polychrome.")?;
    let mut d = Device::open(&dll, &path)?;
    let config = std::env::var_os("APPDATA")
        .and_then(|a| std::fs::read_to_string(Path::new(&a).join("OpenRGB").join("OpenRGB.json")).ok())
        .unwrap_or_default();
    for (i, _, (mode, rgb, speed)) in &todo {
        let order = match st.order.get(i) {
            Some(o) => *o,
            None => {
                let s = d.read_zone(*i)?;
                let o = c.zones.get(*i as usize).map(|z| infer_rgb_order(&z.name, s.raw, dominant(c, z), order_in(&config, &z.name))).unwrap_or(true);
                st.order.insert(*i, o);
                o
            }
        };
        d.write_zone(&ZoneWrite { zone: *i, mode: *mode, rgb: *rgb, speed: *speed, rgb_order: order })?;
    }
    d.commit()?;
    for (_, name, k) in todo.iter() {
        st.written.insert(name.clone(), *k);
    }
    Ok(todo.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets_match_fly_hub_3() {
        let p = zone_packet(6, 11, [0xFF, 0x10, 0x00], speed_byte(80), true);
        assert_eq!(&p[..10], &[0, 0x10, 0, 6, 11, 0xFF, 0x10, 0x00, 51, 0xFF]);
        let swapped = zone_packet(2, 1, [0xFF, 0x10, 0x00], 0, false);
        assert_eq!(&swapped[5..8], &[0x10, 0xFF, 0x00]);
        assert_eq!(&commit_packet()[..2], &[0, 0x12]);
        assert_eq!(&read_packet(3)[..4], &[0, 0x11, 0, 3]);
        assert!(p[10..].iter().all(|b| *b == 0));
    }

    #[test]
    fn speed_is_inverted_like_the_controller() {
        assert_eq!(speed_byte(0), 255);
        assert_eq!(speed_byte(50), 128);
        assert_eq!(speed_byte(100), 0);
    }

    #[test]
    fn every_zone_effect_has_its_official_mode() {
        let ids = ["off", "solid", "breathing", "strobe", "cycling", "random", "music", "wave", "spring", "stack", "cram", "scan", "neon", "water", "rainbow"];
        for (n, id) in ids.iter().enumerate() {
            assert_eq!(mode_of(id), Some(n as u8), "{id}");
        }
    }

    #[test]
    fn only_asrock_usb_boards_use_this_path() {
        assert!(hid_path(r"HID: \\?\HID#VID_26CE&PID_01A2#6&1&0&0000#{x}").is_some());
        assert!(hid_path("I2C: i801, address 0x59").is_none());
    }

    #[test]
    fn colour_order_follows_what_the_zone_stores() {
        assert!(infer_rgb_order("PCB", [255, 0, 0], [255, 0, 0], Some(false)));
        assert!(!infer_rgb_order("PCB", [0, 255, 0], [255, 0, 0], Some(true)));
        assert!(infer_rgb_order("IO Cover", [0, 255, 0], [255, 0, 0], Some(false)));
        // En modo directo la placa devuelve blanco: decide la configuración de OpenRGB.
        assert!(!infer_rgb_order("RGB LED 1 Header", [255; 3], [255, 0, 0], Some(false)));
        assert!(infer_rgb_order("PCB", [255; 3], [255, 0, 0], Some(true)));
        assert!(infer_rgb_order("PCB", [255; 3], [255, 0, 0], None));
        let config = r#"{"ASRock Polychrome USB":{"RGSwap":{"PCB":true,"RGB LED 1 Header":false}}}"#;
        assert_eq!((order_in(config, "PCB"), order_in(config, "RGB LED 1 Header"), order_in(config, "Otra"), order_in("", "PCB")), (Some(true), Some(false), None, None));
    }

    #[test]
    fn empty_messages_are_not_taken_as_a_reply() {
        let mut r = [0u8; 64];
        r[3] = 2;
        assert!(!is_zone_reply(&r, 2));
        r[4..10].copy_from_slice(&[1, 0x16, 0xE3, 0xFF, 0x80, 0xFF]);
        assert!(is_zone_reply(&r, 2));
        assert!(!is_zone_reply(&r, 3));
        assert!(!is_zone_reply(&[], 0));
    }
}
