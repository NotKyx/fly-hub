//! Importación de la configuración de Fly Hub 3 (`%APPDATA%\RgbHub\lighting-state.json`).
//! Solo lee ese archivo; nunca lo modifica. Los ids de 3.x (`openrgb:N`) eran posiciones y no
//! sirven: se empareja por ubicación de hardware y, si no hay ubicación, por nombre.

use crate::devices::stable_location;
use serde::Serialize;
use serde_json::Value;

use crate::zones::{ZoneLook, EFFECTS};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LegacyItem {
    pub device_id: String,
    pub name: String,
    /// `false`: Fly Hub 4 no puede representar ese estilo; el componente queda sin cambios.
    pub supported: bool,
    pub effect: String,
    pub color: String,
    pub brightness: u8,
    pub speed: u8,
    pub note: String,
    /// Efectos por zona de Fly Hub 3 (vacío si el componente usaba un solo efecto).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<ZoneLook>,
    /// Efecto propio del componente que usaba en Fly Hub 3 (por ejemplo "Rain" en la RAM Corsair).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native: Option<crate::apply::NativeLook>,
}

/// Componente detectado ahora: id de Fly Hub 4, nombre del controlador y ubicación.
pub struct Known<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub location: &'a str,
    /// Admite un efecto por zona.
    pub zoned: bool,
    /// Nombres de sus efectos propios (modos de hardware).
    pub native: Vec<String>,
}

pub fn path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("RgbHub").join("lighting-state.json"))
}

fn effect_of(name: &str) -> Option<&'static str> {
    match name.to_ascii_lowercase().as_str() {
        "__rgbhub_static__" | "static" | "direct" | "custom" => Some("static"),
        "breathing" | "color pulse" => Some("breathing"),
        "spectrum cycle" | "color cycle" | "rainbow" | "rainbow wave" => Some("cycle"),
        "off" => Some("off"),
        _ => None,
    }
}

fn pct(v: Option<&Value>) -> u8 {
    v.and_then(Value::as_f64).map(|x| x.round().clamp(0.0, 100.0) as u8).unwrap_or(100)
}

fn hex(v: Option<&Value>) -> Option<String> {
    let s = v?.as_str()?;
    let ok = s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit());
    ok.then(|| s.to_ascii_uppercase())
}

/// Zonas activas de Fly Hub 3. Las desactivadas se omiten: quedan como están.
fn zone_looks(e: &Value) -> Vec<ZoneLook> {
    let Some(zones) = e.get("Zones").and_then(Value::as_array) else { return Vec::new() };
    zones
        .iter()
        .filter(|z| z.get("Enabled").and_then(Value::as_bool).unwrap_or(true))
        .filter_map(|z| {
            let name = z.get("ZoneName").and_then(Value::as_str)?.to_string();
            let id = z.get("EffectId").and_then(Value::as_str).unwrap_or("solid").to_ascii_lowercase();
            let effect = if EFFECTS.contains(&id.as_str()) { id } else { "solid".into() };
            Some(ZoneLook {
                name,
                effect,
                color: hex(z.get("PrimaryColor")).unwrap_or_else(|| "#FFFFFF".into()),
                brightness: pct(z.get("BrightnessPercent")),
                speed: pct(z.get("SpeedPercent")),
                mono: false,
            })
        })
        .collect()
}

/// Ajustes de la app en Fly Hub 3 (`settings.json`): inicio con Windows, ventana al iniciar y bandeja.
pub fn app_settings() -> Option<Value> {
    let path = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("RgbHub").join("settings.json");
    let v: Value = serde_json::from_str(std::fs::read_to_string(path).ok()?.trim_start_matches('\u{feff}')).ok()?;
    let flag = |k: &str| v.get(k).and_then(Value::as_bool);
    Some(serde_json::json!({
        "startWithWindows": flag("StartWithWindows"),
        "showOnStartup": flag("ShowWindowOnStartup"),
        "trayMode": flag("MinimizeToTray"),
    }))
}

pub fn map(json: &Value, known: &[Known]) -> Vec<LegacyItem> {
    let mut out = Vec::new();
    let Some(entries) = json.as_array() else { return out };
    for e in entries {
        let name = e.get("DeviceName").and_then(Value::as_str).unwrap_or_default();
        let location = e.get("HardwareLocation").and_then(Value::as_str).filter(|l| !l.is_empty());
        let found = match location {
            Some(l) => known.iter().find(|k| stable_location(k.location) == stable_location(l)),
            None => known.iter().find(|k| k.name == name),
        };
        let Some(k) = found else { continue };
        if out.iter().any(|i: &LegacyItem| i.device_id == k.id) {
            continue;
        }
        let colors: Vec<String> = e.get("Colors").and_then(Value::as_array).map(|c| c.iter().filter_map(|x| hex(Some(x))).collect()).unwrap_or_default();
        let editor = e.get("Editor").and_then(Value::as_str).unwrap_or("simple");
        let effect_name = e.get("EffectName").and_then(Value::as_str).unwrap_or_default();
        let mut item = LegacyItem {
            device_id: k.id.to_string(),
            name: k.name.to_string(),
            supported: false,
            effect: "static".into(),
            color: colors.first().cloned().unwrap_or_else(|| "#FFFFFF".into()),
            brightness: pct(e.get("BrightnessPercent")),
            speed: pct(e.get("SpeedPercent")),
            note: String::new(),
            zones: Vec::new(),
            native: None,
        };
        if editor == "zones" {
            item.zones = zone_looks(e);
            if k.zoned && !item.zones.is_empty() {
                item.supported = true;
            } else {
                item.note = "Tenía efectos distintos por zona que este componente no admite; se deja como está.".into();
            }
        } else if let Some(mode) = k.native.iter().find(|m| m.eq_ignore_ascii_case(effect_name) && effect_of(effect_name).is_none()) {
            // Efecto propio del componente: se aplica igual que en Fly Hub 3.
            item.supported = true;
            item.effect = "native".into();
            item.native = Some(crate::apply::NativeLook {
                mode: mode.clone(),
                colors: colors.clone(),
                direction: e.get("Direction").and_then(Value::as_u64).map(|d| d as u32),
            });
        } else if let Some(effect) = effect_of(effect_name) {
            item.supported = true;
            item.effect = effect.into();
            if effect == "off" {
                item.brightness = 0;
            }
        } else {
            item.note = format!("El efecto \"{effect_name}\" no existe en Fly Hub 4; se deja como está.");
        }
        out.push(item);
    }
    out
}
