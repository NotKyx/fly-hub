//! Convierte controladores de OpenRGB en dispositivos para la interfaz y decide
//! cuáles pueden recibir escritura (portado de `ControllerSupportPolicy.cs`).

use serde::Serialize;

use crate::openrgb::parser::Controller;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub kind: &'static str,
    pub writable: bool,
    /// Zonas con LEDs, en orden.
    pub zones: Vec<String>,
    /// Permite un efecto distinto en cada zona (estudio por zonas).
    pub zone_studio: bool,
    /// Puede recibir animaciones por software (no guarda en su memoria con cada cambio).
    pub animatable: bool,
    /// Efectos propios del componente (modos de hardware), como en Fly Hub 3.
    pub native_modes: Vec<NativeMode>,
    /// Placa ASRock Polychrome USB: cada zona recibe su efecto oficial por USB y lo corre la
    /// propia placa (como Fly Hub 3), en vez de animarlo Fly Hub.
    pub hardware_zones: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NativeMode {
    pub name: String,
    /// Cuántos colores pide el efecto (0 = usa sus propios colores).
    pub colors: u32,
    pub speed: bool,
    pub brightness: bool,
    pub direction: bool,
}

fn native_modes(c: &Controller) -> Vec<NativeMode> {
    use crate::openrgb::parser::{color_mode as cm, flags as f};
    if !allows_writes(c) {
        return Vec::new();
    }
    c.modes.iter().filter(|m| crate::apply::native_mode_ok(m)).map(|m| NativeMode {
        name: m.name.clone(),
        colors: match m.color_mode {
            cm::MODE_SPECIFIC => m.colors_max.max(m.colors_min).max(1).min(4),
            cm::PER_LED => 1,
            _ => 0,
        },
        speed: m.flags & f::HAS_SPEED != 0,
        brightness: m.flags & f::HAS_BRIGHTNESS != 0,
        direction: m.flags & crate::apply::DIRECTION_MASK != 0,
    }).collect()
}

pub fn kind_of(c: &Controller) -> &'static str {
    match c.kind {
        0 => "board",
        1 => "ram",
        2 => "gpu",
        _ => "other",
    }
}

fn has(text: &str, term: &str) -> bool {
    text.to_lowercase().contains(&term.to_lowercase())
}

/// Marca reconocible a partir de lo que reporta OpenRGB.
pub fn manufacturer(c: &Controller) -> String {
    let text = format!(" {} {} {} ", c.vendor, c.name, c.description);
    const BRANDS: &[(&str, &[&str])] = &[
        ("ASRock", &["asrock", "polychrome"]),
        ("Corsair", &["corsair", "vengeance"]),
        ("Gigabyte", &["gigabyte", "aorus", "vision"]),
        ("XPG / ADATA", &["xpg", "adata"]),
        ("ASUS", &["asus", "republic of gamers", "aura"]),
        ("MSI", &["micro-star", " msi ", "mystic light"]),
        ("Kingston", &["kingston", "hyperx", "fury"]),
        ("G.Skill", &["g.skill", "trident z"]),
    ];
    for (brand, terms) in BRANDS {
        if terms.iter().any(|t| has(&text, t)) {
            return (*brand).into();
        }
    }
    if c.name.eq_ignore_ascii_case("ENE DRAM") || has(&c.vendor, "ENE") {
        return "XPG / ENE".into();
    }
    let v = c.vendor.trim();
    if v.is_empty() || v.eq_ignore_ascii_case("unknown") { "No reportado".into() } else { v.into() }
}

/// Familias validadas en hardware físico. Todo lo demás se muestra en solo lectura.
pub fn allows_writes(c: &Controller) -> bool {
    if c.colors.is_empty() && c.modes.is_empty() {
        return false;
    }
    let maker = manufacturer(c);
    let kind = kind_of(c);
    if has(&maker, "ASRock") && kind == "board" {
        return true;
    }
    if has(&maker, "Gigabyte") && kind == "gpu" {
        return true;
    }
    if has(&maker, "Corsair") && kind == "ram" {
        return true;
    }
    kind == "ram" && (has(&maker, "XPG") || has(&maker, "ADATA") || has(&c.name, "ENE DRAM"))
}

fn display_name(c: &Controller) -> String {
    if c.name.eq_ignore_ascii_case("ENE DRAM") {
        return "Memoria XPG (ENE)".into();
    }
    c.name.trim().to_string()
}

/// Identificador estable: la ubicación física no cambia aunque OpenRGB reordene la lista.
pub fn stable_id(c: &Controller) -> String {
    format!("orgb:{}|{}", c.location.trim(), c.name.trim())
}

/// Construye la lista; numera los nombres repetidos ("Memoria XPG (ENE) · 2").
pub fn build(controllers: &[Controller]) -> Vec<Device> {
    let mut out: Vec<Device> = controllers.iter().map(|c| Device {
        id: stable_id(c),
        name: display_name(c),
        vendor: manufacturer(c),
        kind: kind_of(c),
        writable: allows_writes(c),
        zones: c.zones.iter().filter(|z| z.leds > 0).map(|z| z.name.clone()).collect(),
        zone_studio: allows_writes(c) && crate::zones::supports_zones(c),
        animatable: allows_writes(c) && !crate::zones::saves_on_every_change(c),
        native_modes: native_modes(c),
        hardware_zones: allows_writes(c) && crate::zones::supports_zones(c) && crate::asrock::hid_path(&c.location).is_some(),
    }).collect();
    let names: Vec<String> = out.iter().map(|d| d.name.clone()).collect();
    let mut seen = std::collections::HashMap::<String, usize>::new();
    for d in &mut out {
        if names.iter().filter(|n| **n == d.name).count() > 1 {
            let n = seen.entry(d.name.clone()).or_insert(0);
            *n += 1;
            d.name = format!("{} · {}", d.name, n);
        }
    }
    out
}
