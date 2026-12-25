//! The user's own names for a device and its Signals. They belong to the device, so every Vizlet
//! shows them (D43).

use std::num::NonZeroU16;

use crate::{DeviceIdentity, SignalKind};

/// One device's names. A blank name is no name. Two devices can each have a Signal of the same
/// name (D64).
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceNaming {
    pub device: DeviceIdentity,
    pub name: String,
    pub signals: Vec<SignalNaming>,
}

/// The name of one Signal. A hat's four directions are buttons, as everywhere else.
#[derive(Debug, Clone, PartialEq)]
pub struct SignalNaming {
    pub kind: SignalKind,
    pub number: NonZeroU16,
    pub name: String,
}
