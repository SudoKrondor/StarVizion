//! A Signal as a Vizlet's graph stores it: which device, which kind, which number
//! (`docs/signals-and-synapses.md`, Signals).

use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

use crate::DeviceIdentity;

/// The two kinds of controller Signal. Lives here, not in `input`, so a Vizlet file can store it
/// (as with [`DeviceIdentity`], D25).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalKind {
    /// On or off.
    Button,
    /// A number from −1.0 to 1.0.
    Axis,
}

/// One numbered Signal on one device, "Axis 6 of this stick", found again after a replug or a
/// restart by the device's identity. Numbers start at 1.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Signal {
    pub device: DeviceIdentity,
    pub kind: SignalKind,
    pub number: NonZeroU16,
}
