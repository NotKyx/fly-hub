//! Traduce lo que elige el usuario (efecto, color, brillo, velocidad) a modos de OpenRGB.
//! Portado de `OpenRgbControlService.cs` de Fly Hub 3.13. Pendiente de validar con datos reales de
//! los controladores (los de `mock.rs` son una aproximación).

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::openrgb::parser::{color_mode as cm, flags as f, Controller, Mode, Rgb};
use crate::openrgb::protocol::Client;
use crate::openrgb::OrgbError;
use crate::zones::{self, ZoneLook};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub device_id: String,
    pub effect: String,
    pub color: String,
    pub brightness: u8,
    pub speed: u8,
    /// Estudio por zonas: si tiene elementos, cada zona lleva su propio efecto y se ignora `effect`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<ZoneLook>,
    /// Efecto propio del componente (sus modos de hardware, como "Rain" de la RAM Corsair).
    /// Si está, se ignora `effect`. Usa `brightness` y `speed` del elemento.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native: Option<NativeLook>,
    /// Segundo color de la "Lluvia": la estela de cada gota pasa de `color` a este.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color2: Option<String>,
    /// Dirección de la "Lluvia": "up" o "down" (por defecto).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NativeLook {
    pub mode: String,
    #[serde(default)]
    pub colors: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<u32>,
}

/// Bits de dirección de un modo (izquierda/derecha, arriba/abajo, horizontal/vertical).
pub const DIRECTION_MASK: u32 = 0x2 | 0x4 | 0x8;

/// Modos de hardware que se ofrecen como "efectos propios": todos menos los de control directo.
pub fn native_mode_ok(m: &Mode) -> bool {
    !["Direct", "Custom", "Off", "Static"].iter().any(|n| m.name.eq_ignore_ascii_case(n))
}

/// Igual que `ApplyEffectAsync` de 3.13 con un modo propio del componente: colores del modo
/// (con el brillo aplicado), velocidad, brillo y dirección según los flags.
pub fn configure_native(c: &Controller, n: &NativeLook, brightness: u8, speed: u8) -> Option<(usize, Mode)> {
    let i = c.modes.iter().position(|m| m.name.eq_ignore_ascii_case(&n.mode) && native_mode_ok(m))?;
    let mut m = normalize(c, &c.modes[i]);
    if m.flags & f::HAS_SPEED != 0 {
        m.speed = scale(speed, m.speed_min, m.speed_max);
    }
    if m.flags & f::HAS_BRIGHTNESS != 0 {
        m.brightness = scale(brightness, m.brightness_min, m.brightness_max);
    }
    if let Some(d) = n.direction {
        if m.flags & DIRECTION_MASK != 0 {
            m.direction = d;
        }
    }
    let wanted: Vec<Rgb> = n.colors.iter().filter_map(|h| Rgb::from_hex(h)).collect();
    if m.color_mode == cm::MODE_SPECIFIC {
        let wanted = if wanted.is_empty() { vec![Rgb { r: 47, g: 128, b: 237 }] } else { wanted };
        let min = m.colors_min.max(1) as usize;
        let max = if m.colors_max == 0 { min.max(wanted.len()) } else { (m.colors_max as usize).max(min) };
        let count = wanted.len().clamp(min, max);
        m.colors = (0..count).map(|k| wanted[k.min(wanted.len() - 1)].scaled(brightness)).collect();
    }
    Some((i, m))
}

/// "Lluvia" en un componente que no se puede animar (RAM Corsair RS): si trae su propia
/// lluvia de fábrica, se usa esa con los mismos colores y dirección.
pub fn rain_native(c: &Controller, item: &PlanItem) -> Option<NativeLook> {
    let i = find(c, &["Rain"], |_| true)?;
    let colors = if c.modes[i].colors_max >= 2 || c.modes[i].colors.len() >= 2 {
        vec![item.color.clone(), item.color2.clone().unwrap_or_else(|| item.color.clone())]
    } else {
        vec![item.color.clone()]
    };
    let up = item.direction.as_deref() == Some("up");
    Some(NativeLook { mode: c.modes[i].name.clone(), colors, direction: Some(if up { 2 } else { 3 }) })
}

pub fn apply_native(cl: &mut Client, index: u32, c: &Controller, item: &PlanItem, n: &NativeLook, persist: bool) -> Result<(), OrgbError> {
    let Some((i, m)) = configure_native(c, n, item.brightness, item.speed) else {
        return Err(OrgbError::Protocol(format!("{} ya no tiene el efecto {}.", c.name, n.mode)));
    };
    // Si el componente ya está en ese efecto (por ejemplo al encender el PC), no se escribe:
    // la RAM Corsair lo guardaría de nuevo en su memoria.
    let cur = &c.modes[i];
    if c.active_mode == i as i32 && m.color_mode != cm::PER_LED
        && (cur.speed, cur.brightness, cur.direction, cur.color_mode, &cur.colors) == (m.speed, m.brightness, m.direction, m.color_mode, &m.colors)
    {
        return Ok(());
    }
    cl.update_mode(index, i, &m)?;
    thread::sleep(MODE_DELAY);
    if m.color_mode == cm::PER_LED && !c.colors.is_empty() {
        let first = n.colors.first().and_then(|h| Rgb::from_hex(h)).unwrap_or(Rgb { r: 0, g: 0xE0, b: 0xC8 });
        cl.update_leds(index, &vec![first.scaled(item.brightness); c.colors.len()])?;
    }
    save(cl, index, c, i, &m, persist).map(|_| ())
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub items: Vec<PlanItem>,
    #[serde(default)]
    pub needs_background: bool,
}

const MODE_DELAY: Duration = Duration::from_millis(75);
const CYCLE_NAMES: &[&str] = &["Spectrum Cycle", "Color Cycle", "Rainbow Wave", "Rainbow", "Cycle", "Color Wave"];

fn find(c: &Controller, names: &[&str], ok: impl Fn(&Mode) -> bool) -> Option<usize> {
    names.iter().find_map(|n| c.modes.iter().position(|m| m.name.eq_ignore_ascii_case(n) && ok(m)))
}

fn scale(percent: u8, min: u32, max: u32) -> u32 {
    if min == max {
        return min;
    }
    let p = f64::from(percent.min(100));
    (f64::from(min) + (f64::from(max) - f64::from(min)) * p / 100.0).round() as u32
}

fn is_ene(c: &Controller) -> bool {
    c.name.to_lowercase().contains("ene dram") || (c.vendor.to_lowercase().contains("ene") && c.kind == 1)
}

fn is_gigabyte_gpu(c: &Controller) -> bool {
    c.kind == 2 && (c.vendor.to_lowercase().contains("gigabyte") || c.name.to_lowercase().contains("gigabyte"))
}

/// En 3.13 la memoria Corsair solo se guardaba si el usuario lo activaba a mano
/// (`SupportsDeviceMemory`). Fly Hub 4 todavía no tiene ese interruptor, así que no la guarda.
fn has_explicit_memory_control(c: &Controller) -> bool {
    c.kind == 1 && (c.vendor.to_lowercase().contains("corsair") || c.name.to_lowercase().contains("corsair"))
}

/// Arreglos conocidos por familia (adaptador Gigabyte de 3.13).
fn normalize(c: &Controller, m: &Mode) -> Mode {
    let mut m = m.clone();
    if is_gigabyte_gpu(c) && m.name.eq_ignore_ascii_case("Color Cycle") {
        m.value = 0x10;
        m.flags |= f::HAS_BRIGHTNESS | f::MANUAL_SAVE;
        m.brightness_min = 0;
        m.brightness_max = 99;
        if m.brightness == 0 {
            m.brightness = 99;
        }
    }
    m
}

/// Igual que `ApplyEffectAsync` de 3.13: velocidad y brillo según los flags del modo,
/// y colores del modo con el brillo ya aplicado.
fn configure(m: &mut Mode, color: Rgb, brightness: u8, speed: u8) {
    if m.flags & f::HAS_SPEED != 0 {
        m.speed = scale(speed, m.speed_min, m.speed_max);
    }
    if m.flags & f::HAS_BRIGHTNESS != 0 {
        m.brightness = scale(brightness, m.brightness_min, m.brightness_max);
    }
    if m.color_mode == cm::MODE_SPECIFIC {
        let min = m.colors_min.max(1);
        let max = if m.colors_max == 0 { min } else { m.colors_max.max(min) };
        let n = 1u32.clamp(min, max) as usize;
        m.colors = vec![color.scaled(brightness); n];
    }
}

/// Aplica un elemento del plan a un controlador. `persist` guarda en la memoria del
/// dispositivo cuando el modo lo permite (se usa con moderación para no gastar su memoria flash).
/// Si el dispositivo no tiene el efecto pedido, se usa color fijo.
pub fn apply_item(cl: &mut Client, index: u32, c: &Controller, item: &PlanItem, persist: bool) -> Result<(), OrgbError> {
    let color = Rgb::from_hex(&item.color).unwrap_or(Rgb { r: 0x00, g: 0xE0, b: 0xC8 });
    let effect = item.effect.as_str();

    if effect == "off" || item.brightness == 0 {
        if let Some(i) = find(c, &["Off"], |_| true) {
            cl.update_mode(index, i, &c.modes[i])?;
            return save(cl, index, c, i, &c.modes[i], persist).map(|_| ());
        }
        return apply_static(cl, index, c, Rgb::BLACK, 100, persist);
    }

    let picked = match effect {
        "breathing" => find(c, &["Breathing", "Color Pulse"], |m| !is_ene(c) || m.color_mode != cm::RANDOM),
        "cycle" => find(c, CYCLE_NAMES, |_| true),
        _ => None,
    };
    if effect == "rain" && can_animate(c) {
        // La lluvia la anima Fly Hub sobre un fondo apagado.
        return apply_static(cl, index, c, Rgb::BLACK, 100, persist);
    }
    let Some(i) = picked else {
        // "static", "wave" (la animación por software parte desde un color fijo)
        // y efectos que el dispositivo no tiene.
        return apply_static(cl, index, c, color, item.brightness, persist);
    };

    let mut m = normalize(c, &c.modes[i]);
    if effect == "cycle" && m.flags & f::RANDOM_COLOR != 0 {
        m.color_mode = cm::RANDOM;
    } else if effect == "breathing" && m.color_mode == cm::RANDOM {
        m.color_mode = if m.flags & f::PER_LED_COLOR != 0 { cm::PER_LED } else { cm::MODE_SPECIFIC };
    }
    configure(&mut m, color, item.brightness, item.speed);
    cl.update_mode(index, i, &m)?;
    thread::sleep(MODE_DELAY);
    let led = color.scaled(item.brightness);
    if m.color_mode == cm::PER_LED && !c.colors.is_empty() {
        cl.update_leds(index, &vec![led; c.colors.len()])?;
    }
    let saved = save(cl, index, c, i, &m, persist)?;
    if saved && m.color_mode == cm::PER_LED && is_gigabyte_gpu(c) && !c.colors.is_empty() {
        thread::sleep(Duration::from_millis(90));
        cl.update_leds(index, &vec![led; c.colors.len()])?;
    }
    Ok(())
}

/// Igual que `ApplyStaticAsync` + `SelectCompatibleStaticModeAsync` de 3.13: se elige el modo
/// fijo, se envía tal como lo reporta el controlador y después siempre se escriben los LEDs.
fn apply_static(cl: &mut Client, index: u32, c: &Controller, color: Rgb, brightness: u8, persist: bool) -> Result<(), OrgbError> {
    if c.colors.is_empty() {
        return Err(OrgbError::Protocol("El motor no reportó LEDs controlables.".into()));
    }
    let led = color.scaled(brightness);
    let leds = vec![led; c.colors.len()];
    let chosen = find(c, &["Static"], |m| !is_ene(c) || m.color_mode == cm::PER_LED)
        .map(|i| (i, c.modes[i].clone(), MODE_DELAY))
        .or_else(|| find(c, &["Custom"], |_| true).map(|i| (i, c.modes[i].clone(), MODE_DELAY)))
        .or_else(|| {
            find(c, &["Direct"], |m| m.color_mode == cm::PER_LED).map(|i| {
                let delay = if is_gigabyte_gpu(c) { Duration::from_millis(140) } else { MODE_DELAY };
                (i, normalize(c, &c.modes[i]), delay)
            })
        });
    let Some((i, m, delay)) = chosen else {
        cl.set_custom_mode(index)?;
        return cl.update_leds(index, &leds);
    };
    cl.update_mode(index, i, &m)?;
    thread::sleep(delay);
    cl.update_leds(index, &leds)?;
    if save(cl, index, c, i, &m, persist)? && is_gigabyte_gpu(c) {
        // RGB Fusion reescribe el modo durante el guardado; se repite el color.
        thread::sleep(Duration::from_millis(90));
        cl.update_leds(index, &leds)?;
    }
    Ok(())
}

/// Modo directo con un color por LED: no se guarda en la memoria del componente.
pub fn direct_mode(c: &Controller) -> Option<usize> {
    find(c, &["Direct"], |m| m.color_mode == cm::PER_LED)
}

/// Componentes en prueba: solo un color fijo en modo directo. Nunca guarda ni usa otros modos.
pub fn apply_experimental(cl: &mut Client, index: u32, c: &Controller, color: Rgb, brightness: u8) -> Result<(), OrgbError> {
    let Some(i) = direct_mode(c).filter(|_| crate::devices::can_try(c)) else {
        return Err(OrgbError::Protocol("Este componente no se puede probar de forma segura.".into()));
    };
    cl.update_mode(index, i, &c.modes[i])?;
    thread::sleep(MODE_DELAY);
    cl.update_leds(index, &vec![color.scaled(brightness); c.colors.len()])
}

/// Regla `ShouldSaveMode` de 3.13 para el guardado automático: solo modos con guardado
/// manual y solo en dispositivos sin control explícito de memoria. Devuelve si guardó.
fn save(cl: &mut Client, index: u32, c: &Controller, i: usize, m: &Mode, persist: bool) -> Result<bool, OrgbError> {
    if persist && !has_explicit_memory_control(c) && m.flags & f::MANUAL_SAVE != 0 {
        cl.save_mode(index, i, m)?;
        return Ok(true);
    }
    Ok(false)
}

/// Animaciones por software a 16 FPS ("Ola" y efectos por zona). Es lo único que mantiene
/// Fly Hub activo. Solo envía un fotograma cuando cambia, y nunca guarda en la memoria.
pub struct Animator {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

pub enum AnimTarget {
    /// "Ola": todo el componente respira, desfasado respecto de los demás.
    Wave { index: u32, controller: Controller, color: Rgb, brightness: u8, speed: u8 },
    /// Estudio por zonas.
    Zones { index: u32, controller: Controller, looks: Vec<ZoneLook> },
    /// "Lluvia": una gota larga que cae por el componente y pasa del primer color al segundo.
    Rain { index: u32, controller: Controller, colors: [Rgb; 2], brightness: u8, speed: u8, up: bool },
}

/// Un fotograma de la lluvia, imitando la "Rain" de la RAM Corsair: una gota larga que cae
/// por toda la barra, con la cabeza en el primer color y la estela fundiéndose al segundo.
/// Las posiciones son continuas, así que también se ve suave en memorias de 5 LEDs.
/// `seed` desfasa componentes distintos para que no caigan iguales.
pub fn rain_frame(leds: usize, colors: [Rgb; 2], brightness: u8, speed: u8, up: bool, seed: usize, t: f32) -> Vec<Rgb> {
    if leds == 0 {
        return Vec::new();
    }
    let n = leds as f32;
    let tail = (n * 0.9).max(2.5);
    let span = n + tail + n * 0.25; // recorrido completo más una pausa corta
    let drops = (leds / 12).max(1);
    let hz = 0.3 + 1.0 * f32::from(speed.min(100)) / 100.0; // gotas por segundo
    let mut out = vec![Rgb::BLACK; leds];
    let mut best = vec![0.0f32; leds];
    for k in 0..drops {
        let phase = (t * hz + k as f32 / drops as f32) * span + seed as f32 * 2.3;
        let cycle = (phase / span).floor();
        let jitter = hash01(k as u32 * 7919 + seed as u32 * 104_729 + cycle as i64 as u32) * n * 0.2;
        let head = phase - cycle * span - jitter;
        for (led, px) in out.iter_mut().enumerate() {
            let pos = if up { n - 1.0 - led as f32 } else { led as f32 };
            let d = head - pos;
            if d < 0.0 || d >= tail {
                continue;
            }
            let k = 1.0 - d / tail; // 1 en la cabeza, 0 al final de la estela
            let light = k.powf(1.0);
            if light <= best[led] {
                continue;
            }
            best[led] = light;
            // Cabeza en el primer color y estela en el segundo, sin mezclarlos a lo largo:
            // mezclar blanco con rojo da rosado, que en un LED se ve pastel.
            let mix = ((k - 0.7) / 0.15).clamp(0.0, 1.0);
            let c = Rgb {
                r: (f32::from(colors[1].r) + (f32::from(colors[0].r) - f32::from(colors[1].r)) * mix).round() as u8,
                g: (f32::from(colors[1].g) + (f32::from(colors[0].g) - f32::from(colors[1].g)) * mix).round() as u8,
                b: (f32::from(colors[1].b) + (f32::from(colors[0].b) - f32::from(colors[1].b)) * mix).round() as u8,
            };
            *px = c.scaled((f32::from(brightness) * light).round() as u8);
        }
    }
    out
}

fn hash01(x: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h % 10_000) as f32 / 10_000.0
}

impl AnimTarget {
    fn parts(&mut self) -> (&mut u32, &Controller) {
        match self {
            AnimTarget::Wave { index, controller, .. } | AnimTarget::Zones { index, controller, .. } | AnimTarget::Rain { index, controller, .. } => (index, controller),
        }
    }

    /// Busca el componente en la lista actual. Falso si ya no está (o si cambió cuántos LED tiene).
    fn locate(&mut self, list: &[Controller]) -> bool {
        let (index, known) = self.parts();
        let found = list.iter().position(|c| crate::devices::same(c, known) && c.colors.len() == known.colors.len());
        if let Some(i) = found {
            *index = i as u32;
        }
        found.is_some()
    }

    fn frame(&self, n: usize, t: f32) -> Vec<Rgb> {
        match self {
            AnimTarget::Wave { controller, color, brightness, speed, .. } => {
                let hz = 0.15 + 0.85 * f32::from(*speed) / 100.0;
                let wave = 0.5 + 0.5 * (t * hz * std::f32::consts::TAU - n as f32 * 0.9).sin();
                let pct = (f32::from(*brightness) * (0.25 + 0.75 * wave)).round() as u8;
                vec![color.scaled(pct); controller.colors.len()]
            }
            AnimTarget::Zones { controller, looks, .. } => zones::render(controller, looks, f64::from(t)),
            // Mismo reloj en todos: dos memorias con el mismo estilo (vinculadas) caen juntas.
            AnimTarget::Rain { controller, colors, brightness, speed, up, .. } => rain_frame(controller.colors.len(), *colors, *brightness, *speed, *up, 0, t),
        }
    }
}

/// Solo se anima lo que no guarda en su memoria con cada cambio.
pub fn can_animate(c: &Controller) -> bool {
    !zones::saves_on_every_change(c) && !c.colors.is_empty()
}

impl Animator {
    pub fn start(addr: SocketAddr, mut targets: Vec<AnimTarget>) -> Animator {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let handle = thread::spawn(move || {
            let Ok(mut cl) = Client::connect(addr) else { return };
            let start = Instant::now();
            let mut last: Vec<Vec<Rgb>> = vec![Vec::new(); targets.len()];
            // Es una conexión nueva: la lista pudo cambiar antes de abrirla.
            let mut present = vec![false; targets.len()];
            let mut check = true;
            while !flag.load(Ordering::Relaxed) {
                let t = start.elapsed().as_secs_f32();
                // Al conectar o quitar un USB los índices cambian: sin esto se animaría otro componente.
                match cl.list_changed() {
                    Ok(moved) => check |= moved,
                    Err(_) => return,
                }
                if check {
                    let Ok(list) = cl.controllers() else { return };
                    for (n, tg) in targets.iter_mut().enumerate() {
                        present[n] = tg.locate(&list);
                        last[n].clear();
                    }
                    check = false;
                }
                for (n, tg) in targets.iter_mut().enumerate().filter(|(n, _)| present[*n]) {
                    let frame = tg.frame(n, t);
                    if frame != last[n] {
                        if cl.update_leds(*tg.parts().0, &frame).is_err() {
                            return;
                        }
                        last[n] = frame;
                    }
                }
                thread::sleep(Duration::from_micros(62_500));
            }
        });
        Animator { stop, handle: Some(handle) }
    }
}

impl Drop for Animator {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}
