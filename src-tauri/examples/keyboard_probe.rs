//! Prueba controlada en un teclado MADLIONS real. Necesita FLYHUB_REAL_KEYBOARD=1.
//!
//!   leer:      keyboard_probe read <carpeta>
//!   una tecla: keyboard_probe key  <carpeta> <posición 0-74>
//!   efecto:    keyboard_probe fx   <carpeta> <segundos>
//!
//! `fx` prueba el efecto doble, con varias combinaciones, y devuelve los colores.
//! `read` muestra la configuración sin escribir. `key` guarda la copia en esa carpeta, cambia un
//! poco una sola tecla, comprueba que las demás siguen igual y deja todo como estaba.
use flyhub_lib::keyboard::{read, restore, save, Usb};
use flyhub_lib::keyfx::{Fx, Idle, Look, Press, Spec};

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().collect();
    let [_, mode, dir, rest @ ..] = a.as_slice() else { return Err("Uso: keyboard_probe read|key|fx <carpeta> [posición o segundos]".into()) };
    let dir = std::path::Path::new(dir);
    let mut usb = Usb::open()?.ok_or("El teclado no está conectado, o falta FLYHUB_REAL_KEYBOARD=1.")?;
    let before = read(&mut usb, dir)?;
    println!("{}", serde_json::to_string(&before).map_err(|e| e.to_string())?);
    if mode == "fx" {
        let wait = std::time::Duration::from_secs(rest.first().and_then(|n| n.parse().ok()).unwrap_or(10));
        let mut look = Look {
            idle: Idle::Breathing, idle_color: [0, 90, 255], idle_speed: 30, idle_level: 60,
            press: Press::Fade, press_color: [255, 60, 0], press_random: false, press_speed: 80, press_level: 100, press_reach: 100,
        };
        let spec = |look| Spec { looks: vec![look; before.config.keys.len()], white: [255, 131, 110], brightness: before.config.light.brightness };
        let fx = Fx::start(spec(look), dir.to_path_buf(), Some(usb))?;
        std::thread::sleep(wait);
        for (idle, press) in [(Idle::Aurora, Press::Ripple), (Idle::Fire, Press::Prism), (Idle::Stars, Press::Cross), (Idle::Vortex, Press::Heat)] {
            (look.idle, look.press) = (idle, press);
            let changed = fx.change(spec(look));
            std::thread::sleep(wait);
            let live = fx.live();
            println!("{idle:?} y {press:?}: {}", changed && live.colors.is_some_and(|c| c.iter().any(|c| *c != [0; 3])) && live.depth.len() == before.config.keys.len());
        }
        drop(fx);
        let mut usb = Usb::open()?.ok_or("El teclado se desconectó.")?;
        println!("todo como al principio: {}", read(&mut usb, dir)?.config == before.config);
        return Ok(());
    }
    if mode != "key" {
        return Ok(());
    }
    let at: usize = rest.first().and_then(|n| n.parse().ok()).filter(|n| *n < before.config.keys.len()).ok_or("Posición inválida.")?;
    let step = |v: u16| if v >= 200 { v - 2 } else { v + 2 };
    let original = &before.config;
    let mut failed = false;
    // Cada ajuste por separado: si uno falla se sabe cuál, y qué valor dejó el teclado.
    for name in ["actuación", "rapid trigger", "zona muerta", "brillo", "rojo", "azul", "naranja tenue", "respiración", "apagado", "tecla naranja", "tecla azul oscura"] {
        let mut c = original.clone();
        match name {
            "actuación" => c.keys[at].actuation = step(c.keys[at].actuation),
            "rapid trigger" => c.keys[at].press = step(c.keys[at].press),
            "zona muerta" => c.dead_release = step(c.dead_release),
            "rojo" => c.light.color = [255, 0, 0],
            "azul" => c.light.color = [0, 128, 255],
            "naranja tenue" => (c.light.color, c.light.brightness) = ([255, 64, 0], 30),
            "respiración" => (c.light.effect, c.light.speed) = (6, 200),
            "apagado" => c.light.effect = 0,
            "tecla naranja" => c.colors[at] = [255, 64, 0],
            "tecla azul oscura" => c.colors[at] = [10, 40, 90],
            _ => c.light.brightness = if c.light.brightness > 100 { c.light.brightness - 10 } else { c.light.brightness + 10 },
        }
        let result = save(&mut usb, dir, &c);
        let got = read(&mut usb, dir)?.config;
        println!("{name}: {}", if result.is_ok() { "correcto" } else { "NO quedó como se pidió" });
        if result.is_err() {
            failed = true;
            for (i, (g, w)) in got.keys.iter().zip(&c.keys).enumerate().filter(|(_, (g, w))| g != w) {
                println!("  tecla {i}: pedido {w:?}, quedó {g:?}");
            }
            println!("  zonas pedidas {}/{}, quedaron {}/{}", c.dead_press, c.dead_release, got.dead_press, got.dead_release);
            println!("  color pedido {:?}, quedó {:?}", c.colors[at], got.colors[at]);
            println!("  luz pedida {:?}, quedó {:?}", c.light, got.light);
        }
    }
    restore(&mut usb, dir)?;
    let after = read(&mut usb, dir)?;
    println!("restaurado igual que al principio: {}", after.config == *original);
    if failed { Err("Algún ajuste no quedó como se pidió.".into()) } else { Ok(()) }
}
