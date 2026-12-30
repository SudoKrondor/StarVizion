//! Every device the user has had, with the names and the icon given to it (D43, D64). A device has
//! one set of them, so a new name shows everywhere at once. They are saved in the database, all
//! together (D77).

use std::num::NonZeroU16;

use starvizion_model::{DeviceIcon, DeviceIdentity, DeviceNaming, SignalKind, SignalNaming};

use crate::signal_table::{OnPort, SignalTable};

#[derive(Default)]
pub struct DeviceNames {
    devices: Vec<DeviceNaming>,
    /// Counts the changes to the names and the devices, so a caller can tell they changed.
    revision: u64,
    /// They changed since they were last handed over to be saved.
    changed: bool,
}

impl DeviceNames {
    /// The names as saved.
    pub fn new(devices: Vec<DeviceNaming>) -> DeviceNames {
        DeviceNames {
            devices,
            ..DeviceNames::default()
        }
    }

    /// Every device with its names.
    pub fn all(&self) -> &[DeviceNaming] {
        &self.devices
    }

    /// Puts older names back (Undo). A device first seen since then stays known, without names.
    pub fn put_back(&mut self, devices: Vec<DeviceNaming>) {
        let now = std::mem::replace(&mut self.devices, devices);
        for entry in now {
            let known = self.has(&entry.device);
            if !known && is_plain(&entry) {
                self.devices.push(entry);
            }
        }
        self.changed();
    }

    /// Gives each device in `old`, out of a backup (D78), the names and the icon it has there in place of those it
    /// has now. One without any there keeps today's, and so do all others. Returns how many devices that is.
    pub fn take_over(&mut self, mut old: Vec<DeviceNaming>, table: &SignalTable) -> usize {
        old.retain(|entry| !is_plain(entry));
        // WHY: the very same ones first, so that one on another port does not get the names of one that is here.
        old.sort_by_key(|entry| !self.has(&entry.device));
        let mut done = Vec::new();
        for entry in old {
            let index = self.entry_of(&entry.device, table);
            let index = match index.filter(|index| !done.contains(index)) {
                Some(index) => {
                    let now = &mut self.devices[index];
                    (now.name, now.icon, now.signals) = (entry.name, entry.icon, entry.signals);
                    index
                }
                None => {
                    self.devices.push(entry);
                    self.devices.len() - 1
                }
            };
            done.push(index);
        }
        if !done.is_empty() {
            self.changed();
        }
        done.len()
    }

    /// Every name, if one changed since the last call: to be saved.
    pub fn take_changed(&mut self) -> Option<Vec<DeviceNaming>> {
        std::mem::take(&mut self.changed).then(|| self.devices.clone())
    }

    /// Takes in every device of `table` that is new here, or calls itself something else now.
    /// Nothing changes for one that is known already.
    pub fn devices_seen(&mut self, table: &SignalTable) {
        for device in table.devices() {
            let known = self.entry_of(&device.identity, table);
            if known.is_some_and(|index| self.devices[index].model == device.name) {
                continue;
            }
            // WHY: two alike devices without a serial are told apart by their path only, and on
            // Linux that is another one after each start. Without this, each start would add one.
            let index = known.or_else(|| self.unused_entry(&device.identity, table));
            match index {
                Some(index) => {
                    let entry = &mut self.devices[index];
                    entry.model.clone_from(&device.name);
                    if known.is_none() {
                        entry.device.clone_from(&device.identity);
                    }
                }
                None => self.devices.push(DeviceNaming {
                    device: device.identity.clone(),
                    model: device.name.clone(),
                    icon: None,
                    name: String::new(),
                    signals: Vec::new(),
                }),
            }
            self.changed();
        }
    }

    /// Gives the names and the icon of the device `from` to the one known as `to`: the user said
    /// they are the same one. Nothing is lost that was given to `to`.
    pub fn moved(&mut self, from: &DeviceIdentity, to: &DeviceIdentity) {
        let place = |of: &DeviceIdentity| self.devices.iter().position(|e| e.device == *of);
        let Some(old) = place(from) else {
            return;
        };
        if let Some(new) = place(to) {
            if !is_plain(&self.devices[new]) {
                return;
            }
            self.devices[new].device.clone_from(from);
        }
        self.devices[old].device.clone_from(to);
        self.changed();
    }

    /// An entry that can be `device`, that the user gave nothing, and that no device seen this
    /// session has.
    fn unused_entry(&self, device: &DeviceIdentity, table: &SignalTable) -> Option<usize> {
        self.devices.iter().position(|entry| {
            let mut seen = table.devices().iter();
            is_plain(entry)
                && entry.device.matches(device)
                && !seen.any(|seen| seen.identity == entry.device)
        })
    }

    /// Whether the user has had this very device, on this port.
    pub fn has(&self, device: &DeviceIdentity) -> bool {
        self.devices.iter().any(|entry| entry.device == *device)
    }

    /// Whether the user has had this device.
    pub fn knows(&self, device: &DeviceIdentity, table: &SignalTable) -> bool {
        self.entry_of(device, table).is_some()
    }

    /// The icon the user picked for a device.
    pub fn icon(&self, device: &DeviceIdentity, table: &SignalTable) -> Option<DeviceIcon> {
        self.devices[self.entry_of(device, table)?].icon
    }

    pub fn set_icon(&mut self, device: &DeviceIdentity, table: &SignalTable, icon: DeviceIcon) {
        self.entry_mut(device, table).icon = Some(icon);
        self.changed();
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
        signals.push(SignalNaming { kind, number, name });
        self.changed();
    }

    /// Changes whenever a device is added, or a name or an icon is edited.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn changed(&mut self) {
        self.revision += 1;
        self.changed = true;
    }

    /// The place of a device's names. A device seen this session is looked up as it is now, so
    /// an identity stored before its serial was read finds the same names. Two alike devices
    /// without a serial are told apart by their port, as Vizlets do: one on a port that is not
    /// known has the names of neither.
    fn entry_of(&self, device: &DeviceIdentity, table: &SignalTable) -> Option<usize> {
        let exact = |device: &DeviceIdentity| {
            let mut devices = self.devices.iter();
            devices.position(|entry| entry.device == *device)
        };
        let tab = table.tab_of(device, OnPort::Any);
        let now = tab.map_or(device, |tab| &table.devices()[tab].identity);
        exact(device).or_else(|| exact(now)).or_else(|| {
            let devices = self.devices.iter().enumerate();
            let mut alike = devices.filter(|(_, entry)| entry.device.matches(now));
            let (index, entry) = alike.next()?;
            let is_it = tab.is_none() || table.tab_of(&entry.device, OnPort::Any) == tab;
            (is_it && alike.next().is_none()).then_some(index)
        })
    }

    /// The names of a device, added if it has none yet, and from now on kept under the identity
    /// it has now.
    fn entry_mut(&mut self, device: &DeviceIdentity, table: &SignalTable) -> &mut DeviceNaming {
        let entry = self.entry_of(device, table);
        if let Some(index) = entry.filter(|&index| self.devices[index].device == *device) {
            return &mut self.devices[index];
        }
        let identity = table
            .tab_of(device, OnPort::Any)
            .map_or(device, |tab| &table.devices()[tab].identity);
        let index = entry.unwrap_or_else(|| {
            self.devices.push(DeviceNaming {
                device: identity.clone(),
                model: String::new(),
                icon: None,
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

/// A Signal's own name, "Axis 3", before the user gives it one.
pub fn numbered(kind: SignalKind, number: NonZeroU16) -> String {
    match kind {
        SignalKind::Axis => format!("Axis {number}"),
        SignalKind::Button => format!("Button {number}"),
    }
}

/// How many of `devices` the user gave a name or an icon.
pub fn named(devices: &[DeviceNaming]) -> usize {
    devices.iter().filter(|entry| !is_plain(entry)).count()
}

/// Whether the user gave a device neither a name nor an icon.
fn is_plain(entry: &DeviceNaming) -> bool {
    let mut signals = entry.signals.iter();
    given(&entry.name).is_none()
        && entry.icon.is_none()
        && signals.all(|signal| given(&signal.name).is_none())
}

fn given(name: &str) -> Option<&str> {
    (!name.trim().is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use starvizion_input::{DeviceInfo, DeviceKey, InputEvent};

    use super::*;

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

    #[test]
    fn the_names_are_handed_over_once_after_each_change() {
        let left = stick(Some("A1"), "a");
        let table = table_of(&[&left]);
        let mut names = DeviceNames::default();
        assert_eq!(names.take_changed(), None);
        names.set_device_name(&left, &table, "Left ".to_owned());
        names.set_signal_name(&left, AXIS, ONE, &table, "Throttle".to_owned());

        let saved = names.take_changed().unwrap();

        assert_eq!(names.take_changed(), None);
        let field = names.device_name(&left, &table);
        assert_eq!(field, Some("Left "), "as typed, in the field");
        let names = DeviceNames::new(saved);
        assert_eq!(
            names.signal_name(&left, AXIS, ONE, &table),
            Some("Throttle")
        );
        assert_eq!(
            names.signal_name(&left, SignalKind::Button, ONE, &table),
            None
        );
    }

    #[test]
    fn a_vizlet_from_before_serials_finds_the_names_of_its_stick() {
        let now = stick(Some("A1"), "a");
        let table = table_of(&[&now]);
        let mut names = DeviceNames::default();
        names.set_device_name(&now, &table, "Left".to_owned());
        assert_eq!(names.device_name(&stick(None, "a"), &table), Some("Left"));
    }

    #[test]
    fn two_alike_sticks_without_a_serial_keep_their_own_names() {
        let (a, b) = (stick(None, "a"), stick(None, "b"));
        let table = table_of(&[&a, &b]);
        let mut names = DeviceNames::default();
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
        let mut names = DeviceNames::default();
        names.set_device_name(&before, &table_of(&[&before]), "Left".to_owned());
        let name = names.device_name(&after, &table_of(&[&after]));
        assert_eq!(name, Some("Left"));
    }

    #[test]
    fn older_names_put_back_keep_a_device_seen_since() {
        let (left, right) = (stick(Some("A1"), "a"), stick(Some("B2"), "b"));
        let table = table_of(&[&left]);
        let mut names = DeviceNames::default();
        names.set_device_name(&left, &table, "Left".to_owned());
        let before = names.all().to_vec();
        names.set_device_name(&left, &table, "Other".to_owned());
        let table = table_of(&[&left, &right]);
        names.devices_seen(&table);
        names.take_changed();

        names.put_back(before);

        assert_eq!(names.device_name(&left, &table), Some("Left"));
        assert!(names.has(&right));
        assert!(names.take_changed().is_some(), "to be saved");
    }

    #[test]
    fn names_out_of_a_backup_replace_those_of_their_devices_only() {
        let [left, right, throttle] = ["A1", "B2", "C3"].map(|serial| stick(Some(serial), "a"));
        let table = table_of(&[&left, &right, &throttle]);
        let mut names = DeviceNames::default();
        names.devices_seen(&table);
        names.set_device_name(&left, &table, "Left".to_owned());
        names.set_signal_name(&left, AXIS, ONE, &table, "Roll".to_owned());
        let backup = names.all().to_vec();
        names.set_device_name(&left, &table, "Other".to_owned());
        names.set_signal_name(&left, SignalKind::Button, ONE, &table, "Fire".to_owned());
        names.set_device_name(&right, &table, "Right".to_owned());

        assert_eq!(names.take_over(backup.clone(), &table), 1);

        assert_eq!(names.device_name(&left, &table), Some("Left"));
        assert_eq!(names.signal_name(&left, AXIS, ONE, &table), Some("Roll"));
        let button = names.signal_name(&left, SignalKind::Button, ONE, &table);
        assert_eq!(button, None);
        assert_eq!(
            names.device_name(&right, &table),
            Some("Right"),
            "it had none in the backup"
        );
        assert_eq!(names.all().len(), 3);

        // On another computer it is a device the user has not had there.
        let mut names = DeviceNames::default();
        assert_eq!(names.take_over(backup, &SignalTable::default()), 1);
        assert_eq!(names.all().len(), 1);
    }

    #[test]
    fn alike_devices_get_each_its_own_names_out_of_a_backup() {
        let (a, b) = (stick(None, "a"), stick(None, "b"));
        let table = table_of(&[&a, &b]);
        let mut names = DeviceNames::default();
        names.set_device_name(&a, &table, "Left".to_owned());
        names.set_device_name(&b, &table, "Right".to_owned());
        let backup = names.all().to_vec();

        // Only one of them was plugged in since.
        let table = table_of(&[&b]);
        let mut names = DeviceNames::default();
        names.devices_seen(&table);
        names.take_over(backup, &table);

        assert_eq!(names.device_name(&b, &table), Some("Right"));
        assert_eq!(names.device_name(&a, &table), Some("Left"));
        assert_eq!(names.all().len(), 2);
    }

    #[test]
    fn a_device_seen_is_saved_once_with_its_model() {
        let left = stick(Some("A1"), "a");
        let table = table_of(&[&left]);
        let mut names = DeviceNames::default();
        assert!(!names.knows(&left, &table));

        names.devices_seen(&table);

        let saved = names.take_changed().unwrap();
        assert_eq!((saved.len(), saved[0].model.as_str()), (1, "Stick"));
        assert!(names.knows(&left, &table));
        names.devices_seen(&table);
        assert_eq!(names.take_changed(), None, "nothing new");
    }

    #[test]
    fn alike_devices_on_new_paths_after_each_start_do_not_add_up() {
        let mut names = DeviceNames::default();
        for start in 0..4 {
            let (a, b) = (format!("a{start}"), format!("b{start}"));
            names.devices_seen(&table_of(&[&stick(None, &a), &stick(None, &b)]));
        }
        assert_eq!(names.devices.len(), 2);

        // One with a name is never given to another device.
        let (a, b) = (stick(None, "a3"), stick(None, "b3"));
        let table = table_of(&[&a, &b]);
        names.set_device_name(&a, &table, "Left".to_owned());
        names.set_device_name(&b, &table, "Right".to_owned());
        names.devices_seen(&table_of(&[&stick(None, "c"), &stick(None, "d")]));
        for (stick, name) in [(a, "Left"), (b, "Right")] {
            let kept = names.devices.iter().find(|entry| entry.device == stick);
            assert_eq!(kept.map(|entry| entry.name.as_str()), Some(name));
        }
    }

    #[test]
    fn a_stick_on_an_unknown_port_has_the_names_of_neither_until_the_user_says_so() {
        let (a, b, c) = (stick(None, "a"), stick(None, "b"), stick(None, "c"));
        let mut names = DeviceNames::default();
        let table = table_of(&[&a, &b]);
        names.set_device_name(&a, &table, "Left".to_owned());
        names.set_device_name(&b, &table, "Right".to_owned());

        let table = table_of(&[&c]);
        names.devices_seen(&table);
        assert_eq!(names.device_name(&c, &table), None);
        assert_eq!(names.device_name(&a, &table), Some("Left"));
        names.set_device_name(&b, &table, "Other".to_owned());
        assert_eq!(
            names.device_name(&b, &table),
            Some("Other"),
            "and is still b"
        );

        names.moved(&a, &c);
        assert_eq!(names.device_name(&c, &table), Some("Left"));
        names.set_device_name(&b, &table, "Right".to_owned());
        names.moved(&b, &c);
        assert_eq!(
            names.device_name(&c, &table),
            Some("Left"),
            "not written over"
        );
    }

    #[test]
    fn an_icon_is_kept_with_the_device() {
        let left = stick(Some("A1"), "a");
        let table = table_of(&[&left]);
        let mut names = DeviceNames::default();
        names.devices_seen(&table);
        assert_eq!(names.icon(&left, &table), None);
        names.set_icon(&left, &table, DeviceIcon::Pedals);
        let names = DeviceNames::new(names.take_changed().unwrap());
        assert_eq!(names.icon(&left, &table), Some(DeviceIcon::Pedals));
    }
}
