//! Lectura de SOLO LECTURA de un OpenRGB que ya está corriendo.
//! Envía únicamente tres tipos de mensaje: versión (40), cantidad (0) y datos de componente (1).
//! No usa `Client`, así que no tiene ningún camino para escribir en el hardware.
//!
//! Uso: cargo run --example read_only_dump -- <host:puerto> <carpeta_crudos> <carpeta_fixtures>
//! - carpeta_crudos: respuestas tal cual (incluyen números de serie; no van al repositorio).
//! - carpeta_fixtures: copia sin número de serie, para las pruebas.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

use flyhub_lib::devices;
use flyhub_lib::openrgb::mock::encode_controller;
use flyhub_lib::openrgb::parser::parse_controller;
use flyhub_lib::openrgb::protocol::{decode_header, encode_header};

const READ_ONLY: [u32; 3] = [40, 0, 1];

fn request(s: &mut TcpStream, device: u32, packet: u32, body: &[u8]) -> Vec<u8> {
    assert!(READ_ONLY.contains(&packet), "solo se permiten mensajes de lectura");
    let mut frame = encode_header(device, packet, body.len()).unwrap().to_vec();
    frame.extend_from_slice(body);
    s.write_all(&frame).unwrap();
    let mut h = [0u8; 16];
    s.read_exact(&mut h).unwrap();
    let (kind, size) = decode_header(&h).unwrap();
    assert_eq!(kind, packet, "respuesta inesperada");
    let mut payload = vec![0u8; size as usize];
    s.read_exact(&mut payload).unwrap();
    payload
}

/// Quita el identificador de instancia de Windows de las rutas HID (propio de cada PC).
fn anonymize(location: &str) -> String {
    let mut parts: Vec<String> = location.split('#').map(str::to_string).collect();
    if location.contains("HID#") && parts.len() >= 4 {
        parts[2] = "0&00000000&0&0000".into();
    }
    parts.join("#")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let addr: SocketAddr = args.get(1).map(String::as_str).unwrap_or("127.0.0.1:6742").parse().unwrap();
    assert!(addr.ip().is_loopback(), "solo este equipo");
    let raw_dir = PathBuf::from(args.get(2).expect("falta carpeta de crudos"));
    let fix_dir = PathBuf::from(args.get(3).expect("falta carpeta de fixtures"));
    std::fs::create_dir_all(&raw_dir).unwrap();
    std::fs::create_dir_all(&fix_dir).unwrap();

    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let server = u32::from_le_bytes(request(&mut s, 0, 40, &3u32.to_le_bytes())[..4].try_into().unwrap());
    let version = server.min(3);
    let count = u32::from_le_bytes(request(&mut s, 0, 0, &[])[..4].try_into().unwrap());
    println!("protocolo servidor {server}, usado {version}, componentes {count}\n");

    let mut controllers = Vec::new();
    for i in 0..count {
        let raw = request(&mut s, i, 1, &version.to_le_bytes());
        std::fs::write(raw_dir.join(format!("controller_{i}.bin")), &raw).unwrap();
        let mut c = parse_controller(&raw, version).expect("no se pudo leer el componente");
        c.serial.clear();
        c.location = anonymize(&c.location);
        std::fs::write(fix_dir.join(format!("controller_{i}.bin")), encode_controller(&c, version)).unwrap();
        controllers.push(c);
    }
    std::fs::write(fix_dir.join("version.txt"), version.to_string()).unwrap();

    let list = devices::build(&controllers);
    for (i, (c, d)) in controllers.iter().zip(&list).enumerate() {
        println!("#{i} {} | fabricante \"{}\" | tipo {} | escritura {} | modo activo {}", c.name, c.vendor, c.kind, d.writable, c.active_mode);
        println!("   ubicación {} | {} zonas | {} LEDs", c.location, c.zones.len(), c.colors.len());
        for (mi, m) in c.modes.iter().enumerate() {
            println!(
                "   modo {mi:>2} {:<22} valor 0x{:<4x} flags 0x{:<4x} color_mode {} colores {}..{} brillo {}..{} vel {}..{}",
                m.name, m.value, m.flags, m.color_mode, m.colors_min, m.colors_max,
                m.brightness_min, m.brightness_max, m.speed_min, m.speed_max
            );
        }
        println!();
    }
}
