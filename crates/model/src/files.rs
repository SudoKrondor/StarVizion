//! The User Library folder: one JSON file per Synapse, Engram, NeuroNode and Vizlet, named
//! `{Name}-{ID}.svsynapse`, `.svengram`, `.svneuronode` or `.svvizlet` (D45), read once at start
//! and written as things change
//! (`docs/holoframes-and-persistence.md`, Vizlet Persistence; D24, D28).
//!
//! Every file starts with the shared format version, `"format": 2`. A file from a newer
//! StarVizion is refused, never half-read; one from format 1 is upgraded, except an Engram, which
//! is dropped (D36). One bad file, or one bad node in a Vizlet, is reported and the rest loads.
//!
//! An item deleted for good whose file cannot be removed yet is listed in `pending-deletes.json`
//! ([`pending_deletes`]): it never loads again, and its file is removed as soon as it can be.

mod pending_deletes;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    DanglingReference, Engram, EngramId, GraphError, Library, NeuroNode, NeuroNodeId, Node,
    NodeKind, Synapse, SynapseId, Vizlet, VizletId,
};
use pending_deletes::PendingDeletes;

/// The format version every file this release writes carries (D28), the app's own settings files
/// included. It goes up when the layout of a file changes; an older file is then upgraded on load.
///
/// Format 2 (D37) is D33's Engram shapes and Synapse slots.
pub const FORMAT_VERSION: u64 = 2;

/// The longest name part of a file name, in characters. The id after it keeps the file unique.
const MAX_NAME_CHARS: usize = 64;

/// One thing the user builds that has its own file.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Synapse(Synapse),
    Engram(Engram),
    NeuroNode(NeuroNode),
    Vizlet(Vizlet),
}

/// An [`Item`]'s id, which says what kind of item it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemId {
    Synapse(SynapseId),
    Engram(EngramId),
    NeuroNode(NeuroNodeId),
    Vizlet(VizletId),
}

/// The User Library folder, and which file holds each item in it.
#[derive(Debug)]
pub struct LibraryFolder {
    path: PathBuf,
    files: HashMap<ItemId, PathBuf>,
    /// Items whose file loaded only in part (a node skipped, a reference or an old slot
    /// dropped): their file is copied to a `.bak` before it is first overwritten.
    back_up: HashSet<ItemId>,
    /// Every item deleted for good, this run or (still owed) before: none is ever written again.
    deleted: HashSet<ItemId>,
    /// The deleted items whose file is still there.
    owed: PendingDeletes,
}

/// What [`LibraryFolder::open`] read: the folder, ready to save into, everything that loaded, and
/// what did not.
#[derive(Debug)]
pub struct OpenedLibrary {
    pub folder: LibraryFolder,
    pub library: Library,
    pub problems: Vec<LoadProblem>,
}

/// A file that could not be read or written.
#[derive(Debug)]
pub struct FileError {
    pub path: PathBuf,
    pub kind: FileErrorKind,
}

#[derive(Debug)]
pub enum FileErrorKind {
    Io(io::Error),
    /// Not JSON, not the item its name says, or without a format version this release knows.
    Malformed(String),
    /// Written by a newer StarVizion.
    NewerFormat {
        found: u64,
    },
}

/// A delete that is not done yet. It stays owed and is tried again by
/// [`LibraryFolder::retry_deletes`], at every start included, until it is done.
#[derive(Debug)]
pub enum DeleteProblem {
    /// The file of a deleted item could not be removed, such as one another program has open.
    FileKept(FileError),
    /// The list of deletes still owed could not be written, so if StarVizion stopped now an
    /// item it could not remove would load again at the next start.
    ListNotWritten(FileError),
}

/// Something in the folder that did not load, or loaded only in part. The rest still loads.
#[derive(Debug)]
pub enum LoadProblem {
    /// The whole file was skipped.
    Unreadable(FileError),
    /// Two files hold the same item; the one whose name sorts first is kept.
    DuplicateId { kept: PathBuf, skipped: PathBuf },
    /// A node in a Vizlet's graph that could not be read was skipped.
    MalformedNode { file: PathBuf, error: String },
    /// A wire, layer or group member that named a node the Vizlet's graph does not have was
    /// dropped.
    DanglingReference {
        file: PathBuf,
        reference: DanglingReference,
    },
    /// A Vizlet uses a Synapse, Engram or NeuroNode the folder does not have (or that did not
    /// load). The node stays in the graph.
    MissingItem { vizlet: String, item: String },
    /// A Vizlet's graph cannot be evaluated, such as one with a loop.
    UnusableGraph { vizlet: String, error: GraphError },
    /// An Engram saved before shapes were reworked (format 1, with a Bar type and a size) was
    /// dropped, not upgraded (D36).
    OldEngram { file: PathBuf },
    /// A format-1 Synapse's Position, Size or Fill slot, which format 2 does not have, was
    /// dropped; the rest of the Synapse loaded (D37).
    DroppedSlot {
        file: PathBuf,
        slot: String,
        formula: String,
    },
}

/// What kind of item a file holds, read from the end of its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Synapse,
    Engram,
    NeuroNode,
    Vizlet,
}

/// A file as written: the format version first, then the item's own fields.
#[derive(Serialize)]
struct Envelope<'a, T> {
    format: u64,
    #[serde(flatten)]
    item: &'a T,
}

impl LibraryFolder {
    /// Reads every item file in `path`, creating the folder if it does not exist. Files with other
    /// names, such as a temporary file left by a crash, are left alone. An item whose delete is
    /// still owed is not loaded; [`LibraryFolder::retry_deletes`] removes its file.
    ///
    /// # Errors
    ///
    /// Only if the folder itself cannot be created or listed. A file that cannot be read is a
    /// [`LoadProblem`], not an error.
    pub fn open(path: &Path) -> Result<OpenedLibrary, FileError> {
        fs::create_dir_all(path).map_err(|error| FileError::io(path, error))?;
        let mut problems = Vec::new();
        let owed = PendingDeletes::load(path).unwrap_or_else(|error| {
            // WHY: a damaged list is reported and the rest loads, like any damaged file; it
            // cannot say which items to leave out, so they load.
            problems.push(LoadProblem::Unreadable(error));
            PendingDeletes::default()
        });
        let mut folder = LibraryFolder {
            path: path.to_owned(),
            files: HashMap::new(),
            back_up: HashSet::new(),
            deleted: owed.ids().collect(),
            owed,
        };
        let mut library = Library::default();
        for (file, kind) in item_files(path)? {
            match read_item(&file, kind) {
                Ok((item, _)) if folder.deleted.contains(&item.id()) => {}
                Ok((item, item_problems)) => {
                    if !item_problems.is_empty() {
                        folder.back_up.insert(item.id());
                    }
                    problems.extend(item_problems);
                    problems.extend(folder.add_loaded(item, file, &mut library));
                }
                Err(ItemError::Unreadable(error)) => problems.push(LoadProblem::Unreadable(error)),
                Err(ItemError::Dropped(problem)) => problems.push(problem),
            }
        }
        problems.extend(check_references(&library));
        Ok(OpenedLibrary {
            folder,
            library,
            problems,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Writes `item` to its file, atomically: a crash leaves the old file or the new one, never
    /// half of one. If the item was renamed, its file is renamed first. A file that loaded only
    /// in part is first copied to `<file name>.bak` (or `.2.bak` and on, if that is taken), so
    /// what was left out of it is not lost (*Alan, 2026-12-12*).
    ///
    /// # Errors
    ///
    /// If the backup cannot be made, or the file cannot be renamed or written. The item stays as
    /// it was on disk.
    pub fn save(&mut self, item: &Item) -> Result<(), FileError> {
        // WHY: an item deleted for good stays deleted (D51), even if a change to it was still on
        // its way when it was deleted.
        if self.deleted.contains(&item.id()) {
            return Ok(());
        }
        if self.back_up.contains(&item.id())
            && let Some(old) = self.files.get(&item.id())
        {
            back_up(old)?;
            self.back_up.remove(&item.id());
        }
        let target = self.path.join(file_name(item));
        if let Some(old) = self.files.get(&item.id()).filter(|old| **old != target) {
            match fs::rename(old, &target) {
                Ok(()) => {}
                // WHY: the old file was removed outside StarVizion; writing the new one is all
                // that is left to do.
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(FileError::io(old, error)),
            }
        }
        self.files.insert(item.id(), target.clone());
        write_atomically(&target, &item.to_json())
    }

    /// Deletes the item `id` for good: its file is removed and it is never written again (D51).
    /// A file that cannot be removed now stays owed: it is listed in `pending-deletes.json`, the
    /// item does not load at the next start, and [`LibraryFolder::retry_deletes`] removes it.
    ///
    /// Returns every delete still owed, this one included if it is; empty when all are done.
    pub fn delete(&mut self, id: ItemId) -> Vec<DeleteProblem> {
        self.deleted.insert(id);
        self.back_up.remove(&id);
        if let Some(file) = self.files.remove(&id) {
            self.owed.add(id, file);
        }
        self.retry_deletes()
    }

    /// Tries again to remove the files of deleted items that could not be removed. Returns every
    /// delete still owed; empty when all are done.
    pub fn retry_deletes(&mut self) -> Vec<DeleteProblem> {
        self.owed.retry(&self.path)
    }

    /// Keeps a file just read, unless another file already holds the same item.
    fn add_loaded(
        &mut self,
        item: Item,
        file: PathBuf,
        library: &mut Library,
    ) -> Option<LoadProblem> {
        if let Some(kept) = self.files.get(&item.id()) {
            return Some(LoadProblem::DuplicateId {
                kept: kept.clone(),
                skipped: file,
            });
        }
        self.files.insert(item.id(), file);
        match item {
            Item::Synapse(synapse) => library.insert_synapse(synapse),
            Item::Engram(engram) => library.insert_engram(engram),
            Item::NeuroNode(neuronode) => library.insert_neuronode(neuronode),
            Item::Vizlet(vizlet) => library.insert_vizlet(vizlet),
        }
        None
    }
}

impl Item {
    pub fn id(&self) -> ItemId {
        match self {
            Item::Synapse(synapse) => ItemId::Synapse(synapse.id()),
            Item::Engram(engram) => ItemId::Engram(engram.id()),
            Item::NeuroNode(neuronode) => ItemId::NeuroNode(neuronode.id()),
            Item::Vizlet(vizlet) => ItemId::Vizlet(vizlet.id()),
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Item::Synapse(synapse) => &synapse.name,
            Item::Engram(engram) => &engram.name,
            Item::NeuroNode(neuronode) => &neuronode.name,
            Item::Vizlet(vizlet) => &vizlet.name,
        }
    }

    fn kind(&self) -> Kind {
        match self {
            Item::Synapse(_) => Kind::Synapse,
            Item::Engram(_) => Kind::Engram,
            Item::NeuroNode(_) => Kind::NeuroNode,
            Item::Vizlet(_) => Kind::Vizlet,
        }
    }

    /// The file's contents, format version first.
    fn to_json(&self) -> String {
        match self {
            Item::Synapse(synapse) => enveloped(synapse),
            Item::Engram(engram) => enveloped(engram),
            Item::NeuroNode(neuronode) => enveloped(neuronode),
            Item::Vizlet(vizlet) => enveloped(vizlet),
        }
    }
}

impl Kind {
    const ALL: [Kind; 4] = [Kind::Synapse, Kind::Engram, Kind::NeuroNode, Kind::Vizlet];

    fn extension(self) -> &'static str {
        match self {
            Kind::Synapse => ".svsynapse",
            Kind::Engram => ".svengram",
            Kind::NeuroNode => ".svneuronode",
            Kind::Vizlet => ".svvizlet",
        }
    }

    fn of_file_name(name: &str) -> Option<Kind> {
        Kind::ALL
            .into_iter()
            .find(|kind| name.ends_with(kind.extension()))
    }
}

impl FileError {
    fn io(path: &Path, error: io::Error) -> FileError {
        FileError {
            path: path.to_owned(),
            kind: FileErrorKind::Io(error),
        }
    }

    fn malformed(path: &Path, message: impl fmt::Display) -> FileError {
        FileError {
            path: path.to_owned(),
            kind: FileErrorKind::Malformed(message.to_string()),
        }
    }
}

/// The item files in `folder`, sorted by name so that loading is the same on every run.
fn item_files(folder: &Path) -> Result<Vec<(PathBuf, Kind)>, FileError> {
    let entries = fs::read_dir(folder).map_err(|error| FileError::io(folder, error))?;
    let mut found = Vec::new();
    for entry in entries {
        let path = entry.map_err(|error| FileError::io(folder, error))?.path();
        let kind = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(Kind::of_file_name);
        if let Some(kind) = kind {
            found.push((path, kind));
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found)
}

/// Reads one file, with the problems found in it that did not stop it loading.
fn read_item(path: &Path, kind: Kind) -> Result<(Item, Vec<LoadProblem>), ItemError> {
    let text = fs::read_to_string(path).map_err(|error| FileError::io(path, error))?;
    let mut value: Value =
        serde_json::from_str(&text).map_err(|error| FileError::malformed(path, error))?;
    let mut problems = Vec::new();
    if read_format(path, &value)? == 1 {
        problems = upgrade_from_1(path, kind, &mut value)?;
    }
    let item = match kind {
        Kind::Synapse => {
            let mut synapse: Synapse = typed(path, value)?;
            synapse.repair();
            Item::Synapse(synapse)
        }
        Kind::Engram => Item::Engram(typed(path, value)?),
        Kind::NeuroNode => Item::NeuroNode(typed(path, value)?),
        Kind::Vizlet => {
            let (vizlet, vizlet_problems) = read_vizlet(path, value)?;
            problems.extend(vizlet_problems);
            vizlet
        }
    };
    Ok((item, problems))
}

/// Why a file was not loaded: it could not be read, or it is one that is dropped on purpose.
enum ItemError {
    Unreadable(FileError),
    Dropped(LoadProblem),
}

impl From<FileError> for ItemError {
    fn from(error: FileError) -> ItemError {
        ItemError::Unreadable(error)
    }
}

/// The file's format version: this release's, or format 1, which is upgraded.
fn read_format(path: &Path, value: &Value) -> Result<u64, FileError> {
    match value.get("format").and_then(Value::as_u64) {
        Some(found @ (1 | FORMAT_VERSION)) => Ok(found),
        Some(found) if found > FORMAT_VERSION => Err(FileError {
            path: path.to_owned(),
            kind: FileErrorKind::NewerFormat { found },
        }),
        _ => Err(FileError::malformed(
            path,
            "it has no format version this StarVizion knows",
        )),
    }
}

/// Format 1 to 2 (D37): a format-1 Engram is dropped (D36); a Synapse loses its Position, Size
/// and Fill slots, each one that held a formula reported, since X and Y cannot be read out of
/// `(X, 0)`; NeuroNodes and Vizlets read as they are.
fn upgrade_from_1(
    path: &Path,
    kind: Kind,
    value: &mut Value,
) -> Result<Vec<LoadProblem>, ItemError> {
    match kind {
        Kind::Engram => Err(ItemError::Dropped(LoadProblem::OldEngram {
            file: path.to_owned(),
        })),
        Kind::Synapse => Ok(drop_old_slots(path, value)),
        Kind::NeuroNode | Kind::Vizlet => Ok(Vec::new()),
    }
}

fn drop_old_slots(path: &Path, synapse: &mut Value) -> Vec<LoadProblem> {
    let Some(slots) = synapse.get_mut("slots").and_then(Value::as_object_mut) else {
        return Vec::new();
    };
    let mut problems = Vec::new();
    for slot in ["position", "size", "fill"] {
        if let Some(Value::String(formula)) = slots.remove(slot) {
            problems.push(LoadProblem::DroppedSlot {
                file: path.to_owned(),
                slot: slot.to_owned(),
                formula,
            });
        }
    }
    for (slot, empty) in [
        ("x_units", Value::from("fit")),
        ("y_units", Value::from("fit")),
        ("settings", Value::Array(Vec::new())),
        ("rows", Value::Array(Vec::new())),
    ] {
        slots.entry(slot).or_insert(empty);
    }
    problems
}

/// Reads a Vizlet, skipping each graph node that cannot be read and dropping whatever named it,
/// so the rest of the Vizlet still loads.
fn read_vizlet(path: &Path, mut value: Value) -> Result<(Item, Vec<LoadProblem>), FileError> {
    let mut problems: Vec<LoadProblem> = take_malformed_nodes(&mut value)
        .into_iter()
        .map(|error| LoadProblem::MalformedNode {
            file: path.to_owned(),
            error,
        })
        .collect();
    let mut vizlet: Vizlet = typed(path, value)?;
    problems.extend(vizlet.graph.repair().into_iter().map(|reference| {
        LoadProblem::DanglingReference {
            file: path.to_owned(),
            reference,
        }
    }));
    Ok((Item::Vizlet(vizlet), problems))
}

/// Removes the graph nodes that do not read as a [`Node`], returning why each one did not. A
/// graph with no node list is left for the Vizlet as a whole to refuse.
fn take_malformed_nodes(vizlet: &mut Value) -> Vec<String> {
    let Some(nodes) = vizlet
        .pointer_mut("/graph/nodes")
        .and_then(Value::as_array_mut)
    else {
        return Vec::new();
    };
    let mut errors = Vec::new();
    nodes.retain(|node| match Node::deserialize(node) {
        Ok(_) => true,
        Err(error) => {
            errors.push(error.to_string());
            false
        }
    });
    errors
}

fn typed<T: for<'de> Deserialize<'de>>(path: &Path, value: Value) -> Result<T, FileError> {
    serde_json::from_value(value).map_err(|error| FileError::malformed(path, error))
}

/// What the loaded Vizlets use but the folder does not have, and graphs that cannot be ordered.
fn check_references(library: &Library) -> Vec<LoadProblem> {
    let mut problems = Vec::new();
    for vizlet in library.vizlets() {
        for node in vizlet.graph.nodes() {
            let missing = match node.kind {
                NodeKind::Signal(_) | NodeKind::Source(_) => None,
                NodeKind::Synapse(id) => library
                    .synapse(id)
                    .is_none()
                    .then(|| format!("Synapse {id}")),
                NodeKind::Engram(id) => {
                    library.engram(id).is_none().then(|| format!("Engram {id}"))
                }
                NodeKind::NeuroNode(id) => library
                    .neuronode(id)
                    .is_none()
                    .then(|| format!("NeuroNode {id}")),
            };
            if let Some(item) = missing {
                problems.push(LoadProblem::MissingItem {
                    vizlet: vizlet.name.clone(),
                    item,
                });
            }
        }
        if let Err(error) = vizlet.graph.analyse(library) {
            problems.push(LoadProblem::UnusableGraph {
                vizlet: vizlet.name.clone(),
                error,
            });
        }
    }
    problems
}

fn enveloped<T: Serialize>(item: &T) -> String {
    let envelope = Envelope {
        format: FORMAT_VERSION,
        item,
    };
    let mut json = serde_json::to_string_pretty(&envelope)
        .expect("model items have string keys only, so they always serialise to JSON");
    json.push('\n');
    json
}

/// `{Name}-{ID}.sv<kind>`. The name part is only there so a person browsing the folder knows
/// the file; StarVizion finds items by the id stored inside.
fn file_name(item: &Item) -> String {
    let id = match item.id() {
        ItemId::Synapse(id) => id.to_string(),
        ItemId::Engram(id) => id.to_string(),
        ItemId::NeuroNode(id) => id.to_string(),
        ItemId::Vizlet(id) => id.to_string(),
    };
    format!(
        "{}-{id}{}",
        file_safe_name(item.name()),
        item.kind().extension()
    )
}

/// The name with every character Windows or Linux refuses in a file name replaced by `_`, cut to
/// [`MAX_NAME_CHARS`]; "Unnamed" if nothing is left.
pub fn file_safe_name(name: &str) -> String {
    let safe: String = name
        .trim()
        .chars()
        .take(MAX_NAME_CHARS)
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    if safe.is_empty() {
        return "Unnamed".to_owned();
    }
    safe
}

/// Writes to a temporary file beside `target`, then renames it over `target`.
/// Copies `file` to the first free name of `<file name>.bak`, `<file name>.2.bak` and on. A
/// backup already there, from an earlier run, is never overwritten.
fn back_up(file: &Path) -> Result<(), FileError> {
    let free = (1..)
        .map(|number: u32| {
            let mut name = file.as_os_str().to_owned();
            if number > 1 {
                name.push(format!(".{number}"));
            }
            name.push(".bak");
            PathBuf::from(name)
        })
        .find(|candidate| !candidate.exists())
        .expect("some backup number is free");
    match fs::copy(file, &free) {
        Ok(_) => Ok(()),
        // WHY: the file was removed outside StarVizion; there is nothing left to keep.
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(FileError::io(&free, error)),
    }
}

fn write_atomically(target: &Path, contents: &str) -> Result<(), FileError> {
    let mut temporary = target.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    let written =
        write_and_sync(&temporary, contents).and_then(|()| fs::rename(&temporary, target));
    if let Err(error) = written {
        // WHY: the temporary file is only litter now. Failing to remove it changes nothing; the
        // write error is what is reported.
        let _ = fs::remove_file(&temporary);
        return Err(FileError::io(target, error));
    }
    Ok(())
}

fn write_and_sync(path: &Path, contents: &str) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.kind)
    }
}

impl fmt::Display for FileErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileErrorKind::Io(error) => write!(f, "{error}"),
            FileErrorKind::Malformed(message) => {
                write!(f, "not a StarVizion file this release can read: {message}")
            }
            FileErrorKind::NewerFormat { found } => write!(
                f,
                "written by a newer StarVizion (format {found}; this one reads format \
                 {FORMAT_VERSION}), so it was not read"
            ),
        }
    }
}

impl std::error::Error for FileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.kind {
            FileErrorKind::Io(error) => Some(error),
            FileErrorKind::Malformed(_) | FileErrorKind::NewerFormat { .. } => None,
        }
    }
}

impl fmt::Display for DeleteProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeleteProblem::FileKept(error) => write!(
                f,
                "could not delete {}, the file of a deleted item: {}; it is tried again until it \
                 is gone",
                error.path.display(),
                error.kind
            ),
            DeleteProblem::ListNotWritten(error) => write!(
                f,
                "could not write the list of files still to delete, {}: {}",
                error.path.display(),
                error.kind
            ),
        }
    }
}

impl fmt::Display for LoadProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadProblem::Unreadable(error) => write!(f, "skipped {error}"),
            LoadProblem::DuplicateId { kept, skipped } => write!(
                f,
                "skipped {}: it holds the same item as {}",
                skipped.display(),
                kept.display()
            ),
            LoadProblem::MalformedNode { file, error } => write!(
                f,
                "{}: skipped a node that could not be read: {error}",
                file.display()
            ),
            LoadProblem::DanglingReference { file, reference } => write!(
                f,
                "{}: dropped {reference}, which names a node the graph does not have",
                file.display()
            ),
            LoadProblem::MissingItem { vizlet, item } => write!(
                f,
                "the Vizlet \"{vizlet}\" uses {item}, which is not in the User Library"
            ),
            LoadProblem::UnusableGraph { vizlet, error } => {
                write!(f, "the Vizlet \"{vizlet}\" cannot be evaluated: {error}")
            }
            LoadProblem::OldEngram { file } => write!(
                f,
                "skipped {}: an Engram saved before shapes were reworked (format 1) is not \
                 upgraded; make it again from a shape preset",
                file.display()
            ),
            LoadProblem::DroppedSlot {
                file,
                slot,
                formula,
            } => write!(
                f,
                "{}: dropped the {slot} slot ({formula}), which Synapses no longer have; use the \
                 X and Y slots or the shape's settings instead",
                file.display()
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_keeps_what_both_systems_accept_and_replaces_the_rest() {
        assert_eq!(file_safe_name("Stick Dot (left)"), "Stick Dot (left)");
        assert_eq!(
            file_safe_name(r#"a<b>c:d"e/f\g|h?i*j"#),
            "a_b_c_d_e_f_g_h_i_j"
        );
        assert_eq!(file_safe_name("tab\there"), "tab_here");
    }

    #[test]
    fn a_blank_name_becomes_unnamed() {
        assert_eq!(file_safe_name(""), "Unnamed");
        assert_eq!(file_safe_name("   "), "Unnamed");
    }

    #[test]
    fn a_long_name_is_cut() {
        assert_eq!(
            file_safe_name(&"ä".repeat(100)).chars().count(),
            MAX_NAME_CHARS
        );
    }

    #[test]
    fn the_kind_is_read_from_the_end_of_the_file_name() {
        assert_eq!(Kind::of_file_name("Stick-1.svvizlet"), Some(Kind::Vizlet));
        assert_eq!(Kind::of_file_name("Stick-1.svvizlet.tmp"), None);
        assert_eq!(Kind::of_file_name("notes.json"), None);
        assert_eq!(Kind::of_file_name("Stick-1.vizlet.json"), None);
    }
}
