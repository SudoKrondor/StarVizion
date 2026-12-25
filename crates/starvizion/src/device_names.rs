//! Every device the user has had, with the names and the icon given to it (D43, D64). A device has
//! one set of them, so a new name shows everywhere at once. They are saved in the database, all
//! together (D77).

use std::num::NonZeroU16;

use starvizion_model::{
    DeviceIcon, DeviceIdentity, DeviceNaming, DeviceNode, SignalKind, SignalNaming,
};

use crate::signal_table::SignalTable;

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

    /// Takes in a device that is not known here with the names its node was saved with, so that
    /// giving it one new name does not lose the others.
    pub fn adopt(&mut self, node: &DeviceNode, table: &SignalTable) {
        if self.knows(&node.device, table) {
            return;
        }
        self.devices.push(DeviceNaming {
            device: node.device.clone(),
            model: node.model.clone(),
            icon: None,
            name: node.name.clone(),
            signals: node.signals.clone(),
        });
        self.changed();
    }

    /// An entry that can be `device`, that the user gave nothing, and that no device seen this
    /// session has.
    fn unused_entry(&self, device: &DeviceIdentity, table: &SignalTable) -> Option<usize> {
        self.devices.iter().position(|entry| {
            let is_plain = given(&entry.name).is_none()
                && entry.icon.is_none()
                && entry.signals.iter().all(|s| given(&s.name).is_none());
            let mut seen = table.devices().iter();
            is_plain
                && entry.device.matches(device)
                && !seen.any(|seen| seen.identity == entry.device)
        })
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
