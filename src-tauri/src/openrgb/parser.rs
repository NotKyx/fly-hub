//! Lectura de la respuesta REQUEST_CONTROLLER_DATA (portado de `OpenRgbControllerParser.cs`).

use serde::{Deserialize, Serialize};

use super::OrgbError;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };

    /// Acepta "#RRGGBB".
    pub fn from_hex(hex: &str) -> Option<Rgb> {
        let h = hex.strip_prefix('#')?;
        if h.len() != 6 || !h.is_ascii() {
            return None;
        }
        let n = u32::from_str_radix(h, 16).ok()?;
        Some(Rgb { r: (n >> 16) as u8, g: (n >> 8) as u8, b: n as u8 })
    }

    pub fn scaled(self, percent: u8) -> Rgb {
        let p = u16::from(percent.min(100));
        let s = |v: u8| ((u16::from(v) * p + 50) / 100) as u8;
        Rgb { r: s(self.r), g: s(self.g), b: s(self.b) }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mode {
    pub name: String,
    pub value: u32,
    pub flags: u32,
    pub speed_min: u32,
    pub speed_max: u32,
    pub brightness_min: u32,
    pub brightness_max: u32,
    pub colors_min: u32,
    pub colors_max: u32,
    pub speed: u32,
    pub brightness: u32,
    pub direction: u32,
    pub color_mode: u32,
    pub colors: Vec<Rgb>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zone {
    pub name: String,
    pub start: usize,
    pub leds: usize,
    /// Límites que acepta el controlador. Iguales = el tamaño es fijo.
    pub leds_min: usize,
    pub leds_max: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Controller {
    pub kind: u32,
    pub name: String,
    pub vendor: String,
    pub description: String,
    pub version: String,
    pub serial: String,
    pub location: String,
    pub active_mode: i32,
    pub modes: Vec<Mode>,
    pub zones: Vec<Zone>,
    pub colors: Vec<Rgb>,
}

/// Flags de capacidades de un modo según el SDK de OpenRGB.
pub mod flags {
    pub const HAS_SPEED: u32 = 0x001;
    pub const HAS_BRIGHTNESS: u32 = 0x010;
    pub const PER_LED_COLOR: u32 = 0x020;
    pub const MODE_SPECIFIC_COLOR: u32 = 0x040;
    pub const RANDOM_COLOR: u32 = 0x080;
    pub const MANUAL_SAVE: u32 = 0x100;
    pub const AUTOMATIC_SAVE: u32 = 0x200;
}

/// Modos de color del SDK.
pub mod color_mode {
    pub const NONE: u32 = 0;
    pub const PER_LED: u32 = 1;
    pub const MODE_SPECIFIC: u32 = 2;
    pub const RANDOM: u32 = 3;
}

pub fn parse_controller(payload: &[u8], version: u32) -> Result<Controller, OrgbError> {
    let mut r = Reader { data: payload, at: 0 };
    let _size = r.u32()?;
    let kind = r.u32()?;
    let name = r.string()?;
    let vendor = r.string()?;
    let description = r.string()?;
    let fw = r.string()?;
    let serial = r.string()?;
    let location = r.string()?;

    let mode_count = r.u16()?;
    let active_mode = r.i32()?;
    let mut modes = Vec::with_capacity(mode_count.into());
    for _ in 0..mode_count {
        modes.push(read_mode(&mut r, version)?);
    }

    let zone_count = r.u16()?;
    let mut zones = Vec::with_capacity(zone_count.into());
    let mut start = 0usize;
    for _ in 0..zone_count {
        let zname = r.string()?;
        let _ztype = r.u32()?;
        let leds_min = r.u32()? as usize;
        let leds_max = r.u32()? as usize;
        let leds = r.u32()? as usize;
        let matrix = r.u16()?;
        r.skip(matrix.into())?;
        zones.push(Zone { name: if zname.trim().is_empty() { "Zona".into() } else { zname }, start, leds, leds_min, leds_max });
        start += leds;
    }

    let led_count = r.u16()?;
    for _ in 0..led_count {
        r.string()?;
        r.u32()?;
    }
    let color_count = r.u16()?;
    let mut colors = Vec::with_capacity(color_count.into());
    for _ in 0..color_count {
        colors.push(r.color()?);
    }
    while colors.len() < led_count as usize {
        colors.push(Rgb::BLACK);
    }

    Ok(Controller { kind, name, vendor, description, version: fw, serial, location, active_mode, modes, zones, colors })
}

fn read_mode(r: &mut Reader, version: u32) -> Result<Mode, OrgbError> {
    let name = r.string()?;
    let value = r.u32()?;
    let flags = r.u32()?;
    let speed_min = r.u32()?;
    let speed_max = r.u32()?;
    let (brightness_min, brightness_max) = if version >= 3 { (r.u32()?, r.u32()?) } else { (0, 0) };
    let colors_min = r.u32()?;
    let colors_max = r.u32()?;
    let speed = r.u32()?;
    let brightness = if version >= 3 { r.u32()? } else { 0 };
    let direction = r.u32()?;
    let color_mode = r.u32()?;
    let n = r.u16()?;
    let mut colors = Vec::with_capacity(n.into());
    for _ in 0..n {
        colors.push(r.color()?);
    }
    Ok(Mode {
        name, value, flags, speed_min, speed_max, brightness_min, brightness_max,
        colors_min, colors_max, speed, brightness, direction, color_mode, colors,
    })
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], OrgbError> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.data.len())
            .ok_or_else(|| OrgbError::Protocol("Respuesta de dispositivo incompleta.".into()))?;
        let s = &self.data[self.at..end];
        self.at = end;
        Ok(s)
    }
    fn u16(&mut self) -> Result<u16, OrgbError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, OrgbError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32, OrgbError> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn color(&mut self) -> Result<Rgb, OrgbError> {
        let s = self.take(4)?;
        Ok(Rgb { r: s[0], g: s[1], b: s[2] })
    }
    fn string(&mut self) -> Result<String, OrgbError> {
        let n = self.u16()? as usize;
        let mut s = self.take(n)?;
        if let Some((&0, rest)) = s.split_last() {
            s = rest;
        }
        Ok(String::from_utf8_lossy(s).into_owned())
    }
    fn skip(&mut self, n: usize) -> Result<(), OrgbError> {
        self.take(n).map(|_| ())
    }
}
