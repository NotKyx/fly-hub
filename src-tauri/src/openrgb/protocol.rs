//! Cliente del protocolo SDK de OpenRGB (portado de Fly Hub 3.13, `OpenRgbProtocol.cs`).
//! Todo es little-endian. Cada paquete: "ORGB" + device_id + tipo + tamaño, y luego el cuerpo.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use super::parser::{parse_controller, Controller, Mode, Rgb};
use super::OrgbError;

pub const MAGIC: &[u8; 4] = b"ORGB";
pub const REQUEST_CONTROLLER_COUNT: u32 = 0;
pub const REQUEST_CONTROLLER_DATA: u32 = 1;
pub const REQUEST_PROTOCOL_VERSION: u32 = 40;
/// OpenRGB lo manda sin que se le pida cuando se conecta o se quita un componente.
pub const DEVICE_LIST_UPDATED: u32 = 100;
pub const RESIZE_ZONE: u32 = 1000;
pub const UPDATE_LEDS: u32 = 1050;
pub const SET_CUSTOM_MODE: u32 = 1100;
pub const UPDATE_MODE: u32 = 1101;
pub const SAVE_MODE: u32 = 1102;
pub const SUPPORTED_PROTOCOL_VERSION: u32 = 3;
const MAX_PAYLOAD: u32 = 16 * 1024 * 1024;

pub struct Client {
    stream: TcpStream,
    version: u32,
    /// Llegó un aviso de que la lista cambió: los índices anteriores ya no sirven.
    moved: bool,
}

impl Client {
    /// Conecta y negocia la versión del protocolo. Solo se aceptan direcciones locales.
    pub fn connect(addr: SocketAddr) -> Result<Self, OrgbError> {
        if !addr.ip().is_loopback() {
            return Err(OrgbError::Protocol("El motor solo puede estar en este equipo.".into()));
        }
        let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2))?;
        stream.set_read_timeout(Some(Duration::from_secs(8)))?;
        stream.set_write_timeout(Some(Duration::from_secs(4)))?;
        stream.set_nodelay(true)?;
        let mut client = Client { stream, version: 0, moved: false };
        client.send(0, REQUEST_PROTOCOL_VERSION, &SUPPORTED_PROTOCOL_VERSION.to_le_bytes())?;
        let payload = client.receive(REQUEST_PROTOCOL_VERSION)?;
        let server = read_u32(&payload, 0)?;
        client.version = server.min(SUPPORTED_PROTOCOL_VERSION);
        Ok(client)
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    pub fn controller_count(&mut self) -> Result<u32, OrgbError> {
        self.send(0, REQUEST_CONTROLLER_COUNT, &[])?;
        let payload = self.receive(REQUEST_CONTROLLER_COUNT)?;
        read_u32(&payload, 0)
    }

    pub fn controller(&mut self, index: u32) -> Result<Controller, OrgbError> {
        self.send(index, REQUEST_CONTROLLER_DATA, &self.version.to_le_bytes())?;
        let payload = self.receive(REQUEST_CONTROLLER_DATA)?;
        parse_controller(&payload, self.version)
    }

    /// Todos los componentes, en el orden actual del motor. Si la lista cambia a mitad de la lectura, empieza de nuevo.
    pub fn controllers(&mut self) -> Result<Vec<Controller>, OrgbError> {
        for _ in 0..5 {
            self.list_changed()?;
            let count = self.controller_count()?;
            let list = (0..count).map(|i| self.controller(i)).collect::<Result<Vec<_>, _>>()?;
            if !self.list_changed()? {
                return Ok(list);
            }
        }
        Err(OrgbError::Protocol("Los componentes siguen cambiando. Espera unos segundos y vuelve a intentar.".into()))
    }

    /// ¿Avisó el motor que la lista cambió desde la última consulta? No espera.
    pub fn list_changed(&mut self) -> Result<bool, OrgbError> {
        let mut header = [0u8; 16];
        loop {
            self.stream.set_nonblocking(true)?;
            let got = self.stream.peek(&mut header);
            self.stream.set_nonblocking(false)?;
            match got {
                Ok(0) => return Err(OrgbError::Protocol("El motor cerró la conexión.".into())),
                Ok(16) => {
                    self.read_packet()?;
                }
                Ok(_) => break,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e.into()),
            }
        }
        Ok(std::mem::take(&mut self.moved))
    }

    pub fn set_custom_mode(&mut self, device: u32) -> Result<(), OrgbError> {
        self.send(device, SET_CUSTOM_MODE, &[])
    }

    pub fn update_mode(&mut self, device: u32, index: usize, mode: &Mode) -> Result<(), OrgbError> {
        let body = encode_mode(index, mode, self.version)?;
        self.send(device, UPDATE_MODE, &body)
    }

    pub fn save_mode(&mut self, device: u32, index: usize, mode: &Mode) -> Result<(), OrgbError> {
        let body = encode_mode(index, mode, self.version)?;
        self.send(device, SAVE_MODE, &body)
    }

    pub fn update_leds(&mut self, device: u32, colors: &[Rgb]) -> Result<(), OrgbError> {
        let body = encode_leds(colors)?;
        self.send(device, UPDATE_LEDS, &body)
    }

    /// Cambia cuántos LED tiene una zona. `zone` es su posición en `Controller::zones`.
    /// OpenRGB no comprueba los límites, no responde y, si no puede hacerlo, no avisa: usa
    /// `channels::resize`, que valida antes y vuelve a leer después.
    pub fn resize_zone(&mut self, device: u32, zone: u32, leds: u32) -> Result<(), OrgbError> {
        let mut body = [0u8; 8];
        body[..4].copy_from_slice(&zone.to_le_bytes());
        body[4..].copy_from_slice(&leds.to_le_bytes());
        self.send(device, RESIZE_ZONE, &body)
    }

    fn send(&mut self, device: u32, packet: u32, body: &[u8]) -> Result<(), OrgbError> {
        let mut frame = Vec::with_capacity(16 + body.len());
        frame.extend_from_slice(&encode_header(device, packet, body.len())?);
        frame.extend_from_slice(body);
        self.stream.write_all(&frame)?;
        Ok(())
    }

    fn receive(&mut self, expected: u32) -> Result<Vec<u8>, OrgbError> {
        loop {
            let (packet, payload) = self.read_packet()?;
            if packet == expected {
                return Ok(payload);
            }
            if packet != DEVICE_LIST_UPDATED {
                return Err(OrgbError::Protocol(format!("Tipo de paquete inesperado: {packet}.")));
            }
        }
    }

    fn read_packet(&mut self) -> Result<(u32, Vec<u8>), OrgbError> {
        let mut header = [0u8; 16];
        self.stream.read_exact(&mut header)?;
        let (packet, size) = decode_header(&header)?;
        let mut payload = vec![0u8; size as usize];
        self.stream.read_exact(&mut payload)?;
        self.moved |= packet == DEVICE_LIST_UPDATED;
        Ok((packet, payload))
    }
}

pub fn encode_header(device: u32, packet: u32, len: usize) -> Result<[u8; 16], OrgbError> {
    let len = u32::try_from(len).map_err(|_| OrgbError::Protocol("Paquete demasiado grande.".into()))?;
    let mut h = [0u8; 16];
    h[..4].copy_from_slice(MAGIC);
    h[4..8].copy_from_slice(&device.to_le_bytes());
    h[8..12].copy_from_slice(&packet.to_le_bytes());
    h[12..16].copy_from_slice(&len.to_le_bytes());
    Ok(h)
}

/// Devuelve (tipo, tamaño) de una cabecera recibida.
pub fn decode_header(h: &[u8; 16]) -> Result<(u32, u32), OrgbError> {
    if &h[..4] != MAGIC {
        return Err(OrgbError::Protocol("La respuesta no pertenece al protocolo OpenRGB.".into()));
    }
    let packet = u32::from_le_bytes(h[8..12].try_into().unwrap());
    let size = u32::from_le_bytes(h[12..16].try_into().unwrap());
    if size > MAX_PAYLOAD {
        return Err(OrgbError::Protocol("Respuesta OpenRGB demasiado grande.".into()));
    }
    Ok((packet, size))
}

pub fn encode_leds(colors: &[Rgb]) -> Result<Vec<u8>, OrgbError> {
    let count = u16::try_from(colors.len()).map_err(|_| OrgbError::Protocol("Demasiados LEDs.".into()))?;
    let total = 6 + colors.len() * 4;
    let mut b = Vec::with_capacity(total);
    b.extend_from_slice(&(total as u32).to_le_bytes());
    b.extend_from_slice(&count.to_le_bytes());
    for c in colors {
        b.extend_from_slice(&[c.r, c.g, c.b, 0]);
    }
    Ok(b)
}

pub fn encode_mode(index: usize, m: &Mode, version: u32) -> Result<Vec<u8>, OrgbError> {
    let index = i32::try_from(index).map_err(|_| OrgbError::Protocol("Índice de modo inválido.".into()))?;
    let colors = u16::try_from(m.colors.len()).map_err(|_| OrgbError::Protocol("Demasiados colores.".into()))?;
    let mut b = Vec::with_capacity(96 + m.name.len() + m.colors.len() * 4);
    b.extend_from_slice(&0u32.to_le_bytes()); // tamaño interno, se completa al final
    b.extend_from_slice(&index.to_le_bytes());
    write_string(&mut b, &m.name)?;
    for v in [m.value, m.flags, m.speed_min, m.speed_max] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    if version >= 3 {
        b.extend_from_slice(&m.brightness_min.to_le_bytes());
        b.extend_from_slice(&m.brightness_max.to_le_bytes());
    }
    for v in [m.colors_min, m.colors_max, m.speed] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    if version >= 3 {
        b.extend_from_slice(&m.brightness.to_le_bytes());
    }
    b.extend_from_slice(&m.direction.to_le_bytes());
    b.extend_from_slice(&m.color_mode.to_le_bytes());
    b.extend_from_slice(&colors.to_le_bytes());
    for c in &m.colors {
        b.extend_from_slice(&[c.r, c.g, c.b, 0]);
    }
    let len = b.len() as u32;
    b[..4].copy_from_slice(&len.to_le_bytes());
    Ok(b)
}

pub fn write_string(b: &mut Vec<u8>, s: &str) -> Result<(), OrgbError> {
    let len = u16::try_from(s.len() + 1).map_err(|_| OrgbError::Protocol("Texto demasiado largo.".into()))?;
    b.extend_from_slice(&len.to_le_bytes());
    b.extend_from_slice(s.as_bytes());
    b.push(0);
    Ok(())
}

fn read_u32(p: &[u8], at: usize) -> Result<u32, OrgbError> {
    p.get(at..at + 4)
        .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
        .ok_or_else(|| OrgbError::Protocol("Respuesta incompleta.".into()))
}
