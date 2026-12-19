//! Servidor OpenRGB simulado. Sirve para las pruebas y para revisar la app sin tocar hardware.
//! Escucha solo en 127.0.0.1, en un puerto libre que elige el sistema.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use super::parser::{color_mode as cm, flags as f, Controller, Mode, Rgb, Zone};
use super::protocol::{self as p, write_string};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packet {
    pub device: u32,
    pub kind: u32,
    pub body: Vec<u8>,
}

pub struct MockServer {
    pub addr: SocketAddr,
    pub log: Arc<Mutex<Vec<Packet>>>,
    pub state: Arc<Mutex<Vec<Controller>>>,
    /// Como un controlador que no acepta el tamaño pedido: OpenRGB no avisa.
    pub ignore_resize: Arc<AtomicBool>,
    clients: Arc<Mutex<Vec<TcpStream>>>,
}

impl MockServer {
    pub fn start(controllers: Vec<Controller>) -> std::io::Result<MockServer> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        let log = Arc::new(Mutex::new(Vec::new()));
        let state = Arc::new(Mutex::new(controllers));
        let ignore_resize = Arc::new(AtomicBool::new(false));
        let (l2, s2, i2) = (log.clone(), state.clone(), ignore_resize.clone());
        let clients = Arc::new(Mutex::new(Vec::new()));
        let open = clients.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                open.lock().unwrap().extend(stream.try_clone());
                let (l3, s3, i3) = (l2.clone(), s2.clone(), i2.clone());
                thread::spawn(move || {
                    let _ = serve(stream, l3, s3, i3);
                });
            }
        });
        Ok(MockServer { addr, log, state, ignore_resize, clients })
    }

    /// Como OpenRGB 1.1 al conectar o quitar un USB: cambia la lista (y los índices) y avisa a todos.
    pub fn change_list(&self, edit: impl FnOnce(&mut Vec<Controller>)) {
        edit(&mut self.state.lock().unwrap());
        for c in self.clients.lock().unwrap().iter_mut() {
            let _ = reply(c, 0, p::DEVICE_LIST_UPDATED, &[]);
        }
    }

    /// Paquetes de escritura recibidos (tamaño de zonas, modos, LEDs y guardados).
    pub fn writes(&self) -> Vec<Packet> {
        self.log.lock().unwrap().iter()
            .filter(|x| matches!(x.kind, p::RESIZE_ZONE | p::UPDATE_LEDS | p::UPDATE_MODE | p::SAVE_MODE | p::SET_CUSTOM_MODE))
            .cloned().collect()
    }
}

fn serve(mut s: TcpStream, log: Arc<Mutex<Vec<Packet>>>, state: Arc<Mutex<Vec<Controller>>>, ignore_resize: Arc<AtomicBool>) -> std::io::Result<()> {
    let mut version = 0u32;
    loop {
        let mut h = [0u8; 16];
        s.read_exact(&mut h)?;
        let device = u32::from_le_bytes(h[4..8].try_into().unwrap());
        let kind = u32::from_le_bytes(h[8..12].try_into().unwrap());
        let size = u32::from_le_bytes(h[12..16].try_into().unwrap()) as usize;
        let mut body = vec![0u8; size];
        s.read_exact(&mut body)?;
        log.lock().unwrap().push(Packet { device, kind, body: body.clone() });
        match kind {
            p::REQUEST_PROTOCOL_VERSION => {
                version = p::SUPPORTED_PROTOCOL_VERSION;
                reply(&mut s, 0, kind, &version.to_le_bytes())?;
            }
            p::REQUEST_CONTROLLER_COUNT => {
                let n = state.lock().unwrap().len() as u32;
                reply(&mut s, 0, kind, &n.to_le_bytes())?;
            }
            p::REQUEST_CONTROLLER_DATA => {
                let c = state.lock().unwrap().get(device as usize).cloned();
                if let Some(c) = c {
                    reply(&mut s, device, kind, &encode_controller(&c, version))?;
                }
            }
            // Como OpenRGB 1.1: ignora en silencio lo que no puede hacer y no comprueba los límites.
            p::RESIZE_ZONE if body.len() == 8 && !ignore_resize.load(Ordering::Relaxed) => {
                let zone = u32::from_le_bytes(body[..4].try_into().unwrap()) as usize;
                let leds = u32::from_le_bytes(body[4..].try_into().unwrap()) as usize;
                if let Some(c) = state.lock().unwrap().get_mut(device as usize) {
                    if let Some(z) = c.zones.get_mut(zone).filter(|z| z.leds_min != z.leds_max) {
                        z.leds = leds;
                        let mut start = 0;
                        for z in &mut c.zones {
                            z.start = start;
                            start += z.leds;
                        }
                        c.colors.resize(start, Rgb::BLACK);
                    }
                }
            }
            p::UPDATE_LEDS => {
                if let Some(c) = state.lock().unwrap().get_mut(device as usize) {
                    let n = u16::from_le_bytes(body[4..6].try_into().unwrap()) as usize;
                    c.colors = (0..n).map(|i| Rgb { r: body[6 + i * 4], g: body[7 + i * 4], b: body[8 + i * 4] }).collect();
                }
            }
            p::UPDATE_MODE | p::SAVE_MODE => {
                if let Some(c) = state.lock().unwrap().get_mut(device as usize) {
                    c.active_mode = i32::from_le_bytes(body[4..8].try_into().unwrap());
                }
            }
            _ => {}
        }
    }
}

fn reply(s: &mut TcpStream, device: u32, kind: u32, body: &[u8]) -> std::io::Result<()> {
    s.write_all(&p::encode_header(device, kind, body.len()).unwrap())?;
    s.write_all(body)
}

pub fn encode_controller(c: &Controller, version: u32) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&c.kind.to_le_bytes());
    for s in [&c.name, &c.vendor, &c.description, &c.version, &c.serial, &c.location] {
        write_string(&mut b, s).unwrap();
    }
    b.extend_from_slice(&(c.modes.len() as u16).to_le_bytes());
    b.extend_from_slice(&c.active_mode.to_le_bytes());
    for m in &c.modes {
        // Mismo formato que encode_mode, sin el tamaño ni el índice.
        let full = p::encode_mode(0, m, version).unwrap();
        b.extend_from_slice(&full[8..]);
    }
    b.extend_from_slice(&(c.zones.len() as u16).to_le_bytes());
    for z in &c.zones {
        write_string(&mut b, &z.name).unwrap();
        for v in [1u32, z.leds_min as u32, z.leds_max as u32, z.leds as u32] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&0u16.to_le_bytes());
    }
    b.extend_from_slice(&(c.colors.len() as u16).to_le_bytes());
    for i in 0..c.colors.len() {
        write_string(&mut b, &format!("LED {}", i + 1)).unwrap();
        b.extend_from_slice(&0u32.to_le_bytes());
    }
    b.extend_from_slice(&(c.colors.len() as u16).to_le_bytes());
    for x in &c.colors {
        b.extend_from_slice(&[x.r, x.g, x.b, 0]);
    }
    let len = b.len() as u32;
    b[..4].copy_from_slice(&len.to_le_bytes());
    b
}

pub fn mode(name: &str, value: u32, flags: u32, color_mode: u32, colors: usize) -> Mode {
    Mode {
        name: name.into(), value, flags,
        speed_min: 0, speed_max: 100, brightness_min: 0, brightness_max: 100,
        colors_min: colors as u32, colors_max: colors as u32,
        speed: 50, brightness: 100, direction: 0, color_mode,
        colors: vec![Rgb { r: 47, g: 128, b: 237 }; colors],
    }
}

fn controller(kind: u32, name: &str, vendor: &str, location: &str, modes: Vec<Mode>, zones: &[(&str, usize)]) -> Controller {
    let mut start = 0;
    let zones: Vec<Zone> = zones.iter().map(|(n, l)| {
        let z = Zone { name: (*n).into(), start, leds: *l, leds_min: *l, leds_max: *l };
        start += l;
        z
    }).collect();
    Controller {
        kind, name: name.into(), vendor: vendor.into(), description: String::new(), version: String::new(),
        serial: String::new(), location: location.into(), active_mode: 0, modes, zones,
        colors: vec![Rgb { r: 101, g: 222, b: 213 }; start],
    }
}

/// Controlador ARGB sin validar cuyos canales llegan con 0 LED: hay que indicarlos para probarlo.
pub fn argb_hub() -> Controller {
    let mut c = controller(11, "Controlador ARGB", "Generic", "HID: \\\\?\\hid#vid_1234&pid_0002",
        vec![mode("Direct", 0, f::PER_LED_COLOR, cm::PER_LED, 0)],
        &[("Channel 1", 0), ("Channel 2", 0)]);
    for z in &mut c.zones {
        z.leds_max = 120;
    }
    c
}

/// Componentes inventados para probar reglas generales. Los datos reales del PC de
/// desarrollo están en `tests/fixtures/controllers` y se prueban en `tests/controllers.rs`.
pub fn demo_controllers() -> Vec<Controller> {
    let speed_bright = f::HAS_SPEED | f::HAS_BRIGHTNESS;
    vec![
        controller(0, "ASRock Motherboard", "ASRock", "HID: \\\\?\\hid#vid_26ce&pid_01a2",
            vec![mode("Off", 0, 0, cm::NONE, 0), mode("Static", 1, f::MODE_SPECIFIC_COLOR | f::MANUAL_SAVE, cm::MODE_SPECIFIC, 1),
                 mode("Breathing", 2, speed_bright | f::MODE_SPECIFIC_COLOR | f::MANUAL_SAVE, cm::MODE_SPECIFIC, 1),
                 mode("Spectrum Cycle", 4, f::HAS_SPEED | f::MANUAL_SAVE, cm::NONE, 0)],
            &[("PCH", 1), ("IO Cover", 1), ("PCB", 1), ("RGB LED 1 Header", 1), ("RGB LED 2 Header", 1), ("Addressable Header 1", 1), ("Addressable Header 2", 1)]),
        controller(2, "Gigabyte GPU", "Gigabyte", "I2C: NVIDIA, address 0x47",
            vec![mode("Direct", 0, f::PER_LED_COLOR | f::MANUAL_SAVE, cm::PER_LED, 0),
                 mode("Breathing", 2, speed_bright | f::MODE_SPECIFIC_COLOR | f::MANUAL_SAVE, cm::MODE_SPECIFIC, 1),
                 mode("Color Cycle", 4, f::HAS_SPEED | f::MANUAL_SAVE, cm::NONE, 0)],
            &[("GPU", 1)]),
        controller(1, "ENE DRAM", "ENE", "I2C: PIIX4, address 0x70",
            vec![mode("Direct", 0xFFFF, f::PER_LED_COLOR, cm::PER_LED, 0), mode("Off", 0, 0, cm::NONE, 0),
                 mode("Static", 1, f::PER_LED_COLOR, cm::PER_LED, 0),
                 mode("Breathing", 2, f::HAS_SPEED | f::PER_LED_COLOR | f::RANDOM_COLOR, cm::PER_LED, 0),
                 mode("Spectrum Cycle", 4, f::HAS_SPEED, cm::NONE, 0)],
            &[("DRAM", 8)]),
        controller(1, "ENE DRAM", "ENE", "I2C: PIIX4, address 0x71",
            vec![mode("Direct", 0xFFFF, f::PER_LED_COLOR, cm::PER_LED, 0), mode("Off", 0, 0, cm::NONE, 0),
                 mode("Static", 1, f::PER_LED_COLOR, cm::PER_LED, 0),
                 mode("Breathing", 2, f::HAS_SPEED | f::PER_LED_COLOR | f::RANDOM_COLOR, cm::PER_LED, 0),
                 mode("Spectrum Cycle", 4, f::HAS_SPEED, cm::NONE, 0)],
            &[("DRAM", 8)]),
        controller(1, "Memoria Corsair", "Corsair", "I2C: PIIX4, address 0x19",
            vec![mode("Direct", 0, f::PER_LED_COLOR, cm::PER_LED, 0), mode("Custom", 1, f::PER_LED_COLOR | f::MANUAL_SAVE, cm::PER_LED, 0),
                 mode("Breathing", 2, f::HAS_SPEED | f::MODE_SPECIFIC_COLOR | f::MANUAL_SAVE, cm::MODE_SPECIFIC, 2),
                 mode("Rainbow Wave", 3, f::HAS_SPEED | f::MANUAL_SAVE, cm::NONE, 0)],
            &[("DRAM", 6)]),
        controller(11, "Generic RGB Controller", "Unknown", "HID: \\\\?\\hid#vid_1234",
            vec![mode("Direct", 0, f::PER_LED_COLOR, cm::PER_LED, 0)],
            &[("Channel 1", 4)]),
    ]
}
