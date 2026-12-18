//! Importación desde Fly Hub 3 con el formato real de `lighting-state.json` (datos de ejemplo).
use flyhub_lib::legacy::{map, Known};
use serde_json::json;

fn known() -> Vec<Known<'static>> {
    vec![
        Known { id: "orgb:I2C: i801, address 0x72|ENE DRAM", name: "ENE DRAM", location: "I2C: i801, address 0x72", zoned: false, native: vec![] },
        Known { id: "orgb:I2C: i801, address 0x73|ENE DRAM", name: "ENE DRAM", location: "I2C: i801, address 0x73", zoned: false, native: vec![] },
        Known { id: "orgb:GPU", name: "Gigabyte GPU", location: "I2C: Nvidia NvAPI I2C on GPU 0, address 0x63", zoned: false, native: vec![] },
        Known { id: "orgb:BOARD", name: "ASRock Motherboard", location: "HID: board", zoned: true, native: vec![] },
        Known { id: "orgb:CORSAIR", name: "Memoria Corsair", location: "I2C: i801, address 0x59", zoned: false, native: vec!["Color Shift".into(), "Rain".into(), "Visor".into()] },
    ]
}

#[test]
fn imports_matching_by_location_then_name() {
    let state = json!([
        { "DeviceId": "openrgb:4", "DeviceName": "ASRock Motherboard", "Editor": "zones", "EffectName": null,
          "Colors": [], "BrightnessPercent": 0, "SpeedPercent": 0, "HardwareLocation": "HID: board",
          "Zones": [
            { "ZoneName": "PCH", "EffectId": "neon", "PrimaryColor": "#FFFFFF", "SpeedPercent": 14.1, "BrightnessPercent": 100, "Enabled": true },
            { "ZoneName": "IO Cover", "EffectId": "solid", "PrimaryColor": "#16e3ff", "SpeedPercent": 0, "BrightnessPercent": 80, "Enabled": true },
            { "ZoneName": "PCB", "EffectId": "stack", "PrimaryColor": "#FFFFFF", "SpeedPercent": 52.9, "BrightnessPercent": 100, "Enabled": true },
            { "ZoneName": "Addressable Header 1", "EffectId": "solid", "PrimaryColor": "#FFFFFF", "Enabled": false }
          ] },
        { "DeviceId": "openrgb:0", "DeviceName": "Memoria Corsair", "Editor": "simple", "EffectName": "Rain", "Direction": 3,
          "Colors": ["#FFFFFF", "#FF0000"], "BrightnessPercent": 100, "SpeedPercent": 100, "HardwareLocation": "I2C: i801, address 0x59" },
        { "DeviceId": "openrgb:3", "DeviceName": "Gigabyte GPU", "Editor": "simple", "EffectName": "__RGBHUB_STATIC__",
          "Colors": ["#ffffff"], "BrightnessPercent": 100, "SpeedPercent": 50, "HardwareLocation": null },
        { "DeviceId": "openrgb:5", "DeviceName": "PRO X Wireless", "Editor": "simple", "EffectName": "__RGBHUB_STATIC__",
          "Colors": ["#00E0FF"], "BrightnessPercent": 100, "SpeedPercent": 50, "HardwareLocation": "HID: mouse" },
        { "DeviceId": "openrgb:1", "DeviceName": "XPG / ADATA RGB DDR4 · módulo 1", "Editor": "simple", "EffectName": "Static",
          "Colors": ["#FF0000"], "BrightnessPercent": 80, "SpeedPercent": 50, "HardwareLocation": "I2C: i801, address 0x72" },
        { "DeviceId": "openrgb:2", "DeviceName": "XPG / ADATA RGB DDR4 · módulo 2", "Editor": "simple", "EffectName": "Breathing",
          "Colors": ["#00FF00"], "BrightnessPercent": 100, "SpeedPercent": 30.4, "HardwareLocation": "I2C: i801, address 0x73" }
    ]);
    let items = map(&state, &known());
    let get = |id: &str| items.iter().find(|i| i.device_id == id).unwrap_or_else(|| panic!("falta {id}"));

    assert_eq!(items.len(), 5, "el mouse que ya no está conectado se ignora");
    let board = get("orgb:BOARD");
    assert!(board.supported, "la placa admite efectos por zona");
    let zones: Vec<(&str, &str, &str, u8)> =
        board.zones.iter().map(|z| (z.name.as_str(), z.effect.as_str(), z.color.as_str(), z.brightness)).collect();
    assert_eq!(zones, vec![("PCH", "neon", "#FFFFFF", 100), ("IO Cover", "solid", "#16E3FF", 80), ("PCB", "stack", "#FFFFFF", 100)],
        "las zonas desactivadas quedan como están");
    let corsair = get("orgb:CORSAIR");
    // Como en Fly Hub 3: su efecto propio "Rain" con sus dos colores, velocidad y dirección.
    assert!(corsair.supported, "{}", corsair.note);
    let n = corsair.native.as_ref().expect("efecto propio");
    assert_eq!(n.mode, "Rain");
    assert_eq!(n.colors, vec!["#FFFFFF".to_string(), "#FF0000".to_string()]);
    assert_eq!(n.direction, Some(3));
    assert_eq!(corsair.speed, 100);
    let gpu = get("orgb:GPU");
    assert!(gpu.supported, "la GPU sin ubicación se empareja por nombre");
    assert_eq!((gpu.effect.as_str(), gpu.color.as_str(), gpu.brightness), ("static", "#FFFFFF", 100));
    let ram1 = get("orgb:I2C: i801, address 0x72|ENE DRAM");
    assert_eq!((ram1.effect.as_str(), ram1.color.as_str(), ram1.brightness), ("static", "#FF0000", 80));
    let ram2 = get("orgb:I2C: i801, address 0x73|ENE DRAM");
    assert_eq!((ram2.effect.as_str(), ram2.speed), ("breathing", 30));
}

#[test]
fn bad_files_import_nothing() {
    assert!(map(&json!({}), &known()).is_empty());
    assert!(map(&json!([{ "DeviceName": 5 }]), &known()).is_empty());
}
