//! Signals and the events the input layer publishes (`docs/signals-and-synapses.md`, Signals).

use std::num::NonZeroU16;

use starvizion_model::{DeviceIdentity, SignalKind};

use crate::UnreadController;

/// A connected device, for as long as it stays connected. A replugged device gets a new key; its
/// [`DeviceIdentity`] is what finds it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceKey(u32);

impl DeviceKey {
    /// Keys come from the input layer as devices are added; making one elsewhere is for tests.
    pub fn new(raw: u32) -> DeviceKey {
        DeviceKey(raw)
    }
}

/// One numbered Signal on one device: "Device 2, Axis 6". Numbers start at 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SignalId {
    pub device: DeviceKey,
    pub kind: SignalKind,
    pub number: NonZeroU16,
}

/// A Signal's value: a button is on or off, an axis is a number from −1.0 to 1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SignalValue {
    Button(bool),
    Axis(f64),
}

/// A device as it was when it was added, with every Signal's current value.
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceInfo {
    pub key: DeviceKey,
    pub name: String,
    pub identity: DeviceIdentity,
    /// Axis 1..N, in order.
    pub axes: Vec<f64>,
    /// Button 1..N, in order: the device's own buttons, then four per hat (up, right, down, left).
    pub buttons: Vec<bool>,
}

/// What the input layer publishes. Only changes: a Signal that did not change sends nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum InputEvent {
    DeviceAdded(DeviceInfo),
    DeviceRemoved(DeviceKey),
    SignalChanged {
        signal: SignalId,
        value: SignalValue,
    },
    /// All the controllers that are attached and not read, now that they are others than before.
    UnreadControllers(Vec<UnreadController>),
}
