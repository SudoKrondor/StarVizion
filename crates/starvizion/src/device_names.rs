//! The user's names for devices and their Signals, keyed by device (D43). A Vizlet stores no Signal
//! name of its own, so a new name shows everywhere at once. They are saved in the database, all
//! together (D77).

use std::num::NonZeroU16;

use starvizion_model::{DeviceIdentity, DeviceNaming, Signal, SignalKind, SignalNaming};

use crate::signal_table::SignalTable;

#[derive(Default)]
pub struct DeviceNames {
    devices: Vec<DeviceNaming>,
    /// Counts the edits to the names, so a caller can tell they changed.
    revision: u64,
    /// The names changed since they were last handed over to be saved.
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

    /// Every name, if one changed since the last call: to be saved.
    pub fn take_changed(&mut self) -> Option<Vec<DeviceNaming>> {
        std::mem::take(&mut self.changed).then(|| self.devices.clone())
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
        signals.push(SignalNaming { kind, number, name });
        self.changed();
    }

    /// Changes whenever a device or Signal name is edited.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn changed(&mut self) {
        self.revision += 1;
        self.changed = true;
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
    fn entry_mut(&mut self, device: &DeviceIdentity, table: &SignalTable) -> &mut DeviceNaming {
        let entry = self.entry_of(device, table);
        let identity = table
            .tab_of(device)
            .map_or(device, |tab| &table.devices()[tab].identity);
        let index = entry.unwrap_or_else(|| {
            self.devices.push(DeviceNaming {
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
    fn a_title_uses_the_names_there_are() {
        let device = stick(Some("A1"), "a");
        let table = table_of(&[&device]);
        let signal = Signal {
            device: device.clone(),
            kind: AXIS,
            number: ONE,
        };
        let mut names = DeviceNames::default();
        assert_eq!(names.signal_title(&signal, &table), "Axis 1 (3344:83f4)");
        names.set_device_name(&device, &table, "Left".to_owned());
        assert_eq!(names.signal_title(&signal, &table), "Axis 1 (Left)");
        names.set_signal_name(&device, AXIS, ONE, &table, "Roll".to_owned());
        assert_eq!(names.signal_title(&signal, &table), "Roll (Left)");
    }
}
