//! Teclado MADLIONS (USB 373B:1058): actuación, Rapid Trigger, zonas muertas e iluminación.
//!
//! OpenRGB no lo admite. El teclado acepta mensajes de 32 bytes por su interfaz de configuración
//! (página FF60, uso 61), con la misma base que VIA. Los números van con el byte alto primero y
//! las distancias en centésimas de milímetro.
//!
//! El protocolo no es público y un firmware nuevo puede cambiarlo: solo se escribe en las
//! versiones de `TESTED`. Antes del primer cambio se guarda una copia de la configuración, y
//! después de cada escritura se vuelve a leer para confirmar que quedó igual.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

const VENDOR: u16 = 0x373B;
const PRODUCT: u16 = 0x1058;
const USAGE_PAGE: u16 = 0xFF60;
const USAGE: u16 = 0x61;
/// Versiones del teclado en las que se comprobó la escritura.
const TESTED: &[&str] = &["1.06"];

/// Matriz de 5 filas por 15 columnas. Algunas posiciones no tienen tecla.
pub const KEYS: usize = COLUMNS * 5;
pub(crate) const COLUMNS: usize = 15;
const REPORT: usize = 32;
const TIMEOUT: Duration = Duration::from_millis(1000);
/// Lo que tarda el teclado en borrar o guardar su memoria.
const FLASH_WAIT: Duration = Duration::from_millis(200);

const GET: u8 = 0x02;
const SET: u8 = 0x03;
const LIGHT_SET: u8 = 0x07;
const LIGHT_GET: u8 = 0x08;
const CUSTOM: u8 = 0x96;
const DEAD_ZONE: u8 = 0x0B;
const ACTUATION: u8 = 0x0D;
const RAPID: u8 = 0x0E;
const LIGHT: u8 = 0x41;
/// Color de cada tecla: se ve en el efecto 1 («Por tecla»). Se escribe, se lee y se guarda aparte.
const LAMP_SET: u8 = 0x42;
const LAMP_GET: u8 = 0x45;
const LAMP_SAVE: u8 = 0x12;
/// Cuánto baja cada tecla en este momento, en centésimas de milímetro.
const DEPTH: u8 = 0x17;
/// Efecto que muestra el color de cada tecla.
pub(crate) const PER_KEY: u8 = 1;

const TRAVEL: std::ops::RangeInclusive<u16> = 10..=350;
const RAPID_TRAVEL: std::ops::RangeInclusive<u16> = 2..=350;
const DEAD_TRAVEL: std::ops::RangeInclusive<u16> = 0..=100;
const EFFECTS: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 13, 19, 23, 25, 26, 28, 30, 31, 36, 39];
pub(crate) const MAX_BRIGHTNESS: u8 = 210;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    pub actuation: u16,
    /// Rapid Trigger: 1 activado, 0 desactivado.
    pub rapid: u8,
    pub press: u16,
    pub release: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Light {
    pub effect: u8,
    pub speed: u8,
    pub color: [u8; 3],
    pub brightness: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    /// Fila × 15 + columna.
    pub keys: Vec<Key>,
    pub dead_press: u16,
    pub dead_release: u16,
    pub light: Light,
    /// Color de cada tecla. Vacío solo en copias hechas antes de que Fly Hub los leyera.
    #[serde(default)]
    pub colors: Vec<[u8; 3]>,
}

#[derive(Clone, Debug, Serialize)]
pub struct State {
    pub version: String,
    /// Falso si la versión del teclado no se ha probado: solo se muestra.
    pub writable: bool,
    /// Ya existe una copia de la configuración original.
    pub backup: bool,
    pub config: Config,
}

/// Un mensaje y su respuesta. Las pruebas usan un teclado simulado.
pub trait Link {
    fn exchange(&mut self, request: &[u8; REPORT]) -> Result<[u8; REPORT], String>;
    fn settle(&mut self) {
        std::thread::sleep(FLASH_WAIT);
    }
}

fn packet(bytes: &[u8]) -> [u8; REPORT] {
    let mut p = [0; REPORT];
    p[..bytes.len()].copy_from_slice(bytes);
    p
}

fn word(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([b[at], b[at + 1]])
}

/// Cuántos bytes repite la respuesta para saber que corresponde a ese mensaje.
fn echo_len(request: &[u8; REPORT]) -> usize {
    match (request[0], request[2]) {
        (LIGHT_GET | LIGHT_SET, _) => if request[1] == LIGHT { 2 } else { 5 },
        (SET, LAMP_SAVE) => 3,
        (GET | SET, ACTUATION | RAPID | DEPTH) => 8,
        (GET | SET, DEAD_ZONE) => 3,
        _ => 2,
    }
}

/// Lee una tabla por bloques. `width`: bytes de cada tecla.
fn read_table(link: &mut dyn Link, table: u8, width: usize, per_block: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(KEYS * width);
    for start in (0..KEYS).step_by(per_block) {
        let n = per_block.min(KEYS - start);
        let r = link.exchange(&packet(&[GET, CUSTOM, table, 0, 0, 0, start as u8, n as u8]))?;
        out.extend_from_slice(&r[8..8 + n * width]);
    }
    Ok(out)
}

/// Escribe una tabla completa: el primer bloque borra la anterior y el último la guarda.
fn write_table(link: &mut dyn Link, table: u8, width: usize, per_block: usize, data: &[u8]) -> Result<(), String> {
    let blocks = KEYS.div_ceil(per_block);
    for (i, chunk) in data.chunks(per_block * width).enumerate() {
        let op = if i == 0 { 1 } else if i == blocks - 1 { 2 } else { 0 };
        let mut p = vec![SET, CUSTOM, table, 0, 0, 0, (i * per_block) as u8, (chunk.len() / width) as u8, op];
        p.extend_from_slice(chunk);
        link.exchange(&packet(&p))?;
        if op != 0 {
            link.settle();
        }
    }
    Ok(())
}

fn read_version(link: &mut dyn Link) -> Result<String, String> {
    let r = link.exchange(&packet(&[GET, CUSTOM]))?;
    Ok(format!("{:x}.{:02x}", r[5], r[6]))
}

pub fn read_config(link: &mut dyn Link) -> Result<Config, String> {
    let act = read_table(link, ACTUATION, 2, 12)?;
    let rapid = read_table(link, RAPID, 5, 4)?;
    let keys = act
        .chunks(2)
        .zip(rapid.chunks(5))
        .map(|(a, r)| Key { actuation: word(a, 0), rapid: r[0], release: word(r, 1), press: word(r, 3) })
        .collect();
    let dead = link.exchange(&packet(&[GET, CUSTOM, DEAD_ZONE]))?;
    let l = link.exchange(&packet(&[LIGHT_GET, LIGHT]))?;
    let mut colors = Vec::with_capacity(KEYS);
    for start in (0..KEYS).step_by(COLUMNS) {
        for (col, n) in [(0, 8), (8, COLUMNS - 8)] {
            let r = link.exchange(&packet(&[LIGHT_GET, LAMP_GET, (start / COLUMNS) as u8, col, n as u8]))?;
            colors.extend(r[5..5 + n * 3].chunks(3).map(|c| sent_color([c[0], c[1], c[2]])));
        }
    }
    Ok(Config {
        keys,
        dead_press: word(&dead, 3),
        dead_release: word(&dead, 5),
        light: Light { effect: l[2], speed: l[4], color: full_color([l[5], l[6], l[7]]), brightness: l[8] },
        colors,
    })
}

/// El teclado guarda tono y saturación, y devuelve el color ya oscurecido por el brillo: aquí se
/// recupera el color a plena luz.
fn full_color(c: [u8; 3]) -> [u8; 3] {
    let max = c.into_iter().max().unwrap_or(0) as u32;
    if max == 0 { [255; 3] } else { c.map(|v| ((v as u32 * 255 + max / 2) / max) as u8) }
}

/// Cómo muestra y devuelve el teclado el color de una tecla: lo pasa a tono, saturación y brillo de
/// 8 bits, y aplica al brillo la curva de luminosidad CIE 1931. Coincide en 3000 colores al azar.
pub(crate) fn shown([r, g, b]: [u8; 3]) -> [u8; 3] {
    let max = r.max(g).max(b);
    let spread = i32::from(max - r.min(g).min(b));
    let l = f64::from(max) / 2.55;
    let y = if l > 8.0 { ((l + 16.0) / 116.0).powi(3) } else { l / 903.3 };
    let v = (y * 255.0).ceil().min(255.0) as i32;
    if spread == 0 {
        return [v as u8; 3];
    }
    let [ir, ig, ib] = [r, g, b].map(i32::from);
    let hue = if r == max { 43 * (ig - ib) / spread } else if g == max { 85 + 43 * (ib - ir) / spread } else { 171 + 43 * (ir - ig) / spread } & 255;
    let sat = 255 * spread / i32::from(max);
    let region = hue * 6 / 255;
    let rest = (hue * 2 - region * 85) * 3;
    let p = (v * (255 - sat)) >> 8;
    let q = (v * (255 - ((sat * rest) >> 8))) >> 8;
    let t = (v * (255 - ((sat * (255 - rest)) >> 8))) >> 8;
    match region {
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        5 => [v, p, q],
        _ => [v, t, p],
    }.map(|c| c as u8)
}

/// Un color que el teclado muestra igual que `c`. Sin esto, cada vez que se devolviera un color
/// quedaría un poco más oscuro.
fn sent_color(c: [u8; 3]) -> [u8; 3] {
    let max = c.into_iter().max().unwrap_or(0);
    if max == 0 {
        return c;
    }
    let v = (0..=255u8).find(|v| shown([*v; 3])[0] >= max).unwrap_or(255);
    let guess = c.map(|x| (u32::from(x) * u32::from(v) / u32::from(max)) as u8);
    let miss = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).map(|(a, b)| u32::from(a.abs_diff(b))).sum::<u32>();
    let top = c.iter().position(|x| *x == max).unwrap_or(0);
    let (i, j) = ((top + 1) % 3, (top + 2) % 3);
    let around = |x: u8| x.saturating_sub(6)..=x.saturating_add(14).min(v);
    around(guess[i]).flat_map(|a| around(guess[j]).map(move |b| (a, b)))
        .map(|(a, b)| { let mut s = guess; (s[i], s[j]) = (a, b); s })
        .min_by_key(|s| (miss(shown(*s), c), miss(*s, guess)))
        .unwrap_or(guess)
}

fn near(a: [u8; 3], b: [u8; 3], margin: u8) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= margin)
}

/// Si lo leído es lo pedido. El color vuelve redondeado, y con poco brillo ya no se distingue.
fn matches(got: &Config, want: &Config) -> bool {
    let (g, w) = (&got.light, &want.light);
    let close = g.brightness < 100 || near(g.color, full_color(w.color), 12);
    // Apagado, el teclado no guarda ni el color ni el brillo.
    let light = g.effect == w.effect && (w.effect == 0 || (close && (g.speed, g.brightness) == (w.speed, w.brightness)));
    light
        && got.colors.len() == want.colors.len()
        && got.colors.iter().zip(&want.colors).all(|(a, b)| shown(*a) == shown(*b))
        && got.keys == want.keys
        && (got.dead_press, got.dead_release) == (want.dead_press, want.dead_release)
}

/// Solo acepta valores que ofrece el fabricante, salvo los que el teclado ya tenía.
fn validate(new: &Config, now: &Config) -> Result<(), String> {
    if [new.keys.len(), now.keys.len(), new.colors.len(), now.colors.len()] != [KEYS; 4] {
        return Err("La configuración del teclado está incompleta.".into());
    }
    let ok = |v: u16, old: u16, range: &std::ops::RangeInclusive<u16>| v == old || (range.contains(&v) && v % 2 == 0);
    let keys = new.keys.iter().zip(&now.keys).all(|(n, o)| {
        ok(n.actuation, o.actuation, &TRAVEL)
            && ok(n.press, o.press, &RAPID_TRAVEL)
            && ok(n.release, o.release, &RAPID_TRAVEL)
            && (n.rapid <= 1 || n.rapid == o.rapid)
    });
    let dead = ok(new.dead_press, now.dead_press, &DEAD_TRAVEL) && ok(new.dead_release, now.dead_release, &DEAD_TRAVEL);
    let light = new.light == now.light || (EFFECTS.contains(&new.light.effect) && new.light.brightness <= MAX_BRIGHTNESS);
    if keys && dead && light { Ok(()) } else { Err("Hay un valor que el teclado no admite.".into()) }
}

pub(crate) fn set_light(link: &mut dyn Link, l: &Light) -> Result<(), String> {
    link.exchange(&packet(&[LIGHT_SET, LIGHT, l.effect, 0, l.speed, l.color[0], l.color[1], l.color[2], l.brightness]))?;
    link.settle();
    Ok(())
}

/// Color de cada tecla, sin guardarlo en la memoria del teclado. Va en bloques de hasta 8 teclas y
/// se saltan los que ya están como en `now`.
pub(crate) fn paint(link: &mut dyn Link, new: &[[u8; 3]], now: Option<&[[u8; 3]]>) -> Result<(), String> {
    for start in (0..KEYS).step_by(COLUMNS) {
        for (col, n) in [(0, 8), (8, COLUMNS - 8)] {
            let block = start + col..start + col + n;
            if now.is_some_and(|now| now[block.clone()] == new[block.clone()]) {
                continue;
            }
            let mut p = vec![LIGHT_SET, LAMP_SET, (start / COLUMNS) as u8, col as u8, n as u8];
            p.extend(new[block].as_flattened());
            link.exchange(&packet(&p))?;
        }
    }
    Ok(())
}

pub(crate) fn read_depth(link: &mut dyn Link) -> Result<Vec<u16>, String> {
    Ok(read_table(link, DEPTH, 2, 12)?.chunks(2).map(|b| word(b, 0)).collect())
}

/// Escribe solo las partes que cambian.
fn write_diff(link: &mut dyn Link, new: &Config, now: &Config) -> Result<(), String> {
    let act = |c: &Config| c.keys.iter().flat_map(|k| k.actuation.to_be_bytes()).collect::<Vec<u8>>();
    let rapid = |c: &Config| {
        c.keys.iter().flat_map(|k| {
            let (r, p) = (k.release.to_be_bytes(), k.press.to_be_bytes());
            [k.rapid, r[0], r[1], p[0], p[1]]
        }).collect::<Vec<u8>>()
    };
    if act(new) != act(now) {
        write_table(link, ACTUATION, 2, 11, &act(new))?;
    }
    if rapid(new) != rapid(now) {
        write_table(link, RAPID, 5, 4, &rapid(new))?;
    }
    if (new.dead_press, new.dead_release) != (now.dead_press, now.dead_release) {
        let (p, r) = (new.dead_press.to_be_bytes(), new.dead_release.to_be_bytes());
        link.exchange(&packet(&[SET, CUSTOM, DEAD_ZONE, p[0], p[1], r[0], r[1]]))?;
        link.settle();
    }
    if new.colors != now.colors {
        paint(link, &new.colors, Some(&now.colors))?;
        link.exchange(&packet(&[SET, CUSTOM, LAMP_SAVE]))?;
        link.settle();
    }
    if new.light != now.light {
        set_light(link, &new.light)?;
    }
    Ok(())
}

fn backup_path(dir: &Path) -> PathBuf {
    dir.join("keyboard-backup.json")
}

fn load_backup(dir: &Path) -> Result<Config, String> {
    let text = std::fs::read_to_string(backup_path(dir)).map_err(|_| "No hay una copia de la configuración del teclado.")?;
    serde_json::from_str(&text).map_err(|_| "La copia de la configuración del teclado está dañada.".into())
}

/// Guarda la configuración original una sola vez: nunca se reemplaza con una ya modificada.
fn ensure_backup(dir: &Path, now: &Config) -> Result<(), String> {
    let now = match load_backup(dir) {
        // Copia de antes de los colores por tecla: solo le faltan esos, que nadie ha cambiado aún.
        Ok(old) if old.colors.is_empty() => Config { colors: now.colors.clone(), ..old },
        Ok(_) => return Ok(()),
        Err(_) => now.clone(),
    };
    let fail = |e: std::io::Error| format!("No se cambió nada: no se pudo guardar la copia del teclado ({e}).");
    std::fs::create_dir_all(dir).map_err(fail)?;
    let text = serde_json::to_string_pretty(&now).map_err(|e| e.to_string())?;
    let tmp = dir.join("keyboard-backup.json.tmp");
    std::fs::write(&tmp, text).map_err(fail)?;
    std::fs::rename(&tmp, backup_path(dir)).map_err(fail)
}

pub fn read(link: &mut dyn Link, dir: &Path) -> Result<State, String> {
    let version = read_version(link)?;
    let writable = TESTED.contains(&version.as_str());
    Ok(State { writable, backup: load_backup(dir).is_ok(), config: read_config(link)?, version })
}

pub fn save(link: &mut dyn Link, dir: &Path, new: &Config) -> Result<State, String> {
    write(link, dir, new, false)
}

/// `original`: es la copia, así que se aceptan los valores que el teclado ya traía.
fn write(link: &mut dyn Link, dir: &Path, new: &Config, original: bool) -> Result<State, String> {
    let before = read(link, dir)?;
    if !before.writable {
        return Err(format!("La versión {} de este teclado todavía no está probada: Fly Hub solo la puede leer.", before.version));
    }
    validate(new, if original { new } else { &before.config })?;
    if *new == before.config {
        return Ok(before);
    }
    ensure_backup(dir, &before.config)?;
    // Si se corta a la mitad puede quedar una tabla a medio escribir: se intenta una vez más.
    let mut now = before.config;
    let mut last = String::new();
    for _ in 0..2 {
        last = write_diff(link, new, &now).err().unwrap_or_default();
        match read_config(link) {
            Ok(c) if matches(&c, new) => return Ok(State { version: before.version, writable: true, backup: true, config: new.clone() }),
            Ok(c) => now = c,
            Err(e) => last = e,
        }
    }
    let detail = if last.is_empty() { "algunos valores no quedaron como se pidió.".to_string() } else { last };
    Err(format!("El teclado no guardó todos los cambios: {detail} Usa «Restaurar copia» para volver a tu configuración original."))
}

pub fn restore(link: &mut dyn Link, dir: &Path) -> Result<State, String> {
    let mut original = load_backup(dir)?;
    if original.colors.is_empty() {
        original.colors = read_config(link)?.colors;
    }
    write(link, dir, &original, true)
}

// ---------- USB ----------

/// `hid_device_info` de hidapi. Solo se usan los campos hasta `next`.
#[repr(C)]
struct Info {
    path: *const c_char,
    vendor: u16,
    product: u16,
    serial: *const u16,
    release: u16,
    manufacturer: *const u16,
    name: *const u16,
    usage_page: u16,
    usage: u16,
    interface: c_int,
    next: *mut Info,
}

type Enumerate = unsafe extern "C" fn(u16, u16) -> *mut Info;
type Free = unsafe extern "C" fn(*mut Info);
type OpenPath = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type Write = unsafe extern "C" fn(*mut c_void, *const u8, usize) -> c_int;
type Read = unsafe extern "C" fn(*mut c_void, *mut u8, usize, c_int) -> c_int;
type Close = unsafe extern "C" fn(*mut c_void);

// SAFETY: el identificador de hidapi se puede usar desde cualquier hilo, y nunca desde dos a la vez
// porque todo pide `&mut Usb`.
unsafe impl Send for Usb {}

pub struct Usb {
    lib: libloading::Library,
    handle: *mut c_void,
}

impl Usb {
    /// `Ok(None)` si el teclado no está conectado.
    pub fn open() -> Result<Option<Usb>, String> {
        // Como el resto de Fly Hub: las compilaciones de desarrollo no tocan hardware real.
        if cfg!(debug_assertions) && std::env::var("FLYHUB_REAL_KEYBOARD").as_deref() != Ok("1") {
            return Ok(None);
        }
        let dll = crate::engine::usb_library().ok_or("No se encontró la biblioteca USB junto al motor.")?;
        // SAFETY: se carga por ruta completa la biblioteca incluida con OpenRGB y se usan sus
        // funciones públicas. Las rutas se copian antes de liberar la lista.
        unsafe {
            let lib = libloading::Library::new(dll).map_err(|e| format!("No se pudo cargar la biblioteca USB: {e}"))?;
            let handle = {
                let enumerate: libloading::Symbol<Enumerate> = lib.get(b"hid_enumerate\0").map_err(|e| e.to_string())?;
                let free: libloading::Symbol<Free> = lib.get(b"hid_free_enumeration\0").map_err(|e| e.to_string())?;
                let open: libloading::Symbol<OpenPath> = lib.get(b"hid_open_path\0").map_err(|e| e.to_string())?;
                let list = enumerate(VENDOR, PRODUCT);
                let mut path: Option<CString> = None;
                let mut at = list;
                while let Some(d) = at.as_ref() {
                    if d.usage_page == USAGE_PAGE && d.usage == USAGE && !d.path.is_null() {
                        path = Some(CStr::from_ptr(d.path).to_owned());
                        break;
                    }
                    at = d.next;
                }
                free(list);
                let Some(path) = path else { return Ok(None) };
                open(path.as_ptr())
            };
            if handle.is_null() {
                return Err("El teclado está ocupado por otro programa. Cierra su página de configuración y vuelve a intentarlo.".into());
            }
            Ok(Some(Usb { lib, handle }))
        }
    }
}

impl Link for Usb {
    fn exchange(&mut self, request: &[u8; REPORT]) -> Result<[u8; REPORT], String> {
        let mut out = [0u8; REPORT + 1]; // el primer byte es el identificador de reporte, 0
        out[1..].copy_from_slice(request);
        let echo = echo_len(request);
        // SAFETY: `handle` sigue abierto y los tamaños son los de cada búfer.
        unsafe {
            let write: libloading::Symbol<Write> = self.lib.get(b"hid_write\0").map_err(|e| e.to_string())?;
            let read: libloading::Symbol<Read> = self.lib.get(b"hid_read_timeout\0").map_err(|e| e.to_string())?;
            if write(self.handle, out.as_ptr(), out.len()) < 0 {
                return Err("No se pudo hablar con el teclado. Revisa que siga conectado.".into());
            }
            // Si la página del fabricante está abierta también llegan sus respuestas: se descartan.
            let end = Instant::now() + TIMEOUT;
            while Instant::now() < end {
                let mut buf = [0u8; REPORT];
                let n = read(self.handle, buf.as_mut_ptr(), buf.len(), 200);
                if n < 0 {
                    return Err("El teclado se desconectó.".into());
                }
                if n as usize == REPORT && buf[..echo] == request[..echo] {
                    return Ok(buf);
                }
            }
        }
        Err("El teclado no respondió.".into())
    }
}

impl Drop for Usb {
    fn drop(&mut self) {
        // SAFETY: es el identificador que abrió `open`, y solo se cierra aquí.
        unsafe {
            if let Ok(close) = self.lib.get::<Close>(b"hid_close\0") {
                close(self.handle);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Teclado simulado: borrar vacía la tabla y solo lo guardado se puede volver a leer.
    pub(crate) struct Fake {
        version: [u8; 2],
        act: Vec<u8>,
        rapid: Vec<u8>,
        pending: Vec<u8>,
        dead: [u8; 4],
        pub(crate) light: [u8; 7],
        pub(crate) lamps: Vec<[u8; 3]>,
        pub(crate) saved_lamps: Vec<[u8; 3]>,
        pub(crate) writes: usize,
        /// Falla en esa escritura (contando desde 1).
        pub(crate) fail_at: usize,
        pub(crate) depth: [u16; KEYS],
    }

    impl Fake {
        pub(crate) fn new() -> Fake {
            Fake {
                version: [1, 6],
                act: [0, 150].repeat(KEYS),
                rapid: [1, 0, 50, 0, 60].repeat(KEYS),
                pending: vec![],
                dead: [0, 16, 0, 20],
                light: [3, 0, 90, 0, 78, 156, 210],
                lamps: vec![[21, 219, 255]; KEYS],
                saved_lamps: vec![[21, 219, 255]; KEYS],
                writes: 0,
                fail_at: 0,
                depth: [0; KEYS],
            }
        }
    }

    impl Link for Fake {
        fn settle(&mut self) {}
        fn exchange(&mut self, q: &[u8; REPORT]) -> Result<[u8; REPORT], String> {
            let mut r = *q;
            if q[0] == SET || q[0] == LIGHT_SET {
                self.writes += 1;
                if self.writes == self.fail_at {
                    return Err("se cortó.".into());
                }
            }
            let (at, n) = (word(q, 5) as usize, q[7] as usize);
            match (q[0], q[1], q[2]) {
                (GET, CUSTOM, 0) => r[5..7].copy_from_slice(&self.version),
                (GET, CUSTOM, DEAD_ZONE) => r[3..7].copy_from_slice(&self.dead),
                (SET, CUSTOM, DEAD_ZONE) => self.dead.copy_from_slice(&q[3..7]),
                (LIGHT_GET, LIGHT, _) => r[2..9].copy_from_slice(&self.light),
                (LIGHT_SET, LIGHT, _) => self.light.copy_from_slice(&q[2..9]),
                (LIGHT_GET, LAMP_GET, row) => for i in 0..q[4] as usize {
                    let c = shown(self.lamps[row as usize * COLUMNS + q[3] as usize + i]);
                    r[5 + i * 3..8 + i * 3].copy_from_slice(&c);
                },
                (LIGHT_SET, LAMP_SET, row) => for i in 0..q[4] as usize {
                    self.lamps[row as usize * COLUMNS + q[3] as usize + i] = [q[5 + i * 3], q[6 + i * 3], q[7 + i * 3]];
                },
                (GET, CUSTOM, DEPTH) => for i in 0..n {
                    r[8 + i * 2..10 + i * 2].copy_from_slice(&self.depth[at + i].to_be_bytes());
                },
                (SET, CUSTOM, LAMP_SAVE) => self.saved_lamps = self.lamps.clone(),
                (GET, CUSTOM, t) => {
                    let (w, table) = if t == ACTUATION { (2, &self.act) } else { (5, &self.rapid) };
                    r[8..8 + n * w].copy_from_slice(&table[at * w..(at + n) * w]);
                }
                (SET, CUSTOM, t) => {
                    let w = if t == ACTUATION { 2 } else { 5 };
                    if q[8] == 1 {
                        self.pending = vec![0xFF; KEYS * w];
                    }
                    assert!(at + n <= KEYS, "nunca se escribe fuera de la tabla");
                    self.pending[at * w..(at + n) * w].copy_from_slice(&q[9..9 + n * w]);
                    let table = if t == ACTUATION { &mut self.act } else { &mut self.rapid };
                    if q[8] == 1 || q[8] == 2 {
                        *table = self.pending.clone();
                    }
                }
                _ => panic!("mensaje desconocido {q:?}"),
            }
            Ok(r)
        }
    }

    pub(crate) fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("flyhub-kbd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn reads_every_value() {
        let s = read(&mut Fake::new(), &temp("read")).unwrap();
        assert_eq!((s.version.as_str(), s.writable, s.backup), ("1.06", true, false));
        assert_eq!(s.config.keys, vec![Key { actuation: 150, rapid: 1, release: 50, press: 60 }; KEYS]);
        assert_eq!((s.config.dead_press, s.config.dead_release), (16, 20));
        assert_eq!(s.config.light, Light { effect: 3, speed: 90, color: [0, 128, 255], brightness: 210 });
    }

    #[test]
    fn saves_verifies_and_restores_the_original() {
        let (mut k, dir) = (Fake::new(), temp("save"));
        k.act[3] = 155; // un valor que Fly Hub no ofrece también se debe poder restaurar
        let original = read_config(&mut k).unwrap();
        let mut c = original.clone();
        c.keys[74].actuation = 20;
        c.keys[0].press = 2;
        c.keys[33].rapid = 0;
        c.dead_release = 0;
        c.light.effect = 6;
        assert_eq!(save(&mut k, &dir, &c).unwrap().config, c);
        c.keys[1].actuation = 350;
        save(&mut k, &dir, &c).unwrap();
        // La copia sigue siendo la original, no la del segundo cambio.
        assert_eq!(load_backup(&dir).unwrap(), original);
        assert_eq!(restore(&mut k, &dir).unwrap().config, original);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn compares_the_color_as_the_keyboard_returns_it() {
        let c = read_config(&mut Fake::new()).unwrap();
        let with = |color, brightness| Config { light: Light { color, brightness, ..c.light }, ..c.clone() };
        assert_eq!(full_color([156; 3]), [255; 3]);
        assert_eq!(full_color([0; 3]), [255; 3]);
        assert!(matches(&with([0, 130, 255], 210), &with([0, 128, 255], 210)));
        assert!(!matches(&with([255, 0, 0], 210), &with([0, 128, 255], 210)));
        assert!(!matches(&with([0, 128, 255], 200), &with([0, 128, 255], 210)));
        assert!(matches(&with([255, 0, 0], 4), &with([0, 128, 255], 4)));
        let off = |color| { let mut c = with(color, 210); c.light.effect = 0; c };
        assert!(matches(&off([255, 0, 0]), &off([0, 128, 255])));
        assert!(!matches(&with([255, 0, 0], 210), &off([255, 0, 0])));
    }

    #[test]
    fn paints_keys_and_restores_their_colors() {
        // Lo que devolvió un teclado real.
        for (sent, back) in [([17, 130, 201], [12, 87, 140]), ([255, 64, 0], [255, 60, 0]), ([21, 219, 255], [20, 213, 255]), ([22, 223, 255], [21, 219, 255]), ([1; 3], [1; 3])] {
            assert_eq!(shown(sent), back);
        }
        // Leer y devolver un color no lo cambia, por muchas veces que se haga.
        for n in 0..4000u32 {
            let c = shown([(n * 37 % 256) as u8, (n * 91 % 256) as u8, (n * 151 % 253) as u8]);
            assert_eq!(shown(sent_color(c)), c);
        }
        let (mut k, dir) = (Fake::new(), temp("paint"));
        k.lamps[3] = [40, 20, 60];
        let original = read_config(&mut k).unwrap();
        let mut c = original.clone();
        for i in [3, 17, 74] {
            c.colors[i] = [255, 64, 0];
        }
        assert_eq!(save(&mut k, &dir, &c).unwrap().config, c);
        assert_eq!(k.writes, 4); // tres bloques y guardar
        assert_eq!(k.saved_lamps, k.lamps);
        assert_eq!(shown(k.lamps[16]), shown([21, 219, 255]));
        restore(&mut k, &dir).unwrap();
        assert_eq!(shown(k.saved_lamps[3]), shown([40, 20, 60]));
        assert_eq!(shown(k.saved_lamps[74]), shown([21, 219, 255]));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn completes_a_backup_made_before_key_colors() {
        let (mut k, dir) = (Fake::new(), temp("old"));
        let first = read_config(&mut k).unwrap();
        let mut old = serde_json::to_value(&first).unwrap();
        old.as_object_mut().unwrap().remove("colors");
        old["deadPress"] = 40.into();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(backup_path(&dir), old.to_string()).unwrap();
        // Restaurar una copia sin colores deja los que tiene el teclado.
        assert_eq!(restore(&mut k, &dir).unwrap().config.colors, first.colors);
        let mut c = read_config(&mut k).unwrap();
        c.colors[0] = [255, 0, 0];
        save(&mut k, &dir, &c).unwrap();
        let b = load_backup(&dir).unwrap();
        assert_eq!((b.dead_press, b.colors), (40, first.colors));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn writes_only_what_changed() {
        let (mut k, dir) = (Fake::new(), temp("diff"));
        let mut c = read_config(&mut k).unwrap();
        save(&mut k, &dir, &c).unwrap();
        assert_eq!(k.writes, 0);
        assert!(!backup_path(&dir).exists());
        c.light.brightness = 100;
        save(&mut k, &dir, &c).unwrap();
        assert_eq!(k.writes, 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn retries_after_an_interrupted_write() {
        let (mut k, dir) = (Fake::new(), temp("retry"));
        k.fail_at = 4;
        let mut c = read_config(&mut k).unwrap();
        c.keys[10].actuation = 100;
        assert_eq!(save(&mut k, &dir, &c).unwrap().config, c);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rejects_untested_versions_and_bad_values() {
        let (mut k, dir) = (Fake::new(), temp("reject"));
        let good = read_config(&mut k).unwrap();
        let bad = |f: &dyn Fn(&mut Config)| { let mut c = good.clone(); f(&mut c); c };
        for c in [
            bad(&|c| c.keys[0].actuation = 351),
            bad(&|c| c.keys[0].actuation = 8),
            bad(&|c| c.keys[0].actuation = 101),
            bad(&|c| c.keys[0].press = 0),
            bad(&|c| c.keys[0].rapid = 2),
            bad(&|c| c.dead_press = 102),
            bad(&|c| c.light.effect = 200),
            bad(&|c| c.light.brightness = 211),
            bad(&|c| { c.keys.pop(); }),
            bad(&|c| { c.colors.pop(); }),
        ] {
            assert!(save(&mut k, &dir, &c).is_err());
        }
        k.version = [1, 7];
        assert!(!read(&mut k, &dir).unwrap().writable);
        assert!(save(&mut k, &dir, &bad(&|c| c.keys[0].actuation = 100)).is_err());
        assert_eq!(k.writes, 0);
        assert!(!dir.exists());
    }
}
