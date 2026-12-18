//! SOLO LECTURA: muestra cómo cambian los colores de una zona durante unos segundos.
//! Usa únicamente los mensajes de lectura 40, 0 y 1 (no puede escribir en el hardware).
//!
//! Uso: cargo run --example watch_zone -- <host:puerto> <nombre del componente> <zona> <segundos>
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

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

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let addr: SocketAddr = a[1].parse().unwrap();
    assert!(addr.ip().is_loopback(), "solo este equipo");
    let (name, zone, secs) = (&a[2], &a[3], a[4].parse::<f32>().unwrap().min(20.0));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let server = u32::from_le_bytes(request(&mut s, 0, 40, &3u32.to_le_bytes())[..4].try_into().unwrap());
    let v = server.min(3);
    let count = u32::from_le_bytes(request(&mut s, 0, 0, &[])[..4].try_into().unwrap());
    let idx = (0..count).find(|&i| parse_controller(&request(&mut s, i, 1, &v.to_le_bytes()), v).map(|c| c.name.contains(name.as_str())).unwrap_or(false)).expect("no encontrado");
    let start = Instant::now();
    while start.elapsed().as_secs_f32() < secs {
        let c = parse_controller(&request(&mut s, idx, 1, &v.to_le_bytes()), v).unwrap();
        let z = c.zones.iter().find(|z| z.name == *zone).expect("zona");
        let cols: Vec<String> = c.colors[z.start..z.start + z.leds].iter().map(|x| format!("{:02X}{:02X}{:02X}", x.r, x.g, x.b)).collect();
        println!("{:5.2}s modo {} | {}", start.elapsed().as_secs_f32(), c.modes.get(c.active_mode as usize).map(|m| m.name.as_str()).unwrap_or("?"), cols.join(" "));
        std::thread::sleep(Duration::from_millis(250));
    }
}
