//! Every device seen this session and its Signals' current values, as the devices'
//! nodes show them. Filled from the input layer's events at the start of each frame. Plain data, so the
//! rules are tested without a device.

use std::collections::HashMap;
use std::num::NonZeroU16;

use starvizion_input::{
    DeviceInfo, DeviceKey, InputEvent, SignalKind, SignalValue, UnreadController,
};
use starvizion_model::{DeviceIdentity, PluginNode, Signal};

/// One device. It stays when the device is unplugged, so a replugged device comes back to it.
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceEntry {
    pub identity: DeviceIdentity,
    pub name: String,
    /// The device while it is connected; `None` while it is missing.
    key: Option<DeviceKey>,
    /// The ports it was on before, this session.
    earlier_ports: Vec<String>,
    pub axes: Vec<f64>,
    pub buttons: Vec<bool>,
}

impl DeviceEntry {
    pub fn is_connected(&self) -> bool {
        self.key.is_some()
    }
}

/// Which port a device must be on to be the one a Vizlet or a name was stored for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnPort {
    /// Any: there is no other device it could be mistaken for.
    Any,
    /// Its own: only the port tells it from another one alike.
    Own,
}

/// The devices in tab order: the order they first appeared this session.
#[derive(Debug, Default)]
pub struct SignalTable {
    devices: Vec<DeviceEntry>,
    /// Counts the devices added and removed, so a caller can tell the device list changed.
    revision: u64,
    unread: Vec<UnreadController>,
}

impl SignalTable {
    pub fn devices(&self) -> &[DeviceEntry] {
        &self.devices
    }

    /// The controllers attached now that Linux does not show to StarVizion. None is in `devices`.
    pub fn unread(&self) -> &[UnreadController] {
        &self.unread
    }

    /// Changes whenever a device is added or removed; Signal values do not change it.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The tab of the device a Signal was taken from: of the devices this identity matches (same
    /// vendor, product and serial), the one on the same port. On any port, else the one that was
    /// on it this session, else the first.
    pub fn tab_of(&self, identity: &DeviceIdentity, port: OnPort) -> Option<usize> {
        let find = |is_it: &dyn Fn(&DeviceEntry) -> bool| {
            let mut devices = self.devices.iter();
            devices.position(|device| identity.matches(&device.identity) && is_it(device))
        };
        let own = find(&|device| device.identity.path() == identity.path());
        if port == OnPort::Own {
            return own;
        }
        let was_on = |device: &DeviceEntry| {
            let mut ports = device.earlier_ports.iter();
            ports.any(|port| port == identity.path())
        };
        own.or_else(|| find(&was_on)).or_else(|| find(&|_| true))
    }

    /// A Signal's current value: the last one known while its device is missing, `None` if the
    /// device was never seen this session or has no such Signal.
    pub fn value(
        &self,
        (identity, port): (&DeviceIdentity, OnPort),
        kind: SignalKind,
        number: NonZeroU16,
    ) -> Option<SignalValue> {
        let device = &self.devices[self.tab_of(identity, port)?];
        let index = usize::from(number.get()) - 1;
        match kind {
            SignalKind::Axis => device.axes.get(index).copied().map(SignalValue::Axis),
            SignalKind::Button => device.buttons.get(index).copied().map(SignalValue::Button),
        }
    }

    pub fn apply(&mut self, event: InputEvent) {
        match event {
            InputEvent::DeviceAdded(info) => {
                self.revision += 1;
                self.add(info);
            }
            InputEvent::DeviceRemoved(key) => {
                self.revision += 1;
                if let Some(device) = self.connected_mut(key) {
                    device.key = None;
                }
            }
            InputEvent::SignalChanged { signal, value } => {
                if let Some(device) = self.connected_mut(signal.device) {
                    set_value(device, signal.kind, signal.number, value);
                }
            }
            InputEvent::UnreadControllers(unread) => self.unread = unread,
        }
    }

    /// A device that matches a missing tab takes that tab back; otherwise it gets a new one.
    fn add(&mut self, info: DeviceInfo) {
        let mut entry = DeviceEntry {
            key: Some(info.key),
            earlier_ports: Vec::new(),
            identity: info.identity,
            name: info.name,
            axes: info.axes,
            buttons: info.buttons,
        };
        match self.missing_tab_for(&entry.identity) {
            Some(index) => {
                let before = &mut self.devices[index];
                entry.earlier_ports = std::mem::take(&mut before.earlier_ports);
                if before.identity.path() != entry.identity.path() {
                    entry.earlier_ports.push(before.identity.path().to_owned());
                }
                *before = entry;
            }
            None => self.devices.push(entry),
        }
    }

    /// The missing tab with exactly this identity, else the first missing tab whose identity
    /// finds this device (same vendor, product and serial; the path may have changed).
    fn missing_tab_for(&self, identity: &DeviceIdentity) -> Option<usize> {
        let missing = || {
            self.devices
                .iter()
                .enumerate()
                .filter(|(_, device)| !device.is_connected())
        };
        let exact = missing().find(|(_, device)| device.identity == *identity);
        exact
            .or_else(|| {
                missing().find(|(_, device)| {
                    device
                        .identity
                        .find_in(std::slice::from_ref(identity))
                        .is_some()
                })
            })
            .map(|(index, _)| index)
    }

    fn connected_mut(&mut self, key: DeviceKey) -> Option<&mut DeviceEntry> {
        self.devices
            .iter_mut()
            .find(|device| device.key == Some(key))
    }
}

/// The Signals held at a value in Try it, in one Synapse's editor (Refactor 25c), and the Signals and triggers held
/// for the pictures of WHEN PRESSED. What is previewed reads them before the devices' and the plugins' own, which are
/// left as they are.
#[derive(Debug, Default)]
pub struct TriedSignals {
    signals: HashMap<Signal, SignalValue>,
    /// Each trigger held, by its plugin's node and its item (D104). A handful at most.
    triggers: Vec<(PluginNode, String, bool)>,
}

impl TriedSignals {
    pub fn hold(&mut self, signal: Signal, value: SignalValue) {
        self.signals.insert(signal, value);
    }

    /// Holds the trigger `item` of the plugin's `node` on or off.
    pub fn hold_trigger(&mut self, node: &PluginNode, item: &str, on: bool) {
        let mut held = self.triggers.iter_mut();
        match held.find(|(of, held, _)| held == item && of == node) {
            Some((_, _, held)) => *held = on,
            None => self.triggers.push((node.clone(), item.to_owned(), on)),
        }
    }

    /// Whether the trigger `item` of the plugin's `node` is held on, or off; `None` if it is not held.
    pub fn trigger(&self, node: &PluginNode, item: &str) -> Option<bool> {
        let mut held = self.triggers.iter();
        let (_, _, on) = held.find(|(of, held, _)| held == item && of == node)?;
        Some(*on)
    }

    pub fn value(&self, signal: &Signal) -> Option<SignalValue> {
        self.signals.get(signal).copied()
    }

    pub fn is_empty(&self) -> bool {
        self.signals.is_empty() && self.triggers.is_empty()
    }

    /// Lets every Signal be what its device says again.
    pub fn let_go(&mut self) {
        self.signals.clear();
        self.triggers.clear();
    }
}

/// The input layer only sends numbers the device reported when it was added, so a number out of
/// range is a bug there, not device data; it is ignored rather than crashing the editor.
fn set_value(device: &mut DeviceEntry, kind: SignalKind, number: NonZeroU16, value: SignalValue) {
    let index = usize::from(number.get()) - 1;
    match (kind, value) {
        (SignalKind::Axis, SignalValue::Axis(value)) => {
            if let Some(axis) = device.axes.get_mut(index) {
                *axis = value;
            }
        }
        (SignalKind::Button, SignalValue::Button(pressed)) => {
            if let Some(button) = device.buttons.get_mut(index) {
                *button = pressed;
            }
        }
        (kind, value) => tracing::warn!(?kind, ?value, "a Signal value of the wrong kind"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use starvizion_input::SignalId;

    fn identity(path: &str) -> DeviceIdentity {
        DeviceIdentity::new(0x231d, 0x0200, None, path)
    }

    fn added(key: DeviceKey, path: &str) -> InputEvent {
        InputEvent::DeviceAdded(DeviceInfo {
            key,
            name: "Stick".to_owned(),
            identity: identity(path),
            axes: vec![0.0, 0.0],
            buttons: vec![false; 3],
        })
    }

    fn changed(key: DeviceKey, kind: SignalKind, number: u16, value: SignalValue) -> InputEvent {
        InputEvent::SignalChanged {
            signal: SignalId {
                device: key,
                kind,
                number: NonZeroU16::new(number).unwrap(),
            },
            value,
        }
    }

    fn table_with(events: impl IntoIterator<Item = InputEvent>) -> SignalTable {
        let mut table = SignalTable::default();
        events.into_iter().for_each(|event| table.apply(event));
        table
    }

    fn keys() -> (DeviceKey, DeviceKey, DeviceKey) {
        (DeviceKey::new(1), DeviceKey::new(2), DeviceKey::new(3))
    }

    #[test]
    fn devices_get_tabs_in_the_order_they_appear() {
        let (a, b, _) = keys();
        let table = table_with([added(a, "/dev/input/event5"), added(b, "/dev/input/event6")]);
        let paths: Vec<_> = table.devices().iter().map(|d| d.identity.path()).collect();
        assert_eq!(paths, ["/dev/input/event5", "/dev/input/event6"]);
    }

    #[test]
    fn a_change_updates_its_signal() {
        let (a, _, _) = keys();
        let table = table_with([
            added(a, "/dev/input/event5"),
            changed(a, SignalKind::Axis, 2, SignalValue::Axis(-0.5)),
            changed(a, SignalKind::Button, 3, SignalValue::Button(true)),
        ]);
        assert_eq!(table.devices()[0].axes, [0.0, -0.5]);
        assert_eq!(table.devices()[0].buttons, [false, false, true]);
    }

    #[test]
    fn a_removed_device_keeps_its_tab_as_missing() {
        let (a, _, _) = keys();
        let table = table_with([added(a, "/dev/input/event5"), InputEvent::DeviceRemoved(a)]);
        assert_eq!(table.devices().len(), 1);
        assert!(!table.devices()[0].is_connected());
    }

    #[test]
    fn a_replugged_device_returns_to_its_tab_and_new_key() {
        let (a, b, c) = keys();
        let table = table_with([
            added(a, "/dev/input/event5"),
            added(b, "/dev/input/event6"),
            InputEvent::DeviceRemoved(a),
            added(c, "/dev/input/event5"),
            changed(c, SignalKind::Axis, 1, SignalValue::Axis(1.0)),
        ]);
        assert_eq!(table.devices().len(), 2);
        assert!(table.devices()[0].is_connected());
        assert_eq!(table.devices()[0].axes, [1.0, 0.0]);
    }

    #[test]
    fn a_lone_device_on_another_port_returns_to_its_tab() {
        let (a, b, _) = keys();
        let table = table_with([
            added(a, "/dev/input/event5"),
            InputEvent::DeviceRemoved(a),
            added(b, "/dev/input/event9"),
        ]);
        assert_eq!(table.devices().len(), 1);
        assert_eq!(table.devices()[0].identity.path(), "/dev/input/event9");
    }

    #[test]
    fn an_identical_device_still_connected_does_not_take_a_tab() {
        let (a, b, _) = keys();
        let table = table_with([added(a, "/dev/input/event5"), added(b, "/dev/input/event9")]);
        assert_eq!(table.devices().len(), 2);
    }

    #[test]
    fn a_signal_value_is_found_by_identity_even_after_a_port_change() {
        let (a, b, _) = keys();
        let number = |n| NonZeroU16::new(n).unwrap();
        let table = table_with([
            added(a, "/dev/input/event5"),
            InputEvent::DeviceRemoved(a),
            added(b, "/dev/input/event9"),
            changed(b, SignalKind::Axis, 2, SignalValue::Axis(-0.5)),
            changed(b, SignalKind::Button, 3, SignalValue::Button(true)),
        ]);
        let taken_before = identity("/dev/input/event5");
        assert_eq!(
            table.value((&taken_before, OnPort::Any), SignalKind::Axis, number(2)),
            Some(SignalValue::Axis(-0.5))
        );
        assert_eq!(
            table.value((&taken_before, OnPort::Any), SignalKind::Button, number(3)),
            Some(SignalValue::Button(true))
        );
        assert_eq!(
            table.value((&taken_before, OnPort::Any), SignalKind::Axis, number(9)),
            None
        );
        let unknown = DeviceIdentity::new(0x044f, 0xb10a, None, "/dev/input/event5");
        let unknown = (&unknown, OnPort::Any);
        assert_eq!(table.value(unknown, SignalKind::Axis, number(1)), None);
    }

    #[test]
    fn a_signal_stored_without_a_serial_finds_its_stick_among_two_alike() {
        let (a, b, _) = keys();
        let mut table = SignalTable::default();
        for (key, serial, path) in [(a, "B2", "right"), (b, "A1", "left")] {
            table.apply(InputEvent::DeviceAdded(DeviceInfo {
                key,
                name: "Stick".to_owned(),
                identity: DeviceIdentity::new(0x231d, 0x0200, Some(serial), path),
                axes: vec![0.0],
                buttons: Vec::new(),
            }));
        }
        assert_eq!(table.tab_of(&identity("left"), OnPort::Any), Some(1));
        assert_eq!(table.tab_of(&identity("right"), OnPort::Any), Some(0));
    }

    #[test]
    fn a_stick_told_by_its_port_is_never_found_on_another_one() {
        let (a, b, c) = keys();
        let mut table = table_with([added(b, "right")]);
        assert_eq!(table.tab_of(&identity("right"), OnPort::Own), Some(0));
        assert_eq!(table.tab_of(&identity("left"), OnPort::Own), None);
        assert_eq!(table.tab_of(&identity("left"), OnPort::Any), Some(0));

        // The left one comes, goes, and is back on a third port: only a lone one follows it.
        table.apply(added(a, "left"));
        table.apply(InputEvent::DeviceRemoved(a));
        assert_eq!(table.tab_of(&identity("left"), OnPort::Any), Some(1));
        table.apply(added(c, "third"));
        assert_eq!(table.tab_of(&identity("left"), OnPort::Any), Some(1));
        assert_eq!(table.tab_of(&identity("left"), OnPort::Own), None);
    }

    #[test]
    fn sticks_with_serials_never_swap_whatever_port_they_are_on() {
        let stick = |serial, path| DeviceIdentity::new(0x231d, 0x0200, Some(serial), path);
        let mut table = SignalTable::default();
        for (key, identity) in [(1, stick("B2", "left")), (2, stick("A1", "right"))] {
            table.apply(InputEvent::DeviceAdded(DeviceInfo {
                key: DeviceKey::new(key),
                name: "Stick".to_owned(),
                identity,
                axes: vec![0.0],
                buttons: Vec::new(),
            }));
        }
        assert_eq!(table.tab_of(&stick("A1", "left"), OnPort::Any), Some(1));
        assert_eq!(table.tab_of(&stick("B2", "right"), OnPort::Any), Some(0));
        assert_eq!(table.tab_of(&stick("C3", "left"), OnPort::Any), None);
    }

    #[test]
    fn changes_from_a_removed_device_are_ignored() {
        let (a, _, _) = keys();
        let table = table_with([
            added(a, "/dev/input/event5"),
            InputEvent::DeviceRemoved(a),
            changed(a, SignalKind::Axis, 1, SignalValue::Axis(1.0)),
        ]);
        assert_eq!(table.devices()[0].axes, [0.0, 0.0]);
    }
}
