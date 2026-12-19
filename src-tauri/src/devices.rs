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
    /// Sin validar, pero la persona puede probarlo y activarlo por su cuenta (ver `can_try`).
    pub experimental: bool,
    /// Canales a los que se les puede indicar cuántos LED tienen conectados (ver `channels`).
    pub channels: Vec<Channel>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Channel {
    /// Posición en `Controller::zones`.
    pub zone: u32,
    pub name: String,
    pub leds: usize,
    pub min: usize,
    pub max: usize,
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

/// Componentes sin validar que se pueden probar con un color fijo. Solo por USB (la RAM y las gráficas
/// van por buses donde un error es más grave) y solo con modo directo, que no guarda en su memoria.
/// Las MSI quedan fuera: OpenRGB documenta que su código dañó el controlador RGB de algunas placas.
pub fn can_try(c: &Controller) -> bool {
    trial_rules(c) && !c.colors.is_empty()
}

/// Canales de tamaño variable. Solo en componentes que se podrían probar: los validados, la RAM
/// y las MSI no se tocan.
pub fn channels(c: &Controller) -> Vec<Channel> {
    if !trial_rules(c) {
        return Vec::new();
    }
    c.zones.iter().enumerate().filter(|(_, z)| z.leds_min < z.leds_max).map(|(i, z)| Channel {
        zone: i as u32, name: z.name.clone(), leds: z.leds, min: z.leds_min, max: z.leds_max,
    }).collect()
}

/// Reglas de `can_try` sin contar los LED: muchos controladores ARGB llegan con 0.
fn trial_rules(c: &Controller) -> bool {
    let text = format!(" {} {} {} ", c.vendor, c.name, c.description);
    let msi = [" msi ", "micro-star", "mystic light", " ms-7"].iter().any(|t| has(&text, t));
    let usb = ["HID:", "USB:"].iter().any(|p| c.location.trim_start().starts_with(p));
    !allows_writes(c) && usb && !msi && c.kind != 1
        && !crate::zones::saves_on_every_change(c) && crate::apply::direct_mode(c).is_some()
}

fn display_name(c: &Controller) -> String {
    if c.name.eq_ignore_ascii_case("ENE DRAM") {
        return "Memoria XPG (ENE)".into();
    }
    c.name.trim().to_string()
}

/// Ubicación con el nombre que usaba OpenRGB hasta la 1.0rc3.1, para reconocer lo guardado con
/// cualquier versión del motor. Desde la 1.1 escribe "I2C: PawnIO SMBus i801 0, address 0x59"
/// donde antes decía "I2C: i801, address 0x59".
pub fn stable_location(location: &str) -> String {
    let location = location.trim();
    let short = || {
        let (bus, address) = location.strip_prefix("I2C: PawnIO SMBus ")?.split_once(", address ")?;
        let name = match bus.rsplit_once(' ')?.0 {
            "piix4_0" | "piix4_1" => "piix4",
            "SkylakeIMC_0" | "SkylakeIMC_1" => "Intel Skylake IMC",
            other => other,
        };
        Some(format!("I2C: {name}, address {address}"))
    };
    short().unwrap_or_else(|| location.to_string())
}

/// Identificador estable: la ubicación física no cambia aunque OpenRGB reordene la lista.
pub fn stable_id(c: &Controller) -> String {
    format!("orgb:{}|{}", stable_location(&c.location), c.name.trim())
}

/// ¿Es el mismo componente? Compara la ubicación completa: el índice cambia al conectar o quitar un USB.
pub fn same(a: &Controller, b: &Controller) -> bool {
    a.location == b.location && a.name == b.name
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
        experimental: can_try(c),
        channels: channels(c),
    }).collect();
    // Los nombres antiguos no distinguían el segundo bus. Si hay un componente en la misma dirección
    // de los dos, el del primero conserva el identificador de siempre y el otro usa el completo.
    let ids: Vec<String> = out.iter().map(|d| d.id.clone()).collect();
    for (d, c) in out.iter_mut().zip(controllers) {
        if c.location.contains("_1 1, address ") && ids.iter().filter(|i| **i == d.id).count() > 1 {
            d.id = format!("orgb:{}|{}", c.location.trim(), c.name.trim());
        }
    }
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

#[cfg(test)]
mod tests {
    use super::stable_location;

    #[test]
    fn both_engine_spellings_name_the_same_place() {
        assert_eq!(stable_location("I2C: PawnIO SMBus i801 0, address 0x59"), "I2C: i801, address 0x59");
        assert_eq!(stable_location("I2C: PawnIO SMBus piix4_1 1, address 0x70"), "I2C: piix4, address 0x70");
        assert_eq!(stable_location("I2C: PawnIO SMBus SkylakeIMC_0 0, address 0x58"), "I2C: Intel Skylake IMC, address 0x58");
        for same in ["I2C: i801, address 0x59", "I2C: Nvidia NvAPI I2C on GPU 0, address 0x63", r"HID: \\?\HID#VID_26CE", ""] {
            assert_eq!(stable_location(same), same);
        }
    }
}
