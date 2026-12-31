//! The zip files with a database and its sounds that StarVizion makes (D78), a backup or one item for somebody else:
//! what both write and read, and why one is refused.
//!
//! What is in such a file comes from outside, so all of it is checked and nothing of it is taken for a path.

use std::collections::HashSet;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::{DatabaseError, SoundFile};

/// What is in the zip.
pub(crate) const ABOUT: &str = "about.json";
pub(crate) const DATABASE: &str = "starvizion.db";
/// More than any `about.json` has.
const LARGEST_ABOUT: u64 = 64 * 1024;

/// Why a file was not made, or nothing taken from one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveError {
    /// The database could not be copied.
    Database(DatabaseError),
    /// A file could not be read or written.
    File { path: PathBuf, why: String },
    /// The file is not one of StarVizion's, or something in it makes no sense.
    Damaged(String),
    /// The copy of its database could not be used, as on a full disk.
    NotRead(String),
    /// A newer StarVizion made it.
    Newer { version: String },
}

/// A folder that goes with this.
#[derive(Debug)]
pub(crate) struct OwnFolder(PathBuf);

impl OwnFolder {
    /// An empty folder at `path`. What was left there, as when StarVizion was stopped, is removed.
    pub fn new(path: PathBuf) -> Result<OwnFolder, ArchiveError> {
        match fs::remove_dir_all(&path) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(failed(&path)(error)),
            _ => {}
        }
        fs::create_dir_all(&path).map_err(failed(&path))?;
        Ok(OwnFolder(path))
    }

    pub fn database(&self) -> PathBuf {
        self.0.join(DATABASE)
    }
}

impl Drop for OwnFolder {
    fn drop(&mut self) {
        // WHY: only copies are in it, and what is left goes before the next one is opened.
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn add(
    zip: &mut ZipWriter<File>,
    name: &str,
    from: &mut impl io::Read,
) -> io::Result<()> {
    zip.start_file(name, SimpleFileOptions::default())?;
    io::copy(from, zip)?;
    zip.flush()
}

/// Adds the files `names` of the folder `sounds`. Returns the names of those that are not there.
pub(crate) fn add_sounds(
    zip: &mut ZipWriter<File>,
    sounds: &Path,
    names: HashSet<String>,
) -> Result<Vec<String>, ArchiveError> {
    let mut missing = Vec::new();
    let mut names: Vec<String> = names.into_iter().collect();
    names.sort();
    for name in names {
        // WHY: a name that is a path would read a file from anywhere. Its Engram cannot be read either.
        let Ok(file) = SoundFile::try_from(name.clone()) else {
            missing.push(name);
            continue;
        };
        let path = sounds.join(file.name());
        let mut sound = match File::open(&path) {
            Ok(sound) => sound,
            // WHY: a Vizlet whose sound is gone still works, and says so (D105); so does its copy.
            Err(error) if error.kind() == ErrorKind::NotFound => {
                missing.push(name);
                continue;
            }
            Err(error) => return Err(failed(&path)(error)),
        };
        add(zip, &name_in_zip(&file), &mut sound).map_err(failed(&path))?;
    }
    Ok(missing)
}

/// Where a sound file is in the zip.
fn name_in_zip(file: &SoundFile) -> String {
    format!("sounds/{file}")
}

/// The bytes of `about.json` in the zip at `path`.
pub(crate) fn about_in(
    archive: &mut ZipArchive<File>,
    path: &Path,
) -> Result<Vec<u8>, ArchiveError> {
    let entry = match archive.by_name(ABOUT) {
        Ok(entry) => entry,
        Err(ZipError::FileNotFound) => return Err(is_missing(ABOUT)),
        Err(error) => return Err(not_read(path, error)),
    };
    read_up_to(entry, LARGEST_ABOUT, ABOUT).map_err(|error| not_read(path, error.into()))
}

/// Copies the database, of at most `largest` bytes, out of the zip at `path` to `to`.
pub(crate) fn extract_database(
    archive: &mut ZipArchive<File>,
    path: &Path,
    to: &Path,
    largest: u64,
) -> Result<(), ArchiveError> {
    let entry = match archive.by_name(DATABASE) {
        Ok(entry) => entry,
        Err(ZipError::FileNotFound) => return Err(is_missing(DATABASE)),
        Err(error) => return Err(not_read(path, error)),
    };
    let mut copy = File::create_new(to).map_err(failed(to))?;
    let copied = io::copy(&mut entry.take(largest + 1), &mut copy);
    // WHY: a disk that is full is no fault of the file, and the error says which it was.
    let copied = copied.map_err(|error| not_read(to, error.into()))?;
    if copied > largest {
        return Err(ArchiveError::Damaged(format!("{DATABASE} is too large")));
    }
    Ok(())
}

/// The bytes of the sound `file`, at most `largest`, in the zip at `path`; `None` if it has none of this name.
pub(crate) fn sound_in(
    archive: &mut ZipArchive<File>,
    path: &Path,
    file: &SoundFile,
    largest: u64,
) -> Result<Option<Vec<u8>>, ArchiveError> {
    let entry = match archive.by_name(&name_in_zip(file)) {
        Ok(entry) => entry,
        Err(ZipError::FileNotFound) => return Ok(None),
        Err(error) => return Err(not_read(path, error)),
    };
    let bytes = read_up_to(entry, largest, file.name());
    bytes
        .map(Some)
        .map_err(|error| not_read(path, error.into()))
}

/// All of `entry`, called `name`, which has at most `largest` bytes.
fn read_up_to(entry: impl Read, largest: u64, name: &str) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    entry.take(largest + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > largest {
        let why = format!("{name} is too large");
        return Err(io::Error::new(ErrorKind::InvalidData, why));
    }
    Ok(bytes)
}

fn is_missing(name: &str) -> ArchiveError {
    ArchiveError::Damaged(format!("{name} is not in it"))
}

pub(crate) fn remove_if_there(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The error about the file or folder at `path`.
pub(crate) fn failed(path: &Path) -> impl Fn(io::Error) -> ArchiveError {
    move |error| ArchiveError::File {
        path: path.to_owned(),
        why: error.to_string(),
    }
}

/// Why something in the zip was not read: the zip is damaged, or the file at `path` could not be read or written.
pub(crate) fn not_read(path: &Path, error: ZipError) -> ArchiveError {
    match error {
        ZipError::Io(error) => match error.kind() {
            ErrorKind::InvalidData | ErrorKind::InvalidInput | ErrorKind::UnexpectedEof => {
                ArchiveError::Damaged(error.to_string())
            }
            _ => failed(path)(error),
        },
        error => ArchiveError::Damaged(error.to_string()),
    }
}

/// What is wrong with the copy of its database, said of the file.
pub(crate) fn of_the_file(error: DatabaseError) -> ArchiveError {
    match error {
        DatabaseError::Damaged(why) => ArchiveError::Damaged(why),
        DatabaseError::Failed(why) => ArchiveError::NotRead(why),
        DatabaseError::NewerVersion { app_version } => ArchiveError::Newer {
            version: app_version,
        },
    }
}

impl fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArchiveError::Database(error) => write!(f, "the database could not be copied: {error}"),
            ArchiveError::File { path, why } => {
                write!(f, "{} could not be read or written: {why}", path.display())
            }
            ArchiveError::Damaged(why) => write!(f, "the file is damaged ({why})"),
            ArchiveError::NotRead(why) => write!(f, "the file could not be read: {why}"),
            ArchiveError::Newer { version } => {
                write!(f, "a newer StarVizion made the file, version {version}")
            }
        }
    }
}

impl std::error::Error for ArchiveError {}
