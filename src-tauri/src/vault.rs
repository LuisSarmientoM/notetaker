use crate::{atomic, daily::daily_location, parser, pins, trash};
use chrono::{Local, NaiveDate, NaiveDateTime};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug)]
pub enum Error {
    EmptyTitle,
    InvalidTitle { title: String, reason: String },
    InvalidFolder { folder: String, reason: String },
    AlreadyExists(String),
    NotFound(String),
    TemplateNotFound(String),
    NoteChanged,
    NotATask { title: String, line: usize },
    InvalidAttachmentExtension(String),
    EmptyAttachment,
    AttachmentTooLarge,
    InvalidAttachmentDirectory,
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTitle => f.write_str("title cannot be empty"),
            Self::InvalidTitle { title, reason } => write!(f, "invalid title {title:?}: {reason}"),
            Self::InvalidFolder { folder, reason } => write!(f, "invalid folder {folder:?}: {reason}"),
            Self::AlreadyExists(title) => write!(f, "a note titled {title:?} already exists"),
            Self::NotFound(title) => write!(f, "note {title:?} not found"),
            Self::NoteChanged => f.write_str("la nota cambió"),
            Self::NotATask { title, line } => write!(f, "line {line} of {title:?} is not a task"),
            Self::TemplateNotFound(name) => write!(f, "template {name:?} not found in Plantillas/"),
            Self::InvalidAttachmentExtension(extension) => write!(f, "unsupported attachment extension {extension:?}; expected png, jpg, jpeg, gif, or webp"),
            Self::EmptyAttachment => f.write_str("attachment cannot be empty"),
            Self::AttachmentTooLarge => f.write_str("attachment exceeds 25 MiB"),
            Self::InvalidAttachmentDirectory => f.write_str("attachments must be a directory, not a symlink or other file"),
            Self::Io(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(err: io::Error) -> Self { Self::Io(err) }
}

pub fn validate_title(title: &str) -> Result<&str, Error> {
    let title = title.trim();
    let invalid = |reason: String| Error::InvalidTitle { title: title.to_owned(), reason };
    if title.is_empty() {
        return Err(Error::EmptyTitle);
    }
    if let Some(ch) = title.chars().find(|&ch| "/\\:*?\"<>|\0".contains(ch)) {
        return Err(invalid(format!("contains forbidden character '{ch}'").replace('\0', "\\0")));
    }
    if title.starts_with('.') {
        return Err(invalid("cannot start with '.'".into()));
    }
    Ok(title)
}

/// Normalizes a vault-relative folder (`a/b`, `""` for the root). Each segment
/// follows the title rules, so a folder can never escape the vault.
pub fn validate_folder(folder: &str) -> Result<String, Error> {
    let invalid = |reason: String| Error::InvalidFolder { folder: folder.to_owned(), reason };
    let trimmed = folder.trim().trim_matches('/');
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let mut segments = Vec::new();
    for segment in trimmed.split('/') {
        let segment = segment.trim();
        if segment.is_empty() {
            return Err(invalid("empty segment".into()));
        }
        match validate_title(segment) {
            Ok(segment) => segments.push(segment),
            Err(Error::InvalidTitle { reason, .. }) if reason.starts_with("cannot start") =>
                return Err(invalid(format!("segment {segment:?} {reason}"))),
            Err(Error::InvalidTitle { reason, .. }) => return Err(invalid(reason)),
            Err(err) => return Err(err),
        }
    }
    Ok(segments.join("/"))
}

/// Splits `folder/sub/Title` into its folder and title.
pub fn split_location(location: &str) -> (&str, &str) {
    location.trim().rsplit_once('/').unwrap_or(("", location))
}

pub(crate) fn title_key(title: &str) -> String {
    title.to_lowercase()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Fingerprint {
    pub mtime: i64,
    pub size: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoteFile {
    pub title: String,
    /// Vault-relative path of the Markdown file.
    pub path: PathBuf,
    pub fingerprint: Fingerprint,
}

impl NoteFile {
    /// Vault-relative folder with `/` separators; empty for the root.
    pub fn folder(&self) -> String {
        self.path.parent().map(slash_path).unwrap_or_default()
    }

    /// Vault-relative path with `/` separators.
    pub fn rel_path(&self) -> String {
        slash_path(&self.path)
    }

    fn from_metadata(title: String, path: PathBuf, metadata: fs::Metadata) -> io::Result<Self> {
        let nanos = match metadata.modified()?.duration_since(UNIX_EPOCH) {
            Ok(d) => d.as_nanos() as i128,
            Err(e) => -(e.duration().as_nanos() as i128),
        };
        let mtime = i64::try_from(nanos).map_err(io::Error::other)?;
        Ok(Self { title, path, fingerprint: Fingerprint { mtime, size: metadata.len() } })
    }
}

pub(crate) fn slash_path(path: &Path) -> String {
    path.components().filter_map(|part| part.as_os_str().to_str()).collect::<Vec<_>>().join("/")
}

fn file_name(title: &str) -> String {
    format!("{title}.md")
}

#[derive(Clone, Debug)]
pub struct Vault {
    path: PathBuf,
}

impl Vault {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path { &self.path }

    fn absolute(&self, rel: &Path) -> PathBuf {
        self.path.join(rel)
    }

    /// Checks existing components without following symlinks. A missing prefix
    /// means the remaining components will be created by the caller.
    fn check_folder(&self, folder: &str, normalized: &str) -> Result<(), Error> {
        let mut prefix = self.path.clone();
        for segment in normalized.split('/').filter(|segment| !segment.is_empty()) {
            prefix.push(segment);
            let reason = match fs::symlink_metadata(&prefix) {
                Ok(metadata) if metadata.is_symlink() => format!("segment {segment:?} is a symbolic link"),
                Ok(metadata) if !metadata.is_dir() => format!("segment {segment:?} is not a folder"),
                Ok(_) => continue,
                Err(err) if err.kind() == io::ErrorKind::NotFound => break,
                Err(err) => return Err(err.into()),
            };
            return Err(Error::InvalidFolder { folder: folder.to_owned(), reason });
        }
        Ok(())
    }

    /// Maps a filesystem path to a note title and vault-relative path, if the
    /// vault could have created that file there.
    pub(crate) fn event_note(&self, path: &Path) -> Option<(String, PathBuf)> {
        let rel = path.strip_prefix(&self.path).ok()?;
        if rel.extension()? != "md" {
            return None;
        }
        let title = rel.file_stem()?.to_str()?;
        if validate_title(title).ok()? != title {
            return None;
        }
        let folder = rel.parent().map(slash_path).unwrap_or_default();
        if validate_folder(&folder).ok()? != folder {
            return None;
        }
        Some((title.to_owned(), rel.to_owned()))
    }

    pub(crate) fn event_title(&self, path: &Path) -> Option<String> {
        self.event_note(path).map(|(title, _)| title)
    }

    fn file_at(&self, title: &str, rel: &Path) -> Result<Option<NoteFile>, Error> {
        match fs::symlink_metadata(self.absolute(rel)) {
            Ok(metadata) if metadata.is_file() =>
                Ok(Some(NoteFile::from_metadata(title.to_owned(), rel.to_owned(), metadata)?)),
            Ok(_) => Ok(None),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    /// Every note at any depth, skipping hidden folders and symlinked folders.
    /// When two files share a title, the first vault-relative path wins.
    pub fn list(&self) -> Result<Vec<NoteFile>, Error> {
        let mut found = Vec::new();
        let mut pending = vec![self.path.clone()];
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(&dir)? {
                let entry = entry?;
                let path = entry.path();
                let kind = entry.file_type()?;
                if kind.is_dir() {
                    let hidden = entry.file_name().to_str().is_none_or(|name| name.starts_with('.'));
                    if !hidden {
                        pending.push(path);
                    }
                } else if let Some((title, rel)) = self.event_note(&path)
                    && let Some(note) = self.file_at(&title, &rel)?
                {
                    found.push(note);
                }
            }
        }
        found.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        let mut seen = std::collections::HashSet::new();
        let mut notes: Vec<_> = found.into_iter().filter(|note| seen.insert(title_key(&note.title))).collect();
        notes.sort_unstable_by(|a, b| a.title.cmp(&b.title));
        Ok(notes)
    }

    fn lookup(&self, title: &str) -> Result<Option<NoteFile>, Error> {
        let key = title_key(title);
        Ok(self.list()?.into_iter().find(|note| title_key(&note.title) == key))
    }

    pub fn resolve(&self, title: &str) -> Result<NoteFile, Error> {
        let title = validate_title(title)?;
        self.lookup(title)?.ok_or_else(|| Error::NotFound(title.to_owned()))
    }

    pub(crate) fn read_file(&self, file: &NoteFile) -> Result<String, Error> {
        Ok(fs::read_to_string(self.absolute(&file.path))?)
    }

    /// The file's birth time, when the filesystem records one.
    pub fn created_time(&self, file: &NoteFile) -> Option<std::time::SystemTime> {
        fs::metadata(self.absolute(&file.path)).and_then(|metadata| metadata.created()).ok()
    }

    pub fn read(&self, title: &str) -> Result<String, Error> {
        self.read_file(&self.resolve(title)?)
    }

    pub fn create(&self, title: &str, content: &str) -> Result<NoteFile, Error> {
        self.create_in("", title, content)
    }

    /// Creates a note in a vault-relative folder, creating the folder if needed.
    pub fn create_in(&self, folder: &str, title: &str, content: &str) -> Result<NoteFile, Error> {
        let title = validate_title(title)?;
        let normalized = validate_folder(folder)?;
        if self.lookup(title)?.is_some() {
            return Err(Error::AlreadyExists(title.to_owned()));
        }
        self.check_folder(folder, &normalized)?;
        let rel = Path::new(&normalized).join(file_name(title));
        let path = self.absolute(&rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let metadata = atomic::write(&path, content.as_bytes(), false)
            .map_err(|err| {
                if err.kind() == io::ErrorKind::AlreadyExists {
                    Error::AlreadyExists(title.to_owned())
                } else {
                    err.into()
                }
            })?;
        Ok(NoteFile::from_metadata(title.to_owned(), rel, metadata)?)
    }

    /// Opens the day's note by title anywhere in the vault, or creates it in Diario.
    pub fn open_or_create_daily(&self, date: NaiveDate, content_if_new: &str) -> Result<(NoteFile, bool), Error> {
        let (folder, title) = daily_location(date);
        match self.create_in(&folder, &title, content_if_new) {
            Ok(note) => Ok((note, true)),
            Err(err @ Error::AlreadyExists(_)) => self.lookup(&title)?.map(|note| (note, false)).ok_or(err),
            Err(err) => Err(err),
        }
    }

    /// Saves a pasted image and returns its vault-relative path with `/` separators.
    pub fn save_attachment(&self, bytes: &[u8], extension: &str, now: NaiveDateTime) -> Result<String, Error> {
        const MAX_BYTES: usize = 25 * 1024 * 1024;
        const FOLDER: &str = "attachments";

        let normalized = extension.to_ascii_lowercase();
        if !matches!(normalized.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp") {
            return Err(Error::InvalidAttachmentExtension(extension.to_owned()));
        }
        if bytes.is_empty() {
            return Err(Error::EmptyAttachment);
        }
        if bytes.len() > MAX_BYTES {
            return Err(Error::AttachmentTooLarge);
        }

        let dir = self.path.join(FOLDER);
        match fs::create_dir(&dir) {
            Ok(()) => (),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                if !fs::symlink_metadata(&dir)?.is_dir() {
                    return Err(Error::InvalidAttachmentDirectory);
                }
            }
            Err(err) => return Err(err.into()),
        }

        let stem = format!("pasted-{}", now.format("%Y%m%d-%H%M%S"));
        let mut attempt = 1;
        loop {
            let suffix = if attempt == 1 { String::new() } else { format!("-{attempt}") };
            let rel = format!("{FOLDER}/{stem}{suffix}.{normalized}");
            match atomic::write(&self.absolute(Path::new(&rel)), bytes, false) {
                Ok(_) => return Ok(rel),
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => attempt += 1,
                Err(err) => return Err(err.into()),
            }
        }
    }

    pub fn write(&self, title: &str, content: &str) -> Result<NoteFile, Error> {
        let file = self.resolve(title)?;
        self.write_file(file.title, file.path, content)
    }

    fn write_file(&self, title: String, rel: PathBuf, content: &str) -> Result<NoteFile, Error> {
        let metadata = atomic::write(&self.absolute(&rel), content.as_bytes(), true)?;
        Ok(NoteFile::from_metadata(title, rel, metadata)?)
    }

    /// Moves a note to the current month's trash.
    pub fn delete(&self, title: &str) -> Result<NoteFile, Error> {
        self.delete_at(title, Local::now().date_naive()).map(|(file, _)| file)
    }

    /// Moves a note to trash, returning the original note and its trash path.
    pub fn delete_at(&self, title: &str, today: NaiveDate) -> Result<(NoteFile, String), Error> {
        let file = self.resolve(title)?;
        let update_pins = pins::prepare_retarget(self, &file.title, None)?;
        let destination = trash::move_to_trash(self, &file, today)?;
        update_pins()?;
        Ok((file, destination))
    }

    /// Moves a note to another vault-relative folder. Links are unaffected
    /// because titles are unique across the vault.
    pub fn move_to(&self, title: &str, folder: &str) -> Result<NoteFile, Error> {
        let file = self.resolve(title)?;
        let normalized = validate_folder(folder)?;
        self.check_folder(folder, &normalized)?;
        let rel = Path::new(&normalized).join(file_name(&file.title));
        if rel == file.path {
            return Ok(file);
        }
        self.check_destination(&file, &rel, &file.title)?;
        self.move_file(&file.path, &rel)?;
        let metadata = fs::symlink_metadata(self.absolute(&rel))?;
        Ok(NoteFile::from_metadata(file.title, rel, metadata)?)
    }

    fn move_file(&self, from: &Path, to: &Path) -> Result<(), Error> {
        let target = self.absolute(to);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::rename(self.absolute(from), target)?;
        Ok(())
    }

    fn check_destination(&self, file: &NoteFile, rel: &Path, title: &str) -> Result<(), Error> {
        if rel == file.path {
            return Ok(());
        }
        let metadata = match fs::symlink_metadata(self.absolute(rel)) {
            Ok(metadata) => metadata,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(err) => return Err(err.into()),
        };
        // On case-insensitive filesystems the target of a case-only rename
        // can resolve to the source. A separately named entry is still a collision.
        if metadata.is_file() && title_key(title) == title_key(&file.title)
            && let Some(parent) = rel.parent()
            && Some(parent) == file.path.parent()
        {
            for entry in fs::read_dir(self.absolute(parent))? {
                if Some(entry?.file_name().as_os_str()) == rel.file_name() {
                    return Err(Error::AlreadyExists(title.to_owned()));
                }
            }
            return Ok(());
        }
        Err(Error::AlreadyExists(title.to_owned()))
    }

    /// Moves and/or renames a note in one filesystem rename, checking the final
    /// destination before changing anything. A title change also updates incoming links.
    pub fn relocate(&self, old: &str, folder: Option<&str>, new: &str) -> Result<String, Error> {
        let new = validate_title(new)?;
        let dest = folder.map(|folder| {
            let normalized = validate_folder(folder)?;
            self.check_folder(folder, &normalized)?;
            Ok::<_, Error>(normalized)
        }).transpose()?;
        self.relocate_file(self.resolve(old)?, dest.as_deref(), new)?;
        Ok(new.to_owned())
    }

    pub fn rename(&self, old: &str, new: &str) -> Result<(), Error> {
        let file = self.resolve(old)?;
        self.relocate_file(file, None, validate_title(new)?)
    }

    fn relocate_file(&self, file: NoteFile, folder: Option<&str>, new: &str) -> Result<(), Error> {
        let renamed = match folder {
            Some(folder) => Path::new(folder).join(file_name(new)),
            None => file.path.with_file_name(file_name(new)),
        };
        self.check_destination(&file, &renamed, new)?;
        if file.title == new {
            return if renamed == file.path { Ok(()) } else { self.move_file(&file.path, &renamed) };
        }

        let notes = self.list()?;
        if notes.iter().any(|note| note.title != file.title && title_key(&note.title) == title_key(new)) {
            return Err(Error::AlreadyExists(new.to_owned()));
        }

        // Read before changing any file so an unreadable note cannot cause a partial rename.
        let mut rewrites = Vec::new();
        for note in notes {
            let content = self.read_file(&note)?;
            if let Some(rewritten) = parser::rewrite_links(&content, &file.title, new) {
                let (title, rel) = if note.title == file.title {
                    (new.to_owned(), renamed.clone())
                } else {
                    (note.title, note.path)
                };
                rewrites.push((title, rel, rewritten));
            }
        }
        let update_pins = pins::prepare_retarget(self, &file.title, Some(new))?;
        self.move_file(&file.path, &renamed)?;
        update_pins()?;
        for (title, rel, content) in rewrites {
            self.write_file(title, rel, &content)?;
        }
        Ok(())
    }
}
