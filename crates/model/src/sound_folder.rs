//! The `sounds` folder, next to the database, with StarVizion's own copies of sound files (D105): putting one in,
//! and taking out those nothing uses.

use std::collections::HashSet;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::{Database, DatabaseError, SoundFile};

/// Puts `bytes`, a file called `name`, into `folder`, which is made if there is none. One that is there already is not
/// written again, and another of the same name gets a number after its name.
///
/// # Errors
///
/// If the folder cannot be read or written. Nothing is left half written.
pub fn add_sound(folder: &Path, name: &str, bytes: &[u8]) -> io::Result<SoundFile> {
    fs::create_dir_all(folder)?;
    for number in 1.. {
        let file = SoundFile::for_copy_of(name, number);
        match is_same(&folder.join(file.name()), bytes) {
            Ok(true) => return Ok(file),
            Ok(false) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {
                write(folder, &file, bytes)?;
                return Ok(file);
            }
            Err(error) => return Err(error),
        }
    }
    unreachable!("some number is free")
}

fn is_same(path: &Path, bytes: &[u8]) -> io::Result<bool> {
    // WHY: the length first, so a large file is read only when it may be the same.
    Ok(fs::metadata(path)?.len() == bytes.len() as u64 && fs::read(path)? == bytes)
}

/// Writes `file` whole or not at all: a copy cut short would be a damaged sound.
fn write(folder: &Path, file: &SoundFile, bytes: &[u8]) -> io::Result<()> {
    let unfinished = folder.join(format!("{file}.part"));
    let written = fs::write(&unfinished, bytes)
        .and_then(|()| fs::rename(&unfinished, folder.join(file.name())));
    if written.is_err() {
        // WHY: what went wrong is told already; a part left behind harms nothing.
        let _ = fs::remove_file(&unfinished);
    }
    written
}

/// Removes the files in `folder` that nothing uses: not `database`, and no other database of StarVizion's beside it, which
/// is a copy made before an upgrade or one that was set aside. Returns their names.
///
/// Only for the start, when there is nothing to undo that could still need one.
///
/// # Errors
///
/// If one of those cannot be read. Nothing is removed then.
pub fn remove_unused_sounds(
    database: &Database,
    folder: &Path,
) -> Result<Vec<String>, DatabaseError> {
    let failed = |error: io::Error| {
        DatabaseError::Failed(format!("{} was not cleared up: {error}", folder.display()))
    };
    let mut unused = files_in(folder).map_err(failed)?;
    leave_out(&mut unused, &database.sounds_used()?);
    // WHY: the others are read only if it matters, which it seldom does.
    if unused.is_empty() {
        return Ok(Vec::new());
    }
    for other in database.others_beside()? {
        leave_out(&mut unused, &Database::sounds_used_in(&other)?);
    }
    let mut removed = Vec::new();
    for (name, path) in unused {
        fs::remove_file(path).map_err(failed)?;
        removed.push(name);
    }
    Ok(removed)
}

/// The names of the files in `folder`, with their paths; none if there is no folder.
fn files_in(folder: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        // WHY: StarVizion gives no file a name that is not text, so such a one is not its own.
        if let Ok(name) = entry.file_name().into_string() {
            files.push((name, entry.path()));
        }
    }
    Ok(files)
}

fn leave_out(files: &mut Vec<(String, PathBuf)>, used: &HashSet<String>) {
    // WHY: Windows finds `horn.wav` as `Horn.wav` too.
    let used: HashSet<String> = used.iter().map(|name| name.to_lowercase()).collect();
    files.retain(|(name, _)| !used.contains(&name.to_lowercase()));
}
