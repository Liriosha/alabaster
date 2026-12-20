use std::fmt;
use std::fs;
use std::io::{self, ErrorKind, Read};
use std::path::Path;

use calcite_nbt::{Accounter, Compound, NbtError, read_named};
use flate2::read::GzDecoder;

const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

#[derive(Debug)]
pub enum FileError {
    Io(io::Error),
    Nbt(NbtError),
}

impl fmt::Display for FileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileError::Io(error) => write!(formatter, "{error}"),
            FileError::Nbt(error) => write!(formatter, "{error}"),
        }
    }
}

pub fn read_nbt_file(path: &Path, mut accounter: Accounter) -> Result<Option<Compound>, FileError> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(FileError::Io(error)),
    };
    let raw = if bytes.starts_with(&GZIP_MAGIC) {
        let mut raw = Vec::new();
        GzDecoder::new(bytes.as_slice())
            .read_to_end(&mut raw)
            .map_err(FileError::Io)?;
        raw
    } else {
        bytes
    };
    read_named(&raw, &mut accounter)
        .map(Some)
        .map_err(FileError::Nbt)
}
