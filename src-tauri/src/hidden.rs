//! Checked access to the vault's private metadata directory.

use crate::vault::Vault;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub(crate) fn folder(vault: &Vault) -> PathBuf {
    vault.path().join(".notetaker")
}

pub(crate) fn check_folder(folder: &Path) -> io::Result<()> {
    if fs::symlink_metadata(folder)?.is_dir() {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::InvalidData, ".notetaker no es una carpeta"))
    }
}

pub(crate) fn ensure_folder(folder: &Path) -> io::Result<()> {
    match fs::create_dir(folder) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => check_folder(folder),
        Err(err) => Err(err),
    }
}
