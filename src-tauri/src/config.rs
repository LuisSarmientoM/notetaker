use crate::atomic;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const APP_IDENTIFIER: &str = "dev.luis.notetaker";

#[derive(Serialize, Deserialize)]
struct Config {
    vault: PathBuf,
}

pub fn config_path(base: Option<&Path>) -> io::Result<PathBuf> {
    app_dir(base, dirs::config_dir).map(|dir| dir.join("config.json"))
}

pub fn index_dir(base: Option<&Path>) -> io::Result<PathBuf> {
    app_dir(base, dirs::data_dir)
}

pub(crate) fn backup_dir() -> io::Result<PathBuf> {
    app_dir(None, dirs::data_dir).map(|dir| dir.join("backups"))
}

fn app_dir(base: Option<&Path>, default: fn() -> Option<PathBuf>) -> io::Result<PathBuf> {
    base.map(Path::to_owned)
        .or_else(default)
        .map(|dir| dir.join(APP_IDENTIFIER))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "app directory unavailable"))
}

pub fn load_vault(base: Option<&Path>) -> io::Result<Option<PathBuf>> {
    match fs::read(config_path(base)?) {
        Ok(bytes) => Ok(Some(serde_json::from_slice::<Config>(&bytes)?.vault)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

pub fn save_vault(base: Option<&Path>, vault: &Path) -> io::Result<()> {
    let path = config_path(base)?;
    fs::create_dir_all(path.parent().expect("config path has a parent"))?;
    let bytes = serde_json::to_vec(&Config { vault: vault.to_owned() })?;
    atomic::write(&path, &bytes, true)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_matches_tauri_config() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json");
        let config: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(config["identifier"], APP_IDENTIFIER);
    }
}
