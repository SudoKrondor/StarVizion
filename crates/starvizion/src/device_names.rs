//! The user's names for devices and their Signals, keyed by device (D43): one file per device,
//! `{Name}-{VID}_{PID}_{serial}.svdevice` in `Devices` in the per-user config folder (D45). The
//! identity inside the file is what finds the device; the file name is for people, and follows
//! the device's name. A Vizlet stores no Signal name of its own, so a new name shows everywhere at
//! once and no Vizlet file is touched.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::num::NonZeroU16;
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use eframe::egui;
use serde::{Deserialize, Serialize};
use starvizion_model::{DeviceIdentity, Signal, SignalKind, file_safe_name};

use crate::settings_file;
use crate::signal_table::SignalTable;

const FOLDER: &str = "Devices";
const EXTENSION: &str = "svdevice";

/// How long after the first unsaved change the names are written, so typing a name is one save.
const SAVE_DELAY: Duration = Duration::from_millis(500);

/// How long after a failed save it is tried again.
const RETRY_DELAY: Duration = Duration::from_secs(5);

pub struct DeviceNames {
    devices: Vec<NamedDevice>,
    /// The folder the names are saved in, or why they cannot be.
    folder: Result<PathBuf, String>,
    /// Files that could not be read. They are left alone: never written over or removed.
    unreadable: HashSet<PathBuf>,
    /// Why each of them could not be read.
    problems: Vec<String>,
    /// When the changes not yet saved are to be written.
    save_due: Option<Instant>,
    /// The last save, which the next one waits for: two at once would write the same file.
    saving: Option<JoinHandle<Saved>>,
    /// Counts the edits to the names, so a caller can tell they changed.
    revision: u64,
}

/// One device's names, and its file's contents. A blank name is no name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct NamedDevice {
    device: DeviceIdentity,
    name: String,
    signals: Vec<NamedSignal>,
    /// The file the names were read from or last saved to.
    #[serde(skip)]
    file: Option<PathBuf>,
}

/// One save: the files to write, then the files to remove. A device is named by its place in
/// [`DeviceNames::devices`], which only ever grows.
#[derive(Debug, Default)]
struct Save {
    writes: Vec<Write>,
    removes: Vec<(usize, PathBuf)>,
}

/// One device's names written to `file`, its `old` file first renamed to it.
#[derive(Debug)]
struct Write {
    device: usize,
    old: Option<PathBuf>,
    file: PathBuf,
    names: NamedDevice,
}

/// What a save did: each device's file now, and whether anything failed and is to be tried again.
#[derive(Debug, Default)]
struct Saved {
    files: Vec<(usize, Option<PathBuf>)>,
    failed: bool,
}

/// A hat's four directions are buttons, as everywhere else.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct NamedSignal {
    kind: SignalKind,
    number: NonZeroU16,
    name: String,
}

impl DeviceNames {
    /// Reads the saved names.
    pub fn load() -> DeviceNames {
        DeviceNames::load_from(settings_file::path(FOLDER))
    }

    fn load_from(folder: Result<PathBuf, String>) -> DeviceNames {
        let mut names = DeviceNames {
            devices: Vec::new(),
            folder,
            unreadable: HashSet::new(),
            problems: Vec::new(),
            save_due: None,
            saving: None,
            revision: 0,
        };
        match names.folder.clone() {
            Ok(folder) => names.read(&folder),
            // WHY: devices still work by their numbers; the Signals panel says why their names
            // are gone.
            Err(error) => tracing::error!("the device names are off: {error}"),
        }
        names
    }

    /// Reads every `.svdevice` file in `folder`. A file that cannot be read, or that names a
    /// device another file already named, is reported and kept out of the way.
    fn read(&mut self, folder: &Path) {
        let entries = match fs::read_dir(folder) {
            Ok(entries) => entries,
            // WHY: no folder is the first run, not a fault.
            Err(error) if error.kind() == io::ErrorKind::NotFound => return,
            Err(error) => {
                let error = format!("{} could not be read: {error}", folder.display());
                tracing::error!("the device names are off: {error}");
                self.folder = Err(error);
                return;
            }
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().is_some_and(|found| found == EXTENSION))
            .collect();
        // WHY: of two files for one device, the same one wins on every run.
        files.sort();
        for file in files {
            let problem = match settings_file::load::<NamedDevice>(&file) {
                Ok(Some(device)) if self.devices.iter().any(|d| d.device == device.device) => {
                    format!(
                        "{} names a device another file already names",
                        file.display()
                    )
                }
                Ok(Some(mut device)) => {
                    device.file = Some(file);
                    self.devices.push(device);
                    continue;
                }
                // WHY: removed between listing and reading; nothing to load.
                Ok(None) => continue,
                Err(error) => error,
            };
            tracing::error!("device names skipped: {problem}");
            self.problems.push(problem);
            self.unreadable.insert(file);
        }
    }

    /// No names, and nowhere to save them.
    #[cfg(test)]
    pub fn unsaved() -> DeviceNames {
        DeviceNames::load_from(Err("a test saves nothing".to_owned()))
    }

    /// What went wrong reading or saving names, if anything did, for the Signals panel.
    pub fn error(&self) -> Option<String> {
        if let Err(error) = &self.folder {
            return Some(format!("Names are not saved: {error}"));
        }
        let first = self.problems.first()?;
        Some(match self.problems.len() {
            1 => format!("Some names were not read: {first}"),
            count => format!("Some names were not read: {first} (and {} more)", count - 1),
        })
    }

    /// The user's name for a device.
    pub fn device_name(&self, device: &DeviceIdentity, table: &SignalTable) -> Option<&str> {
        let entry = &self.devices[self.entry_of(device, table)?];
        given(&entry.name)
    }

    /// The user's name for one Signal of a device.
    pub fn signal_name(
        &self,
        device: &DeviceIdentity,
        kind: SignalKind,
        number: NonZeroU16,
        table: &SignalTable,
    ) -> Option<&str> {
        let entry = &self.devices[self.entry_of(device, table)?];
        let signal = entry
            .signals
            .iter()
            .find(|signal| signal.kind == kind && signal.number == number)?;
        given(&signal.name)
    }

    /// A Signal with its device, as its node shows it: "Throttle (Left Stick)", or
    /// "Axis 3 (3344:83f4)" without names.
    pub fn signal_title(&self, signal: &Signal, table: &SignalTable) -> String {
        let device = &signal.device;
        let name = self
            .signal_name(device, signal.kind, signal.number, table)
            .map_or_else(|| numbered(signal.kind, signal.number), str::to_owned);
        let device = self.device_name(device, table).map_or_else(
            || format!("{:04x}:{:04x}", device.vendor_id(), device.product_id()),
            str::to_owned,
        );
        format!("{name} ({device})")
    }

    /// Names a device; a blank name takes the name away.
    pub fn set_device_name(&mut self, device: &DeviceIdentity, table: &SignalTable, name: String) {
        self.entry_mut(device, table).name = name;
        self.changed();
    }

    /// Names one Signal of a device; a blank name takes the name away.
    pub fn set_signal_name(
        &mut self,
        device: &DeviceIdentity,
        kind: SignalKind,
        number: NonZeroU16,
        table: &SignalTable,
        name: String,
    ) {
        let signals = &mut self.entry_mut(device, table).signals;
        signals.retain(|signal| (signal.kind, signal.number) != (kind, number));
        signals.push(NamedSignal { kind, number, name });
        self.changed();
    }

    /// Saves changes once they are [`SAVE_DELAY`] old, on a thread of its own. Called each frame;
    /// asks `context` for the frame the save is due in.
    pub fn save_when_due(&mut self, context: &egui::Context) {
        if self.saving.as_ref().is_some_and(JoinHandle::is_finished)
            && let Some(saving) = self.saving.take()
        {
            self.finished(saving);
        }
        let Some(due) = self.save_due else {
            return;
        };
        let waiting = due.saturating_duration_since(Instant::now());
        if !waiting.is_zero() || self.saving.is_some() {
            context.request_repaint_after(waiting.max(Duration::from_millis(50)));
            return;
        }
        self.save_due = None;
        let save = self.plan_save();
        let spawned = thread::Builder::new()
            .name("device-names-save".to_owned())
            .spawn(move || save.run());
        match spawned {
            Ok(saving) => self.saving = Some(saving),
            Err(error) => {
                tracing::error!("the device names were not saved: {error}");
                self.retry();
            }
        }
    }

    /// Changes whenever a device or Signal name is edited.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn changed(&mut self) {
        self.revision += 1;
        self.save_due
            .get_or_insert_with(|| Instant::now() + SAVE_DELAY);
    }

    /// Asks for another save after a failed one, unless a change already asked for one.
    fn retry(&mut self) {
        self.save_due
            .get_or_insert_with(|| Instant::now() + RETRY_DELAY);
    }

    /// Takes in a save that has ended.
    fn finished(&mut self, saving: JoinHandle<Saved>) {
        match saving.join() {
            Ok(saved) => self.apply(saved),
            Err(_) => {
                tracing::error!("saving the device names stopped unexpectedly");
                self.retry();
            }
        }
    }

    /// Saves now, on this thread.
    fn save_now(&mut self) {
        let saved = self.plan_save().run();
        self.apply(saved);
    }

    /// Keeps each device's file as the save left it, and asks for another save if one failed.
    fn apply(&mut self, saved: Saved) {
        for (device, file) in saved.files {
            if let Some(device) = self.devices.get_mut(device) {
                device.file = file;
            }
        }
        if saved.failed {
            self.retry();
        }
    }

    /// What saving writes and removes: each device's names trimmed and without blank ones, in a
    /// file named after the device, its old file renamed to that; and the file of a device left
    /// with no names removed. The names in memory stay as typed, as a field may still be
    /// editing them.
    fn plan_save(&self) -> Save {
        let Ok(folder) = &self.folder else {
            return Save::default();
        };
        let all: Vec<NamedDevice> = self.devices.iter().map(trimmed).collect();
        let mut save = Save::default();
        // WHY: a file stays held until it is renamed or removed, so no other device may take
        // its name. Case is ignored, as Windows does.
        let mut held: HashSet<String> = self.unreadable.iter().map(|file| key(file)).collect();
        held.extend(
            self.devices
                .iter()
                .filter_map(|device| device.file.as_deref().map(key)),
        );
        for (index, (device, names)) in self.devices.iter().zip(all).enumerate() {
            let named = !names.name.is_empty() || !names.signals.is_empty();
            match (&device.file, named) {
                (Some(file), false) => save.removes.push((index, file.clone())),
                (None, false) => {}
                (old, true) => {
                    if let Some(old) = old {
                        held.remove(&key(old));
                    }
                    let file = free_file(folder, &names, &held);
                    held.insert(key(&file));
                    save.writes.push(Write {
                        device: index,
                        old: old.clone(),
                        file,
                        names,
                    });
                }
            }
        }
        save
    }

    /// The place of a device's names. A device seen this session is looked up as it is now, so
    /// an identity stored before its serial was read finds the same names. Two alike devices
    /// without a serial are told apart by their path, as Vizlets do.
    fn entry_of(&self, device: &DeviceIdentity, table: &SignalTable) -> Option<usize> {
        let tab = table.tab_of(device);
        let device = tab.map_or(device, |tab| &table.devices()[tab].identity);
        let exact = self
            .devices
            .iter()
            .position(|entry| entry.device == *device);
        exact.or_else(|| {
            self.devices.iter().position(|entry| {
                entry.device.matches(device)
                    && (tab.is_none() || table.tab_of(&entry.device) == tab)
            })
        })
    }

    /// The names of a device, added if it has none yet, and from now on kept under the identity
    /// it has now.
    fn entry_mut(&mut self, device: &DeviceIdentity, table: &SignalTable) -> &mut NamedDevice {
        let entry = self.entry_of(device, table);
        let identity = table
            .tab_of(device)
            .map_or(device, |tab| &table.devices()[tab].identity);
        let index = entry.unwrap_or_else(|| {
            self.devices.push(NamedDevice {
                device: identity.clone(),
                name: String::new(),
                signals: Vec::new(),
                file: None,
            });
            self.devices.len() - 1
        });
        let entry = &mut self.devices[index];
        entry.device = identity.clone();
        entry
    }
}

impl Drop for DeviceNames {
    /// Saves what closing the app would lose.
    fn drop(&mut self) {
        if let Some(saving) = self.saving.take() {
            self.finished(saving);
        }
        if self.save_due.is_none() {
            return;
        }
        if let Err(error) = &self.folder {
            tracing::error!("the device names were not saved: {error}");
            return;
        }
        self.save_now();
    }
}

impl Save {
    /// Renames each device's old file to its new name, then writes it, so a case-only rename
    /// works on Windows and a failed write leaves the old names in place. Removes last.
    fn run(self) -> Saved {
        let mut saved = Saved::default();
        for write in self.writes {
            let moved = match &write.old {
                Some(old) if *old != write.file => match fs::rename(old, &write.file) {
                    Ok(()) => Ok(()),
                    // WHY: removed outside StarVizion; writing the new file is all that is left.
                    Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                    Err(error) => Err(format!("{} could not be renamed: {error}", old.display())),
                },
                Some(_) | None => Ok(()),
            };
            let written = moved
                .clone()
                .and_then(|()| settings_file::save(&write.file, &write.names));
            if let Err(error) = written {
                tracing::error!("device names not saved: {error}");
                saved.failed = true;
            }
            let file = match moved {
                Ok(()) => Some(write.file),
                Err(_) => write.old,
            };
            saved.files.push((write.device, file));
        }
        for (device, file) in self.removes {
            match fs::remove_file(&file) {
                Ok(()) => saved.files.push((device, None)),
                // WHY: removed outside StarVizion already.
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    saved.files.push((device, None));
                }
                Err(error) => {
                    tracing::error!("{} could not be removed: {error}", file.display());
                    saved.failed = true;
                }
            }
        }
        saved
    }
}

/// A device's names as its file holds them: trimmed, without blank Signal names.
fn trimmed(device: &NamedDevice) -> NamedDevice {
    let signals = device
        .signals
        .iter()
        .filter(|signal| !signal.name.trim().is_empty())
        .map(|signal| NamedSignal {
            name: signal.name.trim().to_owned(),
            ..signal.clone()
        })
        .collect();
    NamedDevice {
        device: device.device.clone(),
        name: device.name.trim().to_owned(),
        signals,
        file: None,
    }
}

/// A file as Windows compares names: case ignored.
fn key(file: &Path) -> String {
    file.to_string_lossy().to_lowercase()
}

/// `{Name}-{VID}_{PID}_{serial}.svdevice`, without the serial when there is none, with `-2` and
/// on when that file is `held` by another device or could not be read.
fn free_file(folder: &Path, device: &NamedDevice, held: &HashSet<String>) -> PathBuf {
    let base = format!(
        "{}-{}",
        file_safe_name(&device.name),
        device_id(&device.device)
    );
    (1..)
        .map(|number: u32| match number {
            1 => folder.join(format!("{base}.{EXTENSION}")),
            _ => folder.join(format!("{base}-{number}.{EXTENSION}")),
        })
        .find(|file| !held.contains(&key(file)))
        .expect("some number is free")
}

/// The device ID in a file name: `3344_83F4_080E2000`, or `3344_83F4` without a serial.
fn device_id(device: &DeviceIdentity) -> String {
    let ids = format!("{:04X}_{:04X}", device.vendor_id(), device.product_id());
    match device.serial() {
        Some(serial) => format!("{ids}_{}", file_safe_name(serial)),
        None => ids,
    }
}

/// A Signal's own name, "Axis 3", before the user gives it one.
pub fn numbered(kind: SignalKind, number: NonZeroU16) -> String {
    match kind {
        SignalKind::Axis => format!("Axis {number}"),
        SignalKind::Button => format!("Button {number}"),
    }
}

fn given(name: &str) -> Option<&str> {
    (!name.trim().is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use starvizion_input::{DeviceInfo, DeviceKey, InputEvent};

    use super::*;
    use crate::settings_file::tests::Folder;

    const AXIS: SignalKind = SignalKind::Axis;
    const ONE: NonZeroU16 = NonZeroU16::MIN;

    fn stick(serial: Option<&str>, path: &str) -> DeviceIdentity {
        DeviceIdentity::new(0x3344, 0x83f4, serial, path)
    }

    fn table_of(devices: &[&DeviceIdentity]) -> SignalTable {
        let mut table = SignalTable::default();
        for (key, device) in (1..).zip(devices) {
            table.apply(InputEvent::DeviceAdded(DeviceInfo {
                key: DeviceKey::new(key),
                name: "Stick".to_owned(),
                identity: (*device).clone(),
                axes: vec![0.0],
                buttons: Vec::new(),
            }));
        }
        table
    }

    fn devices_folder(folder: &Folder) -> PathBuf {
        folder.file().with_file_name(FOLDER)
    }

    fn names_in(folder: &Folder) -> DeviceNames {
        DeviceNames::load_from(Ok(devices_folder(folder)))
    }

    /// The `.svdevice` files' names, sorted.
    fn files_in(folder: &Folder) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(devices_folder(folder))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn names_survive_a_restart_trimmed_and_blank_ones_are_gone() {
        let folder = Folder::new("names-restart");
        let (left, right) = (stick(Some("A1"), "a"), stick(Some("B2"), "b"));
        let table = table_of(&[&left, &right]);
        let mut names = names_in(&folder);
        names.set_device_name(&left, &table, "Left Stick ".to_owned());
        names.set_signal_name(&left, AXIS, ONE, &table, "Throttle".to_owned());
        names.set_device_name(&right, &table, "  ".to_owned());
        assert_eq!(names.device_name(&right, &table), None);
        drop(names);

        let names = names_in(&folder);

        assert_eq!(names.devices.len(), 1);
        assert_eq!(names.device_name(&left, &table), Some("Left Stick"));
        let axis = names.signal_name(&left, AXIS, ONE, &table);
        assert_eq!(axis, Some("Throttle"));
        let button = names.signal_name(&left, SignalKind::Button, ONE, &table);
        assert_eq!(button, None);
    }

    #[test]
    fn a_vizlet_from_before_serials_finds_the_names_of_its_stick() {
        let now = stick(Some("A1"), "a");
        let table = table_of(&[&now]);
        let mut names = DeviceNames::unsaved();
        names.set_device_name(&now, &table, "Left".to_owned());
        assert_eq!(names.device_name(&stick(None, "a"), &table), Some("Left"));
    }

    #[test]
    fn two_alike_sticks_without_a_serial_keep_their_own_names() {
        let (a, b) = (stick(None, "a"), stick(None, "b"));
        let table = table_of(&[&a, &b]);
        let mut names = DeviceNames::unsaved();
        names.set_device_name(&a, &table, "Left".to_owned());
        assert_eq!(names.device_name(&b, &table), None);
        names.set_device_name(&b, &table, "Right".to_owned());
        assert_eq!(names.device_name(&a, &table), Some("Left"));
        assert_eq!(names.device_name(&b, &table), Some("Right"));
    }

    #[test]
    fn a_stick_on_another_port_keeps_its_names() {
        let before = stick(Some("A1"), "a");
        let after = stick(Some("A1"), "z");
        let mut names = DeviceNames::unsaved();
        names.set_device_name(&before, &table_of(&[&before]), "Left".to_owned());
        let name = names.device_name(&after, &table_of(&[&after]));
        assert_eq!(name, Some("Left"));
    }

    #[test]
    fn a_title_uses_the_names_there_are() {
        let device = stick(Some("A1"), "a");
        let table = table_of(&[&device]);
        let signal = Signal {
            device: device.clone(),
            kind: AXIS,
            number: ONE,
        };
        let mut names = DeviceNames::unsaved();
        assert_eq!(names.signal_title(&signal, &table), "Axis 1 (3344:83f4)");
        names.set_device_name(&device, &table, "Left".to_owned());
        assert_eq!(names.signal_title(&signal, &table), "Axis 1 (Left)");
        names.set_signal_name(&device, AXIS, ONE, &table, "Roll".to_owned());
        assert_eq!(names.signal_title(&signal, &table), "Roll (Left)");
    }

    #[test]
    fn each_device_has_a_file_named_after_it_and_renamed_with_it() {
        let folder = Folder::new("names-files");
        let (left, plain) = (stick(Some("A1"), "a"), stick(None, "b"));
        let table = table_of(&[&left, &plain]);
        let mut names = names_in(&folder);
        names.set_device_name(&left, &table, "Left".to_owned());
        names.set_signal_name(&plain, AXIS, ONE, &table, "Rudder".to_owned());
        names.save_now();
        assert_eq!(
            files_in(&folder),
            ["Left-3344_83F4_A1.svdevice", "Unnamed-3344_83F4.svdevice"]
        );

        names.set_device_name(&left, &table, "Left Stick".to_owned());
        names.set_signal_name(&plain, AXIS, ONE, &table, String::new());
        names.save_now();

        assert_eq!(files_in(&folder), ["Left Stick-3344_83F4_A1.svdevice"]);
        assert_eq!(
            names_in(&folder).device_name(&left, &table),
            Some("Left Stick")
        );
    }

    #[test]
    fn changing_only_the_case_of_a_name_keeps_the_file() {
        let folder = Folder::new("names-case");
        let left = stick(Some("A1"), "a");
        let table = table_of(&[&left]);
        let mut names = names_in(&folder);
        names.set_device_name(&left, &table, "left".to_owned());
        names.save_now();
        names.set_device_name(&left, &table, "Left".to_owned());
        names.save_now();
        assert_eq!(files_in(&folder), ["Left-3344_83F4_A1.svdevice"]);
        assert_eq!(names_in(&folder).device_name(&left, &table), Some("Left"));
    }

    #[test]
    fn names_differing_only_in_case_get_a_file_each() {
        let folder = Folder::new("names-case-twins");
        let (a, b) = (stick(None, "a"), stick(None, "b"));
        let table = table_of(&[&a, &b]);
        let mut names = names_in(&folder);
        names.set_device_name(&a, &table, "Twin".to_owned());
        names.set_device_name(&b, &table, "twin".to_owned());
        drop(names);
        let names = names_in(&folder);
        assert_eq!(names.device_name(&a, &table), Some("Twin"));
        assert_eq!(names.device_name(&b, &table), Some("twin"));
    }

    #[test]
    fn a_failed_save_keeps_the_old_file_and_is_tried_again() {
        let folder = Folder::new("names-failed");
        let left = stick(Some("A1"), "a");
        let table = table_of(&[&left]);
        let mut names = names_in(&folder);
        names.set_device_name(&left, &table, "Left".to_owned());
        names.save_now();
        // WHY: a folder where the file should go makes the write fail on every system.
        let blocked = devices_folder(&folder).join("Right-3344_83F4_A1.svdevice");
        fs::create_dir(&blocked).unwrap();
        names.set_device_name(&left, &table, "Right".to_owned());
        names.save_due = None;
        names.save_now();

        assert!(names.save_due.is_some(), "a retry is asked for");
        let reloaded = names_in(&folder);
        assert_eq!(reloaded.device_name(&left, &table), Some("Left"));
        drop(reloaded);

        fs::remove_dir(&blocked).unwrap();
        names.save_now();
        assert_eq!(files_in(&folder), ["Right-3344_83F4_A1.svdevice"]);
        assert_eq!(names_in(&folder).device_name(&left, &table), Some("Right"));
    }

    #[test]
    fn a_save_while_typing_keeps_the_name_as_typed() {
        let folder = Folder::new("names-typing");
        let left = stick(Some("A1"), "a");
        let table = table_of(&[&left]);
        let mut names = names_in(&folder);
        names.set_device_name(&left, &table, "Left ".to_owned());
        names.set_signal_name(&left, AXIS, ONE, &table, "Roll ".to_owned());
        names.save_now();
        assert_eq!(names.device_name(&left, &table), Some("Left "));
        assert_eq!(names.signal_name(&left, AXIS, ONE, &table), Some("Roll "));
        let reloaded = names_in(&folder);
        assert_eq!(reloaded.device_name(&left, &table), Some("Left"));
        assert_eq!(files_in(&folder), ["Left-3344_83F4_A1.svdevice"]);
    }

    #[test]
    fn two_alike_sticks_without_a_serial_get_a_file_each() {
        let folder = Folder::new("names-alike");
        let (a, b) = (stick(None, "a"), stick(None, "b"));
        let table = table_of(&[&a, &b]);
        let mut names = names_in(&folder);
        names.set_device_name(&a, &table, "Twin".to_owned());
        names.set_device_name(&b, &table, "Twin".to_owned());
        drop(names);
        assert_eq!(
            files_in(&folder),
            ["Twin-3344_83F4-2.svdevice", "Twin-3344_83F4.svdevice"]
        );
        let names = names_in(&folder);
        assert_eq!(names.devices.len(), 2);
    }

    #[test]
    fn a_damaged_file_is_reported_and_never_written_over() {
        let folder = Folder::new("names-damaged");
        let damaged = devices_folder(&folder).join("Left-3344_83F4_A1.svdevice");
        fs::create_dir_all(devices_folder(&folder)).unwrap();
        fs::write(&damaged, "{ broken").unwrap();
        let device = stick(Some("A1"), "a");
        let mut names = names_in(&folder);
        assert!(names.error().is_some());
        names.set_device_name(&device, &table_of(&[&device]), "Left".to_owned());
        drop(names);
        assert_eq!(fs::read_to_string(&damaged).unwrap(), "{ broken");
        assert!(
            devices_folder(&folder)
                .join("Left-3344_83F4_A1-2.svdevice")
                .exists()
        );
    }
}
