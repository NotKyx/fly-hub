pub mod apply;
pub mod asrock;
pub mod channels;
pub mod devices;
pub mod engine;
pub mod keyboard;
pub mod keyfx;
pub mod legacy;
pub mod openrgb;
pub mod pawnio;
pub mod report;
pub mod settings;
pub mod zones;

use std::sync::Mutex;

use serde::Serialize;
use serde_json::{json, Value};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

use apply::{AnimTarget, Animator, Plan, PlanItem};
use devices::Device;
use engine::Engine;
use openrgb::parser::{Controller, Rgb};
use openrgb::protocol::Client;

struct Entry {
    device: Device,
    index: u32,
    controller: Controller,
}

#[derive(Default)]
struct Core {
    engine: Option<Engine>,
    devices: Vec<Entry>,
    animator: Option<Animator>,
    last_plan: Option<Plan>,
    persisted: Option<Plan>,
    /// Último ajuste escrito en cada componente (para no repetir escrituras que gastan memoria).
    written: std::collections::HashMap<String, PlanItem>,
    /// Efectos por zona escritos por USB en las placas ASRock (por componente).
    hw_zones: std::collections::HashMap<String, asrock::HwState>,
    /// Componentes sin validar que la persona activó después de probarlos.
    experimental: std::collections::HashSet<String>,
}

struct AppState(Mutex<Core>);

#[derive(Clone, Serialize)]
struct EngineStatus {
    state: &'static str,
    text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Failure {
    device_id: String,
    message: String,
}

#[derive(Serialize)]
struct ChannelResult {
    devices: Vec<Device>,
    /// Canales que el controlador no dejó en el número pedido.
    rejected: Vec<String>,
}

#[derive(Serialize)]
struct ApplyResult {
    applied: usize,
    failures: Vec<Failure>,
    /// La lista de componentes cambió: la interfaz debe volver a leerla.
    moved: bool,
}

fn status(app: &AppHandle, state: &'static str, text: &str) {
    let _ = app.emit("engine-status", EngineStatus { state, text: text.into() });
}

fn engine(core: &mut Core) -> &mut Engine {
    core.engine.get_or_insert_with(Engine::new)
}

/// Lee todos los controladores y reconstruye la lista. Se llama al escanear y cada vez
/// que el motor se vuelve a abrir, porque OpenRGB puede cambiar el orden.
fn refresh(core: &mut Core, addr: std::net::SocketAddr) -> Result<Vec<Device>, String> {
    let mut cl = Client::connect(addr).map_err(|e| e.to_string())?;
    let controllers = cl.controllers().map_err(|e| e.to_string())?;
    #[cfg_attr(not(debug_assertions), allow(unused_mut))]
    let mut list = devices::build(&controllers);
    // Solo en desarrollo: FLYHUB_TEST_WRITE_ONLY="texto1,texto2" deja con escritura únicamente los
    // componentes cuyo nombre contiene alguno de esos textos; el resto pasa a solo lectura.
    #[cfg(debug_assertions)]
    if let Ok(only) = std::env::var("FLYHUB_TEST_WRITE_ONLY") {
        let keys: Vec<String> = only.split(',').map(|k| k.trim().to_lowercase()).filter(|k| !k.is_empty()).collect();
        for (d, c) in list.iter_mut().zip(&controllers) {
            if !keys.iter().any(|k| c.name.to_lowercase().contains(k)) {
                d.writable = false;
                d.experimental = false;
                d.channels.clear();
            }
        }
    }
    core.devices = list.iter().cloned().zip(controllers).enumerate()
        .map(|(i, (device, controller))| Entry { device, index: i as u32, controller })
        .collect();
    Ok(list)
}

/// Conecta antes de escribir y se asegura de que los índices sean los actuales: OpenRGB renumera
/// al conectar o quitar un USB, y un índice viejo escribiría en otro componente.
/// Devuelve también si el motor se acaba de abrir y si se conectó o quitó algún componente.
fn connect_current(core: &mut Core) -> Result<(Client, std::net::SocketAddr, bool, bool), String> {
    let (addr, started) = engine(core).ensure()?;
    let mut cl = Client::connect(addr).map_err(|e| e.to_string())?;
    let mut stale = started || core.devices.is_empty();
    if !stale {
        let now = cl.controllers().map_err(|e| e.to_string())?;
        stale = now.len() != core.devices.len() || !now.iter().zip(&core.devices).all(|(c, e)| devices::same(c, &e.controller));
    }
    let mut moved = false;
    if stale {
        let ids = |core: &Core| core.devices.iter().map(|e| e.device.id.clone()).collect::<std::collections::BTreeSet<_>>();
        let before = ids(core);
        refresh(core, addr)?;
        moved = !before.is_empty() && before != ids(core);
    }
    Ok((cl, addr, started, moved))
}

#[tauri::command]
async fn scan_devices(app: AppHandle) -> Result<Vec<Device>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut core = state.0.lock().map_err(|_| "Estado interno no disponible.")?;
        status(&app, "busy", "Abriendo el motor de luces");
        let (addr, _) = engine(&mut core).ensure().inspect_err(|_| status(&app, "idle", "Motor detenido"))?;
        status(&app, "busy", "Leyendo componentes");
        let list = refresh(&mut core, addr).inspect_err(|_| status(&app, "idle", "El motor no respondió"))?;
        for d in &list {
            let _ = app.emit("device-found", d.clone());
        }
        status(&app, "idle", "Motor listo");
        Ok(list)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn run_plan(app: &AppHandle, core: &mut Core, plan: &Plan, persist: bool) -> Result<ApplyResult, String> {
    core.animator = None; // detiene una animación anterior antes de escribir
    let (mut cl, addr, started, mut moved) = connect_current(core)?;
    let mut applied = 0;
    let mut failures = Vec::new();
    let mut anim = Vec::new();
    for item in &plan.items {
        if cl.list_changed().map_err(|e| e.to_string())? {
            refresh(core, addr)?;
            moved = true;
        }
        let Some(e) = core.devices.iter().find(|e| e.device.id == item.device_id) else {
            failures.push(Failure { device_id: item.device_id.clone(), message: "El componente ya no está conectado.".into() });
            continue;
        };
        // La política se aplica también aquí: la interfaz no puede forzar escritura.
        if !e.device.writable {
            if e.device.experimental && core.experimental.contains(&item.device_id) {
                let color = if item.effect == "off" { Rgb::BLACK } else { Rgb::from_hex(&item.color).unwrap_or(Rgb::BLACK) };
                match apply::apply_experimental(&mut cl, e.index, &e.controller, color, item.brightness) {
                    Ok(()) => applied += 1,
                    Err(err) => failures.push(Failure { device_id: item.device_id.clone(), message: err.to_string() }),
                }
            }
            continue;
        }
        if !item.zones.is_empty() && zones::supports_zones(&e.controller) {
            if e.device.hardware_zones {
                let st = core.hw_zones.entry(item.device_id.clone()).or_default();
                match asrock::apply_zones(&e.controller, &item.zones, st) {
                    Ok(_) => {
                        applied += 1;
                        continue;
                    }
                    // Sin canal USB: se anima por software como antes.
                    Err(_) => {
                        core.hw_zones.remove(&item.device_id);
                    }
                }
            }
            match zones::apply(&mut cl, e.index, &e.controller, &item.zones) {
                Ok(animated) => {
                    applied += 1;
                    if animated {
                        anim.push(AnimTarget::Zones { index: e.index, controller: e.controller.clone(), looks: item.zones.clone() });
                    }
                }
                Err(err) => failures.push(Failure { device_id: item.device_id.clone(), message: err.to_string() }),
            }
            continue;
        }
        // Los componentes que guardan en su memoria con cada cambio (RAM Corsair RS) solo se
        // escriben cuando su ajuste cambia de verdad: no por cambios en otros componentes.
        if zones::saves_on_every_change(&e.controller) && !started && core.written.get(&item.device_id) == Some(item) {
            applied += 1;
            continue;
        }
        // Escribir por OpenRGB reemplaza los efectos por zona: al volver se reescriben todos.
        core.hw_zones.remove(&item.device_id);
        // "Lluvia" en lo que no se puede animar: su propia lluvia de fábrica, si la tiene.
        let rain_hw = (item.native.is_none() && item.effect == "rain" && !apply::can_animate(&e.controller))
            .then(|| apply::rain_native(&e.controller, item))
            .flatten();
        let result = match rain_hw.as_ref().or(item.native.as_ref()) {
            Some(n) => apply::apply_native(&mut cl, e.index, &e.controller, item, n, persist),
            None => apply::apply_item(&mut cl, e.index, &e.controller, item, persist),
        };
        if result.is_ok() {
            core.written.insert(item.device_id.clone(), item.clone());
        }
        match result {
            Ok(()) => applied += 1,
            Err(err) => failures.push(Failure { device_id: item.device_id.clone(), message: err.to_string() }),
        }
        // La RAM Corsair RS guarda en su memoria con cada cambio: con "Ola" queda en color fijo.
        if item.native.is_none() && item.effect == "wave" && apply::can_animate(&e.controller) {
            anim.push(AnimTarget::Wave {
                index: e.index, controller: e.controller.clone(),
                color: Rgb::from_hex(&item.color).unwrap_or(Rgb { r: 0x00, g: 0xE0, b: 0xC8 }),
                brightness: item.brightness, speed: item.speed,
            });
        }
        if item.native.is_none() && item.effect == "rain" && apply::can_animate(&e.controller) {
            let c1 = Rgb::from_hex(&item.color).unwrap_or(Rgb { r: 0xFF, g: 0xFF, b: 0xFF });
            let c2 = item.color2.as_deref().and_then(Rgb::from_hex).unwrap_or(c1);
            anim.push(AnimTarget::Rain {
                index: e.index, controller: e.controller.clone(), colors: [c1, c2],
                brightness: item.brightness, speed: item.speed, up: item.direction.as_deref() == Some("up"),
            });
        }
    }
    if !anim.is_empty() {
        core.animator = Some(Animator::start(addr, anim));
        status(app, "idle", "Animación activa");
    } else {
        status(app, "idle", "Motor listo");
    }
    core.last_plan = Some(plan.clone());
    if persist {
        core.persisted = Some(plan.clone());
    }
    Ok(ApplyResult { applied, failures, moved })
}

#[tauri::command]
async fn apply_plan(app: AppHandle, plan: Plan) -> Result<ApplyResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut core = state.0.lock().map_err(|_| "Estado interno no disponible.")?;
        status(&app, "busy", "Aplicando");
        run_plan(&app, &mut core, &plan, false).inspect_err(|_| status(&app, "idle", "No se pudo aplicar"))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Componentes en prueba que la persona activó (la interfaz los recuerda en la configuración).
#[tauri::command(async)]
fn set_experimental(app: AppHandle, ids: Vec<String>) -> Result<(), String> {
    let state = app.state::<AppState>();
    state.0.lock().map_err(|_| "Estado interno no disponible.")?.experimental = ids.into_iter().collect();
    Ok(())
}

/// Un color de la prueba guiada. Solo toca ese componente: lo demás sigue como estaba.
#[tauri::command]
async fn test_experimental(app: AppHandle, device_id: String, color: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let color = Rgb::from_hex(&color).ok_or("Color inválido.")?;
        let state = app.state::<AppState>();
        let mut core = state.0.lock().map_err(|_| "Estado interno no disponible.")?;
        let (mut cl, ..) = connect_current(&mut core)?;
        let e = core.devices.iter().find(|e| e.device.id == device_id).ok_or("El componente ya no está conectado.")?;
        if !e.device.experimental {
            return Err("Este componente no se puede probar de forma segura.".into());
        }
        apply::apply_experimental(&mut cl, e.index, &e.controller, color, 100).map_err(|e| e.to_string())?;
        // Espera a que el motor procese el cambio; si se cerró, falla aquí y no en la próxima orden.
        cl.controller_count().map(|_| ()).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Cuántos LED hay conectados en cada canal. Solo en componentes que se podrían probar.
#[tauri::command]
async fn set_channel_leds(app: AppHandle, device_id: String, sizes: Vec<channels::Size>) -> Result<ChannelResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut core = state.0.lock().map_err(|_| "Estado interno no disponible.")?;
        let (mut cl, addr, ..) = connect_current(&mut core)?;
        let e = core.devices.iter().find(|e| e.device.id == device_id).ok_or("El componente ya no está conectado.")?;
        if e.device.channels.is_empty() {
            return Err("A este componente no se le puede indicar cuántos LED tiene.".into());
        }
        let rejected = channels::resize(&mut cl, e.index, &e.controller, &sizes)?;
        Ok(ChannelResult { devices: refresh(&mut core, addr)?, rejected })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Texto del informe de compatibilidad. Solo se muestra: no se envía a ninguna parte.
#[tauri::command(async)]
fn compat_report(app: AppHandle, device_id: String, answers: Vec<report::Answer>) -> Result<String, String> {
    let state = app.state::<AppState>();
    let core = state.0.lock().map_err(|_| "Estado interno no disponible.")?;
    let e = core.devices.iter().find(|e| e.device.id == device_id).ok_or("El componente ya no está conectado.")?;
    Ok(report::build(&e.controller, &answers))
}

/// Abre la página de informes en el navegador. El Explorador la abre sin permisos de administrador.
#[tauri::command(async)]
fn open_report_page() -> Result<(), String> {
    // C:\Windows\System32\x -> C:\Windows
    let any = engine::system_exe("x");
    let windows = any.ancestors().nth(2).ok_or("No se encontró la carpeta de Windows.")?;
    std::process::Command::new(windows.join("explorer.exe"))
        .arg("https://github.com/NotKyx/fly-hub/issues/new/choose")
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("No se pudo abrir el navegador: {e}"))
}

/// Al ocultar la ventana: guarda en la memoria de los dispositivos (solo si cambió algo)
/// y cierra el motor si no hay animaciones por software.
fn go_idle(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Ok(mut core) = state.0.lock() else { return };
    if let Some(plan) = core.last_plan.clone() {
        if core.persisted.as_ref() != Some(&plan) {
            let _ = run_plan(app, &mut core, &plan, true);
        }
    }
    // El modo directo puede perderse al cerrar el motor: con componentes en prueba sigue abierto.
    let in_trial = core.last_plan.as_ref().is_some_and(|p| p.items.iter().any(|i| core.experimental.contains(&i.device_id)));
    if core.animator.is_none() && !in_trial {
        if let Some(e) = core.engine.as_mut() {
            e.stop();
        }
        status(app, "idle", "Motor en reposo");
    }
}

/// Un solo mensaje a la vez con el teclado: guardar son varios bloques seguidos.
static KEYBOARD: Mutex<()> = Mutex::new(());
/// Efecto doble en marcha. Se toma siempre después de `KEYBOARD`.
static KEYBOARD_FX: Mutex<Option<(keyfx::Spec, keyfx::Fx)>> = Mutex::new(None);

async fn with_keyboard<T: Send + 'static>(f: impl FnOnce(&mut keyboard::Usb) -> Result<T, String> + Send + 'static) -> Result<Option<T>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _one = KEYBOARD.lock().map_err(|_| "Estado interno no disponible.")?;
        keyboard::Usb::open()?.map(|mut usb| f(&mut usb)).transpose()
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Configuración del teclado MADLIONS, o nada si no está conectado. No usa OpenRGB.
#[tauri::command]
async fn keyboard_read() -> Result<Option<keyboard::State>, String> {
    with_keyboard(|usb| {
        let dir = settings::dir();
        let fx = KEYBOARD_FX.lock().map_err(|_| "Estado interno no disponible.")?;
        if fx.is_none() {
            keyfx::recover(usb, &dir)?;
        }
        let mut state = keyboard::read(usb, &dir)?;
        if let Some(base) = fx.as_ref().and_then(|(_, fx)| fx.base()) {
            keyfx::hide_frames(&mut state.config, &base);
        }
        Ok(state)
    }).await
}

#[tauri::command]
async fn keyboard_save(config: keyboard::Config) -> Result<keyboard::State, String> {
    with_keyboard(move |usb| without_fx(usb, |usb| keyboard::save(usb, &settings::dir(), &config))).await?.ok_or_else(|| "El teclado ya no está conectado.".into())
}

/// Vuelve a la configuración que tenía antes del primer cambio hecho con Fly Hub.
#[tauri::command]
async fn keyboard_restore() -> Result<keyboard::State, String> {
    with_keyboard(|usb| without_fx(usb, |usb| keyboard::restore(usb, &settings::dir()))).await?.ok_or_else(|| "El teclado ya no está conectado.".into())
}

/// Detiene el efecto doble mientras se escribe en la memoria del teclado, y después lo retoma.
fn without_fx<T>(usb: &mut keyboard::Usb, f: impl FnOnce(&mut keyboard::Usb) -> Result<T, String>) -> Result<T, String> {
    let mut fx = KEYBOARD_FX.lock().map_err(|_| "Estado interno no disponible.")?;
    let spec = fx.take().map(|(spec, _)| spec);
    keyfx::recover(usb, &settings::dir())?;
    let result = f(usb);
    if let Some(spec) = spec {
        // Si no pudo volver, no se confunde con un fallo al guardar.
        *fx = keyboard::Usb::open().and_then(|usb| keyfx::Fx::start(spec.clone(), settings::dir(), usb)).ok().map(|f| (spec, f));
    }
    result
}

/// Pone, cambia o quita (`None`) el efecto doble del teclado. Si no está conectado, empieza al conectarlo.
#[tauri::command]
async fn keyboard_fx(spec: Option<keyfx::Spec>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _one = KEYBOARD.lock().map_err(|_| "Estado interno no disponible.")?;
        let mut fx = KEYBOARD_FX.lock().map_err(|_| "Estado interno no disponible.")?;
        let Some(spec) = spec else {
            *fx = None;
            return Ok(());
        };
        if let Some((now, running)) = fx.as_mut() {
            if running.change(spec.clone()) {
                *now = spec;
                return Ok(());
            }
        }
        *fx = None;
        let started = keyfx::Fx::start(spec.clone(), settings::dir(), keyboard::Usb::open()?)?;
        *fx = Some((spec, started));
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Teclado abierto mientras su ventana muestra las teclas en vivo sin efecto doble.
static KEYBOARD_LIVE: Mutex<Option<keyboard::Usb>> = Mutex::new(None);

/// Cuánto baja cada tecla y qué color lleva ahora mismo, para verlo en pantalla. `false`: ya no hace falta.
#[tauri::command]
async fn keyboard_live(on: bool) -> Result<keyfx::Live, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _one = KEYBOARD.lock().map_err(|_| "Estado interno no disponible.")?;
        let mut open = KEYBOARD_LIVE.lock().map_err(|_| "Estado interno no disponible.")?;
        let fx = KEYBOARD_FX.lock().map_err(|_| "Estado interno no disponible.")?;
        if !on || fx.is_some() {
            // Con el efecto en marcha ya se leen las teclas ahí.
            *open = None;
            return Ok(fx.as_ref().filter(|_| on).map(|(_, f)| f.live()).unwrap_or_default());
        }
        if open.is_none() {
            *open = keyboard::Usb::open()?;
        }
        let Some(usb) = open.as_mut() else { return Ok(keyfx::Live::default()) };
        let depth = keyboard::read_depth(usb);
        if depth.is_err() {
            *open = None;
        }
        Ok(keyfx::Live { depth: depth?, colors: None })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn load_settings() -> Option<Value> {
    settings::load_from(&settings::dir())
}

#[tauri::command]
fn save_settings(settings: Value) -> Result<(), String> {
    settings::save_to(&settings::dir(), &settings)
}

/// Actualización encontrada en la última revisión, lista para instalar.
struct PendingUpdate(Mutex<Option<tauri_plugin_updater::Update>>);

/// Revisa GitHub Releases. `Ok(None)` es "ya tienes la última"; `Err`, que no se pudo revisar
/// (al encender el PC la red puede tardar, y la interfaz lo intenta de nuevo).
/// `hidden`: tras instalar, Fly Hub vuelve como en el arranque con Windows, sin abrir la ventana.
#[tauri::command]
async fn check_update(app: AppHandle, hidden: bool) -> Result<Option<Value>, String> {
    use tauri_plugin_updater::UpdaterExt;
    // Va después de los argumentos actuales, que el instalador repite al reabrir: manda el último.
    let updater = app.updater_builder().installer_arg(if hidden { "--boot" } else { "--show" }).build().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let info = json!({ "version": update.version, "notes": update.body });
    if let Ok(mut p) = app.state::<PendingUpdate>().0.lock() {
        *p = Some(update);
    }
    Ok(Some(info))
}

/// Descarga, verifica la firma e instala. En Windows el instalador cierra y reabre Fly Hub.
#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    let update = app
        .state::<PendingUpdate>()
        .0
        .lock()
        .map_err(|_| "Estado interno no disponible.")?
        .clone() // se conserva: si falla, se puede reintentar
        .ok_or("No hay una actualización pendiente. Vuelve a abrir Fly Hub para revisar.")?;
    // Las luces siguen mientras se descarga; el motor se detiene recién al instalar.
    let mut downloaded: u64 = 0;
    let mut last_pct: i64 = -1;
    let progress = app.clone();
    let bytes = update
        .download(
            move |chunk, total| {
                downloaded += chunk as u64;
                let pct = total.map(|t| (downloaded * 100 / t.max(1)) as i64).unwrap_or(-1);
                // Un aviso por cada 1 % (o cada ~256 KB si no se conoce el tamaño).
                if pct != last_pct || (pct < 0 && downloaded % (256 * 1024) < chunk as u64) {
                    last_pct = pct;
                    let _ = progress.emit("update-progress", json!({ "stage": "download", "downloaded": downloaded, "total": total }));
                }
            },
            || {},
        )
        .await
        .map_err(|e| format!("No se pudo descargar la actualización: {e}"))?;
    // Aquí la descarga ya está completa y con la firma verificada.
    let _ = app.emit("update-progress", json!({ "stage": "install" }));
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        if let Ok(mut core) = state.0.lock() {
            core.animator = None;
            core.engine = None;
        }
        update.install(bytes).map_err(|e| {
            // No se instaló: las luces vuelven a como estaban.
            if let Ok(mut core) = state.0.lock() {
                if let Some(plan) = core.last_plan.clone() {
                    let _ = run_plan(&app, &mut core, &plan, false);
                }
            }
            format!("No se pudo instalar la actualización: {e}")
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Estilos de Fly Hub 3 emparejados con los componentes detectados ahora.
#[tauri::command(async)]
fn legacy_import(app: AppHandle) -> Vec<legacy::LegacyItem> {
    let Some(path) = legacy::path() else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let Ok(json) = serde_json::from_str::<Value>(&text) else { return Vec::new() };
    let state = app.state::<AppState>();
    let Ok(core) = state.0.lock() else { return Vec::new() };
    let known: Vec<legacy::Known> = core
        .devices
        .iter()
        .filter(|e| e.device.writable)
        .map(|e| legacy::Known {
            id: &e.device.id,
            name: &e.controller.name,
            location: &e.controller.location,
            zoned: e.device.zone_studio,
            native: e.device.native_modes.iter().map(|m| m.name.clone()).collect(),
        })
        .collect();
    legacy::map(&json, &known)
}

/// Ajustes de la app en Fly Hub 3, para importarlos en el primer uso.
#[tauri::command]
fn legacy_app_settings() -> Option<Value> {
    legacy::app_settings()
}

/// Lo que la interfaz necesita para avisar de problemas del equipo.
#[tauri::command(async)]
fn environment_info() -> Value {
    let version = pawnio::installed_version();
    let outdated = version.as_deref().is_some_and(pawnio::is_older);
    json!({
        "elevated": engine::is_elevated(),
        "pawnio": engine::pawnio_installed(),
        "pawnioVersion": version,
        "pawnioTested": outdated.then_some(pawnio::VERSION),
        "version": env!("CARGO_PKG_VERSION"),
    })
}

/// Descarga PawnIO de su publicación oficial, lo comprueba y abre su instalador. Solo a pedido de
/// la persona. Si queda instalado, el motor se cierra para que la próxima búsqueda vea la RAM.
#[tauri::command]
async fn install_pawnio(app: AppHandle) -> Result<Value, String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    static BUSY: AtomicBool = AtomicBool::new(false);
    struct Free;
    impl Drop for Free {
        fn drop(&mut self) {
            BUSY.store(false, Ordering::SeqCst);
        }
    }
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("El instalador de PawnIO ya está abierto.".into());
    }
    let free = Free;
    let last_pct = std::sync::atomic::AtomicU64::new(u64::MAX);
    let bytes = pawnio::download(|downloaded, total| {
        let pct = downloaded * 100 / total;
        if last_pct.swap(pct, Ordering::Relaxed) != pct {
            let _ = app.emit("pawnio-progress", json!({ "stage": "download", "downloaded": downloaded, "total": total }));
        }
    })
    .await?;
    let _ = app.emit("pawnio-progress", json!({ "stage": "install" }));
    tauri::async_runtime::spawn_blocking(move || {
        let _free = free;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let setup = pawnio::Setup::prepare(exe.parent().unwrap_or(&exe), &bytes)?;
        let restart = setup.run()?;
        let installed = engine::pawnio_installed();
        if installed {
            if let Ok(mut core) = app.state::<AppState>().0.lock() {
                core.animator = None;
                core.engine = None;
            }
        }
        Ok(json!({ "installed": installed, "restart": restart }))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn is_boot() -> bool {
    boot_from(std::env::args())
}

/// Manda el último de `--boot` y `--show`: al reabrir tras una actualización vienen los dos.
fn boot_from(args: impl Iterator<Item = String>) -> bool {
    args.filter(|a| a == "--boot" || a == "--show").last().is_some_and(|a| a == "--boot")
}

/// Arranque con Windows: la ventana no se muestra.
#[tauri::command]
fn boot_mode() -> bool {
    is_boot()
}

/// Fin del arranque: si no hay animación por software, Fly Hub se cierra y libera todo.
#[tauri::command]
fn boot_finish(app: AppHandle, keep_running: bool) {
    if !keep_running {
        if let Ok(mut core) = app.state::<AppState>().0.lock() {
            core.animator = None;
            core.engine = None;
        }
        app.exit(0);
    }
}

/// "Minimizar y cerrar en la bandeja" (como en Fly Hub 3). Activado por defecto.
static TRAY_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

fn tray_mode() -> bool {
    TRAY_MODE.load(std::sync::atomic::Ordering::Relaxed)
}

#[tauri::command]
fn set_tray_mode(enabled: bool) {
    TRAY_MODE.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

const STARTUP_TASK: &str = "Fly Hub";

fn schtasks(args: &[&str]) -> std::io::Result<std::process::Output> {
    let mut cmd = std::process::Command::new(engine::system_exe("schtasks.exe"));
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // sin ventana de consola
    }
    cmd.output()
}

/// Iniciar con Windows: la misma tarea que crea el instalador (permisos de administrador, sin aviso).
#[tauri::command(async)]
fn start_with_windows() -> bool {
    schtasks(&["/Query", "/TN", STARTUP_TASK]).map(|o| o.status.success()).unwrap_or(false)
}

#[tauri::command(async)]
fn set_start_with_windows(enabled: bool) -> Result<(), String> {
    let out = if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let action = format!("\"{}\" --boot", exe.display());
        schtasks(&["/Create", "/TN", STARTUP_TASK, "/SC", "ONLOGON", "/DELAY", "0000:10", "/RL", "HIGHEST", "/TR", &action, "/F"])
    } else {
        if !start_with_windows() {
            return Ok(());
        }
        schtasks(&["/Delete", "/TN", STARTUP_TASK, "/F"])
    };
    match out {
        Ok(o) if o.status.success() => Ok(()),
        _ => Err("Windows no permitió cambiar el inicio automático. Abre Fly Hub desde su acceso directo (necesita permisos de administrador).".into()),
    }
}

#[tauri::command]
async fn window_minimize(app: AppHandle, window: tauri::WebviewWindow) {
    if tray_mode() {
        hide_main(&window.as_ref().window());
        let _ = tauri::async_runtime::spawn_blocking(move || go_idle(&app)).await;
    } else {
        let _ = window.minimize();
        let _ = window.emit("window-visible", false);
    }
}

/// WebView2 no se entera cuando la ventana se oculta y seguiría dibujando la
/// vista previa: se lo avisamos para que se pause.
#[tauri::command]
fn window_visible(window: tauri::WebviewWindow) -> bool {
    window.is_visible().unwrap_or(true) && !window.is_minimized().unwrap_or(false)
}

fn hide_main<R: tauri::Runtime>(window: &tauri::Window<R>) {
    let _ = window.hide();
    let _ = window.emit("window-visible", false);
}

#[tauri::command]
fn window_show(app: AppHandle) {
    show_main(&app);
}

/// Cierra Fly Hub de verdad: guarda en la memoria de los dispositivos si cambió algo y apaga el motor.
fn quit_app(app: &AppHandle) {
    go_idle(app);
    if let Ok(mut core) = app.state::<AppState>().0.lock() {
        core.animator = None;
        core.engine = None;
    }
    app.exit(0);
}

#[tauri::command]
async fn window_hide(app: AppHandle, window: tauri::WebviewWindow) {
    hide_main(&window.as_ref().window());
    let _ = tauri::async_runtime::spawn_blocking(move || go_idle(&app)).await;
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        let _ = w.emit("window-visible", true);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState(Mutex::new(Core::default())))
        .manage(PendingUpdate(Mutex::new(None)))
        .invoke_handler(tauri::generate_handler![
            scan_devices, apply_plan, load_settings, save_settings,
            check_update, install_update, install_pawnio, legacy_import, environment_info,
            boot_mode, boot_finish, window_minimize, window_hide, window_show, window_visible,
            set_tray_mode, start_with_windows, set_start_with_windows, legacy_app_settings,
            set_experimental, test_experimental, set_channel_leds, compat_report, open_report_page,
            keyboard_read, keyboard_save, keyboard_restore, keyboard_fx, keyboard_live
        ])
        .on_window_event(|window, event| match event {
            // Con la bandeja activada, cerrar oculta la ventana (los efectos siguen); si no, sale.
            tauri::WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                hide_main(window);
                let app = window.app_handle().clone();
                let keep = tray_mode();
                tauri::async_runtime::spawn_blocking(move || if keep { go_idle(&app) } else { quit_app(&app) });
            }
            // Minimizar desde Windows (Win+D, barra de tareas) también va a la bandeja.
            tauri::WindowEvent::Resized(_) => {
                let min = window.is_minimized().unwrap_or(false);
                if tray_mode() && min {
                    hide_main(window);
                    let _ = window.unminimize();
                    let _ = window.hide();
                } else {
                    let shown = !min && window.is_visible().unwrap_or(true);
                    let _ = window.emit("window-visible", shown);
                }
            }
            tauri::WindowEvent::Focused(true) => {
                let _ = window.emit("window-visible", true);
            }
            _ => {}
        })
        .setup(|app| {
            if let Ok(dir) = app.path().resource_dir() {
                engine::set_resource_dir(dir);
            }
            // La ventana parte oculta; solo se muestra si no es el arranque con Windows.
            if !is_boot() {
                show_main(app.handle());
            }
            let open = MenuItem::with_id(app, "open", "Abrir Fly Hub", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Salir", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            let mut tray = TrayIconBuilder::with_id("main")
                .tooltip("Fly Hub")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main(app),
                    "quit" => {
                        let app = app.clone();
                        tauri::async_runtime::spawn_blocking(move || quit_app(&app));
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        show_main(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("no se pudo iniciar Fly Hub")
        .run(|app, event| {
            // Pase lo que pase al salir, no se deja OpenRGB abierto.
            if let tauri::RunEvent::Exit = event {
                // Si se está guardando en el teclado, termina antes: cortarlo dejaría una tabla a medias.
                let _keyboard = KEYBOARD.lock();
                if let Ok(mut fx) = KEYBOARD_FX.lock() {
                    *fx = None; // devuelve al teclado sus colores
                }
                if let Ok(mut core) = app.state::<AppState>().0.lock() {
                    core.animator = None;
                    core.engine = None;
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::boot_from;

    #[test]
    fn last_launch_argument_wins() {
        let boot = |a: &[&str]| boot_from(a.iter().map(|s| s.to_string()));
        assert!(!boot(&["FlyHub.exe"]));
        assert!(boot(&["FlyHub.exe", "--boot"]));
        assert!(!boot(&["FlyHub.exe", "--boot", "--show"]));
        assert!(boot(&["FlyHub.exe", "--show", "--boot"]));
    }
}
