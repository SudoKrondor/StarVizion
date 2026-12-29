//! Another device on a device's node (Refactor 3b, D65): the picker, the question whether a stick
//! on another port is the same one, the MATCH SIGNALS list, and what can be dropped on them.
//!
//! Which Signal does the job of an old one is the model's (`Graph::set_match`), once for the
//! device in the whole Vizlet. Here a line only asks for it, by a list, by a Signal dropped on it,
//! or by moving the axis or pressing the button itself. Devices are only read for that.

use std::collections::HashSet;
use std::num::NonZeroU16;

use eframe::egui::{
    self, Align, Color32, Key, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, vec2,
};
use egui_snarl::{NodeId as SnarlId, OutPinId, Snarl};
use starvizion_model::{
    DeviceIdentity, DeviceNode, Endpoint, FormerDevice, NodeId, OldSignal, OldSignalId, Port,
    Section, SignalKind,
};

use super::device_node::{Shown, question, small_bars};
use super::synapse_node::Side;
use super::{DraggedPiece, Edits, Viewer};
use crate::device_names::numbered;
use crate::devices::{self, Presence};
use crate::graph_view::{GraphNode, Kind, Piece, PinRole, Source};
use crate::input_sources::DraggedInput;
use crate::node_panel;
use crate::signal_table::{DeviceEntry, OnPort};
use crate::{device_icon, pieces, theme};

/// The question mark on a title bar, which has the same colour in every theme (the mockup's).
const TITLE_MARK: Color32 = Color32::from_rgb(0xFF, 0xB3, 0x1A);
/// Said when a device the user does not have, or a Signal of it, is to be renamed.
pub(super) const NOT_YOURS_TO_NAME: &str =
    "this device is not yours to name. Choose your own device on its node first";
/// How far an axis moves before it counts, from -1 to 1: half its way from the middle, so a stick
/// that trembles is not picked (Alan, 2026-12-25).
const MOVED: f64 = 0.5;
/// The room a line leaves beside its list, for "In use only" or the button to move a Signal.
const BESIDE_PICKER: f32 = 130.0;
/// The narrowest a list on the node gets.
const SMALLEST_PICKER: f32 = 80.0;

/// What the devices' nodes of one graph keep between frames.
#[derive(Default)]
pub(super) struct DeviceUi {
    waiting: Option<Waiting>,
    /// Devices the user said are not the one of a node: the node's, and the one asked about.
    not_the_same: HashSet<(DeviceIdentity, DeviceIdentity)>,
}

/// A line of MATCH SIGNALS waiting for an axis to be moved or a button to be pressed.
struct Waiting {
    node: NodeId,
    line: OldSignalId,
    from: Before,
    /// The last frame it was shown in.
    frame: u64,
}

/// What the device did when the waiting began.
#[derive(Debug, Clone, PartialEq)]
enum Before {
    Axes(Vec<f64>),
    /// The buttons held since then: one has to be let go before it counts.
    Buttons(Vec<bool>),
}

impl Before {
    fn of(kind: SignalKind, device: &DeviceEntry) -> Before {
        match kind {
            SignalKind::Axis => Before::Axes(device.axes.clone()),
            SignalKind::Button => Before::Buttons(device.buttons.clone()),
        }
    }

    /// The axis moved or the button pressed since, if there is one.
    fn done(&mut self, device: &DeviceEntry) -> Option<NonZeroU16> {
        let index = match self {
            Before::Axes(before) => {
                let moved = before.iter().zip(&device.axes);
                let moved = moved.map(|(before, now)| (now - before).abs()).enumerate();
                let most = moved.max_by(|a, b| a.1.total_cmp(&b.1));
                most.filter(|&(_, by)| by >= MOVED)?.0
            }
            Before::Buttons(held) => {
                for (held, &now) in held.iter_mut().zip(&device.buttons) {
                    *held &= now;
                }
                let mut buttons = held.iter().zip(&device.buttons);
                buttons.position(|(&held, &now)| now && !held)?
            }
        };
        NonZeroU16::new(u16::try_from(index).ok()? + 1)
    }
}

/// A line a Signal can be dropped on: all wires of the Signal `port` of the device at `node`.
pub(super) struct Target {
    pub node: NodeId,
    pub port: Port,
    pub kind: SignalKind,
}

/// A device in the picker.
struct Choice {
    node: DeviceNode,
    title: String,
    /// It is on the node now.
    is_now: bool,
}

impl Viewer<'_> {
    pub(super) fn is_missing(&self, node: NodeId) -> bool {
        let device = self.graph.device(node);
        device.is_some_and(|device| self.devices.presence(device) == Presence::Missing)
    }

    /// The list of devices to put on the node, the one there now included.
    pub(super) fn device_picker(&mut self, ui: &mut Ui, shown: &Shown) {
        let now = match shown.presence {
            Presence::Missing => "Pick your device".to_owned(),
            _ => self.devices.title(shown.device),
        };
        let mut picked = None;
        let width = picker_width(ui);
        let list = egui::ComboBox::from_id_salt(("device", self.vizlet, shown.id))
            .width(width)
            .selected_text(pieces::fitting(ui, &now, width))
            .show_ui(ui, |ui| {
                for choice in self.choices(shown) {
                    if self.choice(ui, &choice) && !choice.is_now {
                        picked = Some(choice.node);
                    }
                }
            });
        list.response
            .on_hover_text("Put another device on this node. Every wire stays, and you choose which Signal does what");
        if let Some(device) = picked {
            self.pick_device(ui, shown.id, &device);
        }
    }

    /// The devices seen since StarVizion started, and those the node was made with, the ones of
    /// the same model first.
    fn choices(&self, shown: &Shown) -> Vec<Choice> {
        let devices = self.devices;
        let now = devices.tab(shown.device);
        let entries = devices.table.devices().iter().enumerate();
        let mut nodes: Vec<(DeviceNode, bool)> = entries
            .map(|(tab, entry)| (devices.new_node(entry), now == Some(tab)))
            .collect();
        if now.is_none() {
            nodes.push((shown.device.clone(), true));
        }
        let former = self.graph.replacement(shown.id);
        let former = former.into_iter().flat_map(|former| former.devices());
        // WHY: one without a serial is only surely the same on its own port.
        let is_listed = |device: &DeviceIdentity| {
            let port = match device.serial() {
                Some(_) => OnPort::Any,
                None => OnPort::Own,
            };
            devices.table.tab_of(device, port).is_some()
        };
        nodes.extend(
            former
                .filter(|former| !is_listed(&former.device))
                .map(|former| (former.node(), false)),
        );
        let model = |device: &DeviceIdentity| (device.vendor_id(), device.product_id());
        nodes.sort_by_key(|(node, _)| model(&node.device) != model(&shown.device.device));
        let choice = |(node, is_now)| Choice {
            title: devices.title(&node),
            node,
            is_now,
        };
        nodes.into_iter().map(choice).collect()
    }

    /// One device in the picker. Returns whether it was clicked.
    fn choice(&self, ui: &mut Ui, choice: &Choice) -> bool {
        let note = match self.devices.presence(&choice.node) {
            Presence::Connected => "",
            Presence::Unplugged => "  (not plugged in)",
            Presence::Missing => "  (missing)",
        };
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
            let colour = ui.visuals().text_color();
            device_icon::paint(ui.painter(), rect, self.devices.icon(&choice.node), colour);
            let text = format!("{}{note}", choice.title);
            ui.selectable_label(choice.is_now, text)
                .on_hover_text(&choice.node.model)
                .clicked()
        })
        .inner
    }

    /// Puts `device` on the node, and on every other node of the device it takes the place of.
    fn pick_device(&mut self, ui: &Ui, node: NodeId, device: &DeviceNode) {
        let was_missing = self.is_missing(node);
        let changed = self.graph.change_device(node, device);
        if changed.is_empty() {
            return;
        }
        for node in changed {
            if let Some(device) = self.graph.device_mut(node)
                && was_missing
            {
                // WHY: what the user has to look at is what the Vizlet uses (the mockup).
                device.in_use_only = true;
            }
        }
        tracing::info!(to = %device.model, "another device put on a node");
        self.device_ui.waiting = None;
        self.matches_changed(ui);
    }

    fn matches_changed(&mut self, ui: &Ui) {
        self.edits.graph_changed = true;
        // WHY: this frame still shows it as it was.
        ui.ctx().request_repaint();
    }

    /// Asks whether a stick like this node's, on a port no node knows, is the same one. Yes
    /// connects it, No leaves the node for the picker.
    pub(super) fn maybe_the_same(&mut self, ui: &mut Ui, shown: &Shown) {
        let own = &shown.device.device;
        let asked = |entry: &&DeviceEntry| {
            let refused = &self.device_ui.not_the_same;
            !refused.contains(&(own.clone(), entry.identity.clone()))
        };
        let maybe = self.devices.maybe(shown.device);
        let Some(entry) = maybe.into_iter().find(asked) else {
            return;
        };
        let question = "This looks like the device that was here. Is it the same one?";
        ui.label(RichText::new(question).color(theme::palette(ui.ctx()).mark));
        let mut answer = None;
        let line = ui.horizontal(|ui| {
            for (text, is_same) in [("Yes", true), ("No", false)] {
                if ui.small_button(text).clicked() {
                    answer = Some(is_same);
                }
            }
            ui.weak(RichText::new("Move it to see").small());
            ui.allocate_space(vec2(ui.available_width(), 0.0));
        });
        small_bars(ui, line.response.rect, entry.axes.iter().copied());
        let same = (own.clone(), entry.identity.clone());
        match answer {
            Some(true) => {
                self.graph.device_moved(&same.0, &same.1);
                self.edits.moved.push(same);
                self.matches_changed(ui);
            }
            Some(false) => {
                self.device_ui.not_the_same.insert(same);
                ui.ctx().request_repaint();
            }
            None => {}
        }
    }

    /// MATCH SIGNALS: a line for each old Signal with a wire. Folded, it keeps the ones that are
    /// still to match.
    pub(super) fn match_signals(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        node: SnarlId,
        shown: &Shown,
    ) {
        let lines: Vec<(FormerDevice, OldSignal)> = (self.graph.lines_to_match(shown.id))
            .into_iter()
            .map(|(device, line)| (device.clone(), line.clone()))
            .collect();
        if lines.is_empty() {
            return;
        }
        let waiting = lines.iter().filter(|(_, line)| line.now.is_none()).count();
        let note = match waiting {
            0 => " · all matched".to_owned(),
            count => format!(" · ? {count} to match"),
        };
        let open = self
            .section(ui, shown.id, Section::MatchSignals, &note)
            .open;
        if open {
            let now = self.devices.title(shown.device);
            ui.weak(RichText::new(made_with(&lines, &now)).small());
            self.wait(ui, shown);
        }
        for (_, line) in &lines {
            if !open && line.now.is_some() {
                continue;
            }
            let rect = ui
                .vertical(|ui| {
                    self.old_signal(ui, snarl, node, line);
                    if open {
                        self.new_signal(ui, shown, line, &lines);
                    }
                })
                .response
                .rect;
            let target = Target {
                node: shown.id,
                port: Port::Old(line.id),
                kind: line.kind,
            };
            self.take_signal(ui, rect, target);
        }
    }

    /// The old Signal of a line, "ForwardThrust Axis 3", and its piece while it is to match.
    fn old_signal(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        node: SnarlId,
        line: &OldSignal,
    ) {
        let role = PinRole::Port(Port::Old(line.id));
        let mut outputs = snarl[node].outputs.iter();
        let output = outputs.position(|pin| pin.role == role);
        ui.horizontal(|ui| {
            let own = numbered(line.kind, line.number);
            if line.name.is_empty() {
                ui.strong(own);
            } else {
                ui.add(egui::Label::new(RichText::new(&line.name).strong()).truncate());
                ui.weak(own);
            }
            if line.now.is_none() {
                question(ui, line.kind);
            }
            let Some(output) = output else {
                return;
            };
            let most = ui.available_width();
            let look = ui
                .with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.output_piece(ui, snarl, OutPinId { node, output }, most)
                })
                .inner;
            self.anchors.insert((node, Side::Out, output), look.anchor);
        });
    }

    /// What a line drives, the list of Signals to do its job, and the button to move or press the
    /// one that should.
    fn new_signal(
        &mut self,
        ui: &mut Ui,
        shown: &Shown,
        line: &OldSignal,
        lines: &[(FormerDevice, OldSignal)],
    ) {
        let drives = self.driven_by(shown.id, line.id).join(", ");
        ui.add(egui::Label::new(RichText::new(drives).small().weak()).truncate());
        ui.horizontal(|ui| {
            let now = self.signal_list(ui, shown, line, lines);
            if now != line.now {
                self.set_match(ui, shown.id, line.id, now);
            }
            self.wait_button(ui, shown, line);
        });
    }

    /// The list of the device's Signals of the line's kind. Returns the one picked.
    fn signal_list(
        &self,
        ui: &mut Ui,
        shown: &Shown,
        line: &OldSignal,
        lines: &[(FormerDevice, OldSignal)],
    ) -> Option<NonZeroU16> {
        let numbers = devices::numbers(shown.device, line.kind, &[]);
        let label = |number: NonZeroU16| {
            let own = numbered(line.kind, number);
            let name = self.devices.signal_name(shown.device, line.kind, number);
            name.map_or(own.clone(), |name| format!("{own} · {name}"))
        };
        let text = match line.now {
            Some(now) => label(now),
            None if numbers.is_empty() => format!("no {} here", many(line.kind)),
            None => "choose one…".to_owned(),
        };
        let mut now = line.now;
        let width = picker_width(ui);
        egui::ComboBox::from_id_salt(("match", self.vizlet, shown.id, line.id))
            .width(width)
            .selected_text(pieces::fitting(ui, &text, width))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut now, None, "not matched");
                for number in numbers {
                    let mut others = lines.iter().map(|(_, other)| other);
                    let other = others.find(|other| {
                        other.id != line.id && other.kind == line.kind && other.now == Some(number)
                    });
                    let mut text = label(number);
                    if let Some(other) = other {
                        text += &format!(" (now {})", old_title(other));
                    }
                    ui.selectable_value(&mut now, Some(number), text);
                }
            });
        now
    }

    fn set_match(&mut self, ui: &Ui, node: NodeId, line: OldSignalId, now: Option<NonZeroU16>) {
        self.device_ui.waiting = None;
        if self.graph.set_match(node, line, now) {
            self.matches_changed(ui);
        }
    }

    /// What the wires of an old Signal go into, on every node of its device.
    fn driven_by(&self, node: NodeId, line: OldSignalId) -> Vec<String> {
        let nodes = self.graph.nodes_alike(node);
        let wires = self.graph.wires().iter();
        wires
            .filter(|wire| wire.from.port == Port::Old(line) && nodes.contains(&wire.from.node))
            .map(|wire| node_panel::row_fed(self.graph, self.library, wire.to))
            .collect()
    }

    /// "Move it" or "Press it": the next axis moved or button pressed on the device is the match.
    fn wait_button(&mut self, ui: &mut Ui, shown: &Shown, line: &OldSignal) {
        let waits = self.device_ui.waiting.as_ref();
        let waits = waits.is_some_and(|w| (w.node, w.line) == (shown.id, line.id));
        let text = match (line.kind, waits) {
            (SignalKind::Axis, false) => "Move it",
            (SignalKind::Axis, true) => "Move an axis…",
            (SignalKind::Button, false) => "Press it",
            (SignalKind::Button, true) => "Press a button…",
        };
        let entry = self.devices.entry(shown.device);
        let entry = entry.filter(|entry| entry.is_connected());
        let button = egui::Button::new(text).selected(waits);
        let response = ui
            .add_enabled(entry.is_some(), button)
            .on_hover_text("Then use it on the device itself. Esc stops")
            .on_disabled_hover_text("Plug the device in first");
        let Some(entry) = entry.filter(|_| response.clicked()) else {
            return;
        };
        self.device_ui.waiting = (!waits).then(|| Waiting {
            node: shown.id,
            line: line.id,
            from: Before::of(line.kind, entry),
            frame: ui.ctx().cumulative_frame_nr(),
        });
    }

    /// Follows the device while a line of this node waits. Escape stops, as does pulling the
    /// device or no longer showing the list.
    fn wait(&mut self, ui: &Ui, shown: &Shown) {
        let waiting = self.device_ui.waiting.as_mut();
        let Some(waiting) = waiting.filter(|waiting| waiting.node == shown.id) else {
            return;
        };
        let frame = ui.ctx().cumulative_frame_nr();
        // WHY: a move made while the list was not shown was not meant for it.
        let was_shown = frame.saturating_sub(waiting.frame) <= 1;
        waiting.frame = frame;
        let entry = self.devices.entry(shown.device);
        let entry = entry.filter(|entry| entry.is_connected() && was_shown);
        let escaped = ui.input(|input| input.key_pressed(Key::Escape));
        let Some(entry) = entry.filter(|_| !escaped) else {
            self.device_ui.waiting = None;
            return;
        };
        if let Some(number) = waiting.from.done(entry) {
            let line = waiting.line;
            self.set_match(ui, shown.id, line, Some(number));
        }
    }

    /// Takes a Signal let go over the line at `rect`: it does the job of the line's Signal from
    /// now on. It may be of another device; one of the wrong kind is refused.
    pub(super) fn take_signal(&mut self, ui: &Ui, rect: Rect, target: Target) {
        if !self.is_over(ui, rect) {
            return;
        }
        let Some(dragged) = egui::DragAndDrop::payload::<DraggedPiece>(ui.ctx()) else {
            return;
        };
        outline(ui, rect);
        if !ui.input(|input| input.pointer.any_released()) {
            return;
        }
        egui::DragAndDrop::clear_payload(ui.ctx());
        let Piece::Output(from) = dragged.piece else {
            self.edits.merge(Edits::refused(ONLY_A_SIGNAL.to_owned()));
            return;
        };
        let edits = self.replace_signal(from, &dragged.label, &target);
        if edits.graph_changed {
            self.device_ui.waiting = None;
            ui.ctx().request_repaint();
        }
        self.edits.merge(edits);
    }

    fn replace_signal(&mut self, from: Endpoint, label: &str, target: &Target) -> Edits {
        let Port::Signal(kind, number) = from.port else {
            return Edits::refused(ONLY_A_SIGNAL.to_owned());
        };
        if kind != target.kind {
            let (is, needs) = (one(kind), one(target.kind));
            return Edits::refused(format!("{label} is {is}, and this line needs {needs}"));
        }
        let mut edits = Edits::default();
        if self.graph.nodes_alike(target.node).contains(&from.node) {
            // WHY: on a missing device a line dropped on another of its lines says nothing.
            if let Port::Old(line) = target.port {
                edits.graph_changed = self.graph.set_match(target.node, line, Some(number));
            }
            return edits;
        }
        let was_missing = self.is_missing(target.node);
        let without_wire = self.graph.take_over(target.node, target.port, from);
        if was_missing {
            for node in without_wire {
                self.graph
                    .remove_node(node)
                    .expect("it was just found in the graph");
            }
        }
        edits.graph_changed = true;
        edits
    }

    /// Takes a device let go anywhere on a device's node: the same as picking it there.
    pub(super) fn take_device(&mut self, ui: &Ui, shown: &GraphNode, rect: Rect) {
        let Source::Node(node) = shown.source else {
            return;
        };
        if shown.kind != Kind::Device || !self.is_over(ui, rect) {
            return;
        }
        let dragged = egui::DragAndDrop::payload::<DraggedInput>(ui.ctx());
        let Some(DraggedInput::Device(device)) = dragged.as_deref() else {
            return;
        };
        outline(ui, rect);
        if ui.input(|input| input.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(ui.ctx());
            self.pick_device(ui, node, device);
        }
    }

    /// Whether the pointer is over `rect`, which is in graph space, and no node in front covers it.
    fn is_over(&self, ui: &Ui, rect: Rect) -> bool {
        let pointer = ui.input(|input| input.pointer.interact_pos());
        self.drawing_in_front()
            && pointer.is_some_and(|at| {
                self.area.contains(at) && rect.contains(self.to_screen.inverse() * at)
            })
    }
}

const ONLY_A_SIGNAL: &str = "only a device's Signal goes here";

/// How wide a list on a line of the node is, which goes on after it.
fn picker_width(ui: &Ui) -> f32 {
    (ui.max_rect().width() - BESIDE_PICKER).max(SMALLEST_PICKER)
}

/// Around what takes the thing being dragged.
fn outline(ui: &Ui, rect: Rect) {
    let stroke = Stroke::new(1.5, theme::palette(ui.ctx()).mark);
    ui.painter()
        .rect_stroke(rect.expand(1.0), 4.0, stroke, StrokeKind::Outside);
}

/// "? missing" after a device's title.
pub(super) fn mark(ui: &mut Ui, kind: Kind, mark: &str) {
    let text = RichText::new(format!("? {mark}")).small().strong();
    let help = match kind {
        Kind::Cortex => MARK_HELP_CLOSED,
        _ => MARK_HELP,
    };
    ui.label(text.color(TITLE_MARK)).on_hover_text(help);
}

const MARK_HELP: &str = "Unplugged: your own device, not there now. The drawing stays as it was, \
     and goes on when the device is back.\n\
     Missing: a device you never had. Pick your own in the list below, or drop it on this node.\n\
     To match: choose in Match Signals which Signal does the job.";

/// On a closed Cortex, whose devices are out of sight.
const MARK_HELP_CLOSED: &str = "Devices in this Cortex that are unplugged or missing, and Signals still to match. \
     Expand it to see which.";

/// The room `mark` needs beside the title.
pub(super) fn mark_width(ui: &Ui, mark: &str) -> f32 {
    pieces::elided(ui, &format!("? {mark}"), f32::INFINITY)
        .size()
        .x
}

/// "Made with Warthog. Choose what does each job on Gladiator."
fn made_with(lines: &[(FormerDevice, OldSignal)], now: &str) -> String {
    let mut before: Vec<&str> = Vec::new();
    for (device, _) in lines {
        let name = former_title(device);
        if !before.contains(&name) {
            before.push(name);
        }
    }
    let before = before.join(" and ");
    format!("Made with {before}. Choose what does each job on {now}.")
}

fn former_title(device: &FormerDevice) -> &str {
    if device.name.trim().is_empty() {
        &device.model
    } else {
        &device.name
    }
}

fn old_title(line: &OldSignal) -> String {
    if line.name.is_empty() {
        numbered(line.kind, line.number)
    } else {
        line.name.clone()
    }
}

fn one(kind: SignalKind) -> &'static str {
    match kind {
        SignalKind::Axis => "an axis",
        SignalKind::Button => "a button",
    }
}

fn many(kind: SignalKind) -> &'static str {
    match kind {
        SignalKind::Axis => "axes",
        SignalKind::Button => "buttons",
    }
}

#[cfg(test)]
pub(super) mod tests {
    use eframe::egui::Pos2;
    use starvizion_input::{DeviceInfo, DeviceKey, InputEvent, SignalId, SignalValue};
    use starvizion_model::{GraphPosition, NodeKind, SignalNaming};

    use crate::devices::Devices;
    use crate::signal_table::SignalTable;

    use super::super::engram_node::section_id;
    use super::super::tests::{Bench, axis_of, stick, with_viewer};
    use super::*;

    const AXIS: SignalKind = SignalKind::Axis;
    const BUTTON: SignalKind = SignalKind::Button;

    fn number(number: u16) -> NonZeroU16 {
        NonZeroU16::new(number).unwrap()
    }

    /// A throttle from somebody else, its axis 3 named.
    pub(in super::super) fn theirs() -> DeviceNode {
        let device = DeviceIdentity::new(0x044f, 0x0404, None, "their port");
        let mut node = DeviceNode::new(device, "Warthog", 4, 30);
        node.signals.push(SignalNaming {
            kind: AXIS,
            number: number(3),
            name: "ForwardThrust".to_owned(),
        });
        node
    }

    pub(in super::super) fn plug_in(bench: &mut Bench, key: u32, device: &DeviceNode) {
        bench.table.apply(InputEvent::DeviceAdded(DeviceInfo {
            key: DeviceKey::new(key),
            name: device.model.clone(),
            identity: device.device.clone(),
            axes: vec![0.0; usize::from(device.axes)],
            buttons: vec![false; usize::from(device.buttons)],
        }));
        bench.names.devices_seen(&bench.table);
    }

    /// The bench with `device` on it, in view and clear of the others, its axis 3 and button 2
    /// wired into the first Synapse.
    pub(in super::super) fn bench_with(device: &DeviceNode) -> (Bench, NodeId) {
        let mut bench = Bench::new();
        let graph = &mut bench.document.vizlet.graph;
        let others: Vec<NodeId> = graph.nodes().iter().map(|node| node.id).collect();
        for (index, &other) in others.iter().enumerate() {
            let away = GraphPosition {
                x: -3000.0,
                y: 500.0 * index as f32,
            };
            graph.move_node(other, away).unwrap();
        }
        let at = GraphPosition {
            x: -400.0,
            y: -400.0,
        };
        let kind = NodeKind::Device(device.clone());
        let node = graph.add_node(kind, at, &bench.library).unwrap();
        let button_2 = Port::Signal(BUTTON, number(2));
        for (field, port, name) in [
            ("PositionX", axis_of(node, 3).port, "In1"),
            ("PositionY", button_2, "In2"),
        ] {
            bench.plug_on_row(field, Endpoint { node, port }, name);
        }
        frames(&mut bench);
        (bench, node)
    }

    fn frames(bench: &mut Bench) {
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
    }

    fn shown(bench: &Bench, node: NodeId) -> &GraphNode {
        let mut nodes = bench.document.snarl.nodes();
        nodes
            .find(|shown| shown.source == Source::Node(node))
            .expect("the node is shown")
    }

    fn mark_of(bench: &Bench, node: NodeId) -> Option<&str> {
        shown(bench, node).mark.as_deref()
    }

    /// Each old Signal and what does its job now.
    fn matches(bench: &Bench, node: NodeId) -> Vec<(OldSignalId, SignalKind, Option<u16>)> {
        let lines = bench.document.vizlet.graph.lines_to_match(node);
        let line = |(_, line): (&FormerDevice, &OldSignal)| {
            (line.id, line.kind, line.now.map(NonZeroU16::get))
        };
        lines.into_iter().map(line).collect()
    }

    fn header(bench: &Bench) -> Pos2 {
        bench.document.view.to_screen() * Pos2::new(-330.0, -388.0)
    }

    fn wait_for(bench: &mut Bench, node: NodeId, line: usize) {
        let (line, kind, _) = matches(bench, node)[line];
        let entry = &bench.table.devices()[0];
        bench.document.device_ui.waiting = Some(Waiting {
            node,
            line,
            from: Before::of(kind, entry),
            frame: bench.context.cumulative_frame_nr(),
        });
    }

    fn move_axis(bench: &mut Bench, axis: u16, value: f64) {
        change(bench, (AXIS, axis), SignalValue::Axis(value));
    }

    fn press(bench: &mut Bench, button: u16, pressed: bool) {
        change(bench, (BUTTON, button), SignalValue::Button(pressed));
    }

    fn change(bench: &mut Bench, (kind, of): (SignalKind, u16), value: SignalValue) {
        let signal = SignalId {
            device: DeviceKey::new(1),
            kind,
            number: number(of),
        };
        bench
            .table
            .apply(InputEvent::SignalChanged { signal, value });
        bench.frame(Vec::new());
    }

    #[test]
    fn a_missing_device_is_marked_and_shows_only_what_the_vizlet_uses() {
        let (bench, node) = bench_with(&theirs());
        assert_eq!(mark_of(&bench, node), Some("missing"));
        let ports: Vec<PinRole> = shown(&bench, node).outputs.iter().map(|p| p.role).collect();
        let wired = [axis_of(node, 3).port, Port::Signal(BUTTON, number(2))];
        assert_eq!(ports[1..], wired.map(PinRole::Port));
    }

    #[test]
    fn a_device_dropped_on_the_node_takes_its_place_and_fills_in_the_same_numbers() {
        let (mut bench, node) = bench_with(&theirs());
        let mine = DeviceNode {
            buttons: 1,
            ..stick()
        };
        plug_in(&mut bench, 1, &mine);
        let nodes = bench.document.vizlet.graph.nodes().len();

        let at = header(&bench);
        let edits = bench.drop_at(DraggedInput::Device(mine.clone()), at);
        frames(&mut bench);

        assert!(edits.graph_changed);
        let graph = &bench.document.vizlet.graph;
        assert_eq!(graph.nodes().len(), nodes, "no second node");
        assert_eq!(graph.device(node).unwrap().device, mine.device);
        let now: Vec<_> = matches(&bench, node).iter().map(|line| line.2).collect();
        assert_eq!(now, [Some(3), None], "it has no button 2");
        assert_eq!(mark_of(&bench, node), Some("1 to match"));

        let edits = bench.drop_at(DraggedInput::Device(mine), at);
        assert!(!edits.graph_changed, "the same device changes nothing");
        assert_eq!(bench.document.vizlet.graph.nodes().len(), nodes);
    }

    /// `theirs` replaced by the stick, which is plugged in.
    fn replaced() -> (Bench, NodeId) {
        let (mut bench, node) = bench_with(&theirs());
        plug_in(&mut bench, 1, &stick());
        bench.document.vizlet.graph.change_device(node, &stick());
        frames(&mut bench);
        (bench, node)
    }

    #[test]
    fn a_long_name_in_the_picker_does_not_widen_the_node() {
        let width = |model: &str| {
            let device = DeviceNode {
                model: model.to_owned(),
                ..stick()
            };
            let (bench, node) = bench_with(&device);
            assert_eq!(mark_of(&bench, node), Some("unplugged"));
            let id = section_id(bench.document.vizlet.id(), node, Section::Axes);
            bench.context.read_response(id).unwrap().rect.width()
        };
        let long = "VKB-Sim (C) Alex Oz 2023 S-TECS MODERN THROTTLE MINI PLUS";
        assert_eq!(width(long), width("Stick"));
    }

    #[test]
    fn moving_an_axis_sets_the_line_that_waits_and_trembling_does_not() {
        let (mut bench, node) = replaced();
        wait_for(&mut bench, node, 0);
        move_axis(&mut bench, 5, 0.4);
        move_axis(&mut bench, 5, -0.4);
        press(&mut bench, 4, true);
        assert_eq!(matches(&bench, node)[0].2, Some(3), "nothing set yet");
        assert!(bench.document.device_ui.waiting.is_some());

        move_axis(&mut bench, 5, 0.6);
        assert_eq!(matches(&bench, node)[0].2, Some(5));
        assert!(bench.document.device_ui.waiting.is_none());
        assert_eq!(matches(&bench, node)[1].2, Some(2), "the other line stays");
    }

    #[test]
    fn a_button_held_from_before_has_to_be_pressed_again() {
        let (mut bench, node) = replaced();
        press(&mut bench, 7, true);
        wait_for(&mut bench, node, 1);
        frames(&mut bench);
        assert!(bench.document.device_ui.waiting.is_some());
        press(&mut bench, 7, false);
        press(&mut bench, 7, true);
        assert_eq!(matches(&bench, node)[1].2, Some(7));
    }

    #[test]
    fn escape_and_a_pulled_cable_stop_the_waiting() {
        let (mut bench, node) = replaced();
        wait_for(&mut bench, node, 0);
        frames(&mut bench);
        bench.press(Key::Escape);
        assert!(bench.document.device_ui.waiting.is_none());

        wait_for(&mut bench, node, 0);
        bench
            .table
            .apply(InputEvent::DeviceRemoved(DeviceKey::new(1)));
        bench.frame(Vec::new());
        assert!(bench.document.device_ui.waiting.is_none());
        assert_eq!(matches(&bench, node)[0].2, Some(3));
    }

    #[test]
    fn a_signal_dropped_on_a_missing_devices_line_takes_over_that_one_and_no_wrong_kind() {
        let (mut bench, node) = bench_with(&theirs());
        let at = GraphPosition { x: 0.0, y: 0.0 };
        let graph = &mut bench.document.vizlet.graph;
        let kind = NodeKind::Device(stick());
        let mine = graph.add_node(kind, at, &bench.library).unwrap();
        frames(&mut bench);
        let target = Target {
            node,
            port: axis_of(node, 3).port,
            kind: AXIS,
        };
        let button = Endpoint {
            node: mine,
            port: Port::Signal(BUTTON, number(1)),
        };

        let wires = bench.document.vizlet.graph.wires().to_vec();
        with_viewer(&mut bench, |viewer, _| {
            let refused = viewer.replace_signal(button, "Trigger", &target).refused;
            let says = "Trigger is a button, and this line needs an axis";
            assert_eq!(refused.as_deref(), Some(says));
        });
        assert_eq!(bench.document.vizlet.graph.wires(), wires);

        with_viewer(&mut bench, |viewer, _| {
            let edits = viewer.replace_signal(axis_of(mine, 1), "Axis1", &target);
            assert!(edits.graph_changed);
        });
        let from = |bench: &Bench| {
            let wires = bench.document.vizlet.graph.wires().iter();
            let signals = wires.filter(|wire| wire.from.port != Port::Fixed);
            signals.map(|wire| wire.from.node).collect::<Vec<_>>()
        };
        assert!(from(&bench).contains(&mine) && from(&bench).contains(&node));

        let target = Target {
            port: Port::Signal(BUTTON, number(2)),
            kind: BUTTON,
            ..target
        };
        with_viewer(&mut bench, |viewer, _| {
            viewer.replace_signal(button, "Trigger", &target);
        });
        assert_eq!(from(&bench), [mine, mine]);
        assert!(bench.document.vizlet.graph.node(node).is_none(), "gone");
    }

    #[test]
    fn a_stick_on_a_port_of_neither_node_is_asked_about_and_never_guessed() {
        let on = |port: &str| {
            let device = DeviceIdentity::new(0x231d, 0x0200, None, port);
            DeviceNode::new(device, "Gladiator", 6, 12)
        };
        let (mut bench, left) = bench_with(&on("left"));
        let at = GraphPosition { x: 0.0, y: 0.0 };
        let kind = NodeKind::Device(on("right"));
        let graph = &mut bench.document.vizlet.graph;
        let right = graph.add_node(kind, at, &bench.library).unwrap();
        // Both were there before, on their own ports.
        for (key, port) in [(1, "left"), (2, "right")] {
            plug_in(&mut bench, key, &on(port));
            let (device, table) = (on(port).device, &bench.table);
            bench.names.set_device_name(&device, table, port.to_owned());
        }
        bench.table = SignalTable::default();
        plug_in(&mut bench, 1, &on("right"));
        frames(&mut bench);
        assert_eq!(mark_of(&bench, left), Some("unplugged"), "not guessed");
        assert_eq!(mark_of(&bench, right), None);

        plug_in(&mut bench, 2, &on("third"));
        frames(&mut bench);
        assert_eq!(mark_of(&bench, left), Some("unplugged"));
        let graph = bench.document.vizlet.graph.clone();
        let on_graph = graph.device_identities();
        let devices = Devices {
            names: &bench.names,
            table: &bench.table,
            on_graph: &on_graph,
        };
        let asked = |node| {
            let maybe = devices.maybe(graph.device(node).unwrap()).into_iter();
            maybe
                .map(|entry| entry.identity.path().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(asked(left), ["third"]);
        assert!(asked(right).is_empty());

        // Yes.
        let (from, to) = (on("left").device, on("third").device);
        assert!(bench.document.vizlet.graph.device_moved(&from, &to));
        bench.names.moved(&from, &to);
        frames(&mut bench);
        assert_eq!(mark_of(&bench, left), None);
        assert_eq!(shown(&bench, left).title, "left");
    }

    /// Every row of a device's node, missing, to match and connected, at its usual width, its
    /// smallest and a wide one, with nothing reaching past its edge.
    #[test]
    fn a_devices_rows_fit_its_node_at_every_width() {
        let mut mine = stick();
        mine.model = "A stick whose name is much too long for a list".to_owned();
        mine.buttons = 1;
        let (missing, on_missing) = bench_with(&theirs());
        let (mut to_match, on_to_match) = bench_with(&theirs());
        plug_in(&mut to_match, 1, &mine);
        let graph = &mut to_match.document.vizlet.graph;
        graph.change_device(on_to_match, &mine);
        let (mut connected, on_connected) = bench_with(&stick());
        plug_in(&mut connected, 1, &stick());
        for (mut bench, node, mark) in [
            (missing, on_missing, Some("missing")),
            (to_match, on_to_match, Some("1 to match")),
            (connected, on_connected, None),
        ] {
            let graph = &mut bench.document.vizlet.graph;
            for section in graph.node(node).unwrap().folded.clone() {
                graph.toggle_section(node, section).unwrap();
            }
            for (width, inside) in [(None, 298.0), (Some(1.0), 240.0), (Some(420.0), 420.0)] {
                bench.set_width(node, width);
                assert_eq!(mark_of(&bench, node), mark);
                let now = bench.inside(node);
                assert!((now - inside).abs() < 0.6, "{mark:?}: {now}, not {inside}");
            }
        }
    }
}
