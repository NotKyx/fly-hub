//! SOLO LECTURA: pregunta al controlador ASRock (comando 0x11) qué tiene guardado cada zona.
//! No envía ningún comando de escritura (0x10) ni de guardado (0x12).
//!
//! Uso: cargo run --example asrock_probe -- <ruta a hidapi.dll> "<ubicación HID de OpenRGB>" <zonas>
use flyhub_lib::asrock::{hid_path, Device};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let path = hid_path(&a[2]).expect("no es un controlador ASRock Polychrome USB");
    let zones: u8 = a[3].parse().unwrap();
    let mut d = Device::open(std::path::Path::new(&a[1]), &path).unwrap_or_else(|e| panic!("{e}"));
    for z in 0..zones.min(8) {
        match d.read_zone(z) {
            Ok(s) => println!("zona {z}: modo {:>2} color {:02X}{:02X}{:02X} velocidad {}", s.mode, s.raw[0], s.raw[1], s.raw[2], s.speed),
            Err(e) => println!("zona {z}: {e}"),
        }
    }
}
