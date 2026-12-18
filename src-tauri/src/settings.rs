//! Configuración en %APPDATA%\FlyHub\settings.json con escritura atómica y copia de respaldo.
//! El esquema lo define la interfaz; aquí solo se valida que sea JSON y que no sea enorme.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::Value;

const MAX_BYTES: usize = 512 * 1024;

pub fn dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("FlyHub")
}

pub fn load_from(dir: &Path) -> Option<Value> {
    let main = dir.join("settings.json");
    let backup = dir.join("settings.json.bak");
    [main, backup].iter().find_map(|p| {
        let text = fs::read_to_string(p).ok()?;
        serde_json::from_str::<Value>(&text).ok().filter(Value::is_object)
    })
}

pub fn save_to(dir: &Path, value: &Value) -> Result<(), String> {
    if !value.is_object() {
        return Err("La configuración no es válida.".into());
    }
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    if text.len() > MAX_BYTES {
        return Err("La configuración es demasiado grande.".into());
    }
    fs::create_dir_all(dir).map_err(|e| format!("No se pudo crear la carpeta de configuración: {e}"))?;
    let main = dir.join("settings.json");
    let tmp = dir.join("settings.json.tmp");
    {
        let mut f = fs::File::create(&tmp).map_err(|e| e.to_string())?;
        f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    if main.exists() {
        let _ = fs::copy(&main, dir.join("settings.json.bak"));
    }
    fs::rename(&tmp, &main).map_err(|e| format!("No se pudo guardar la configuración: {e}"))
}
