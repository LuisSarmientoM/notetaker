use crate::{atomic, config, trash};
use chrono::{DateTime, NaiveDateTime, TimeDelta, Utc};
use flate2::{Compression, write::GzEncoder};
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

// Millisecond names, published without replacement: two backups never overwrite each other.
const TIMESTAMP: &str = "%Y-%m-%d_%H%M%S%.3f";
const ATTEMPTS: usize = 3;
const EXTENSION: &str = ".tar.gz";
const RETAIN: usize = 7;
static BACKUP_LOCK: Mutex<()> = Mutex::new(());

fn lock() -> io::Result<std::sync::MutexGuard<'static, ()>> {
    BACKUP_LOCK.lock().map_err(|err| io::Error::other(err.to_string()))
}

pub fn create_now(vault: &Path) -> io::Result<PathBuf> {
    let _guard = lock()?;
    create(vault, &config::backup_dir()?, Utc::now())
}

pub(crate) fn create_if_due(vault: &Path) -> io::Result<Option<PathBuf>> {
    let _guard = lock()?;
    let directory = config::backup_dir()?;
    let now = Utc::now();
    if is_due(vault, &directory, now)? {
        create(vault, &directory, now).map(Some)
    } else {
        Ok(None)
    }
}

/// The archive names use UTC, so daylight-saving changes do not affect the interval.
pub fn is_due(vault: &Path, directory: &Path, now: DateTime<Utc>) -> io::Result<bool> {
    let prefix = vault_prefix(&vault.canonicalize()?)?;
    let newest = backups(directory, &prefix)?.into_iter().map(|(stamp, _)| stamp).max();
    Ok(newest.is_none_or(|stamp| now - stamp >= TimeDelta::hours(24)))
}

pub fn create(vault: &Path, directory: &Path, now: DateTime<Utc>) -> io::Result<PathBuf> {
    create_checked(vault, directory, now, &mut || {})
}

/// `walked` runs between archiving and the consistency check (a test seam).
fn create_checked(vault: &Path, directory: &Path, now: DateTime<Utc>, walked: &mut dyn FnMut()) -> io::Result<PathBuf> {
    let vault = vault.canonicalize()?;
    if !vault.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotADirectory, "vault path is not a directory"));
    }
    let prefix = vault_prefix(&vault)?;
    let directory = resolve_destination(&std::path::absolute(directory)?)?;
    if directory.starts_with(&vault) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "backup directory must be outside the vault"));
    }
    fs::create_dir_all(&directory)?;
    let target = directory.join(format!("{prefix}{}{EXTENSION}", now.format(TIMESTAMP)));
    // A note moved or written while the walk runs could be missed or captured
    // twice; compare the vault before and after, and archive again if it changed.
    let mut attempt = 0;
    loop {
        attempt += 1;
        let written = atomic::write_with(&target, false, |file| {
            let before = manifest(&vault, Path::new(""))?;
            let mut archive = tar::Builder::new(GzEncoder::new(file, Compression::default()));
            archive.follow_symlinks(false);
            append_contents(&mut archive, &vault, Path::new(""))?;
            archive.into_inner()?.finish()?;
            walked();
            if manifest(&vault, Path::new(""))? == before {
                Ok(())
            } else {
                Err(io::Error::new(io::ErrorKind::Interrupted, "the vault changed during the backup"))
            }
        });
        match written {
            Err(err) if err.kind() == io::ErrorKind::Interrupted && attempt < ATTEMPTS => continue,
            other => { other?; break }
        }
    }

    let mut existing = backups(&directory, &prefix)?;
    existing.sort_unstable_by_key(|(stamp, _)| std::cmp::Reverse(*stamp));
    for (_, path) in existing.into_iter().skip(RETAIN) {
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return Err(err),
        }
    }
    Ok(target)
}

/// `<folder name>-<8 hex digits>-`: the digits hash the canonical vault path
/// (FNV-1a, like the index file), so two vaults with the same folder name
/// never share, or prune, each other's backups.
pub fn archive_prefix(vault: &Path) -> io::Result<String> {
    vault_prefix(&vault.canonicalize()?)
}

fn vault_prefix(vault: &Path) -> io::Result<String> {
    let name = vault.file_name().and_then(OsStr::to_str)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "vault must have a UTF-8 folder name"))?;
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in vault.as_os_str().as_encoded_bytes() {
        hash = (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
    }
    Ok(format!("{name}-{:08x}-", hash >> 32))
}

/// Canonicalize existing ancestors before creating anything, including when
/// the app data directory is reached through a symlink.
fn resolve_destination(path: &Path) -> io::Result<PathBuf> {
    match path.canonicalize() {
        Ok(path) => Ok(path),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
                return Err(err);
            };
            Ok(resolve_destination(parent)?.join(name))
        }
        Err(err) => Err(err),
    }
}

fn backups(directory: &Path, prefix: &str) -> io::Result<Vec<(DateTime<Utc>, PathBuf)>> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    let mut backups = Vec::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let Some(timestamp) = name.to_str()
            .and_then(|name| name.strip_prefix(prefix))
            .and_then(|name| name.strip_suffix(EXTENSION)) else { continue };
        let Ok(stamp) = NaiveDateTime::parse_from_str(timestamp, TIMESTAMP) else { continue };
        if stamp.format(TIMESTAMP).to_string() == timestamp && entry.file_type()?.is_file() {
            backups.push((stamp.and_utc(), entry.path()));
        }
    }
    Ok(backups)
}

fn append_contents<W: io::Write>(archive: &mut tar::Builder<W>, vault: &Path, dir: &Path) -> io::Result<()> {
    for entry in fs::read_dir(vault.join(dir))? {
        let entry = entry?;
        let name = entry.file_name();
        let relative = dir.join(&name);
        let kind = entry.file_type()?;
        // The SQLite index lives in the app data directory, never in the vault.
        if relative == Path::new(trash::TRASH) {
            continue;
        }
        if kind.is_dir() {
            archive.append_dir(&relative, entry.path())?;
            append_contents(archive, vault, &relative)?;
        } else {
            // Files, and symbolic links stored as links (follow_symlinks is off).
            archive.append_path_with_name(entry.path(), &relative)?;
        }
    }
    Ok(())
}

/// Path, is-directory, size and modification time of one vault entry.
type ManifestEntry = (PathBuf, bool, u64, Option<std::time::SystemTime>);

/// Every entry below `dir`, sorted.
fn manifest(vault: &Path, dir: &Path) -> io::Result<Vec<ManifestEntry>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(vault.join(dir))? {
        let entry = entry?;
        let relative = dir.join(entry.file_name());
        if relative == Path::new(trash::TRASH) {
            continue;
        }
        let metadata = entry.path().symlink_metadata()?;
        entries.push((relative.clone(), metadata.is_dir(), metadata.len(), metadata.modified().ok()));
        if metadata.is_dir() {
            entries.extend(manifest(vault, &relative)?);
        }
    }
    entries.sort();
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn archives_again_when_the_vault_changes_during_the_walk_and_gives_up_after_three_tries() {
        let root = tempfile::tempdir().unwrap();
        let (vault, backups) = (root.path().join("vault"), root.path().join("backups"));
        fs::create_dir_all(vault.join("a")).unwrap();
        fs::write(vault.join("a/moved.md"), b"note").unwrap();
        let now = Utc.with_ymd_and_hms(2026, 6, 21, 12, 0, 0).unwrap();

        let mut calls = 0;
        let archive = create_checked(&vault, &backups, now, &mut || {
            calls += 1;
            if calls == 1 {
                fs::create_dir_all(vault.join("b")).unwrap();
                fs::rename(vault.join("a/moved.md"), vault.join("b/moved.md")).unwrap();
            }
        }).unwrap();
        assert_eq!(calls, 2);
        let names: Vec<_> = tar::Archive::new(flate2::read::GzDecoder::new(fs::File::open(archive).unwrap()))
            .entries().unwrap().map(|entry| entry.unwrap().path().unwrap().into_owned()).collect();
        assert!(names.contains(&PathBuf::from("b/moved.md")));

        let mut writes = 0;
        let err = create_checked(&vault, &backups, now + TimeDelta::seconds(1), &mut || {
            writes += 1;
            fs::write(vault.join(format!("busy-{writes}.md")), b"x").unwrap();
        }).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
        assert_eq!(writes, 3);
        assert_eq!(fs::read_dir(&backups).unwrap().count(), 1);
    }
}
