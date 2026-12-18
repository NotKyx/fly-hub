pub mod mock;
pub mod parser;
pub mod protocol;

use std::fmt;

#[derive(Debug)]
pub enum OrgbError {
    Io(std::io::Error),
    Protocol(String),
}

impl fmt::Display for OrgbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OrgbError::Io(e) => write!(f, "No se pudo hablar con el motor de luces: {e}"),
            OrgbError::Protocol(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for OrgbError {}

impl From<std::io::Error> for OrgbError {
    fn from(e: std::io::Error) -> Self {
        OrgbError::Io(e)
    }
}
