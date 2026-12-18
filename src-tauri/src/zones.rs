//! Estudio por zonas: cada zona de un componente con su propio efecto. Portado del motor por
//! zonas de Fly Hub 3.13 (`ZoneAnimationEngine.cs`): mismos efectos e identificadores, para que
//! la configuración de Fly Hub 3 se importe 1:1.
//!
//! Escribe los LEDs en el modo directo del componente. Nunca guarda en la memoria del
//! dispositivo, y no se usa en componentes que guardan solos con cada cambio.

use serde::{Deserialize, Serialize};

use crate::openrgb::parser::{flags as f, Controller, Rgb};
use crate::openrgb::protocol::Client;
use crate::openrgb::OrgbError;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ZoneLook {
    pub name: String,
    pub effect: String,
    pub color: String,
    pub brightness: u8,
    pub speed: u8,
    /// Efectos multicolor en un solo color (el elegido): el dibujo del efecto se mantiene como
    /// variaciones de brillo. Falso = colores de Fly Hub 3.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mono: bool,
}

/// Efectos que por defecto usan sus propios colores (arcoíris, neón...).
pub fn is_multicolor(effect: &str) -> bool {
    matches!(effect, "cycling" | "random" | "wave" | "spring" | "stack" | "cram" | "neon" | "water" | "rainbow")
}

/// Pasa un color del efecto multicolor al color elegido: conserva el brillo y convierte el tono
/// en una variación suave, para que el dibujo (ola, pila, neón) siga viéndose.
fn tint(base: Rgb, out: Rgb) -> Rgb {
    let (r, g, b) = (f64::from(out.r), f64::from(out.g), f64::from(out.b));
    let max = r.max(g).max(b);
    if max <= 0.0 {
        return Rgb::BLACK;
    }
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let shade = 0.25 + 0.75 * (0.5 + 0.5 * h.to_radians().cos());
    mul(base, max / 255.0 * shade)
}

/// Identificadores de efecto por zona (los mismos de Fly Hub 3).
pub const EFFECTS: &[&str] = &[
    "solid", "off", "breathing", "strobe", "cycling", "random", "music", "wave", "spring", "stack", "cram",
    "scan", "neon", "water", "rainbow",
];

pub fn is_animated(effect: &str) -> bool {
    !matches!(effect, "solid" | "off")
}

/// Componentes que guardan en su memoria con cada cambio (por ejemplo la RAM Corsair RS).
/// Nunca reciben animaciones por software: serían miles de escrituras por hora.
pub fn saves_on_every_change(c: &Controller) -> bool {
    c.modes.iter().any(|m| m.flags & f::AUTOMATIC_SAVE != 0)
}

/// Misma regla que `SupportsZoneStudio` de 3.13: modo directo, más de una zona con LEDs y no
/// memorias ENE/XPG. Además se excluyen los que guardan solos con cada cambio.
pub fn supports_zones(c: &Controller) -> bool {
    let lit = c.zones.iter().filter(|z| z.leds > 0).count();
    let ene = c.name.to_lowercase().contains("ene dram") || c.vendor.to_lowercase().contains("xpg");
    lit > 1
        && c.modes.iter().any(|m| m.name.eq_ignore_ascii_case("Direct"))
        && !ene
        && !saves_on_every_change(c)
}

fn hsv(h: f64, s: f64, v: f64) -> Rgb {
    let h = h.rem_euclid(360.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let to = |n: f64| ((n + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Rgb { r: to(r), g: to(g), b: to(b) }
}

fn mul(c: Rgb, k: f64) -> Rgb {
    let to = |n: u8| (f64::from(n) * k).round().clamp(0.0, 255.0) as u8;
    Rgb { r: to(c.r), g: to(c.g), b: to(c.b) }
}

fn lerp(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let to = |x: u8, y: u8| (f64::from(x) + (f64::from(y) - f64::from(x)) * t).round() as u8;
    Rgb { r: to(a.r, b.r), g: to(a.g, b.g), b: to(a.b, b.b) }
}

fn ping_pong(v: f64) -> f64 {
    let w = v % 2.0;
    if w <= 1.0 { w } else { 2.0 - w }
}

fn circular(a: f64, b: f64) -> f64 {
    let d = (a - b).abs();
    d.min(1.0 - d)
}

fn random_hue(led: usize, step: f64) -> f64 {
    let v = ((led as f64 + 1.0) * 12.9898 + (step + 1.0) * 78.233).sin() * 43758.5453;
    (v - v.floor()) * 360.0
}

fn music(phase: f64) -> f64 {
    let pi = std::f64::consts::PI;
    (((phase * pi * 2.0).sin() + (phase * pi * 5.2).sin() * 0.45 + 1.45) / 2.9).clamp(0.0, 1.0)
}

/// Color de un LED de una zona en el instante `t` (segundos). `pos` va de 0 a 1 dentro de la zona.
fn pixel(look: &ZoneLook, color: Rgb, led: usize, pos: f64, t: f64) -> Rgb {
    let out = pixel_raw(look, color, led, pos, t);
    if look.mono && is_multicolor(&look.effect) { tint(color, out) } else { out }
}

/// Color de un LED con un look (para pruebas y vistas previas).
pub fn preview_pixel(look: &ZoneLook, led: usize, pos: f64, t: f64) -> Rgb {
    let color = Rgb::from_hex(&look.color).unwrap_or(Rgb { r: 0x00, g: 0xE0, b: 0xC8 });
    pixel(look, color, led, pos, t)
}

fn pixel_raw(look: &ZoneLook, color: Rgb, led: usize, pos: f64, t: f64) -> Rgb {
    let pi = std::f64::consts::PI;
    let speed = 0.15 + f64::from(look.speed.min(100)) / 100.0 * 2.35;
    let p = t * speed;
    match look.effect.as_str() {
        "off" => Rgb::BLACK,
        "breathing" => mul(color, 0.18 + 0.82 * (((p * pi * 2.0).sin() + 1.0) / 2.0)),
        "strobe" => if p % 1.0 < 0.18 { color } else { Rgb::BLACK },
        "cycling" => hsv(p * 90.0, 1.0, 1.0),
        "random" => hsv(random_hue(led, (p * 2.0).floor()), 1.0, 1.0),
        "music" => mul(color, 0.18 + 0.82 * music(p)),
        "wave" => hsv(pos * 360.0 + p * 105.0, 1.0, 1.0),
        "spring" => mul(
            hsv(pos * 210.0 + p * 120.0, 1.0, 1.0),
            0.22 + 0.78 * (1.0 - circular(pos, ping_pong(p)) * 3.0).max(0.0).powi(2),
        ),
        "stack" => if pos <= ping_pong(p * 0.65) { hsv(pos * 280.0 + p * 75.0, 1.0, 1.0) } else { Rgb::BLACK },
        "cram" => hsv((pos - 0.5).abs() * 500.0 + p * 125.0, 1.0, 1.0),
        // Escáner: un haz angosto que recorre la zona de lado a lado, con una estela tenue.
        // (Fly Hub 3 usaba un haz del 40 % de la zona: en el borde de la placa se veía como
        // una respiración.)
        "scan" => {
            let head = ping_pong(p);
            let beam = (1.0 - (pos - head).abs() * 9.0).max(0.0).powi(2);
            mul(color, beam.max(0.06))
        }
        "neon" => hsv(random_hue(led, (p * 0.55).floor()), 0.9, 1.0),
        "water" => lerp(
            Rgb { r: 0, g: 58, b: 190 },
            Rgb { r: 77, g: 229, b: 255 },
            ((pos * pi * 4.0 - p * pi * 2.0).sin() + 1.0) / 2.0,
        ),
        "rainbow" => hsv(pos * 360.0 + p * 110.0, 1.0, 1.0),
        _ => color, // "solid"
    }
}

/// Fotograma completo del componente: parte de sus colores actuales y pinta cada zona configurada.
/// Las zonas sin configuración quedan como están.
pub fn render(c: &Controller, looks: &[ZoneLook], t: f64) -> Vec<Rgb> {
    let mut frame = c.colors.clone();
    for look in looks {
        let Some(z) = c.zones.iter().find(|z| z.name == look.name) else { continue };
        let start = z.start.min(frame.len());
        let end = (z.start + z.leds).min(frame.len());
        if end <= start {
            continue;
        }
        let color = Rgb::from_hex(&look.color).unwrap_or(Rgb { r: 0x00, g: 0xE0, b: 0xC8 });
        let span = (end - start).max(1) as f64;
        for led in start..end {
            let pos = (led - start) as f64 / span;
            frame[led] = pixel(look, color, led, pos, t).scaled(look.brightness);
        }
    }
    frame
}

/// Activa el modo directo y escribe el primer fotograma. Devuelve si alguna zona necesita animación.
pub fn apply(cl: &mut Client, index: u32, c: &Controller, looks: &[ZoneLook]) -> Result<bool, OrgbError> {
    if !supports_zones(c) {
        return Err(OrgbError::Protocol("Este componente no permite efectos por zona.".into()));
    }
    cl.set_custom_mode(index)?;
    std::thread::sleep(std::time::Duration::from_millis(75));
    cl.update_leds(index, &render(c, looks, 0.0))?;
    Ok(looks.iter().any(|l| is_animated(&l.effect)))
}
