use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

/// Stage bytes beside the destination before publishing a complete file.
pub(crate) fn write(path: &Path, bytes: &[u8], replace: bool) -> io::Result<fs::Metadata> {
    write_with(path, replace, |file| file.write_all(bytes))
}

/// Stream data into a temporary file, publishing it only after it is complete.
pub(crate) fn write_with(
    path: &Path,
    replace: bool,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<fs::Metadata> {
    let dir = path.parent().ok_or_else(|| io::Error::other("missing parent directory"))?;
    let (temp, mut file) = loop {
        let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let temp = dir.join(format!(".notetaker-{}-{id}.tmp", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => break (temp, file),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    };
    let prepared = write(&mut file).and_then(|()| file.sync_all()).and_then(|()| file.metadata());
    drop(file);
    let published = prepared.and_then(|metadata| {
        if replace {
            fs::rename(&temp, path)?;
        } else {
            // Unlike rename, an atomic hard link cannot clobber a concurrent create.
            fs::hard_link(&temp, path)?;
        }
        Ok(metadata)
    });
    if !replace || published.is_err() {
        let _ = fs::remove_file(&temp);
    }
    published
}
