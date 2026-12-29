//! The JSON files the CLI and the desktop app share. Used by the infrastructure of every context.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{Error, Result};

/// What replaces the configuration folder, as the tests do.
pub fn override_dir() -> Option<PathBuf> {
    std::env::var_os("GRIMM_CONFIG_DIR").map(PathBuf::from)
}

pub fn dir() -> Result<PathBuf> {
    Ok(override_dir()
        .or_else(|| dirs::config_dir().map(|d| d.join("grimm")))
        .ok_or_else(|| std::io::Error::new(ErrorKind::NotFound, "pasta de configuração não encontrada"))?)
}

/// A missing file is the default; one that cannot be understood is what `corrupt` says.
pub fn read<T: Default + DeserializeOwned>(file: &Path, corrupt: impl FnOnce(String) -> Error) -> Result<T> {
    match fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| corrupt(e.to_string())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e.into()),
    }
}

/// Replaces the file at once, in a folder that already exists.
pub fn write(file: &Path, value: &impl Serialize) -> Result<()> {
    let mut temp = tempfile::NamedTempFile::new_in(file.parent().unwrap_or(Path::new(".")))?;
    temp.write_all(&serde_json::to_vec_pretty(value).map_err(std::io::Error::from)?)?;
    temp.persist(file).map_err(|e| e.error)?;
    Ok(())
}
