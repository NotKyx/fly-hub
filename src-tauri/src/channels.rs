//! Cuántos LED hay conectados en cada canal de un controlador ARGB.
//! OpenRGB lo recuerda en `%APPDATA%\OpenRGB\Configuration.json` y lo repite al detectar el componente.
//! Algunos controladores reciben además el número por USB y pueden guardarlo ellos mismos.

use serde::Deserialize;

use crate::devices;
use crate::openrgb::parser::Controller;
use crate::openrgb::protocol::Client;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Size {
    /// Posición en `Controller::zones`.
    pub zone: u32,
    pub leds: u32,
}

/// Comprueba todo antes de enviar: OpenRGB no valida los límites. Devuelve solo lo que cambia.
pub fn check(c: &Controller, sizes: &[Size]) -> Result<Vec<Size>, String> {
    let channels = devices::channels(c);
    if channels.is_empty() {
        return Err("A este componente no se le puede indicar cuántos LED tiene.".into());
    }
    let mut total: Vec<usize> = c.zones.iter().map(|z| z.leds).collect();
    let mut changed: Vec<Size> = Vec::new();
    for s in sizes {
        let ch = channels.iter().find(|ch| ch.zone == s.zone).ok_or("Ese canal ya no está disponible. Busca los componentes de nuevo.")?;
        if changed.iter().any(|x| x.zone == s.zone) {
            return Err(format!("{} está repetido.", ch.name));
        }
        if s.leds as usize == ch.leds {
            continue;
        }
        if !(ch.min..=ch.max).contains(&(s.leds as usize)) {
            return Err(format!("{} acepta entre {} y {} LED.", ch.name, ch.min, ch.max));
        }
        total[s.zone as usize] = s.leds as usize;
        changed.push(s.clone());
    }
    // El protocolo cuenta los LED de un componente con 16 bits.
    if total.iter().sum::<usize>() > u16::MAX.into() {
        return Err("Son demasiados LED para un solo componente.".into());
    }
    Ok(changed)
}

/// Cambia los canales y vuelve a leer el componente. Devuelve los canales que quedaron con otro número.
pub fn resize(cl: &mut Client, index: u32, known: &Controller, sizes: &[Size]) -> Result<Vec<String>, String> {
    // Se valida con datos recién leídos: el motor pudo cambiar el orden o los límites.
    let c = cl.controller(index).map_err(|e| e.to_string())?;
    if devices::stable_id(&c) != devices::stable_id(known) {
        return Err("Los componentes cambiaron. Búscalos de nuevo en Ajustes.".into());
    }
    let changed = check(&c, sizes)?;
    for s in &changed {
        cl.resize_zone(index, s.zone, s.leds).map_err(|e| e.to_string())?;
    }
    // OpenRGB atiende en orden: al responder esta lectura ya cambió los canales y guardó su archivo.
    let now = cl.controller(index).map_err(|e| e.to_string())?;
    Ok(changed.iter().filter_map(|s| {
        let z = now.zones.get(s.zone as usize)?;
        (z.leds != s.leds as usize).then(|| format!("{} quedó en {} LED", z.name, z.leds))
    }).collect())
}
