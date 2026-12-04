use crate::{atomic, parser};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug)]
pub enum Error {
    EmptyTitle,
    InvalidTitle { title: String, reason: String },
    AlreadyExists(String),
    NotFound(String),
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTitle => f.write_str("title cannot be empty"),
            Self::InvalidTitle { title, reason } => write!(f, "invalid title {title:?}: {reason}"),
            Self::AlreadyExists(title) => write!(f, "a note titled {title:?} already exists"),
            Self::NotFound(title) => write!(f, "note {title:?} not found"),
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
    pub fingerprint: Fingerprint,
}

impl NoteFile {
    fn from_metadata(title: String, metadata: fs::Metadata) -> io::Result<Self> {
        let nanos = match metadata.modified()?.duration_since(UNIX_EPOCH) {
            Ok(d) => d.as_nanos() as i128,
            Err(e) => -(e.duration().as_nanos() as i128),
        };
        let mtime = i64::try_from(nanos).map_err(io::Error::other)?;
        Ok(Self { title, fingerprint: Fingerprint { mtime, size: metadata.len() } })
    }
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

    fn note_path(&self, title: &str) -> PathBuf {
        self.path.join(format!("{title}.md"))
    }

    pub(crate) fn event_title(&self, path: &Path) -> Option<String> {
        if path.parent()? != self.path || path.extension()? != "md" {
            return None;
        }
        let title = path.file_stem()?.to_str()?;
        // Only filenames that the vault could create are notes.
        (validate_title(title).ok()? == title).then(|| title.to_owned())
    }

    pub(crate) fn file_at(&self, title: &str) -> Result<Option<NoteFile>, Error> {
        match fs::symlink_metadata(self.note_path(title)) {
            Ok(metadata) if metadata.is_file() => Ok(Some(NoteFile::from_metadata(title.to_owned(), metadata)?)),
            Ok(_) => Ok(None),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    pub fn list(&self) -> Result<Vec<NoteFile>, Error> {
        let mut notes = Vec::new();
        for entry in fs::read_dir(&self.path)? {
            let path = entry?.path();
            if let Some(title) = self.event_title(&path)
                && let Some(note) = self.file_at(&title)?
            {
                notes.push(note);
            }
        }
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
        Ok(fs::read_to_string(self.note_path(&file.title))?)
    }

    pub fn read(&self, title: &str) -> Result<String, Error> {
        self.read_file(&self.resolve(title)?)
    }

    pub fn create(&self, title: &str, content: &str) -> Result<NoteFile, Error> {
        let title = validate_title(title)?;
        if self.lookup(title)?.is_some() {
            return Err(Error::AlreadyExists(title.to_owned()));
        }
        let metadata = atomic::write(&self.note_path(title), content.as_bytes(), false)
            .map_err(|err| {
                if err.kind() == io::ErrorKind::AlreadyExists {
                    Error::AlreadyExists(title.to_owned())
                } else {
                    err.into()
                }
            })?;
        Ok(NoteFile::from_metadata(title.to_owned(), metadata)?)
    }

    pub fn write(&self, title: &str, content: &str) -> Result<NoteFile, Error> {
        let file = self.resolve(title)?;
        self.write_file(file.title, content)
    }

    fn write_file(&self, title: String, content: &str) -> Result<NoteFile, Error> {
        let metadata = atomic::write(&self.note_path(&title), content.as_bytes(), true)?;
        Ok(NoteFile::from_metadata(title, metadata)?)
    }

    pub fn delete(&self, title: &str) -> Result<NoteFile, Error> {
        let file = self.resolve(title)?;
        fs::remove_file(self.note_path(&file.title))?;
        Ok(file)
    }

    pub fn rename(&self, old: &str, new: &str) -> Result<(), Error> {
        let file = self.resolve(old)?;
        let new = validate_title(new)?;
        if file.title == new {
            return Ok(());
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
                let title = if note.title == file.title { new.to_owned() } else { note.title };
                rewrites.push((title, rewritten));
            }
        }
        fs::rename(self.note_path(&file.title), self.note_path(new))?;
        for (title, content) in rewrites {
            self.write_file(title, &content)?;
        }
        Ok(())
    }
}
