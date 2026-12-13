//! The user's names for devices and their Signals, kept in one place and keyed by device (D43):
//! `device-names.json` in the per-user config folder. A Vizlet stores no Signal name of its own,
//! so a new name shows everywhere at once and no Vizlet file is touched.

use std::num::NonZeroU16;
use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use eframe::egui;
use serde::{Deserialize, Serialize};
use starvizion_model::{DeviceIdentity, Signal, SignalKind};

use crate::settings_file;
use crate::signal_table::SignalTable;

const FILE: &str = "device-names.json";

/// How long after the first unsaved change the names are written, so typing a name is one save.
const SAVE_DELAY: Duration = Duration::from_millis(500);

pub struct DeviceNames {
    devices: Vec<NamedDevice>,
    /// Where the names are saved, or why they cannot be. A file that could not be read is left
    /// alone, never written over.
    path: Result<PathBuf, String>,
    /// When the first change not yet saved was made.
    unsaved_since: Option<Instant>,
    /// The last save, which the next one waits for: two at once would write the same file.
    saving: Option<JoinHandle<()>>,
}

/// The file's contents.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
struct StoredNames {
    devices: Vec<NamedDevice>,
}

/// One device's names. A blank name is no name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct NamedDevice {
    device: DeviceIdentity,
    name: String,
    signals: Vec<NamedSignal>,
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
        DeviceNames::load_from(settings_file::path(FILE))
    }

    fn load_from(path: Result<PathBuf, String>) -> DeviceNames {
        let read = path.and_then(|path| {
            let stored = settings_file::load::<StoredNames>(&path)?;
            Ok((path, stored.unwrap_or_default()))
        });
        let (path, stored) = match read {
            Ok((path, stored)) => (Ok(path), stored),
            Err(error) => {
                // WHY: devices still work by their numbers; the Signals panel says why their
                // names are gone.
                tracing::error!("the device names are off: {error}");
                (Err(error), StoredNames::default())
            }
        };
        DeviceNames {
            devices: stored.devices,
            path,
            unsaved_since: None,
            saving: None,
        }
    }

    /// No names, and nowhere to save them.
    #[cfg(test)]
    pub fn unsaved() -> DeviceNames {
        DeviceNames::load_from(Err("a test saves nothing".to_owned()))
    }

    /// Why names are neither read nor saved, if they are not.
    pub fn error(&self) -> Option<&str> {
        self.path.as_ref().err().map(String::as_str)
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
        let Some(since) = self.unsaved_since else {
            return;
        };
        let waiting = SAVE_DELAY.saturating_sub(since.elapsed());
        let still_saving = self
            .saving
            .as_ref()
            .is_some_and(|saving| !saving.is_finished());
        if !waiting.is_zero() || still_saving {
            context.request_repaint_after(waiting.max(Duration::from_millis(50)));
            return;
        }
        self.unsaved_since = None;
        self.saving =
            settings_file::save_in_background(&self.path, self.to_stored(), "device names");
    }

    fn changed(&mut self) {
        self.unsaved_since.get_or_insert_with(Instant::now);
    }

    /// The names as saved: trimmed, without blank ones and devices left with none.
    fn to_stored(&self) -> StoredNames {
        let mut devices = self.devices.clone();
        for device in &mut devices {
            device.name = device.name.trim().to_owned();
            for signal in &mut device.signals {
                signal.name = signal.name.trim().to_owned();
            }
            device.signals.retain(|signal| !signal.name.is_empty());
        }
        devices.retain(|device| !device.name.is_empty() || !device.signals.is_empty());
        StoredNames { devices }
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
        if let Some(saving) = self.saving.take()
            && saving.join().is_err()
        {
            tracing::error!("saving the device names stopped unexpectedly");
        }
        if self.unsaved_since.is_none() {
            return;
        }
        let saved = self
            .path
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|path| settings_file::save(path, &self.to_stored()));
        if let Err(error) = saved {
            tracing::error!("the device names were not saved: {error}");
        }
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

    fn names_in(folder: &Folder) -> DeviceNames {
        DeviceNames::load_from(Ok(folder.file()))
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
    fn a_damaged_file_is_reported_and_never_written_over() {
        let folder = Folder::new("names-damaged");
        fs::create_dir_all(folder.file().parent().unwrap()).unwrap();
        fs::write(folder.file(), "{ broken").unwrap();
        let device = stick(Some("A1"), "a");
        let mut names = names_in(&folder);
        assert!(names.error().is_some());
        names.set_device_name(&device, &table_of(&[&device]), "Left".to_owned());
        drop(names);
        assert_eq!(fs::read_to_string(folder.file()).unwrap(), "{ broken");
    }
}
