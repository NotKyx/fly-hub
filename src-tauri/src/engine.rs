//! Ciclo de vida del motor OpenRGB privado de Fly Hub.
//! Se abre solo cuando hace falta, en un puerto libre de 127.0.0.1, y se cierra al terminar.

use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use crate::openrgb::protocol::Client;

static RESOURCE_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Carpeta de recursos de la app instalada (donde el instalador deja `engine/OpenRGB`).
pub fn set_resource_dir(dir: PathBuf) {
    let _ = RESOURCE_DIR.set(dir);
}

/// Programa de Windows con su ruta completa. Fly Hub corre como administrador: si se buscara
/// solo por nombre, Windows miraría antes en la carpeta de la app.
#[cfg(windows)]
pub fn system_exe(name: &str) -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    let mut buf = [0u16; 260];
    // SAFETY: se pasa el tamaño real del búfer; devuelve 0 si falla.
    let n = unsafe { windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    let dir = if n == 0 || n > buf.len() { PathBuf::from(r"C:\Windows\System32") } else { std::ffi::OsString::from_wide(&buf[..n]).into() };
    dir.join(name)
}

#[cfg(not(windows))]
pub fn system_exe(name: &str) -> PathBuf {
    name.into()
}

/// Ata el motor a Fly Hub: si Fly Hub se cierra de golpe, Windows cierra también OpenRGB.
/// Sin esto quedaba abierto y la próxima vez Fly Hub decía que había otro OpenRGB en uso.
#[cfg(windows)]
struct Job(isize);

#[cfg(windows)]
impl Job {
    fn tie(child: &Child) -> Option<Job> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::*;
        // SAFETY: los identificadores son válidos durante la llamada y `Job` cierra el suyo.
        unsafe {
            let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if h.is_null() {
                return None;
            }
            let job = Job(h as isize);
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let size = std::mem::size_of_val(&info) as u32;
            let ok = SetInformationJobObject(h, JobObjectExtendedLimitInformation, std::ptr::from_ref(&info).cast(), size) != 0
                && AssignProcessToJobObject(h, child.as_raw_handle()) != 0;
            ok.then_some(job)
        }
    }
}

#[cfg(windows)]
impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: es el identificador que creó `tie`, y solo se cierra aquí.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0 as _) };
    }
}

pub struct Engine {
    child: Option<Child>,
    #[cfg(windows)]
    job: Option<Job>,
    addr: Option<SocketAddr>,
}

/// Dirección de un servidor ya abierto (por ejemplo el simulado de pruebas).
/// Si está definida, Fly Hub nunca abre ni cierra procesos. Solo en desarrollo.
fn external_addr() -> Option<SocketAddr> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var("FLYHUB_ENGINE_ADDR").ok()?.parse().ok()
}

/// Si se puede hablar por USB con los componentes sin pasar por OpenRGB. En desarrollo no, y nunca
/// con el motor simulado: sus datos llevan la ruta USB de una placa real.
pub fn usb_allowed() -> bool {
    !cfg!(debug_assertions) || (external_addr().is_none() && std::env::var("FLYHUB_ALLOW_REAL_ENGINE").as_deref() == Ok("1"))
}

/// La biblioteca USB (hidapi) que acompaña a OpenRGB.
pub fn usb_library() -> Option<PathBuf> {
    usb_library_in(locate_openrgb()?.parent()?)
}

/// Desde OpenRGB 1.1 se llama `hidapi-hotplug.dll`; antes, `hidapi.dll`. Las funciones son las mismas.
fn usb_library_in(dir: &Path) -> Option<PathBuf> {
    ["hidapi-hotplug.dll", "hidapi.dll"].iter().map(|n| dir.join(n)).find(|p| p.is_file())
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub fn new() -> Self {
        Engine {
            child: None,
            #[cfg(windows)]
            job: None,
            addr: None,
        }
    }

    pub fn is_running(&mut self) -> bool {
        match &mut self.child {
            Some(c) => matches!(c.try_wait(), Ok(None)),
            None => false,
        }
    }

    /// Devuelve la dirección del motor y si se acaba de abrir (en ese caso hay que volver
    /// a leer los componentes: OpenRGB puede numerarlos distinto).
    pub fn ensure(&mut self) -> Result<(SocketAddr, bool), String> {
        if let Some(a) = external_addr() {
            return Ok((a, false));
        }
        if self.is_running() {
            if let Some(a) = self.addr {
                return Ok((a, false));
            }
        }
        self.stop();
        // En compilaciones de desarrollo el hardware real queda bloqueado salvo que se pida.
        if cfg!(debug_assertions) && std::env::var("FLYHUB_ALLOW_REAL_ENGINE").as_deref() != Ok("1") {
            return Err("Versión de desarrollo: el hardware real está bloqueado. Usa el motor simulado (FLYHUB_ENGINE_ADDR) o define FLYHUB_ALLOW_REAL_ENGINE=1.".into());
        }
        if other_openrgb_running() {
            return Err("Hay otro programa OpenRGB abierto (puede ser el de Fly Hub 3). Ciérralo desde la bandeja o el Administrador de tareas y vuelve a intentar: dos programas no pueden controlar las luces a la vez.".into());
        }
        let exe = locate_openrgb().ok_or("No se encontró el motor de luces que viene con Fly Hub. Reinstala Fly Hub para recuperarlo.")?;
        let port = free_port().map_err(|e| format!("No hay un puerto local libre: {e}"))?;
        let mut cmd = Command::new(&exe);
        cmd.args(["--server", "--server-host", "127.0.0.1", "--server-port", &port.to_string(), "--loglevel", "warning"])
            .current_dir(exe.parent().unwrap_or(&exe))
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let child = cmd.spawn().map_err(|e| format!("No se pudo abrir el motor de luces: {e}"))?;
        #[cfg(windows)]
        {
            self.job = Job::tie(&child);
        }
        self.child = Some(child);
        let addr: SocketAddr = ([127, 0, 0, 1], port).into();

        // Espera al servidor y luego a que el número de componentes se estabilice:
        // OpenRGB sigue detectando dispositivos un rato después de aceptar conexiones.
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut last = None;
        while Instant::now() < deadline {
            if !self.is_running() {
                self.child = None;
                return Err("El motor de luces se cerró al iniciar. Reinicia el PC y vuelve a abrir Fly Hub; si sigue pasando, reinstálalo.".into());
            }
            if let Ok(mut cl) = Client::connect(addr) {
                if let Ok(n) = cl.controller_count() {
                    if n > 0 && last == Some(n) {
                        self.addr = Some(addr);
                        return Ok((addr, true));
                    }
                    last = Some(n);
                }
                thread::sleep(Duration::from_millis(1200));
            } else {
                thread::sleep(Duration::from_millis(250));
            }
        }
        if last.is_some() {
            self.addr = Some(addr);
            return Ok((addr, true));
        }
        self.stop();
        Err("El motor de luces no respondió a tiempo. Vuelve a intentarlo en unos segundos.".into())
    }

    pub fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        #[cfg(windows)]
        {
            self.job = None;
        }
        self.addr = None;
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
    }
}

fn free_port() -> std::io::Result<u16> {
    Ok(TcpListener::bind("127.0.0.1:0")?.local_addr()?.port())
}

/// Copia incluida junto a Fly Hub; en desarrollo se admite RGBHUB_OPENRGB_PATH.
pub fn locate_openrgb() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(dir) = RESOURCE_DIR.get() {
        candidates.push(dir.join("engine").join("OpenRGB").join("OpenRGB.exe"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("engine").join("OpenRGB").join("OpenRGB.exe"));
        }
    }
    // La versión final corre como administrador: nunca abre un programa elegido por una variable.
    #[cfg(debug_assertions)]
    if let Ok(p) = std::env::var("RGBHUB_OPENRGB_PATH") {
        let p = PathBuf::from(p);
        candidates.push(if p.is_dir() { p.join("OpenRGB.exe") } else { p });
    }
    candidates.into_iter().find(|p| p.is_file())
}

#[cfg(windows)]
fn other_openrgb_running() -> bool {
    use std::os::windows::process::CommandExt;
    let out = Command::new(system_exe("tasklist.exe"))
        .args(["/FI", "IMAGENAME eq OpenRGB.exe", "/NH", "/FO", "CSV"])
        .creation_flags(0x0800_0000)
        .output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).to_lowercase().contains("openrgb.exe"),
        Err(_) => false,
    }
}

#[cfg(not(windows))]
fn other_openrgb_running() -> bool {
    false
}

/// Sin permisos de administrador OpenRGB no ve la memoria RAM (bus SMBus).
#[cfg(windows)]
pub fn is_elevated() -> bool {
    use std::os::windows::process::CommandExt;
    // S-1-16-12288 = nivel de integridad alto (proceso elevado).
    Command::new(system_exe("whoami.exe"))
        .args(["/groups", "/fo", "csv", "/nh"])
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("S-1-16-12288"))
        .unwrap_or(false)
}

#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    true
}

/// PawnIO es el controlador que OpenRGB usa para leer la RAM y algunas placas.
#[cfg(windows)]
pub fn pawnio_installed() -> bool {
    use std::os::windows::process::CommandExt;
    Command::new(system_exe("sc.exe"))
        .args(["query", "PawnIO"])
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(not(windows))]
pub fn pawnio_installed() -> bool {
    true
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn finds_the_usb_library_with_its_old_and_new_name() {
        let dir = std::env::temp_dir().join(format!("flyhub-usb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(usb_library_in(&dir), None);
        for name in ["hidapi.dll", "hidapi-hotplug.dll"] {
            std::fs::write(dir.join(name), b"").unwrap();
            assert_eq!(usb_library_in(&dir), Some(dir.join(name)));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn system_programs_use_their_full_path() {
        for name in ["tasklist.exe", "whoami.exe", "sc.exe", "schtasks.exe"] {
            let p = system_exe(name);
            assert!(p.is_absolute() && p.is_file(), "{}", p.display());
        }
    }

    #[test]
    fn closing_the_job_closes_the_engine() {
        let mut child = Command::new(system_exe("ping.exe")).args(["-n", "30", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
        let job = Job::tie(&child).expect("job");
        assert!(child.try_wait().unwrap().is_none());
        drop(job);
        let limit = Instant::now() + Duration::from_secs(5);
        while child.try_wait().unwrap().is_none() {
            if Instant::now() > limit {
                let _ = child.kill();
                panic!("el proceso siguió abierto");
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}
