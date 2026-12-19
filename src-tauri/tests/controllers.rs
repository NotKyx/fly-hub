//! Pruebas con muestras anónimas de controladores (placa, gráfica, memorias y un mando que no es
//! compatible). Se leyeron en modo solo lectura con `examples/read_only_dump.rs`, sin número de
//! serie ni identificadores del equipo. Todo corre contra el servidor simulado.

use flyhub_lib::apply::{apply_item, PlanItem};
use flyhub_lib::devices;
use flyhub_lib::openrgb::mock::{MockServer, Packet};
use flyhub_lib::openrgb::parser::{parse_controller, Controller};
use flyhub_lib::openrgb::protocol::{self as p, Client};

const CORSAIR: u32 = 0;
const ENE_1: u32 = 1;
const GPU: u32 = 3;
const OTHER: u32 = 4;
const BOARD: u32 = 5;

fn fixtures() -> Vec<Controller> {
    // FLYHUB_FIXTURES permite pasar las mismas pruebas sobre una lectura de otra versión del motor.
    let dir = std::env::var_os("FLYHUB_FIXTURES").map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/controllers"));
    let version: u32 = std::fs::read_to_string(dir.join("version.txt")).unwrap().trim().parse().unwrap();
    (0..6)
        .map(|i| parse_controller(&std::fs::read(dir.join(format!("controller_{i}.bin"))).unwrap(), version).unwrap())
        .collect()
}

fn item(effect: &str, brightness: u8) -> PlanItem {
    PlanItem { device_id: String::new(), effect: effect.into(), color: "#65DED5".into(), brightness, speed: 50, zones: Vec::new(), native: None, color2: None, direction: None }
}

/// Aplica y devuelve los paquetes que recibió el servidor simulado.
fn run(device: u32, effect: &str, brightness: u8, persist: bool) -> (Controller, Vec<Packet>) {
    let s = MockServer::start(fixtures()).unwrap();
    let mut cl = Client::connect(s.addr).unwrap();
    let c = cl.controller(device).unwrap();
    apply_item(&mut cl, device, &c, &item(effect, brightness), persist).unwrap();
    cl.controller_count().unwrap(); // misma conexión: lo anterior ya fue procesado
    (c, s.writes())
}

fn mode_name(c: &Controller, pk: &Packet) -> String {
    let i = i32::from_le_bytes(pk.body[4..8].try_into().unwrap()) as usize;
    c.modes[i].name.clone()
}

fn modes_used(c: &Controller, w: &[Packet]) -> Vec<String> {
    w.iter().filter(|x| x.kind == p::UPDATE_MODE).map(|x| mode_name(c, x)).collect()
}

fn saves(w: &[Packet]) -> usize {
    w.iter().filter(|x| x.kind == p::SAVE_MODE).count()
}

#[test]
fn real_snapshot_is_complete() {
    let list = devices::build(&fixtures());
    let summary: Vec<_> = list.iter().map(|d| (d.kind.to_string(), d.writable)).collect();
    assert_eq!(summary, [("ram", true), ("ram", true), ("ram", true), ("gpu", true), ("other", false), ("board", true)].map(|(k, w)| (k.to_string(), w)).to_vec());
    assert!(fixtures().iter().all(|c| c.serial.is_empty()), "los datos de prueba no llevan número de serie");
}

/// Lo guardado con el motor anterior debe seguir encontrando a cada memoria.
#[test]
fn saved_settings_survive_the_engine_update() {
    let rename = |from: &str, to: &str| {
        let mut list = fixtures();
        list.iter_mut().for_each(|c| c.location = c.location.replace(from, to));
        list
    };
    let old = rename("I2C: PawnIO SMBus i801 0,", "I2C: i801,");
    let new = rename("I2C: i801,", "I2C: PawnIO SMBus i801 0,");
    assert_ne!(old[0].location, new[0].location);
    let ids = |list: &[Controller]| devices::build(list).into_iter().map(|d| d.id).collect::<Vec<_>>();
    assert!(ids(&new)[0].starts_with("orgb:I2C: i801, address 0x59|"));
    assert_eq!(ids(&old), ids(&new));
}

#[test]
fn same_address_on_two_buses_stays_separate() {
    let ram = fixtures().swap_remove(ENE_1 as usize);
    let on = |bus: u32| {
        let mut c = ram.clone();
        c.location = format!("I2C: PawnIO SMBus piix4_{bus} {bus}, address 0x72");
        c
    };
    let ids = |list: &[Controller]| devices::build(list).into_iter().map(|d| d.id).collect::<Vec<_>>();
    let (a, b) = (ids(&[on(0), on(1)]), ids(&[on(1), on(0)]));
    assert_eq!(a[0], "orgb:I2C: piix4, address 0x72|ENE DRAM");
    assert_ne!(a[0], a[1]);
    assert_eq!((&a[0], &a[1]), (&b[1], &b[0]), "no depende del orden");
    assert_eq!(ids(&[on(1)]), [a[0].clone()], "solo en el segundo bus: conserva lo guardado");
}

#[test]
fn unsupported_device_is_never_written() {
    let list = devices::build(&fixtures());
    assert!(!list[OTHER as usize].writable);
}

#[test]
fn every_effect_maps_to_a_native_mode_on_each_writable_device() {
    // Qué modo real usa cada efecto. Si un nombre cambia en una versión de OpenRGB, esta prueba avisa.
    let expected: &[(u32, &str, &str)] = &[
        (CORSAIR, "static", "Custom"),
        (CORSAIR, "breathing", "Color Pulse"),
        (CORSAIR, "cycle", "Rainbow Wave"),
        (ENE_1, "static", "Static"),
        (ENE_1, "breathing", "Breathing"),
        (ENE_1, "cycle", "Spectrum Cycle"),
        (ENE_1, "off", "Off"),
        (GPU, "static", "Direct"),
        (GPU, "breathing", "Breathing"),
        (GPU, "cycle", "Spectrum Cycle"),
        (BOARD, "static", "Static"),
        (BOARD, "breathing", "Breathing"),
        (BOARD, "cycle", "Spectrum Cycle"),
        (BOARD, "off", "Off"),
    ];
    for (device, effect, mode) in expected {
        let (c, w) = run(*device, effect, 100, false);
        assert_eq!(modes_used(&c, &w), vec![mode.to_string()], "{} / {effect}", c.name);
        assert_eq!(saves(&w), 0, "{} / {effect}: sin persistir no se guarda", c.name);
    }
}

#[test]
fn off_without_native_mode_paints_black() {
    for device in [CORSAIR, GPU] {
        let (c, w) = run(device, "off", 100, false);
        let leds = w.iter().find(|x| x.kind == p::UPDATE_LEDS).expect("escribe LEDs");
        let n = u16::from_le_bytes(leds.body[4..6].try_into().unwrap()) as usize;
        assert_eq!(n, c.colors.len());
        assert!(leds.body[6..6 + n * 4].iter().all(|b| *b == 0), "{} queda en negro", c.name);
    }
}

#[test]
fn flash_memory_rules_on_real_devices() {
    // Corsair: 3.13 solo guardaba si el usuario lo activaba a mano.
    assert_eq!(saves(&run(CORSAIR, "static", 100, true).1), 0);
    // ASRock y ENE: sus modos no anuncian guardado manual, así que no se guarda.
    assert_eq!(saves(&run(BOARD, "static", 100, true).1), 0);
    assert_eq!(saves(&run(ENE_1, "static", 100, true).1), 0);
    // GPU Gigabyte: Direct sí anuncia guardado; se guarda una vez y se repite el color.
    let (_, w) = run(GPU, "static", 100, true);
    assert_eq!(saves(&w), 1);
    let kinds: Vec<u32> = w.iter().map(|x| x.kind).collect();
    assert_eq!(kinds, vec![p::UPDATE_MODE, p::UPDATE_LEDS, p::SAVE_MODE, p::UPDATE_LEDS]);
}

#[test]
fn gigabyte_color_cycle_value_is_corrected() {
    let c = &fixtures()[GPU as usize];
    let cc = c.modes.iter().find(|m| m.name == "Color Cycle").unwrap();
    // Hasta OpenRGB 1.0rc3.1 el controlador reportaba un valor erróneo; la 1.1 ya trae el bueno.
    assert!([0x110, 0x10].contains(&cc.value));
}

#[test]
fn reversed_speed_ranges_are_respected() {
    // ENE (4..0) y ASRock (255..0) anuncian la velocidad al revés: el mínimo es el número mayor.
    let (c, w) = run(BOARD, "breathing", 100, false);
    let m = &c.modes[2];
    assert_eq!((m.speed_min, m.speed_max), (255, 0));
    let speed_at = 8 + 2 + "Breathing".len() + 1 + 4 + 4 + 4 * 6; // nombre, valor, flags y 6 rangos
    let speed = u32::from_le_bytes(w[0].body[speed_at..speed_at + 4].try_into().unwrap());
    assert!((126..=129).contains(&speed), "50% de 255..0 da un valor intermedio, no {speed}");
}

#[test]
fn zone_studio_only_where_it_is_safe() {
    let all = fixtures();
    let list = devices::build(&all);
    let studio: Vec<&str> = list.iter().filter(|d| d.zone_studio).map(|d| d.kind).collect();
    assert_eq!(studio, vec!["board"], "solo la placa: ENE queda fuera (igual que 3.13) y la Corsair guarda sola");
    assert_eq!(list[BOARD as usize].zones.len(), 7);
    assert!(!list[CORSAIR as usize].animatable, "la Corsair RS nunca recibe animaciones por software");
    assert!(!flyhub_lib::apply::can_animate(&all[CORSAIR as usize]));
    assert!(list[ENE_1 as usize].animatable && list[GPU as usize].animatable);
}

#[test]
fn board_zones_use_direct_mode_and_never_save() {
    use flyhub_lib::zones::{self, ZoneLook};
    let s = MockServer::start(fixtures()).unwrap();
    let mut cl = Client::connect(s.addr).unwrap();
    let c = cl.controller(BOARD).unwrap();
    let looks = vec![
        ZoneLook { name: "PCH".into(), effect: "solid".into(), color: "#FF0000".into(), brightness: 100, speed: 50, mono: false },
        ZoneLook { name: "PCB".into(), effect: "stack".into(), color: "#FFFFFF".into(), brightness: 100, speed: 50, mono: false },
    ];
    let animated = zones::apply(&mut cl, BOARD, &c, &looks).unwrap();
    cl.controller_count().unwrap();
    assert!(animated, "stack es animado: Fly Hub debe quedar activo");
    let w = s.writes();
    let kinds: Vec<u32> = w.iter().map(|x| x.kind).collect();
    assert_eq!(kinds, vec![p::SET_CUSTOM_MODE, p::UPDATE_LEDS]);
    assert_eq!(saves(&w), 0);

    let frame = zones::render(&c, &looks, 0.0);
    let pch = c.zones.iter().find(|z| z.name == "PCH").unwrap();
    assert!(frame[pch.start..pch.start + pch.leds].iter().all(|x| (x.r, x.g, x.b) == (255, 0, 0)));
    let io = c.zones.iter().find(|z| z.name == "IO Cover").unwrap();
    assert_eq!(frame[io.start..io.start + io.leds], c.colors[io.start..io.start + io.leds], "las zonas sin configurar quedan como están");
}

#[test]
fn zones_are_refused_on_unsafe_devices() {
    use flyhub_lib::zones::{self, ZoneLook};
    let s = MockServer::start(fixtures()).unwrap();
    let mut cl = Client::connect(s.addr).unwrap();
    let look = vec![ZoneLook { name: "DRAM".into(), effect: "rainbow".into(), color: "#FFFFFF".into(), brightness: 100, speed: 50, mono: false }];
    for dev in [CORSAIR, ENE_1] {
        let c = cl.controller(dev).unwrap();
        assert!(zones::apply(&mut cl, dev, &c, &look).is_err());
    }
    cl.controller_count().unwrap();
    assert!(s.writes().is_empty());
}

#[test]
fn corsair_native_rain_is_written_once_like_fly_hub_3() {
    use flyhub_lib::apply::{configure_native, NativeLook};
    let ctrls = fixtures();
    let corsair = ctrls.iter().find(|c| c.name.contains("Corsair")).unwrap();
    let n = NativeLook { mode: "Rain".into(), colors: vec!["#FFFFFF".into(), "#FF0000".into()], direction: Some(3) };
    let (i, m) = configure_native(corsair, &n, 100, 100).expect("Rain existe");
    assert_eq!(corsair.modes[i].name, "Rain");
    assert_eq!(m.colors.len(), 2);
    assert_eq!(m.direction, 3);
    assert_eq!(m.speed, corsair.modes[i].speed_max, "velocidad 100 %");
    // Direct/Custom nunca se ofrecen como efecto propio.
    assert!(configure_native(corsair, &NativeLook { mode: "Direct".into(), colors: vec![], direction: None }, 100, 50).is_none());
}

#[test]
fn only_safe_unvalidated_devices_can_be_tried() {
    let all = fixtures();
    let tryable: Vec<bool> = devices::build(&all).iter().map(|d| d.experimental).collect();
    assert_eq!(tryable, [false, false, false, false, true, false], "los validados no son experimentales");

    let base = all[OTHER as usize].clone();
    let refused = |why: &str, edit: &dyn Fn(&mut Controller)| {
        let mut c = base.clone();
        edit(&mut c);
        assert!(!devices::can_try(&c), "{why}");
    };
    refused("placa MSI", &|c| { c.kind = 0; c.vendor = "MSI".into(); });
    refused("MSI solo por el nombre", &|c| c.name = "MS-7C00".into());
    refused("RAM", &|c| c.kind = 1);
    refused("bus I2C", &|c| c.location = "I2C: i801, address 0x40".into());
    refused("red", &|c| c.location = "IP: 192.168.0.2".into());
    refused("sin LED", &|c| c.colors.clear());
    refused("sin modo directo", &|c| c.modes.retain(|m| m.name != "Direct"));
    refused("guarda con cada cambio", &|c| c.modes[0].flags |= flyhub_lib::openrgb::parser::flags::AUTOMATIC_SAVE);
}

#[test]
fn experimental_writes_use_direct_mode_and_never_save() {
    use flyhub_lib::apply::apply_experimental;
    use flyhub_lib::openrgb::parser::{flags, Rgb};
    let mut all = fixtures();
    // Aunque el modo anuncie guardado manual, en prueba no se guarda.
    all[OTHER as usize].modes[0].flags |= flags::MANUAL_SAVE;
    let s = MockServer::start(all).unwrap();
    let mut cl = Client::connect(s.addr).unwrap();
    let c = cl.controller(OTHER).unwrap();
    apply_experimental(&mut cl, OTHER, &c, Rgb { r: 255, g: 0, b: 0 }, 100).unwrap();
    cl.controller_count().unwrap();
    let w = s.writes();
    assert_eq!(w.iter().map(|x| x.kind).collect::<Vec<_>>(), [p::UPDATE_MODE, p::UPDATE_LEDS]);
    assert_eq!(modes_used(&c, &w), ["Direct"]);
    assert!(s.state.lock().unwrap()[OTHER as usize].colors.iter().all(|x| (x.r, x.g, x.b) == (255, 0, 0)));

    let ram = cl.controller(CORSAIR).unwrap();
    assert!(apply_experimental(&mut cl, CORSAIR, &ram, Rgb::BLACK, 100).is_err());
    cl.controller_count().unwrap();
    assert_eq!(s.writes().len(), 2, "lo que no se puede probar no recibe nada");
}

#[test]
fn report_has_no_personal_identifiers() {
    use flyhub_lib::report::{build, Answer};
    let mut c = fixtures().swap_remove(OTHER as usize);
    c.serial = "SERIE123".into();
    c.name = "Controlador SERIE123".into();
    c.location = r"HID: \\?\HID#VID_1A2B&PID_3C4D&MI_00#8&instancia&0&0000#{guid}".into();
    let text = build(&c, &[Answer::Ok, Answer::Other, Answer::None]);
    assert!(text.contains("Conexión: HID 1a2b:3c4d"), "{text}");
    assert!(text.contains("Rojo: se vio bien") && text.contains("Verde: se vio otro color") && text.contains("Azul: no cambió"));
    for private in ["SERIE123", "instancia", "guid"] {
        assert!(!text.contains(private), "{private} en:\n{text}");
    }
    c.location = "IP: 192.168.0.2".into();
    assert!(!build(&c, &[]).contains("192.168"));
}

#[test]
fn led_limits_are_read_from_the_engine() {
    use flyhub_lib::openrgb::mock::argb_hub;
    let s = MockServer::start(vec![argb_hub()]).unwrap();
    let c = Client::connect(s.addr).unwrap().controller(0).unwrap();
    assert_eq!(c, argb_hub());
    assert_eq!(c.zones.iter().map(|z| (z.leds, z.leds_min, z.leds_max)).collect::<Vec<_>>(), [(0, 0, 120), (0, 0, 120)]);
    assert!(fixtures().iter().all(|c| c.zones.iter().all(|z| z.leds_min <= z.leds && z.leds <= z.leds_max)));
}

#[test]
fn empty_argb_hub_can_be_tried_after_setting_its_leds() {
    use flyhub_lib::apply::apply_experimental;
    use flyhub_lib::channels::{resize, Size};
    use flyhub_lib::openrgb::{mock::argb_hub, parser::Rgb};
    let s = MockServer::start(vec![argb_hub()]).unwrap();
    let mut cl = Client::connect(s.addr).unwrap();
    let c = cl.controller(0).unwrap();
    assert!(!devices::can_try(&c));
    assert_eq!(devices::channels(&c).len(), 2);

    // El primer canal no cambia y no se envía.
    assert!(resize(&mut cl, 0, &c, &[Size { zone: 0, leds: 0 }, Size { zone: 1, leds: 16 }]).unwrap().is_empty());
    let w = s.writes();
    assert_eq!(w.iter().map(|x| (x.kind, x.body.clone())).collect::<Vec<_>>(), [(p::RESIZE_ZONE, vec![1, 0, 0, 0, 16, 0, 0, 0])]);

    // Al volver a conectar sigue configurado, y la prueba pinta los 16.
    let mut cl = Client::connect(s.addr).unwrap();
    let c = cl.controller(0).unwrap();
    assert!(devices::build(std::slice::from_ref(&c))[0].experimental);
    for color in [Rgb { r: 255, g: 0, b: 0 }, Rgb { r: 0, g: 255, b: 0 }, Rgb { r: 0, g: 0, b: 255 }] {
        apply_experimental(&mut cl, 0, &c, color, 100).unwrap();
        cl.controller_count().unwrap();
        assert_eq!(s.state.lock().unwrap()[0].colors, vec![color; 16]);
    }
    assert_eq!(saves(&s.writes()), 0);
}

#[test]
fn unsafe_channel_changes_send_nothing() {
    use flyhub_lib::channels::{resize, Size};
    use flyhub_lib::openrgb::mock::argb_hub;
    let refused = |why: &str, sizes: &[(u32, u32)], edit: &dyn Fn(&mut Controller)| {
        let mut c = argb_hub();
        edit(&mut c);
        let s = MockServer::start(vec![c.clone()]).unwrap();
        let sizes: Vec<Size> = sizes.iter().map(|&(zone, leds)| Size { zone, leds }).collect();
        assert!(resize(&mut Client::connect(s.addr).unwrap(), 0, &c, &sizes).is_err(), "{why}");
        assert!(s.writes().is_empty(), "{why}");
    };
    refused("más del máximo", &[(0, 8), (1, 121)], &|_| {});
    refused("menos del mínimo", &[(0, 1)], &|c| { c.zones[0].leds_min = 2; });
    refused("canal inexistente", &[(2, 8)], &|_| {});
    refused("canal repetido", &[(0, 8), (0, 9)], &|_| {});
    refused("canal de tamaño fijo", &[(0, 8)], &|c| c.zones[0].leds_max = 0);
    refused("más LED de los que caben", &[(0, 40000), (1, 40000)], &|c| c.zones.iter_mut().for_each(|z| z.leds_max = 50000));
    refused("MSI", &[(0, 8)], &|c| c.vendor = "MSI".into());
    refused("RAM", &[(0, 8)], &|c| c.kind = 1);
    refused("bus I2C", &[(0, 8)], &|c| c.location = "I2C: i801, address 0x40".into());
    refused("validado", &[(0, 8)], &|c| { c.vendor = "ASRock".into(); c.kind = 0; });
    refused("sin modo directo", &[(0, 8)], &|c| c.modes.clear());

    // La lista cambió de orden: en esa posición ya hay otro componente.
    let mut other = argb_hub();
    other.location.push_str("&otro");
    let s = MockServer::start(vec![other]).unwrap();
    assert!(resize(&mut Client::connect(s.addr).unwrap(), 0, &argb_hub(), &[Size { zone: 0, leds: 8 }]).is_err());
    assert!(s.writes().is_empty());
}

#[test]
fn channels_the_engine_ignores_are_reported() {
    use flyhub_lib::channels::{resize, Size};
    use flyhub_lib::openrgb::mock::argb_hub;
    let s = MockServer::start(vec![argb_hub()]).unwrap();
    s.ignore_resize.store(true, std::sync::atomic::Ordering::Relaxed);
    let rejected = resize(&mut Client::connect(s.addr).unwrap(), 0, &argb_hub(), &[Size { zone: 0, leds: 8 }]).unwrap();
    assert_eq!(rejected, ["Channel 1 quedó en 0 LED"]);
}

#[test]
fn unplugging_a_device_never_confuses_the_client() {
    let all = fixtures();
    let s = MockServer::start(all.clone()).unwrap();
    let mut cl = Client::connect(s.addr).unwrap();
    assert!(!cl.list_changed().unwrap());
    s.change_list(|l| drop(l.remove(OTHER as usize)));
    // El aviso llega antes que la respuesta: no es un error y queda anotado.
    assert_eq!(cl.controller_count().unwrap(), 5);
    assert!(cl.list_changed().unwrap());
    assert!(!cl.list_changed().unwrap());
    let now = cl.controllers().unwrap();
    assert!(devices::same(&now[OTHER as usize], &all[BOARD as usize]), "la placa ocupa el lugar del que se quitó");
}

#[test]
fn animation_follows_its_device_when_the_list_changes() {
    use flyhub_lib::apply::{AnimTarget, Animator};
    use flyhub_lib::openrgb::parser::Rgb;
    use std::time::Duration;
    let all = fixtures();
    let s = MockServer::start(all.clone()).unwrap();
    let gpu = all[GPU as usize].clone();
    let _a = Animator::start(s.addr, vec![AnimTarget::Wave { index: GPU, controller: gpu, color: Rgb { r: 255, g: 0, b: 0 }, brightness: 100, speed: 100 }]);
    let targets = || { s.log.lock().unwrap().iter().filter(|x| x.kind == p::UPDATE_LEDS).map(|x| x.device).collect::<Vec<_>>() };
    std::thread::sleep(Duration::from_millis(400));
    assert!(!targets().is_empty() && targets().iter().all(|d| *d == GPU));

    s.change_list(|l| drop(l.remove(CORSAIR as usize)));
    std::thread::sleep(Duration::from_millis(150)); // el cuadro que ya iba en camino
    s.log.lock().unwrap().clear();
    std::thread::sleep(Duration::from_millis(400));
    assert!(!targets().is_empty() && targets().iter().all(|d| *d == GPU - 1), "sigue a la gráfica: {:?}", targets());

    s.change_list(|l| drop(l.remove(GPU as usize - 1)));
    std::thread::sleep(Duration::from_millis(150));
    s.log.lock().unwrap().clear();
    std::thread::sleep(Duration::from_millis(300));
    assert!(targets().is_empty(), "si se quitó, no se anima otro en su lugar");
}
