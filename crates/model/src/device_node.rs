//! A device on the graph: one node, its Signals the pull-offs on it (D64).

use std::collections::BTreeSet;
use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

use crate::{DeviceIdentity, ReplacementId, SignalKind, SignalNaming};

/// How many buttons fold together on a device's node (D64).
pub const BUTTONS_IN_A_GROUP: u16 = 8;

/// What a graph keeps of a device. The names, the model and the counts are the ones last known, so
/// the node can show them without the device; while the device is known, its own names win.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DeviceNode {
    pub device: DeviceIdentity,
    /// What the device calls itself.
    pub model: String,
    /// The user's name for it, blank when it has none.
    pub name: String,
    pub axes: u16,
    /// Its own buttons, then four for each hat.
    pub buttons: u16,
    /// The user's names of the Signals that have a wire.
    pub signals: Vec<SignalNaming>,
    /// Only the Signals with a wire are shown.
    pub in_use_only: bool,
    /// The groups of buttons that are open; group 0 is buttons 1 to 8.
    pub open_groups: BTreeSet<u16>,
    /// The devices it had before ([`crate::Graph::replacement`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement: Option<ReplacementId>,
}

impl DeviceNode {
    /// A device as it is first put on a graph: its first group of buttons open.
    pub fn new(device: DeviceIdentity, model: &str, axes: u16, buttons: u16) -> DeviceNode {
        DeviceNode {
            device,
            model: model.to_owned(),
            name: String::new(),
            axes,
            buttons,
            signals: Vec::new(),
            in_use_only: false,
            open_groups: BTreeSet::from([0]),
            replacement: None,
        }
    }

    /// The user's name for one of its Signals in use, as last known.
    pub fn signal_name(&self, kind: SignalKind, number: NonZeroU16) -> Option<&str> {
        let mut signals = self.signals.iter();
        let found = signals.find(|signal| (signal.kind, signal.number) == (kind, number))?;
        Some(&found.name)
    }

    /// Folds an open group of buttons, or opens a folded one.
    pub fn toggle_group(&mut self, group: u16) {
        if !self.open_groups.remove(&group) {
            self.open_groups.insert(group);
        }
    }
}

/// The group a button folds with.
pub fn button_group(number: NonZeroU16) -> u16 {
    (number.get() - 1) / BUTTONS_IN_A_GROUP
}
