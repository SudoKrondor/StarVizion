//! The deletes still owed: items deleted for good whose file could not be removed, such as one
//! another program held open. They are listed in `pending-deletes.json` in the User Library
//! folder, so the item never loads again and its file is removed as soon as it can be (D51).

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{DeleteProblem, FileError, FileErrorKind, Kind, write_atomically};
use crate::{FORMAT_VERSION, ItemId};

/// The list's file in the User Library folder. Not an item file, so it is never read as one.
pub(super) const FILE_NAME: &str = "pending-deletes.json";

/// The item files still to be removed, by item.
#[derive(Debug, Default)]
pub(super) struct PendingDeletes {
    owed: HashMap<ItemId, Owed>,
    /// The last write of the list failed, so the file does not say what is owed.
    stale: bool,
}

#[derive(Debug)]
struct Owed {
    file: PathBuf,
    /// The list file names it.
    listed: bool,
}

/// The list as written: the format version first, like every StarVizion file.
#[derive(Serialize, Deserialize)]
struct ListFile {
    format: u64,
    items: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    id: ItemId,
    /// The item file's name in the User Library folder, never a path.
    file: String,
}

impl PendingDeletes {
    /// Reads the list in `folder`; none if there is no list.
    ///
    /// # Errors
    ///
    /// If the list is there but cannot be read, is not JSON, comes from a newer StarVizion, or
    /// names something other than a User Library file in the folder.
    pub(super) fn load(folder: &Path) -> Result<PendingDeletes, FileError> {
        let path = folder.join(FILE_NAME);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(PendingDeletes::default());
            }
            Err(error) => return Err(FileError::io(&path, error)),
        };
        let list: ListFile =
            serde_json::from_str(&text).map_err(|error| FileError::malformed(&path, error))?;
        if list.format > FORMAT_VERSION {
            return Err(FileError {
                path,
                kind: FileErrorKind::NewerFormat { found: list.format },
            });
        }
        let mut owed = HashMap::new();
        for entry in list.items {
            // WHY: the list is a file anyone can edit; it must never make StarVizion delete
            // anything but an item file in its own folder.
            if !is_item_file_name(&entry.file) {
                let message = format!("`{}` is not a User Library file", entry.file);
                return Err(FileError::malformed(&path, message));
            }
            let file = folder.join(&entry.file);
            owed.insert(entry.id, Owed { file, listed: true });
        }
        Ok(PendingDeletes { owed, stale: false })
    }

    pub(super) fn ids(&self) -> impl Iterator<Item = ItemId> + '_ {
        self.owed.keys().copied()
    }

    /// Owes the delete of `file`, the file of item `id`. [`PendingDeletes::retry`] removes it.
    pub(super) fn add(&mut self, id: ItemId, file: PathBuf) {
        self.owed.insert(
            id,
            Owed {
                file,
                listed: false,
            },
        );
    }

    /// Removes every file owed that can be removed now, and brings the list in `folder` in line
    /// with what is still owed. Returns what is still owed, and a list that could not be written.
    pub(super) fn retry(&mut self, folder: &Path) -> Vec<DeleteProblem> {
        let mut problems = Vec::new();
        let mut list_changed = self.stale;
        self.owed
            .retain(|_, owed| match remove_if_there(&owed.file) {
                Ok(()) => {
                    list_changed |= owed.listed;
                    false
                }
                Err(error) => {
                    list_changed |= !owed.listed;
                    problems.push(DeleteProblem::FileKept(error));
                    true
                }
            });
        if !list_changed {
            return problems;
        }
        match self.write(folder) {
            Ok(()) => {
                self.stale = false;
                for owed in self.owed.values_mut() {
                    owed.listed = true;
                }
            }
            Err(error) => {
                self.stale = true;
                problems.push(DeleteProblem::ListNotWritten(error));
            }
        }
        problems
    }

    /// Writes the list, or removes it when nothing is owed.
    fn write(&self, folder: &Path) -> Result<(), FileError> {
        let path = folder.join(FILE_NAME);
        if self.owed.is_empty() {
            return remove_if_there(&path);
        }
        let mut items: Vec<Entry> = self
            .owed
            .iter()
            .map(|(&id, owed)| Entry {
                id,
                file: owed
                    .file
                    .file_name()
                    .and_then(|name| name.to_str())
                    .expect("item files are found and named by UTF-8 names only")
                    .to_owned(),
            })
            .collect();
        // WHY: the same list is written the same way every time.
        items.sort_by(|a, b| a.file.cmp(&b.file));
        let list = ListFile {
            format: FORMAT_VERSION,
            items,
        };
        let mut json = serde_json::to_string_pretty(&list)
            .expect("ids and file names always serialise to JSON");
        json.push('\n');
        write_atomically(&path, &json)
    }
}

/// Removes the file at `path`; one already gone is removed too.
fn remove_if_there(path: &Path) -> Result<(), FileError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(FileError::io(path, error)),
    }
}

/// A bare file name with the extension of an item file.
fn is_item_file_name(name: &str) -> bool {
    let bare = Path::new(name).file_name().and_then(|bare| bare.to_str()) == Some(name);
    bare && Kind::of_file_name(name).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VizletId;

    #[test]
    fn only_a_bare_item_file_name_may_be_listed() {
        assert!(is_item_file_name("Stick-1.svvizlet"));
        assert!(!is_item_file_name("../Stick-1.svvizlet"));
        assert!(!is_item_file_name("sub/Stick-1.svvizlet"));
        assert!(!is_item_file_name("notes.txt"));
        assert!(!is_item_file_name(FILE_NAME));
    }

    #[test]
    fn a_list_naming_a_file_outside_the_folder_is_refused_whole() {
        let folder = std::env::temp_dir().join(format!("starvizion-owed-{}", VizletId::generate()));
        fs::create_dir(&folder).unwrap();
        let id = VizletId::generate();
        let list = format!(
            r#"{{"format": 2, "items": [{{"id": {{"vizlet": "{id}"}}, "file": "../Stick-{id}.svvizlet"}}]}}"#
        );
        fs::write(folder.join(FILE_NAME), list).unwrap();

        let error = PendingDeletes::load(&folder).unwrap_err();

        assert!(matches!(error.kind, FileErrorKind::Malformed(_)), "{error}");
        fs::remove_dir_all(&folder).unwrap();
    }
}
