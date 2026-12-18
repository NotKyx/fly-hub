//! Instalación asistida de PawnIO, el controlador que OpenRGB usa para leer la RAM y algunas placas.
//!
//! Fly Hub no lo incluye ni lo instala en silencio: la licencia de PawnIO no permite distribuirlo
//! junto con OpenRGB. Cuando la persona lo pide, se descarga de la publicación oficial del autor,
//! se comprueba y se abre su propio instalador, donde se aceptan sus condiciones.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

/// Versión probada con Fly Hub. Al cambiarla se cambian también el tamaño y la huella.
pub const VERSION: &str = "2.2.0";
const URL: &str = "https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe";
const SIZE: u64 = 3_410_960;
const SHA256: &str = "1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032";

const FOLDER: &str = "pawnio-setup";
const RESTART_REQUIRED: i32 = 3010;
const BAD_FILE: &str = "El archivo descargado no es el oficial o llegó incompleto, así que no se abrió. Vuelve a intentarlo.";

/// Descarga el instalador oficial. `progress` recibe los bytes descargados y el total.
pub async fn download(progress: impl Fn(u64, u64)) -> Result<Vec<u8>, String> {
    let fail = |e: reqwest::Error| format!("No se pudo descargar PawnIO. Revisa tu conexión a internet y vuelve a intentarlo. ({})", e.without_url());
    // reqwest viene sin proveedor de cifrado; si el actualizador ya lo registró, no pasa nada.
    #[allow(deprecated)] // el mismo proveedor que usa tauri-plugin-updater
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = reqwest::Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(30))
        .user_agent("FlyHub")
        .build()
        .map_err(fail)?;
    let mut res = client.get(URL).send().await.and_then(|r| r.error_for_status()).map_err(fail)?;
    let mut bytes = Vec::with_capacity(SIZE as usize);
    while let Some(chunk) = res.chunk().await.map_err(fail)? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() as u64 > SIZE {
            return Err(BAD_FILE.into());
        }
        progress(bytes.len() as u64, SIZE);
    }
    Ok(bytes)
}

/// Instalador comprobado en disco. Mientras existe, nadie puede cambiarlo ni borrarlo;
/// al soltarlo se elimina la carpeta.
pub struct Setup {
    dir: PathBuf,
    lock: Option<File>,
}

impl Setup {
    /// `parent` es la carpeta de Fly Hub: solo los administradores pueden escribir en ella.
    /// En la carpeta temporal, otro programa podría cambiar el archivo o dejar una DLL al lado.
    pub fn prepare(parent: &Path, bytes: &[u8]) -> Result<Setup, String> {
        Self::prepare_expecting(parent, bytes, SHA256)
    }

    fn prepare_expecting(parent: &Path, bytes: &[u8], sha256: &str) -> Result<Setup, String> {
        let io = |e: std::io::Error| format!("No se pudo guardar el instalador de PawnIO: {e}");
        let dir = parent.join(FOLDER);
        if dir.exists() {
            fs::remove_dir_all(&dir).map_err(io)?; // quedó de un intento interrumpido
        }
        fs::create_dir(&dir).map_err(io)?;
        let mut setup = Setup { dir, lock: None };
        fs::write(setup.exe(), bytes).map_err(io)?;
        // Se comprueba lo que quedó en el disco, con el archivo ya bloqueado.
        let mut file = open_locked(&setup.exe()).map_err(io)?;
        let mut saved = Vec::with_capacity(bytes.len());
        file.read_to_end(&mut saved).map_err(io)?;
        setup.lock = Some(file);
        if hex(&Sha256::digest(&saved)) != sha256 {
            return Err(BAD_FILE.into());
        }
        Ok(setup)
    }

    fn exe(&self) -> PathBuf {
        self.dir.join("PawnIO_setup.exe")
    }

    /// Abre el instalador como si la persona le hiciera doble clic y espera a que lo cierre.
    /// Devuelve si hay que reiniciar el PC.
    pub fn run(&self) -> Result<bool, String> {
        let status = std::process::Command::new(self.exe())
            .current_dir(&self.dir)
            .status()
            .map_err(|e| format!("No se pudo abrir el instalador de PawnIO: {e}"))?;
        Ok(status.code() == Some(RESTART_REQUIRED))
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        self.lock = None;
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[cfg(windows)]
fn open_locked(path: &Path) -> std::io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1; // otros pueden leerlo y ejecutarlo, no escribirlo ni borrarlo
    fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(path)
}

#[cfg(not(windows))]
fn open_locked(path: &Path) -> std::io::Result<File> {
    File::open(path)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Versión que figura en "Aplicaciones instaladas" de Windows, sin ceros sobrantes ("2.2.0").
#[cfg(windows)]
pub fn installed_version() -> Option<String> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let key = wide(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO");
    let name = wide("DisplayVersion");
    let mut buf = [0u16; 64];
    let mut size = std::mem::size_of_val(&buf) as u32;
    // SAFETY: las cadenas terminan en cero y `size` es el tamaño real del búfer en bytes.
    let code = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size) };
    if code != 0 {
        return None;
    }
    let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    let text = String::from_utf16_lossy(&buf[..len]);
    Some(text.split('.').take(3).collect::<Vec<_>>().join("."))
}

#[cfg(not(windows))]
pub fn installed_version() -> Option<String> {
    None
}

/// Si `installed` es anterior a la versión probada. Lo que no se entiende no se da por antiguo.
pub fn is_older(installed: &str) -> bool {
    let parts = |v: &str| v.split('.').map(|p| p.parse::<u32>().ok()).collect::<Option<Vec<_>>>();
    matches!((parts(installed), parts(VERSION)), (Some(a), Some(b)) if a < b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("flyhub-pawnio-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_different_file_is_rejected_and_removed() {
        let dir = temp("rechazo");
        assert!(Setup::prepare(&dir, b"otro programa").is_err());
        assert!(!dir.join(FOLDER).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn the_checked_file_cannot_be_replaced() {
        let dir = temp("bloqueo");
        fs::create_dir(dir.join(FOLDER)).unwrap();
        fs::write(dir.join(FOLDER).join("plantada.dll"), b"x").unwrap();
        let setup = Setup::prepare_expecting(&dir, b"hola", "b221d9dbb083a7f33428d7c2a3c3198ae925614d70210e28716ccaa7cd4ddb79").unwrap();
        assert!(!dir.join(FOLDER).join("plantada.dll").exists(), "se parte de una carpeta vacía");
        assert!(fs::write(setup.exe(), b"cambiado").is_err());
        assert!(fs::remove_file(setup.exe()).is_err());
        assert!(fs::rename(dir.join(FOLDER), dir.join("otra")).is_err());
        drop(setup);
        assert!(!dir.join(FOLDER).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    /// Un programa comprobado y bloqueado se puede abrir igual (aquí, uno inofensivo de Windows).
    #[cfg(windows)]
    #[test]
    fn the_locked_file_still_runs() {
        let dir = temp("abrir");
        let bytes = fs::read(crate::engine::system_exe("whoami.exe")).unwrap();
        let sha = hex(&Sha256::digest(&bytes));
        let setup = Setup::prepare_expecting(&dir, &bytes, &sha).unwrap();
        assert_eq!(setup.run(), Ok(false));
        drop(setup);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn compares_versions_by_number() {
        assert!(is_older("2.1.0") && is_older("2.0.1") && is_older("1.10.0"));
        assert!(!is_older("2.2.0") && !is_older("2.10.0") && !is_older("3.0.0"));
        assert!(!is_older("") && !is_older("desconocida"));
    }

    /// Usa internet: `cargo test --lib -- --ignored`. Descarga y comprueba; no abre el instalador.
    #[test]
    #[ignore]
    fn downloads_the_official_installer() {
        let last = std::sync::Mutex::new(0);
        let bytes = tauri::async_runtime::block_on(download(|n, _| *last.lock().unwrap() = n)).unwrap();
        assert_eq!(*last.lock().unwrap(), SIZE);
        let dir = temp("oficial");
        drop(Setup::prepare(&dir, &bytes).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }
}
