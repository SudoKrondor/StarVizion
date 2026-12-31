//! Another device in the place of the one a Vizlet was made with (D65). The wires stay as they
//! are, from an old Signal each, and which Signal does its job now is kept once, for every node of
//! the device in the graph. So a changed match changes one entry and no wire, and the first
//! device put back finds every wire where it was.

use std::collections::BTreeSet;
use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

use crate::{
    DeviceIdentity, DeviceNode, Endpoint, Graph, NodeId, NodeKind, Port, Section, SignalKind,
    SignalNaming,
};

/// The nodes of one device in a graph that another device took the place of, all together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ReplacementId(pub(crate) u32);

/// An old Signal's id within its [`Replacement`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OldSignalId(pub(crate) u32);

/// What some nodes of a graph keep of the devices they had before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replacement {
    pub(crate) id: ReplacementId,
    /// The one the Vizlet was made with first. Each has at least one Signal.
    pub(crate) devices: Vec<FormerDevice>,
}

/// A device another one took the place of, as last known.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormerDevice {
    pub device: DeviceIdentity,
    pub model: String,
    pub name: String,
    pub axes: u16,
    pub buttons: u16,
    /// Its Signals that had a wire.
    pub signals: Vec<OldSignal>,
}

/// One Signal of a former device, and what does its job now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OldSignal {
    pub id: OldSignalId,
    pub kind: SignalKind,
    pub number: NonZeroU16,
    /// The user's name for it then, blank when it had none.
    pub name: String,
    /// The number of the Signal of the device there now, of the same kind; `None` while it is
    /// still to match, and it counts as 0 or off.
    pub now: Option<NonZeroU16>,
}

impl Replacement {
    pub fn devices(&self) -> &[FormerDevice] {
        &self.devices
    }

    /// Every old Signal with the device it is of, the first device's first.
    pub fn signals(&self) -> impl Iterator<Item = (&FormerDevice, &OldSignal)> {
        let devices = self.devices.iter();
        devices.flat_map(|device| device.signals.iter().map(move |signal| (device, signal)))
    }

    fn signals_mut(&mut self) -> impl Iterator<Item = &mut OldSignal> {
        let devices = self.devices.iter_mut();
        devices.flat_map(|device| device.signals.iter_mut())
    }

    /// Matches every old Signal again: with the Signal of the same kind and number, where `to`
    /// has it and nothing in `taken` or before it in the list does.
    fn match_same_numbers(&mut self, to: &DeviceNode, mut taken: BTreeSet<(bool, NonZeroU16)>) {
        for signal in self.signals_mut() {
            let is_axis = signal.kind == SignalKind::Axis;
            let count = if is_axis { to.axes } else { to.buttons };
            let is_free = signal.number.get() <= count && taken.insert((is_axis, signal.number));
            signal.now = is_free.then_some(signal.number);
        }
    }
}

impl FormerDevice {
    /// Its node as it was, to put it back.
    pub fn node(&self) -> DeviceNode {
        let mut node = DeviceNode::new(self.device.clone(), &self.model, self.axes, self.buttons);
        node.name.clone_from(&self.name);
        let named = self.signals.iter().filter(|signal| !signal.name.is_empty());
        let naming = named.map(|signal| SignalNaming {
            kind: signal.kind,
            number: signal.number,
            name: signal.name.clone(),
        });
        node.signals = naming.collect();
        node
    }
}

impl Graph {
    /// The device at `node`; `None` for another kind of node.
    pub fn device(&self, node: NodeId) -> Option<&DeviceNode> {
        match &self.node(node)?.kind {
            NodeKind::Device(device) => Some(device),
            _ => None,
        }
    }

    /// The different devices on this graph.
    pub fn device_identities(&self) -> Vec<DeviceIdentity> {
        let mut identities = Vec::new();
        for node in self.nodes() {
            if let NodeKind::Device(node) = &node.kind
                && !identities.contains(&node.device)
            {
                identities.push(node.device.clone());
            }
        }
        identities
    }

    /// The nodes that change together with the one at `node`: those of the same device, with the
    /// same devices before it. A choice counts for the device in the whole Vizlet (Alan,
    /// 2026-12-25).
    pub fn nodes_alike(&self, node: NodeId) -> Vec<NodeId> {
        let Some(device) = self.device(node) else {
            return Vec::new();
        };
        let is_alike = |other: &DeviceNode| match device.replacement {
            Some(_) => other.replacement == device.replacement,
            None => other.replacement.is_none() && other.device == device.device,
        };
        let nodes = self.nodes().iter();
        nodes
            .filter(|node| matches!(&node.kind, NodeKind::Device(other) if is_alike(other)))
            .map(|node| node.id)
            .collect()
    }

    /// What the device at `node` took the place of; `None` for one the Vizlet was made with.
    pub fn replacement(&self, node: NodeId) -> Option<&Replacement> {
        let id = self.device(node)?.replacement?;
        self.replacements.iter().find(|found| found.id == id)
    }

    /// The old Signal the output `from` is, with the device it is of.
    pub fn old_signal(&self, from: Endpoint) -> Option<(&FormerDevice, &OldSignal)> {
        let Port::Old(id) = from.port else {
            return None;
        };
        let mut signals = self.replacement(from.node)?.signals();
        signals.find(|(_, signal)| signal.id == id)
    }

    /// `from` as the Signal of the device there now that does its job. An old Signal still to
    /// match, and any other output, is itself.
    pub fn current(&self, from: Endpoint) -> Endpoint {
        let port = self
            .old_signal(from)
            .and_then(|(_, signal)| Some(Port::Signal(signal.kind, signal.now?)))
            .unwrap_or(from.port);
        Endpoint { port, ..from }
    }

    /// The old Signals of the nodes alike `node` that have a wire: a line each in Match Signals.
    pub fn lines_to_match(&self, node: NodeId) -> Vec<(&FormerDevice, &OldSignal)> {
        let Some(replacement) = self.replacement(node) else {
            return Vec::new();
        };
        let nodes = self.nodes_alike(node);
        let signals = replacement.signals();
        signals
            .filter(|(_, signal)| {
                let port = Port::Old(signal.id);
                let mut wires = self.wires().iter();
                wires.any(|wire| wire.from.port == port && nodes.contains(&wire.from.node))
            })
            .collect()
    }

    /// Puts the device `to` in the place of the one at `node`, on every node alike. Each wire
    /// keeps the Signal it was made with: a Signal of the same kind and number does its job where
    /// `to` has one, and the others are still to match. `to` one of the devices before puts that
    /// one's wires back. Returns the nodes changed, none if `to` is there already.
    pub fn change_device(&mut self, node: NodeId, to: &DeviceNode) -> Vec<NodeId> {
        let Some(before) = self.device(node).cloned() else {
            return Vec::new();
        };
        if before.device.is_same_device(&to.device) {
            return Vec::new();
        }
        let nodes = self.nodes_alike(node);
        self.drop_unused_old_signals(node);
        let mut replacement = self.take_replacement(before.replacement);
        self.keep_former(&nodes, &before, &mut replacement);
        let mut names = to.signals.clone();
        let mut taken = BTreeSet::new();
        let mut devices = replacement.devices.iter();
        if let Some(index) = devices.position(|former| former.device.is_same_device(&to.device)) {
            let back = replacement.devices.remove(index);
            names = back.node().signals;
            for signal in &back.signals {
                let own = Port::Signal(signal.kind, signal.number);
                self.move_wires(&nodes, Port::Old(signal.id), own);
                taken.insert((signal.kind == SignalKind::Axis, signal.number));
            }
        }
        replacement.match_same_numbers(to, taken);
        let id = (!replacement.devices.is_empty()).then_some(replacement.id);
        if id.is_some() {
            self.replacements.push(replacement);
        }
        for &node in &nodes {
            self.put_device(node, to, &names, id);
        }
        nodes
    }

    /// Makes the Signal numbered `now` of the device at `node` do the job of the old Signal `id`.
    /// If it does another one's, the two trade. `None` leaves it to match. Returns whether
    /// anything changed.
    pub fn set_match(&mut self, node: NodeId, id: OldSignalId, now: Option<NonZeroU16>) -> bool {
        // WHY: an old Signal without a wire has no line, so nothing would show the trade.
        self.drop_unused_old_signals(node);
        let Some(replacement) = self.device(node).and_then(|device| device.replacement) else {
            return false;
        };
        let mut replacements = self.replacements.iter_mut();
        let Some(replacement) = replacements.find(|found| found.id == replacement) else {
            return false;
        };
        let Some((_, signal)) = replacement.signals().find(|(_, signal)| signal.id == id) else {
            return false;
        };
        let (kind, was) = (signal.kind, signal.now);
        if was == now {
            return false;
        }
        for signal in replacement.signals_mut() {
            if signal.id == id {
                signal.now = now;
            } else if now.is_some() && signal.kind == kind && signal.now == now {
                signal.now = was;
            }
        }
        true
    }

    /// Moves every wire of the Signal `port` of the device at `node`, on every node alike, to the
    /// output `to`. The nodes that have no wire left are returned.
    pub fn take_over(&mut self, node: NodeId, port: Port, to: Endpoint) -> Vec<NodeId> {
        let nodes = self.nodes_alike(node);
        for wire in &mut self.wires {
            if wire.from.port == port && nodes.contains(&wire.from.node) {
                wire.from = to;
            }
        }
        self.drop_unused_old_signals(node);
        let has_wire = |node: &NodeId| self.wires.iter().any(|wire| wire.from.node == *node);
        nodes.into_iter().filter(|node| !has_wire(node)).collect()
    }

    /// Leaves out what tells a device from others of its model, its serial and its port, also of those it had before. In
    /// place of the port each gets a number, so two alike ones stay two (D78).
    pub(crate) fn forget_which_devices(&mut self) {
        let mut seen: Vec<DeviceIdentity> = Vec::new();
        let mut forget = |device: &mut DeviceIdentity| {
            let place = seen.iter().position(|other| other == device);
            let place = place.unwrap_or_else(|| {
                seen.push(device.clone());
                seen.len() - 1
            });
            let number = format!("device {}", place + 1);
            *device = DeviceIdentity::new(device.vendor_id(), device.product_id(), None, &number);
        };
        for node in &mut self.nodes {
            if let NodeKind::Device(node) = &mut node.kind {
                forget(&mut node.device);
            }
        }
        for replacement in &mut self.replacements {
            for former in &mut replacement.devices {
                forget(&mut former.device);
            }
        }
    }

    /// The device `from` is the one known as `to` now, on another port: its nodes say so. Returns
    /// whether the graph has it.
    pub fn device_moved(&mut self, from: &DeviceIdentity, to: &DeviceIdentity) -> bool {
        let mut found = false;
        for node in &mut self.nodes {
            if let NodeKind::Device(node) = &mut node.kind
                && node.device == *from
            {
                node.device.clone_from(to);
                found = true;
            }
        }
        found
    }

    /// `device`, copied from the graph `from`, as it goes on this one: with the devices it had before,
    /// which this graph gets too. If a node here is the same device with the same ones before it, they
    /// are matched together (D65).
    pub fn with_former_of(&mut self, from: &Graph, device: &DeviceNode) -> DeviceNode {
        let mut device = device.clone();
        let mut theirs = from.replacements.iter();
        let Some(former) = theirs.find(|found| Some(found.id) == device.replacement) else {
            device.replacement = None;
            return device;
        };
        let has_it = |id| {
            let mut nodes = self.nodes.iter();
            nodes.any(|node| {
                matches!(&node.kind, NodeKind::Device(node)
                    if node.replacement == Some(id) && node.device == device.device)
            })
        };
        let mut ours = self.replacements.iter();
        let same = ours.find(|found| found.devices == former.devices && has_it(found.id));
        let id = same.map(|same| same.id).unwrap_or_else(|| {
            let mut copy = self.take_replacement(None);
            copy.devices.clone_from(&former.devices);
            let id = copy.id;
            self.replacements.push(copy);
            id
        });
        device.replacement = Some(id);
        device
    }

    /// Forgets the old devices no node of this graph has any more.
    pub(crate) fn drop_unused_replacement(&mut self, id: ReplacementId) {
        let mut nodes = self.nodes.iter();
        let is_used = nodes.any(
            |node| matches!(&node.kind, NodeKind::Device(node) if node.replacement == Some(id)),
        );
        if !is_used {
            self.replacements.retain(|found| found.id != id);
        }
    }

    /// The replacement `id`, out of the graph to be changed, or a new one.
    fn take_replacement(&mut self, id: Option<ReplacementId>) -> Replacement {
        let mut replacements = self.replacements.iter();
        if let Some(index) = replacements.position(|found| Some(found.id) == id) {
            return self.replacements.remove(index);
        }
        let last = self.replacements.iter().map(|found| found.id.0).max();
        Replacement {
            id: ReplacementId(last.map_or(0, |last| last + 1)),
            devices: Vec::new(),
        }
    }

    /// Adds the device `before`, now on `nodes`, to `replacement` with its Signals that have a
    /// wire, and lets those wires come from there.
    fn keep_former(
        &mut self,
        nodes: &[NodeId],
        before: &DeviceNode,
        replacement: &mut Replacement,
    ) {
        let own = self.wires.iter().filter_map(|wire| match wire.from.port {
            Port::Signal(kind, number) if nodes.contains(&wire.from.node) => Some((kind, number)),
            _ => None,
        });
        let own = in_order(own.collect());
        if own.is_empty() {
            return;
        }
        let last = replacement.signals().map(|(_, signal)| signal.id.0).max();
        let ids = (last.map_or(0, |last| last + 1)..).map(OldSignalId);
        let mut signals = Vec::new();
        for ((kind, number), id) in own.into_iter().zip(ids) {
            self.move_wires(nodes, Port::Signal(kind, number), Port::Old(id));
            signals.push(OldSignal {
                id,
                kind,
                number,
                name: before.signal_name(kind, number).unwrap_or_default().into(),
                now: None,
            });
        }
        replacement.devices.push(FormerDevice {
            device: before.device.clone(),
            model: before.model.clone(),
            name: before.name.clone(),
            axes: before.axes,
            buttons: before.buttons,
            signals,
        });
    }

    fn move_wires(&mut self, nodes: &[NodeId], port: Port, to: Port) {
        for wire in &mut self.wires {
            if wire.from.port == port && nodes.contains(&wire.from.node) {
                wire.from.port = to;
            }
        }
    }

    /// Lets `node` be the device `to`, shown as it was, with Match Signals open.
    fn put_device(
        &mut self,
        node: NodeId,
        to: &DeviceNode,
        names: &[SignalNaming],
        replacement: Option<ReplacementId>,
    ) {
        let mut nodes = self.nodes.iter_mut();
        let Some(node) = nodes.find(|found| found.id == node) else {
            return;
        };
        node.folded.remove(&Section::MatchSignals);
        if let NodeKind::Device(device) = &mut node.kind {
            *device = DeviceNode {
                device: to.device.clone(),
                model: to.model.clone(),
                name: to.name.clone(),
                axes: to.axes,
                buttons: to.buttons,
                signals: names.to_vec(),
                in_use_only: device.in_use_only,
                open_groups: std::mem::take(&mut device.open_groups),
                replacement,
            };
        }
    }

    /// Forgets the old Signals of the device at `node` whose last wire was taken off.
    fn drop_unused_old_signals(&mut self, node: NodeId) {
        let used: Vec<OldSignalId> = self
            .lines_to_match(node)
            .iter()
            .map(|(_, signal)| signal.id)
            .collect();
        let Some(id) = self.device(node).and_then(|device| device.replacement) else {
            return;
        };
        let nodes = self.nodes_alike(node);
        let mut replacements = self.replacements.iter_mut();
        if let Some(replacement) = replacements.find(|found| found.id == id) {
            for device in &mut replacement.devices {
                device.signals.retain(|signal| used.contains(&signal.id));
            }
            let devices = &mut replacement.devices;
            devices.retain(|device| !device.signals.is_empty());
            if !devices.is_empty() {
                return;
            }
        }
        for node in nodes {
            if let Some(device) = self.device_mut(node) {
                device.replacement = None;
            }
        }
        self.drop_unused_replacement(id);
    }
}

/// `signals` once each: the axes, then the buttons, by number.
pub(crate) fn in_order(
    mut signals: Vec<(SignalKind, NonZeroU16)>,
) -> Vec<(SignalKind, NonZeroU16)> {
    signals.sort_unstable_by_key(|&(kind, number)| (kind == SignalKind::Button, number));
    signals.dedup();
    signals
}
