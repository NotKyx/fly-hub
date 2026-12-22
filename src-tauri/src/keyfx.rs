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
    /// Dos colores que se mezclan despacio.
    Aurora,
    Fire,
    Stars,
    /// Una barra que va y vuelve.
    Scanner,
    /// Arcoíris que gira alrededor del centro.
    Vortex,
    Heartbeat,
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
    /// La luz recorre la fila y la columna.
    Cross,
    /// Onda con los colores del arcoíris.
    Prism,
    /// Cuanto más se usa una tecla, más color guarda; se enfría en unos segundos.
    Heat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    pub idle: Idle,
    pub idle_color: Rgb,
    pub press: Press,
    pub press_color: Rgb,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spec {
    /// Uno por posición: cada tecla puede tener sus dos efectos.
    pub looks: Vec<Look>,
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

/// Número fijo entre 0 y 1 para cada `n`, para lo que tiene que parecer al azar.
fn chance(n: usize) -> f32 {
    (((n as u32).wrapping_mul(2_654_435_761) >> 12) % 1000) as f32 / 1000.0
}

fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let k = k.clamp(0.0, 1.0);
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * k).round() as u8)
}

/// Pasa del color en reposo al de pulsar sin mezclarlos: rojo con blanco o celeste daría rosado.
fn blend(idle: Rgb, press: Rgb, k: f32) -> Rgb {
    const TURN: f32 = 0.25;
    if k < TURN { mix(idle, [0; 3], k / TURN) } else { mix([0; 3], press, k) }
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
    heat: [f32; KEYS],
    hits: Vec<(usize, f32)>,
    last: f32,
}

impl Scene {
    fn new() -> Scene {
        Scene { places: places(), down: [false; KEYS], glow: [0.0; KEYS], heat: [0.0; KEYS], hits: vec![], last: 0.0 }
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
            self.heat[i] = (self.heat[i] - passed / 12.0).max(0.0);
            self.down[i] = depth[i] > if was { UP } else { DOWN };
            if self.down[i] && !was {
                self.hits.push((i, t));
                self.heat[i] = (self.heat[i] + 0.2).min(1.0);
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
            let look = &s.looks[i];
            let dim = |k: f32| mix([0; 3], look.idle_color, 0.08 + 0.92 * k);
            let base = match look.idle {
                Idle::Keys => own[i],
                Idle::Solid => look.idle_color,
                Idle::Breathing => dim(pulse(t * hz)),
                Idle::Wave => dim(pulse(t * hz - x / 16.0)),
                Idle::Rainbow => hue(x / 16.0 - t * hz * 0.5),
                Idle::Aurora => {
                    let [r, g, b] = look.idle_color;
                    let k = pulse(x / 11.0 + t * hz * 0.5) * 0.6 + pulse(y / 6.0 - x / 23.0 + t * hz * 0.3) * 0.4;
                    mix([0; 3], mix([r, g, b], [b, r, g], k), 0.35 + 0.65 * pulse(x / 7.0 - t * hz * 0.4))
                }
                Idle::Fire => {
                    // Cada tecla cambia de una llama a la siguiente. Abajo arde más.
                    let step = t * (3.0 + 6.0 * pace);
                    let at = step as usize;
                    let flame = chance(i * 97 + at) + (chance(i * 97 + at + 1) - chance(i * 97 + at)) * step.fract();
                    let k = y / 4.0 * 0.55 + flame * 0.45;
                    mix(mix([40, 0, 0], [255, 50, 0], k * 1.8), [255, 190, 20], (k - 0.55) * 1.8)
                }
                Idle::Stars => {
                    let step = t * hz + chance(i * 31);
                    dim(if chance(i * 53 + step as usize * 7) > 0.65 { pulse(step.fract()) } else { 0.0 })
                }
                Idle::Scanner => {
                    let off = x - 16.0 * pulse(t * hz * 0.5);
                    dim((-off * off / 2.0).exp())
                }
                Idle::Vortex => hue((y - 2.0).atan2((x - 8.0) / 2.5) / std::f32::consts::TAU - t * hz * 0.5),
                Idle::Heartbeat => {
                    let beat = (t * (0.7 + pace)).fract();
                    let hit = |at: f32| (-(beat - at).powi(2) / 0.004).exp();
                    dim((hit(0.12) + 0.65 * hit(0.36)).min(1.0))
                }
                Idle::Off => [0; 3],
            };
            let mut best = (match look.press {
                Press::Fade => self.glow[i],
                Press::Depth => f32::from(depth[i]) / 350.0,
                Press::Heat => self.heat[i],
                Press::Ripple | Press::Cross | Press::Prism => 0.0,
            }, look.press_color);
            // Lo que sale de una tecla lleva el efecto y el color de esa tecla, y pasa sobre las demás.
            for (from, at) in &self.hits {
                let (Some((fx, fy)), source) = (self.places[*from], &s.looks[*from]) else { continue };
                let (age, far) = (t - at, (x - fx).hypot(y - fy));
                let ring = {
                    let edge = far - age * reach;
                    (-edge * edge / 1.4).exp() * (1.0 - age / life)
                };
                let (k, color) = match source.press {
                    Press::Ripple => (ring, source.press_color),
                    Press::Prism => (ring, hue(far / 9.0 + chance(*from))),
                    Press::Cross if y == fy || (x - fx).abs() <= 0.5 => (if far <= age * reach + 0.5 { 1.0 - age / life } else { 0.0 }, source.press_color),
                    _ => (0.0, source.press_color),
                };
                if k > best.0 {
                    best = (k, color);
                }
            }
            blend(base, best.1, best.0)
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

/// Lo último que se leyó y se dibujó, para mostrarlo en pantalla.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Live {
    pub depth: Vec<u16>,
    /// `None` si las luces las mueve el propio teclado.
    pub colors: Option<Vec<Rgb>>,
}

/// Efecto en marcha. Al soltarlo se detiene y devuelve los colores.
pub struct Fx {
    base: Arc<Mutex<Option<Base>>>,
    live: Arc<Mutex<Live>>,
    send: Option<Sender<Spec>>,
    thread: Option<JoinHandle<()>>,
}

impl Fx {
    /// `usb`: el teclado ya abierto. Sin él, se espera a que lo conecten.
    pub fn start(spec: Spec, dir: PathBuf, usb: Option<Usb>) -> Result<Fx, String> {
        if spec.looks.len() != KEYS {
            return Err("El efecto del teclado está incompleto.".into());
        }
        let mut usb = usb;
        let first = usb.as_mut().map(|u| capture(u, &dir)).transpose()?;
        let base = Arc::new(Mutex::new(first));
        let (send, orders) = channel();
        let shared = base.clone();
        let live = Arc::new(Mutex::new(Live::default()));
        let screen = live.clone();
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
                        stop = play(&mut link, &mut spec, &b, &orders, &screen).is_ok();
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
        Ok(Fx { base, live, send: Some(send), thread: Some(thread) })
    }

    pub fn change(&self, spec: Spec) -> bool {
        spec.looks.len() == KEYS && self.send.as_ref().is_some_and(|s| s.send(spec).is_ok())
    }

    pub fn live(&self) -> Live {
        self.live.lock().map(|l| l.clone()).unwrap_or_default()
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
fn play(link: &mut dyn Link, spec: &mut Spec, base: &Base, orders: &std::sync::mpsc::Receiver<Spec>, screen: &Mutex<Live>) -> Result<(), String> {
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
        if let Ok(mut l) = screen.lock() {
            *l = Live { depth, colors: Some(frame.clone()) };
        }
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

    const LOOK: Look = Look { idle: Idle::Solid, idle_color: [0, 0, 200], press: Press::Fade, press_color: [255, 0, 0] };

    fn spec(look: Look) -> Spec {
        Spec { looks: vec![look; KEYS], speed: 50, brightness: 120 }
    }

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
        assert_eq!(s.frame(&spec(LOOK), &own, &[0; KEYS], 0.0)[17], [0, 0, 200]);
        let f = s.frame(&spec(LOOK), &own, &pressed(17, 200), 0.1);
        assert_eq!((f[17], f[18]), ([255, 0, 0], [0, 0, 200]));
        let f = s.frame(&spec(LOOK), &own, &[0; KEYS], 0.4)[17];
        assert!(f[0] > 0 && f[0] < 255);
        assert_eq!(s.frame(&spec(LOOK), &own, &[0; KEYS], 2.0)[17], [0, 0, 200]);
        // Un roce no cuenta, y las posiciones sin tecla no se encienden.
        assert_eq!(s.frame(&spec(LOOK), &own, &pressed(17, 40), 2.1)[17], [0, 0, 200]);
        assert_eq!(s.frame(&spec(LOOK), &own, &pressed(63, 300), 2.2)[63], [0; 3]);
        assert_eq!(s.frame(&spec(Look { idle: Idle::Keys, ..LOOK }), &own, &[0; KEYS], 4.0)[5], [1, 2, 3]);
    }

    #[test]
    fn ripples_travel_and_depth_follows_the_key() {
        let (mut s, own) = (Scene::new(), vec![[0; 3]; KEYS]);
        let ripple = spec(Look { idle: Idle::Off, press: Press::Ripple, ..LOOK });
        let near = s.frame(&ripple, &own, &pressed(33, 200), 0.0);
        assert!(near[33][0] > 240 && near[38][0] == 0);
        let later = s.frame(&ripple, &own, &pressed(33, 200), 5.0 / 13.0);
        assert!(later[38][0] > 100 && later[33][0] < 20);
        assert!(s.frame(&ripple, &own, &[0; KEYS], 3.0).iter().all(|c| *c == [0; 3]));
        let depth = spec(Look { idle: Idle::Off, press: Press::Depth, ..LOOK });
        assert_eq!(s.frame(&depth, &own, &pressed(33, 175), 3.1)[33], [128, 0, 0]);
    }

    #[test]
    fn each_key_can_have_its_own_effects() {
        let (mut s, own) = (Scene::new(), vec![[0; 3]; KEYS]);
        let mut mixed = spec(Look { idle: Idle::Off, ..LOOK });
        mixed.looks[31] = Look { press: Press::Cross, press_color: [0, 255, 0], ..LOOK };
        let f = s.frame(&mixed, &own, &[0; KEYS], 0.0);
        assert_eq!((f[31], f[32]), ([0, 0, 200], [0; 3]));
        s.frame(&mixed, &own, &pressed(31, 200), 0.1);
        let f = s.frame(&mixed, &own, &pressed(31, 200), 0.5);
        // La cruz de la A pasa por su fila con su color, y no toca otras filas lejanas.
        assert!(f[35][1] > 100 && f[35][0] == 0);
        assert_eq!(f[10], [0; 3]);
        // La vecina usa su propio efecto.
        assert_eq!(s.frame(&mixed, &own, &pressed(32, 200), 3.0)[32], [255, 0, 0]);
    }

    #[test]
    fn heat_builds_up_and_cools() {
        let (mut s, own) = (Scene::new(), vec![[0; 3]; KEYS]);
        let heat = spec(Look { idle: Idle::Off, press: Press::Heat, ..LOOK });
        for n in 0..3 {
            s.frame(&heat, &own, &pressed(20, 200), n as f32 * 0.2);
            s.frame(&heat, &own, &[0; KEYS], n as f32 * 0.2 + 0.1);
        }
        assert!(s.frame(&heat, &own, &[0; KEYS], 0.6)[20][0] > 130);
        assert_eq!(s.frame(&heat, &own, &[0; KEYS], 15.0)[20], [0; 3]);
    }

    #[test]
    fn every_idle_effect_moves_and_lights_keys() {
        use Idle::*;
        for idle in [Breathing, Wave, Rainbow, Aurora, Fire, Stars, Scanner, Vortex, Heartbeat] {
            let (mut s, own, sp) = (Scene::new(), vec![[0; 3]; KEYS], spec(Look { idle, ..LOOK }));
            let frames: Vec<_> = (0..120).map(|n| s.frame(&sp, &own, &[0; KEYS], n as f32 / 30.0)).collect();
            assert!(frames.windows(2).any(|f| f[0] != f[1]), "{idle:?} no se mueve");
            assert!(frames.iter().flatten().flatten().any(|c| *c > 150), "{idle:?} no enciende");
        }
    }

    #[test]
    fn red_never_turns_pink_over_white_keys() {
        for n in 0..=100 {
            let [r, g, b] = blend([255; 3], [255, 0, 0], n as f32 / 100.0);
            assert!((g == 0 && b == 0) || (r == g && g == b), "{r} {g} {b}");
        }
        assert_eq!((blend([9, 8, 7], [255, 0, 0], 0.0), blend([9, 8, 7], [255, 0, 0], 1.0)), ([9, 8, 7], [255, 0, 0]));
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
        let screen = Mutex::new(Live::default());
        k.fail_at = k.writes + 5;
        assert!(play(&mut k, &mut spec(LOOK), &base, &orders, &screen).is_err());
        drop(send);
        play(&mut k, &mut spec(LOOK), &base, &orders, &screen).unwrap();
        assert_eq!((k.lamps[17], k.light[0], k.light[6]), ([255, 0, 0], keyboard::PER_KEY, 120));
        let live = screen.lock().unwrap().clone();
        assert_eq!((live.depth[17], live.colors.unwrap()[17]), (300, [255, 0, 0]));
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
