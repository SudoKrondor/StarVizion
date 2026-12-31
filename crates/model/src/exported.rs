//! One Vizlet, one HoloFrame with its Vizlets, or one thing in the User Library, as a file for somebody else (D78):
//! `Roll Gauge.svvizlet`. It is a zip with `about.json`, a database that has only that item, and the sound files it
//! uses, as a backup has everything.
//!
//! It says nothing of whose it is: no serial number, no USB port and no picture of what was on the screen. A database,
//! so that the scripts that upgrade the user's own upgrade it too: what StarVizion 1.0 exports, every later one imports
//! (Krondor, 2026-12-30). What is imported comes from anybody, so all of it is checked.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use zip::{ZipArchive, ZipWriter};

use crate::archive::{
    self, ABOUT, ArchiveError, DATABASE, OwnFolder, add, failed, not_read, of_the_file,
    remove_if_there,
};
use crate::sound_file::with_allowed_letters;
use crate::{Database, Saved, SavedKind, SoundFile, WindowSize, add_sound};

/// Raised when what is in the file changes so that an older StarVizion cannot read it. A newer one reads every
/// format from 1 on.
const FORMAT: u32 = 1;
/// A thousand times what a large Vizlet has.
const LARGEST_DATABASE: u64 = 64 * 1024 * 1024;
/// Of all sounds of one file together, so a small zip does not fill the disk.
const MOST_OF_SOUNDS: u64 = 512 * 1024 * 1024;

/// Where items are exported from and imported to.
#[derive(Debug, Clone)]
pub struct ItemFiles {
    /// StarVizion's own copies of sound files.
    pub sounds: PathBuf,
    /// A folder only this uses, for one file at a time. It is gone when nothing is exported or imported.
    pub work: PathBuf,
}

/// An item out of a file. Its sounds are in the `sounds` folder already.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedItem {
    /// A copy with ids of its own, called as in the file.
    pub saved: Saved,
    /// A line for each node that could not be read, and for each sound that is not in the file or cannot be played.
    pub problems: Vec<String>,
}

/// `about.json`.
#[derive(Serialize)]
struct About<'a> {
    format: u32,
    starvizion: &'static str,
    /// Nothing reads which it is: that it is there tells the file from a backup.
    item: SavedKind,
    name: &'a str,
}

/// What has to be known of `about.json` before anything else is read.
#[derive(Deserialize)]
struct FoundAbout {
    format: u32,
    starvizion: String,
    item: Option<String>,
}

impl SavedKind {
    /// Every kind that can be exported. A plugin's node only has switches, which are set in a moment.
    pub const EXPORTED: [SavedKind; 7] = [
        SavedKind::Vizlet,
        SavedKind::HoloFrame,
        SavedKind::Cortex,
        SavedKind::Synapse,
        SavedKind::Engram,
        SavedKind::Kinesis,
        SavedKind::Glia,
    ];

    /// What the name of a file with one ends in; `None` for a kind that is not exported.
    pub fn file_ending(self) -> Option<&'static str> {
        Some(match self {
            SavedKind::Vizlet => "svvizlet",
            SavedKind::HoloFrame => "svholoframe",
            SavedKind::Cortex => "svcortex",
            SavedKind::Synapse => "svsynapse",
            SavedKind::Engram => "svengram",
            SavedKind::Kinesis => "svkinesis",
            SavedKind::Glia => "svglia",
            SavedKind::Plugin => return None,
        })
    }
}

impl ItemFiles {
    /// Writes a copy of `saved` to the file `to`, in place of one that is there. Returns the names of its sounds that are
    /// missing, so they are not in it.
    ///
    /// # Errors
    ///
    /// If a file cannot be read or written, or the sounds are more than can be imported. A file that was there is then
    /// as it was.
    pub fn export(&self, saved: &Saved, to: &Path) -> Result<Vec<String>, ArchiveError> {
        let mut unfinished = to.as_os_str().to_owned();
        unfinished.push(".part");
        let unfinished = PathBuf::from(unfinished);
        let written = self.write(saved, &unfinished).and_then(|missing| {
            fs::rename(&unfinished, to).map_err(failed(to))?;
            Ok(missing)
        });
        if written.is_err() {
            // WHY: what went wrong is told already; a part left behind harms nothing.
            let _ = remove_if_there(&unfinished);
        }
        written
    }

    fn write(&self, saved: &Saved, to: &Path) -> Result<Vec<String>, ArchiveError> {
        let mut shared = saved.clone();
        shared.forget_which_devices();
        let engrams = shared.engrams_mut();
        let sounds = engrams.iter().filter_map(|engram| engram.sound_file());
        let sounds: HashSet<String> = sounds.map(|file| file.name().to_owned()).collect();
        self.check_sounds(&sounds, to)?;
        let folder = OwnFolder::new(self.work.clone())?;
        let draft = self.work.join("draft.db");
        Database::write_alone(&shared, &draft, &folder.database())
            .map_err(ArchiveError::Database)?;
        let about = About {
            format: FORMAT,
            starvizion: env!("CARGO_PKG_VERSION"),
            item: shared.kind(),
            name: shared.name(),
        };
        let failed_here = failed(to);
        let about = serde_json::to_vec_pretty(&about).map_err(|error| failed_here(error.into()))?;
        let mut zip = ZipWriter::new(File::create(to).map_err(&failed_here)?);
        add(&mut zip, ABOUT, &mut about.as_slice()).map_err(&failed_here)?;
        let database = folder.database();
        let mut database = File::open(&database).map_err(failed(&database))?;
        add(&mut zip, DATABASE, &mut database).map_err(&failed_here)?;
        let missing = archive::add_sounds(&mut zip, &self.sounds, sounds)?;
        let written = zip.finish().map_err(|error| failed_here(error.into()))?;
        written.sync_all().map_err(failed_here)?;
        Ok(missing)
    }

    /// WHY: else the user finds out only when a friend cannot import the file.
    fn check_sounds(&self, sounds: &HashSet<String>, to: &Path) -> Result<(), ArchiveError> {
        // WHY: one that is missing is told of when it is not found.
        let sizes = sounds
            .iter()
            .filter_map(|name| Some(fs::metadata(self.sounds.join(name)).ok()?.len()));
        if sizes.sum::<u64>() <= MOST_OF_SOUNDS {
            return Ok(());
        }
        let most = MOST_OF_SOUNDS / (1024 * 1024);
        Err(ArchiveError::File {
            path: to.to_owned(),
            why: format!("its sounds have more than {most} MB together"),
        })
    }

    /// Reads the item in the file at `path` and puts its sounds into the `sounds` folder. One that is there already is
    /// not copied again, and one whose name another file has gets a number, and its Engrams the new name. `check` says
    /// what is wrong with a sound of at most `largest_sound` bytes; such a one is left out.
    ///
    /// # Errors
    ///
    /// If StarVizion did not export the file, it is damaged, or a newer StarVizion made it; or if something cannot be
    /// written.
    pub fn import(
        &self,
        path: &Path,
        largest_sound: u64,
        check: impl Fn(&SoundFile, &[u8]) -> Result<(), String>,
    ) -> Result<ImportedItem, ArchiveError> {
        let file = File::open(path).map_err(failed(path))?;
        let mut zip = ZipArchive::new(file).map_err(|error| not_read(path, error))?;
        check_about(&archive::about_in(&mut zip, path)?)?;
        let folder = OwnFolder::new(self.work.clone())?;
        archive::extract_database(&mut zip, path, &folder.database(), LARGEST_DATABASE)?;
        let (mut saved, mut problems) = read_only_item(&folder.database())?;
        check_window(&saved)?;
        let mut sounds = SoundsOut {
            zip,
            path,
            largest: largest_sound,
            left: MOST_OF_SOUNDS,
        };
        // WHY: several Engrams can have one sound.
        let mut taken: HashMap<SoundFile, Option<SoundFile>> = HashMap::new();
        for engram in saved.engrams_mut() {
            let Some(file) = engram.sound_file().cloned() else {
                continue;
            };
            if !taken.contains_key(&file) {
                let put = sounds.put(&file, &self.sounds, &check)?;
                problems.extend(put.as_ref().err().cloned());
                taken.insert(file.clone(), put.ok());
            }
            // WHY: a link to a sound that is gone stays (D105).
            if let Some(Some(new)) = taken.get(&file) {
                engram.set_sound_file(new.clone());
            }
        }
        // WHY: the same file can be imported twice, or by who made it.
        let saved = saved.copy(saved.name());
        Ok(ImportedItem { saved, problems })
    }
}

/// The sounds in a file being imported.
struct SoundsOut<'a> {
    zip: ZipArchive<File>,
    path: &'a Path,
    largest: u64,
    /// How many bytes all that are still to come may have.
    left: u64,
}

impl SoundsOut<'_> {
    /// Puts the sound `file` into `folder` and returns its name there, or what is wrong with it.
    fn put(
        &mut self,
        file: &SoundFile,
        folder: &Path,
        check: &impl Fn(&SoundFile, &[u8]) -> Result<(), String>,
    ) -> Result<Result<SoundFile, String>, ArchiveError> {
        let found = archive::sound_in(&mut self.zip, self.path, file, self.largest)?;
        let Some(bytes) = found else {
            return Ok(Err(format!("{file} is not in the file")));
        };
        let left = self.left.checked_sub(bytes.len() as u64);
        self.left =
            left.ok_or_else(|| ArchiveError::Damaged("its sounds are too large".to_owned()))?;
        if let Err(why) = check(file, &bytes) {
            return Ok(Err(format!("{file} {why}")));
        }
        let added = add_sound(folder, file.name(), &bytes);
        added.map(Ok).map_err(failed(&folder.join(file.name())))
    }
}

/// The name to suggest for a file with an item called `name`; `None` for a kind that is not exported.
pub fn file_name_for(kind: SavedKind, name: &str) -> Option<String> {
    let ending = kind.file_ending()?;
    let name = with_allowed_letters(name);
    // WHY: Windows drops dots and spaces at the end of a name, and Linux hides a file that starts with a dot.
    let name = name.trim_matches(['.', ' ']);
    let name = if name.is_empty() { "StarVizion" } else { name };
    Some(format!("{name}.{ending}"))
}

fn check_about(about: &[u8]) -> Result<(), ArchiveError> {
    let about: FoundAbout = serde_json::from_slice(about)
        .map_err(|error| ArchiveError::Damaged(format!("{ABOUT}: {error}")))?;
    if about.format > FORMAT {
        return Err(ArchiveError::Newer {
            version: about.starvizion,
        });
    }
    if about.item.is_none() {
        return Err(ArchiveError::Damaged(
            "it has more than one item, as a backup".to_owned(),
        ));
    }
    Ok(())
}

/// The one item in the database at `path`, a copy that is brought up to date, and a line for each node of it that could
/// not be read.
fn read_only_item(path: &Path) -> Result<(Saved, Vec<String>), ArchiveError> {
    let mut database = Database::open_from_outside(path).map_err(of_the_file)?;
    let items = database.saved().map_err(of_the_file)?;
    let [item] = items.as_slice() else {
        let why = format!("it has {} items, not one", items.len());
        return Err(ArchiveError::Damaged(why));
    };
    let read = database.read_saved(item.id).map_err(of_the_file)?;
    Ok((read.saved, read.problems))
}

/// WHY: a window of any size can be opened only up to a point, and the editor allows none larger.
fn check_window(saved: &Saved) -> Result<(), ArchiveError> {
    let vizlets = match saved {
        Saved::Vizlet(whole) => std::slice::from_ref(&**whole),
        Saved::HoloFrame(whole) => &whole.vizlets,
        Saved::Cortex(_) | Saved::Part(_) => &[],
    };
    let mut sizes = vizlets.iter().map(|whole| whole.vizlet.window.size);
    if sizes.any(|size| size.width().max(size.height()) > WindowSize::LARGEST) {
        return Err(ArchiveError::Damaged("its window is too large".to_owned()));
    }
    Ok(())
}
