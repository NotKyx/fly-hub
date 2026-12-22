//! Efecto doble del teclado MADLIONS: uno en reposo y otro al pulsar.
//!
//! El teclado solo guarda un efecto, así que Fly Hub dibuja los cuadros y se los envía en el modo
//! «Por tecla», sin guardarlos en su memoria. Lo que baja cada tecla lo cuenta el propio teclado:
//! no se leen las teclas de Windows, y ese dato no se guarda ni sale de aquí.
//!
//! Al terminar se devuelven los colores y el efecto que tenía. Mientras tanto quedan en
//! `keyboard-fx.json`, por si Fly Hub o el PC se cierran de golpe.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::keyboard::{self, Config, Light, Link, Usb, COLUMNS, KEYS};

const FRAME: Duration = Duration::from_millis(33);
const RETRY: Duration = Duration::from_secs(3);
/// Centésimas de milímetro para contar una pulsación, y para darla por terminada.
const DOWN: u16 = 60;
const UP: u16 = 30;

type Rgb = [u8; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Idle {
    /// Los colores que la persona pintó en cada tecla.
    Keys,
    Solid,
    Breathing,
    Wave,
    Rainbow,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Press {
    /// La tecla se enciende y se apaga poco a poco.
    Fade,
    /// Una onda sale de la tecla.
    Ripple,
    /// Más color cuanto más baja la tecla.
    Depth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spec {
    pub idle: Idle,
    pub idle_color: Rgb,
    pub press: Press,
    pub press_color: Rgb,
    /// De 0 a 100.
    pub speed: u8,
    /// En la escala del teclado.
    pub brightness: u8,
}

/// Lo que tenía el teclado antes del efecto.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Base {
    pub light: Light,
    pub colors: Vec<Rgb>,
}

/// Centro de cada tecla, en anchos de tecla. `None` donde no hay ninguna.
fn places() -> [Option<(f32, f32)>; KEYS] {
    // (columna, ancho). Las que no aparecen miden 1 y siguen a la anterior.
    const ROWS: [&[(usize, f32)]; 5] = [
        &[(0, 1.0), (1, 1.0), (2, 1.0), (3, 1.0), (4, 1.0), (5, 1.0), (6, 1.0), (7, 1.0), (8, 1.0), (9, 1.0), (10, 1.0), (11, 1.0), (12, 1.0), (13, 2.0), (14, 1.0)],
        &[(0, 1.5), (1, 1.0), (2, 1.0), (3, 1.0), (4, 1.0), (5, 1.0), (6, 1.0), (7, 1.0), (8, 1.0), (9, 1.0), (10, 1.0), (11, 1.0), (12, 1.0), (13, 1.5), (14, 1.0)],
        &[(0, 1.75), (1, 1.0), (2, 1.0), (3, 1.0), (4, 1.0), (5, 1.0), (6, 1.0), (7, 1.0), (8, 1.0), (9, 1.0), (10, 1.0), (11, 1.0), (13, 2.25), (14, 1.0)],
        &[(0, 2.25), (2, 1.0), (3, 1.0), (4, 1.0), (5, 1.0), (6, 1.0), (7, 1.0), (8, 1.0), (9, 1.0), (10, 1.0), (11, 1.0), (12, 1.75), (13, 1.0), (14, 1.0)],
        &[(0, 1.25), (1, 1.25), (2, 1.25), (6, 6.25), (9, 1.0), (10, 1.0), (11, 1.0), (12, 1.0), (13, 1.0), (14, 1.0)],
    ];
    let mut out = [None; KEYS];
    for (r, row) in ROWS.iter().enumerate() {
        let mut x = 0.0;
        for (col, width) in *row {
            out[r * COLUMNS + col] = Some((x + width / 2.0, r as f32));
            x += width;
        }
    }
    out
}

fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let k = k.clamp(0.0, 1.0);
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * k).round() as u8)
}

fn hue(h: f32) -> Rgb {
    let h = h.rem_euclid(1.0) * 6.0;
    [5.0, 3.0, 1.0].map(|n: f32| {
        let k = (n + h) % 6.0;
        ((1.0 - k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8
    })
}

/// Pulsaciones vivas y cuánto brilla cada tecla.
struct Scene {
    places: [Option<(f32, f32)>; KEYS],
    down: [bool; KEYS],
    glow: [f32; KEYS],
    hits: Vec<(usize, f32)>,
    last: f32,
}

impl Scene {
    fn new() -> Scene {
        Scene { places: places(), down: [false; KEYS], glow: [0.0; KEYS], hits: vec![], last: 0.0 }
    }

    /// Un cuadro en el segundo `t`, con el recorrido de cada tecla en `depth`.
    fn frame(&mut self, s: &Spec, own: &[Rgb], depth: &[u16], t: f32) -> Vec<Rgb> {
        let pace = f32::from(s.speed.min(100)) / 100.0;
        let fade = 1.2 - pace; // segundos hasta apagarse
        let passed = (t - self.last).max(0.0);
        self.last = t;
        for i in 0..KEYS {
            if self.places[i].is_none() {
                continue;
            }
            let was = self.down[i];
            self.down[i] = depth[i] > if was { UP } else { DOWN };
            if self.down[i] && !was {
                self.hits.push((i, t));
            }
            self.glow[i] = if self.down[i] { 1.0 } else { (self.glow[i] - passed / fade).max(0.0) };
        }
        let (reach, life) = (6.0 + 14.0 * pace, 1.2); // teclas por segundo, segundos
        self.hits.retain(|(_, at)| t - at < life);
        // Muchas ondas juntas no se distinguen: quedan las últimas.
        let extra = self.hits.len().saturating_sub(12);
        self.hits.drain(..extra);

        let hz = 0.1 + 0.6 * pace;
        (0..KEYS).map(|i| {
            let Some((x, y)) = self.places[i] else { return [0; 3] };
            let pulse = |phase: f32| 0.5 - 0.5 * (std::f32::consts::TAU * phase).cos();
            let base = match s.idle {
                Idle::Keys => own[i],
                Idle::Solid => s.idle_color,
                Idle::Breathing => mix([0; 3], s.idle_color, 0.12 + 0.88 * pulse(t * hz)),
                Idle::Wave => mix([0; 3], s.idle_color, 0.12 + 0.88 * pulse(t * hz - x / 16.0)),
                Idle::Rainbow => hue(x / 16.0 - t * hz * 0.5),
                Idle::Off => [0; 3],
            };
            let k = match s.press {
                Press::Fade => self.glow[i],
                Press::Depth => f32::from(depth[i]) / 350.0,
                Press::Ripple => self.hits.iter().map(|(from, at)| {
                    let (fx, fy) = self.places[*from].unwrap_or((x, y));
                    let (age, far) = (t - at, (x - fx).hypot(y - fy));
                    let edge = far - age * reach;
                    (-edge * edge / 1.4).exp() * (1.0 - age / life)
                }).fold(0.0, f32::max),
            };
            mix(base, s.press_color, k)
        }).collect()
    }
}

fn file(dir: &Path) -> PathBuf {
    dir.join("keyboard-fx.json")
}

fn load(dir: &Path) -> Option<Base> {
    let b: Base = serde_json::from_str(&std::fs::read_to_string(file(dir)).ok()?).ok()?;
    (b.colors.len() == KEYS).then_some(b)
}

/// Guarda lo que tiene el teclado antes de tocarlo. Si quedó de un cierre brusco, vale lo de entonces.
fn capture(link: &mut dyn Link, dir: &Path) -> Result<Base, String> {
    let now = keyboard::read(link, dir)?;
    if !now.writable {
        return Err("Esta versión del teclado todavía no está probada.".into());
    }
    if let Some(old) = load(dir) {
        return Ok(old);
    }
    let base = Base { light: now.config.light, colors: now.config.colors };
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join("keyboard-fx.json.tmp");
    std::fs::write(&tmp, serde_json::to_string(&base).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, file(dir)).map_err(|e| e.to_string())?;
    Ok(base)
}

fn give_back(link: &mut dyn Link, dir: &Path, base: &Base) -> Result<(), String> {
    keyboard::paint(link, &base.colors, None)?;
    keyboard::set_light(link, &base.light)?;
    let _ = std::fs::remove_file(file(dir));
    Ok(())
}

/// Si un cierre brusco dejó el último cuadro en el teclado, devuelve sus colores.
pub fn recover(link: &mut dyn Link, dir: &Path) -> Result<(), String> {
    match load(dir) {
        Some(base) => give_back(link, dir, &base),
        None => Ok(()),
    }
}

/// Mientras el efecto está en marcha, el teclado muestra cuadros: la configuración real es `base`.
pub fn hide_frames(config: &mut Config, base: &Base) {
    config.light = base.light;
    config.colors.clone_from(&base.colors);
}

/// Efecto en marcha. Al soltarlo se detiene y devuelve los colores.
pub struct Fx {
    base: Arc<Mutex<Option<Base>>>,
    send: Option<Sender<Spec>>,
    thread: Option<JoinHandle<()>>,
}

impl Fx {
    /// `usb`: el teclado ya abierto. Sin él, se espera a que lo conecten.
    pub fn start(spec: Spec, dir: PathBuf, usb: Option<Usb>) -> Result<Fx, String> {
        let mut usb = usb;
        let first = usb.as_mut().map(|u| capture(u, &dir)).transpose()?;
        let base = Arc::new(Mutex::new(first));
        let (send, orders) = channel();
        let shared = base.clone();
        let thread = std::thread::spawn(move || {
            let (mut spec, mut stop) = (spec, false);
            while !stop {
                if let Some(mut link) = usb.take() {
                    let known = shared.lock().ok().and_then(|b| b.clone());
                    if let Ok(b) = known.map_or_else(|| capture(&mut link, &dir), Ok) {
                        if let Ok(mut s) = shared.lock() {
                            *s = Some(b.clone());
                        }
                        // `Err`: se desconectó. Se vuelve a buscar más abajo.
                        stop = play(&mut link, &mut spec, &b, &orders).is_ok();
                        if stop {
                            let _ = give_back(&mut link, &dir, &b);
                            break;
                        }
                    }
                }
                match orders.recv_timeout(RETRY) {
                    Ok(s) => spec = s,
                    Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => {}
                }
                usb = Usb::open().ok().flatten();
            }
        });
        Ok(Fx { base, send: Some(send), thread: Some(thread) })
    }

    pub fn change(&self, spec: Spec) -> bool {
        self.send.as_ref().is_some_and(|s| s.send(spec).is_ok())
    }

    pub fn base(&self) -> Option<Base> {
        self.base.lock().ok().and_then(|b| b.clone())
    }
}

impl Drop for Fx {
    fn drop(&mut self) {
        self.send = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Dibuja hasta que se cierre `orders` (`Ok`) o falle el teclado (`Err`).
fn play(link: &mut dyn Link, spec: &mut Spec, base: &Base, orders: &std::sync::mpsc::Receiver<Spec>) -> Result<(), String> {
    let light = |s: &Spec| Light { effect: keyboard::PER_KEY, brightness: s.brightness.min(keyboard::MAX_BRIGHTNESS), ..base.light };
    keyboard::set_light(link, &light(spec))?;
    let (start, mut scene) = (Instant::now(), Scene::new());
    let mut shown: Option<Vec<Rgb>> = None;
    let mut next = Instant::now();
    loop {
        next = (next + FRAME).max(Instant::now());
        let depth = keyboard::read_depth(link)?;
        let frame = scene.frame(spec, &base.colors, &depth, start.elapsed().as_secs_f32());
        keyboard::paint(link, &frame, shown.as_deref())?;
        shown = Some(frame);
        // Se atiende el último cambio mientras se espera el cuadro siguiente.
        loop {
            match orders.recv_timeout(next.saturating_duration_since(Instant::now())) {
                Ok(s) => {
                    let dimmed = s.brightness != spec.brightness;
                    *spec = s;
                    if dimmed {
                        keyboard::set_light(link, &light(spec))?;
                    }
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyboard::tests::{temp, Fake};

    const SPEC: Spec = Spec { idle: Idle::Solid, idle_color: [0, 0, 200], press: Press::Fade, press_color: [255, 0, 0], speed: 50, brightness: 120 };

    fn pressed(at: usize, depth: u16) -> [u16; KEYS] {
        let mut d = [0; KEYS];
        d[at] = depth;
        d
    }

    #[test]
    fn knows_where_the_68_keys_are() {
        let p = places();
        assert_eq!(p.iter().flatten().count(), 68);
        // Las cinco filas miden lo mismo.
        for r in 0..5 {
            assert_eq!(p[r * COLUMNS + 14].unwrap().0, 15.5);
        }
    }

    #[test]
    fn a_key_lights_up_and_returns_to_the_idle_effect() {
        let (mut s, own) = (Scene::new(), vec![[1, 2, 3]; KEYS]);
        assert_eq!(s.frame(&SPEC, &own, &[0; KEYS], 0.0)[17], [0, 0, 200]);
        let f = s.frame(&SPEC, &own, &pressed(17, 200), 0.1);
        assert_eq!((f[17], f[18]), ([255, 0, 0], [0, 0, 200]));
        let f = s.frame(&SPEC, &own, &[0; KEYS], 0.4)[17];
        assert!(f[0] > 0 && f[0] < 255);
        assert_eq!(s.frame(&SPEC, &own, &[0; KEYS], 2.0)[17], [0, 0, 200]);
        // Un roce no cuenta, y las posiciones sin tecla no se encienden.
        assert_eq!(s.frame(&SPEC, &own, &pressed(17, 40), 2.1)[17], [0, 0, 200]);
        assert_eq!(s.frame(&SPEC, &own, &pressed(63, 300), 2.2)[63], [0; 3]);
        assert_eq!(s.frame(&Spec { idle: Idle::Keys, ..SPEC }, &own, &[0; KEYS], 4.0)[5], [1, 2, 3]);
    }

    #[test]
    fn ripples_travel_and_depth_follows_the_key() {
        let (mut s, own) = (Scene::new(), vec![[0; 3]; KEYS]);
        let ripple = Spec { idle: Idle::Off, press: Press::Ripple, ..SPEC };
        let near = s.frame(&ripple, &own, &pressed(33, 200), 0.0);
        assert!(near[33][0] > 240 && near[38][0] == 0);
        let later = s.frame(&ripple, &own, &pressed(33, 200), 5.0 / 13.0);
        assert!(later[38][0] > 100 && later[33][0] < 20);
        assert!(s.frame(&ripple, &own, &[0; KEYS], 3.0).iter().all(|c| *c == [0; 3]));
        let depth = Spec { idle: Idle::Off, press: Press::Depth, ..SPEC };
        assert_eq!(s.frame(&depth, &own, &pressed(33, 175), 3.1)[33], [128, 0, 0]);
    }

    #[test]
    fn hue_goes_around() {
        assert_eq!([hue(0.0), hue(1.0 / 3.0), hue(2.0 / 3.0), hue(1.0)], [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 0, 0]]);
    }

    #[test]
    fn plays_without_saving_and_gives_everything_back() {
        let (mut k, dir) = (Fake::new(), temp("fx"));
        k.lamps[3] = [40, 20, 60];
        let (light, saved) = (k.light, k.saved_lamps.clone());
        let seen = |k: &Fake| k.lamps.iter().map(|c| keyboard::shown(*c)).collect::<Vec<_>>();
        let before = seen(&k);
        let base = capture(&mut k, &dir).unwrap();
        k.depth[17] = 300;
        // Se desconecta a mitad de un cuadro, y al volver dibuja uno completo.
        let (send, orders) = channel();
        k.fail_at = k.writes + 5;
        assert!(play(&mut k, &mut SPEC.clone(), &base, &orders).is_err());
        drop(send);
        play(&mut k, &mut SPEC.clone(), &base, &orders).unwrap();
        assert_eq!((k.lamps[17], k.light[0], k.light[6]), ([255, 0, 0], keyboard::PER_KEY, 120));
        assert_eq!(k.saved_lamps, saved, "los cuadros nunca se guardan en el teclado");
        // Tras un cierre brusco se devuelve lo de antes, no el último cuadro.
        assert_eq!(capture(&mut k, &dir).unwrap(), base);
        recover(&mut k, &dir).unwrap();
        assert_eq!(seen(&k), before);
        assert_eq!(k.light[..4], light[..4]);
        assert!(!file(&dir).exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
