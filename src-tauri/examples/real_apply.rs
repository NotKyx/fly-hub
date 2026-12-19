//! Prueba de escritura controlada en UN componente real, sin ventana y sin guardar en su memoria.
//!
//!   aplicar:    real_apply apply   <host:puerto> <índice> <texto_del_nombre> <efecto> <#color> <brillo>
//!   zonas:      real_apply zones   <host:puerto> <índice> <texto_del_nombre> <segundos> <zona=efecto:#color:brillo>...
//!   restaurar:  real_apply restore <host:puerto> <índice> <texto_del_nombre> <carpeta_foto>
//!
//! Reglas: solo componentes con permiso de escritura; nunca guarda (persist = false); el nombre
//! debe coincidir para no escribir en otro componente si OpenRGB cambió el orden; los componentes
//! que guardan solos en su memoria (Corsair) se rechazan.
use std::net::SocketAddr;

use flyhub_lib::apply::{apply_item, PlanItem};
use flyhub_lib::devices;
use flyhub_lib::openrgb::parser::{color_mode, flags, parse_controller, Controller};
use flyhub_lib::openrgb::protocol::Client;

const AUTOMATIC_SAVE: u32 = 0x200;

fn fail(msg: &str) -> ! {
    eprintln!("DETENIDO: {msg}");
    std::process::exit(2);
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 5 {
        fail("faltan argumentos");
    }
    let addr: SocketAddr = a[2].parse().unwrap_or_else(|_| fail("dirección inválida"));
    if !addr.ip().is_loopback() {
        fail("solo este equipo");
    }
    let index: u32 = a[3].parse().unwrap_or_else(|_| fail("índice inválido"));
    let expect = a[4].to_lowercase();

    let mut cl = Client::connect(addr).unwrap_or_else(|e| fail(&e.to_string()));
    let count = cl.controller_count().unwrap_or_else(|e| fail(&e.to_string()));
    let all: Vec<Controller> = (0..count).map(|i| cl.controller(i).unwrap_or_else(|e| fail(&e.to_string()))).collect();
    let list = devices::build(&all);
    let c = all.get(index as usize).unwrap_or_else(|| fail("ese índice no existe"));
    if !c.name.to_lowercase().contains(&expect) {
        fail(&format!("el componente {index} es \"{}\", no \"{}\"", c.name, a[4]));
    }
    if !list[index as usize].writable {
        fail("ese componente es de solo lectura en Fly Hub");
    }
    if c.modes.iter().any(|m| m.flags & AUTOMATIC_SAVE != 0) {
        fail("este componente guarda solo en su memoria con cada cambio; queda fuera de la prueba");
    }

    match a[1].as_str() {
        "apply" => {
            if a.len() < 8 {
                fail("faltan efecto, color o brillo");
            }
            let item = PlanItem {
                device_id: list[index as usize].id.clone(),
                effect: a[5].clone(),
                color: a[6].clone(),
                brightness: a[7].parse().unwrap_or_else(|_| fail("brillo inválido")),
                speed: 50,
                zones: Vec::new(),
                native: None,
                color2: None,
                direction: None,
            };
            apply_item(&mut cl, index, c, &item, false).unwrap_or_else(|e| fail(&e.to_string()));
            cl.controller_count().unwrap_or_else(|e| fail(&e.to_string()));
            println!("Aplicado en \"{}\": {} {} {}% (sin guardar en memoria)", c.name, a[5], a[6], a[7]);
        }
        "wave" => {
            // real_apply wave <host:puerto> <índice> <nombre> <#color> <brillo> <segundos (máx. 120)>
            if a.len() < 8 {
                fail("faltan color, brillo o segundos");
            }
            let brightness: u8 = a[6].parse().unwrap_or_else(|_| fail("brillo inválido"));
            let secs: u64 = a[7].parse::<u64>().unwrap_or_else(|_| fail("segundos inválidos")).min(120);
            let item = PlanItem {
                device_id: list[index as usize].id.clone(),
                effect: "wave".into(),
                color: a[5].clone(),
                brightness,
                speed: 50,
                zones: Vec::new(),
                native: None,
                color2: None,
                direction: None,
            };
            apply_item(&mut cl, index, c, &item, false).unwrap_or_else(|e| fail(&e.to_string()));
            let color = flyhub_lib::openrgb::parser::Rgb::from_hex(&a[5]).unwrap_or_else(|| fail("color inválido"));
            let anim = flyhub_lib::apply::Animator::start(
                addr,
                vec![flyhub_lib::apply::AnimTarget::Wave { index, controller: c.clone(), color, brightness, speed: 50 }],
            );
            println!("Ola en \"{}\" durante {secs} s (sin guardar en memoria)", c.name);
            std::thread::sleep(std::time::Duration::from_secs(secs));
            drop(anim);
            println!("Ola detenida");
        }
        "zones" => {
            if a.len() < 7 {
                fail("faltan segundos o zonas");
            }
            let secs: u64 = a[5].parse::<u64>().unwrap_or_else(|_| fail("segundos inválidos")).min(120);
            let looks: Vec<flyhub_lib::zones::ZoneLook> = a[6..]
                .iter()
                .map(|z| {
                    let (name, rest) = z.split_once('=').unwrap_or_else(|| fail("usa zona=efecto:#color:brillo"));
                    let p: Vec<&str> = rest.split(':').collect();
                    if p.len() != 3 || !flyhub_lib::zones::EFFECTS.contains(&p[0]) {
                        fail(&format!("zona inválida: {z}"));
                    }
                    flyhub_lib::zones::ZoneLook {
                        name: name.into(),
                        effect: p[0].into(),
                        color: p[1].into(),
                        brightness: p[2].parse().unwrap_or_else(|_| fail("brillo inválido")),
                        speed: 50,
                        mono: false,
                    }
                })
                .collect();
            let animated = flyhub_lib::zones::apply(&mut cl, index, c, &looks).unwrap_or_else(|e| fail(&e.to_string()));
            cl.controller_count().unwrap_or_else(|e| fail(&e.to_string()));
            if animated {
                let anim = flyhub_lib::apply::Animator::start(
                    addr,
                    vec![flyhub_lib::apply::AnimTarget::Zones { index, controller: c.clone(), looks }],
                );
                std::thread::sleep(std::time::Duration::from_secs(secs));
                drop(anim);
            }
            println!("Zonas aplicadas en \"{}\" (sin guardar en memoria)", c.name);
        }
        "restore" => {
            let dir = std::path::Path::new(a.get(5).map(String::as_str).unwrap_or_else(|| fail("falta la carpeta de la foto")));
            let version: u32 = std::fs::read_to_string(dir.join("version.txt")).unwrap().trim().parse().unwrap();
            let raw = std::fs::read(dir.join(format!("controller_{index}.bin"))).unwrap_or_else(|_| fail("no hay foto de ese componente"));
            let before = parse_controller(&raw, version).unwrap_or_else(|e| fail(&e.to_string()));
            if before.name != c.name || before.location != c.location {
                fail("la foto es de otro componente");
            }
            let mi = usize::try_from(before.active_mode).unwrap_or_else(|_| fail("la foto no tiene modo activo"));
            let m = &before.modes[mi];
            if m.flags & (flags::MANUAL_SAVE | AUTOMATIC_SAVE) != 0 {
                fail("ese modo guarda en memoria; no se restaura automáticamente");
            }
            cl.update_mode(index, mi, m).unwrap_or_else(|e| fail(&e.to_string()));
            std::thread::sleep(std::time::Duration::from_millis(60));
            if m.color_mode == color_mode::PER_LED && !before.colors.is_empty() {
                cl.update_leds(index, &before.colors).unwrap_or_else(|e| fail(&e.to_string()));
            }
            cl.controller_count().unwrap_or_else(|e| fail(&e.to_string()));
            println!("Restaurado \"{}\" a su modo \"{}\" y sus colores anteriores", c.name, m.name);
        }
        _ => fail("usa apply o restore"),
    }
}
