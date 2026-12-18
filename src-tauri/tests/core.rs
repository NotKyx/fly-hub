//! Pruebas seguras: todo corre contra un servidor OpenRGB simulado en un puerto libre.
//! Nunca se conectan al puerto 6742 ni al hardware real.

use flyhub_lib::apply::{apply_item, PlanItem};
use flyhub_lib::devices;
use flyhub_lib::openrgb::mock::{demo_controllers, MockServer, Packet};
use flyhub_lib::openrgb::parser::{parse_controller, Rgb};
use flyhub_lib::openrgb::protocol::{self as p, Client};
use flyhub_lib::settings;

fn item(effect: &str, color: &str, brightness: u8) -> PlanItem {
    PlanItem { device_id: String::new(), effect: effect.into(), color: color.into(), brightness, speed: 50, zones: Vec::new(), native: None, color2: None, direction: None }
}

fn mode_index(pk: &Packet) -> i32 {
    i32::from_le_bytes(pk.body[4..8].try_into().unwrap())
}

fn leds(pk: &Packet) -> Vec<Rgb> {
    let n = u16::from_le_bytes(pk.body[4..6].try_into().unwrap()) as usize;
    (0..n).map(|i| Rgb { r: pk.body[6 + i * 4], g: pk.body[7 + i * 4], b: pk.body[8 + i * 4] }).collect()
}

#[test]
fn reads_all_controllers_from_simulated_server() {
    let s = MockServer::start(demo_controllers()).unwrap();
    let mut cl = Client::connect(s.addr).unwrap();
    assert_eq!(cl.version(), 3);
    assert_eq!(cl.controller_count().unwrap(), 6);
    let board = cl.controller(0).unwrap();
    assert_eq!(board.name, "ASRock Motherboard");
    assert_eq!(board.zones.len(), 7);
    assert_eq!(board.colors.len(), 7);
    assert_eq!(board.modes[1].name, "Static");
    assert!(s.writes().is_empty(), "leer no debe escribir nada");
}

#[test]
fn only_validated_families_are_writable() {
    let list = devices::build(&demo_controllers());
    let writable: Vec<_> = list.iter().map(|d| (d.name.as_str(), d.writable)).collect();
    assert_eq!(writable, vec![
        ("ASRock Motherboard", true),
        ("Gigabyte GPU", true),
        ("Memoria XPG (ENE) · 1", true),
        ("Memoria XPG (ENE) · 2", true),
        ("Memoria Corsair", true),
        ("Generic RGB Controller", false),
    ]);
    assert_ne!(list[2].id, list[3].id, "dos módulos iguales en ranuras distintas no comparten id");
}

#[test]
fn ene_static_uses_per_led_static_mode_without_saving() {
    let s = MockServer::start(demo_controllers()).unwrap();
    let mut cl = Client::connect(s.addr).unwrap();
    let c = cl.controller(2).unwrap();
    apply_item(&mut cl, 2, &c, &item("static", "#FF0000", 50), false).unwrap();
    cl.controller_count().unwrap(); // misma conexión: el servidor ya procesó lo anterior
    cl.controller_count().unwrap();
    let w = s.writes();
    assert_eq!(w[0].kind, p::UPDATE_MODE);
    assert_eq!(mode_index(&w[0]), 2, "Static por LED");
    assert_eq!(w[1].kind, p::UPDATE_LEDS);
    assert!(leds(&w[1]).iter().all(|x| *x == Rgb { r: 128, g: 0, b: 0 }));
    assert!(!w.iter().any(|x| x.kind == p::SAVE_MODE), "sin persistir no se escribe la memoria del dispositivo");
}

#[test]
fn corsair_static_uses_custom_and_never_saves_without_explicit_opt_in() {
    // Regla de 3.13: la memoria Corsair solo se guardaba si el usuario lo activaba a mano.
    let s = MockServer::start(demo_controllers()).unwrap();
    let mut cl = Client::connect(s.addr).unwrap();
    let c = cl.controller(4).unwrap();
    apply_item(&mut cl, 4, &c, &item("static", "#65DED5", 100), true).unwrap();
    cl.controller_count().unwrap();
    let w = s.writes();
    assert_eq!(mode_index(&w[0]), 1, "Custom");
    assert_eq!(w[1].kind, p::UPDATE_LEDS, "el color fijo siempre termina escribiendo los LEDs");
    assert!(!w.iter().any(|x| x.kind == p::SAVE_MODE));
}

#[test]
fn manual_save_mode_is_saved_only_when_persisting() {
    // Datos inventados: el ASRock real no anuncia guardado manual (ver tests/controllers.rs).
    let s = MockServer::start(demo_controllers()).unwrap();
    let mut cl = Client::connect(s.addr).unwrap();
    let c = cl.controller(0).unwrap();
    apply_item(&mut cl, 0, &c, &item("static", "#65DED5", 100), false).unwrap();
    cl.controller_count().unwrap();
    assert!(!s.writes().iter().any(|x| x.kind == p::SAVE_MODE));
    apply_item(&mut cl, 0, &c, &item("static", "#65DED5", 100), true).unwrap();
    cl.controller_count().unwrap();
    let w = s.writes();
    assert_eq!(w.iter().filter(|x| x.kind == p::SAVE_MODE).count(), 1);
    assert_eq!(mode_index(&w[0]), 1, "Static");
}

#[test]
fn ids_survive_reordering_by_the_engine() {
    let original = demo_controllers();
    let mut reordered = original.clone();
    reordered.reverse();
    let a = devices::build(&original);
    let b = devices::build(&reordered);
    for d in &a {
        let same = b.iter().find(|x| x.id == d.id).expect("el mismo componente conserva su id");
        assert_eq!(same.writable, d.writable);
        assert_eq!(same.kind, d.kind);
    }
    // El controlador sin validar sigue sin escritura aunque cambie de posición.
    assert!(!b.iter().find(|x| x.id.contains("vid_1234")).unwrap().writable);
}

#[test]
fn gigabyte_color_cycle_gets_known_fix() {
    let s = MockServer::start(demo_controllers()).unwrap();
    let mut cl = Client::connect(s.addr).unwrap();
    let c = cl.controller(1).unwrap();
    apply_item(&mut cl, 1, &c, &item("cycle", "#FFFFFF", 100), false).unwrap();
    cl.controller_count().unwrap();
    let w = s.writes();
    assert_eq!(w[0].kind, p::UPDATE_MODE);
    assert_eq!(mode_index(&w[0]), 2);
    // Nombre "Color Cycle\0" (2 + 12 bytes) y luego el valor del modo.
    let value_at = 8 + 2 + "Color Cycle".len() + 1;
    let value = u32::from_le_bytes(w[0].body[value_at..value_at + 4].try_into().unwrap());
    assert_eq!(value, 0x10);
}

#[test]
fn off_uses_native_off_mode() {
    let s = MockServer::start(demo_controllers()).unwrap();
    let mut cl = Client::connect(s.addr).unwrap();
    let c = cl.controller(0).unwrap();
    apply_item(&mut cl, 0, &c, &item("off", "#000000", 0), false).unwrap();
    cl.controller_count().unwrap();
    let w = s.writes();
    assert_eq!(w.len(), 1);
    assert_eq!(mode_index(&w[0]), 0, "Off");
}

#[test]
fn rejects_truncated_controller_data() {
    let full = flyhub_lib::openrgb::mock::encode_controller(&demo_controllers()[0], 3);
    assert!(parse_controller(&full, 3).is_ok());
    assert!(parse_controller(&full[..full.len() - 3], 3).is_err());
    assert!(parse_controller(&[], 3).is_err());
}

#[test]
fn refuses_non_local_engine() {
    let addr = "192.168.1.10:6742".parse().unwrap();
    assert!(Client::connect(addr).is_err());
}

#[test]
fn color_helpers() {
    assert_eq!(Rgb::from_hex("#65DED5"), Some(Rgb { r: 0x65, g: 0xDE, b: 0xD5 }));
    assert_eq!(Rgb::from_hex("65DED5"), None);
    assert_eq!(Rgb::from_hex("#GGGGGG"), None);
    assert_eq!(Rgb { r: 200, g: 100, b: 0 }.scaled(50), Rgb { r: 100, g: 50, b: 0 });
}

#[test]
fn settings_roundtrip_and_backup_recovery() {
    let dir = std::env::temp_dir().join(format!("flyhub-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let v1 = serde_json::json!({ "version": 1, "power": true });
    let v2 = serde_json::json!({ "version": 1, "power": false });
    settings::save_to(&dir, &v1).unwrap();
    settings::save_to(&dir, &v2).unwrap();
    assert_eq!(settings::load_from(&dir), Some(v2));
    std::fs::write(dir.join("settings.json"), "{roto").unwrap();
    assert_eq!(settings::load_from(&dir), Some(v1), "si el archivo principal se daña, se usa la copia");
    assert!(settings::save_to(&dir, &serde_json::json!([1, 2])).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn single_colour_keeps_the_pattern_in_the_chosen_colour() {
    let look = |mono| flyhub_lib::zones::ZoneLook {
        name: "PCB".into(), effect: "neon".into(), color: "#FF0000".into(), brightness: 100, speed: 50, mono,
    };
    let multi = flyhub_lib::zones::preview_pixel(&look(false), 3, 0.2, 1.0);
    let mono = flyhub_lib::zones::preview_pixel(&look(true), 3, 0.2, 1.0);
    assert!(multi.g > 0 || multi.b > 0, "neón multicolor usa varios tonos");
    assert_eq!((mono.g, mono.b), (0, 0), "con un solo color, solo rojo");
    assert!(mono.r > 0);
}

#[test]
fn rain_drops_fall_and_respect_direction() {
    use flyhub_lib::apply::rain_frame;
    use flyhub_lib::openrgb::parser::Rgb;
    let white = Rgb { r: 255, g: 255, b: 255 };
    let colors = [white, Rgb { r: 255, g: 0, b: 0 }];
    // En 3 s, en una memoria de 5 LEDs, la gota cae y el dibujo cambia.
    let frames: Vec<_> = (0..48).map(|i| rain_frame(5, colors, 100, 100, false, 0, i as f32 / 16.0)).collect();
    assert!(frames.iter().all(|f| f.len() == 5));
    assert!(frames.windows(2).any(|w| w[0] != w[1]));
    // La gota es larga: hay cuadros con la mayor parte de la barra encendida.
    assert!(frames.iter().any(|f| f.iter().filter(|c| **c != Rgb::BLACK).count() >= 3));
    // Cabeza blanca y estela rojiza: lo más brillante tiende al blanco y lo tenue al rojo.
    let lit: Vec<Rgb> = frames.iter().flatten().copied().filter(|c| *c != Rgb::BLACK).collect();
    assert!(lit.iter().any(|c| c.r > 200 && c.g > 150));
    assert!(lit.iter().any(|c| c.r > 0 && u16::from(c.g) * 3 < u16::from(c.r)));
    // "Arriba" es el mismo dibujo invertido.
    let down = rain_frame(5, colors, 100, 50, false, 0, 0.7);
    let mut up = rain_frame(5, colors, 100, 50, true, 0, 0.7);
    up.reverse();
    assert_eq!(down, up);
    // Brillo 0: apagado.
    assert!(rain_frame(5, colors, 0, 50, false, 0, 0.7).iter().all(|c| *c == Rgb::BLACK));
}
