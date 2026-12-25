//! The user's own names for a device and its Signals. They belong to the device, so every Vizlet
//! shows them (D43).

use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

use crate::{DeviceIdentity, SignalKind};

/// One device the user has had, and the names given on it. A blank name is no name. Two devices can each have a Signal of the same
/// name (D64).
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceNaming {
    pub device: DeviceIdentity,
    /// What the device calls itself.
    pub model: String,
    /// The icon the user picked; `None` while StarVizion guesses it.
    pub icon: Option<DeviceIcon>,
    pub name: String,
    pub signals: Vec<SignalNaming>,
}

/// The name of one Signal. A hat's four directions are buttons, as everywhere else.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SignalNaming {
    pub kind: SignalKind,
    pub number: NonZeroU16,
    pub name: String,
}

/// The picture a device is shown with, until there is a real set of icons (D61).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceIcon {
    LeftStick,
    RightStick,
    Throttle,
    Pedals,
    Wheel,
    Gamepad,
    ButtonBox,
    /// A device of no kind StarVizion knows.
    Other,
}
