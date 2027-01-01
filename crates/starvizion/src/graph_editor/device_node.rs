//! A device's node (Refactor 3a, D64): its Signals with what they do now, each with its piece. AXES,
//! BUTTONS and DEVICE INFO fold, and the buttons fold in groups of eight. An axis with a wire always
//! shows, or the wire would end in nothing. The wires of the buttons folded away start together, at the
//! line they are folded in (D100).
//!
//! The first of the node's outputs is hidden and draws all of this. The others are the pieces.

use std::num::NonZeroU16;
use std::ops::RangeInclusive;

use eframe::egui::{
    self, Align, Color32, Layout, Pos2, Rect, Response, RichText, Sense, Ui, Vec2, pos2, vec2,
};
use egui_snarl::{NodeId as SnarlId, OutPinId, Snarl};
use starvizion_model::{
    BUTTONS_IN_A_GROUP, DeviceNode, NodeId, NodeKind, Port, Section, SignalKind, button_group,
};

use super::device_match::Target;
use super::engram_node::fold_line;
use super::synapse_node::Side;
use super::{DraggedPiece, Edits, Viewer};
use crate::device_icon::{self, ICONS};
use crate::devices::{self, Presence};
use crate::graph_view::{GraphNode, Kind, Piece, PinRole, Source, signal_nib};
use crate::input_sources::paint_status;
use crate::{pieces, theme};

/// The room the tag and the × take in the title bar beside the device's name.
pub(super) const BESIDE_TITLE: f32 = 116.0;
const SPACING: Vec2 = vec2(6.0, 4.0);
const BAR: Vec2 = vec2(80.0, 8.0);
pub(super) const LAMP: f32 = 5.0;
/// How large the piece that takes many buttons is.
const PULL_OFF: f32 = 18.0;
/// Said when a device is dropped where only a Signal goes.
pub(super) const DEVICE_GOES_ON_THE_GRAPH: &str =
    "a device goes on the graph. Then drag one of its Signals here";

/// One Signal shown, and its piece.
#[derive(Clone, Copy)]
struct Row {
    kind: SignalKind,
    number: NonZeroU16,
    pin: OutPinId,
}

/// The node being drawn.
pub(super) struct Shown<'a> {
    pub id: NodeId,
    pub device: &'a DeviceNode,
    pub presence: Presence,
}

impl Viewer<'_> {
    /// All of a device's node under its title.
    pub(super) fn device_body(&mut self, ui: &mut Ui, snarl: &Snarl<GraphNode>, node: SnarlId) {
        let Source::Node(id) = snarl[node].source else {
            return;
        };
        // WHY: taken off with its × this frame, the graph does not have it any more.
        let Some(NodeKind::Device(device)) = self.graph.node(id).map(|node| node.kind.clone())
        else {
            return;
        };
        let shown = Shown {
            id,
            presence: self.devices.presence(&device),
            device: &device,
        };
        let rows = rows(snarl, node);
        let width = self.inner_width(ui, &snarl[node]);
        ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing = SPACING;
            self.device_line(ui, &shown);
            self.maybe_the_same(ui, &shown);
            self.match_signals(ui, snarl, node, &shown);
            self.axes(ui, snarl, &shown, &rows);
            self.buttons(ui, snarl, &shown, &rows);
            if shown.presence == Presence::Missing {
                ui.weak(RichText::new("or drop your own device here").small());
            }
            self.device_info(ui, &shown);
        });
    }

    /// Whether it is connected, the picker for another device, and In use only.
    fn device_line(&mut self, ui: &mut Ui, shown: &Shown) {
        ui.horizontal(|ui| {
            let (connected, status) = match shown.presence {
                Presence::Connected => (true, "Connected"),
                Presence::Unplugged => (false, "Not connected"),
                Presence::Missing => (false, "Not on this computer"),
            };
            status_dot(ui, connected).on_hover_text(status);
            self.device_picker(ui, shown);
            if shown.presence == Presence::Missing {
                return;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut in_use_only = shown.device.in_use_only;
                let ticked = ui
                    .checkbox(&mut in_use_only, "In use only")
                    .on_hover_text("Show only the Signals that have a wire")
                    .changed();
                if ticked {
                    self.change_view(ui, shown.id, |device| device.in_use_only = in_use_only);
                }
            });
        });
    }

    /// AXES, left out with In use only while no axis has a wire, as it would open to nothing. Folded, its line shows
    /// every axis as a small bar.
    fn axes(&mut self, ui: &mut Ui, snarl: &Snarl<GraphNode>, shown: &Shown, rows: &[Row]) {
        let count = shown.device.axes;
        let rows = of_kind(rows, SignalKind::Axis);
        if rows.is_empty() && (count == 0 || in_use_only(shown)) {
            return;
        }
        let note = self.count_note(shown, SignalKind::Axis, count);
        let fold = self.section(ui, shown.id, Section::Axes, &note);
        if !fold.open {
            let values = numbers(count).map(|number| self.devices.axis(shown.device, number));
            small_bars(ui, fold.line, values);
        }
        for row in rows {
            self.signal_row(ui, snarl, shown, row);
        }
    }

    /// BUTTONS, in groups of eight; left out as AXES is. Folded, its line has a lamp, lit while any button is pressed, and the wires of
    /// all of them.
    fn buttons(&mut self, ui: &mut Ui, snarl: &Snarl<GraphNode>, shown: &Shown, rows: &[Row]) {
        let count = shown.device.buttons;
        let rows = of_kind(rows, SignalKind::Button);
        if rows.is_empty() && (count == 0 || in_use_only(shown)) {
            return;
        }
        let note = self.count_note(shown, SignalKind::Button, count);
        let fold = self.section(ui, shown.id, Section::Buttons, &note);
        let line = self.pull_off_all(ui, shown, fold.line, (None, count));
        if !fold.open {
            self.line_lamp(ui, line, shown, 1..=count);
        }
        if !fold.open && !in_use_only(shown) {
            self.start_wires_at(&rows, fold.line);
            return;
        }
        if in_use_only(shown) {
            for row in rows {
                self.signal_row(ui, snarl, shown, row);
            }
            return;
        }
        let last = rows.iter().map(|row| row.number.get()).max().unwrap_or(0);
        for group in 0..count.max(last).div_ceil(BUTTONS_IN_A_GROUP) {
            let mut in_group = rows.clone();
            in_group.retain(|row| button_group(row.number) == group);
            if let Some(folded) = self.button_group(ui, shown, group) {
                self.start_wires_at(&in_group, folded);
                continue;
            }
            for row in in_group {
                self.signal_row(ui, snarl, shown, row);
            }
        }
    }

    /// Starts the wires of `rows`, which are folded away, at the right end of the line that stands for them.
    fn start_wires_at(&mut self, rows: &[Row], line: Rect) {
        let start = pos2(line.right(), line.center().y);
        let wires = rows.iter().map(|row| (row.pin, start));
        self.folded_wires.extend(wires);
    }

    /// The line of one group of buttons, "9–16", which folds it. Returns where that is while the group is folded.
    fn button_group(&mut self, ui: &mut Ui, shown: &Shown, group: u16) -> Option<Rect> {
        let count = shown.device.buttons;
        let first = group * BUTTONS_IN_A_GROUP + 1;
        if first > count {
            // WHY: Signals in use that the device no longer has are shown without a line.
            return None;
        }
        let last = (first + BUTTONS_IN_A_GROUP - 1).min(count);
        let open = shown.device.open_groups.contains(&group);
        let mut text = format!("{first}–{last}");
        if !open {
            let in_use = self.graph.signals_in_use(shown.id);
            let in_group = in_use.iter().filter(|(kind, number)| {
                *kind == SignalKind::Button && button_group(*number) == group
            });
            text += &in_use_note(in_group.count());
        }
        let id = group_id(self.vizlet, shown.id, group);
        let line = fold_line(ui, id, open, RichText::new(text).small());
        let buttons = (Some(group), last - first + 1);
        let beside = self.pull_off_all(ui, shown, line.rect, buttons);
        if !open {
            self.line_lamp(ui, beside, shown, first..=last);
        }
        if line.clicked() {
            self.change_view(ui, shown.id, |device| device.toggle_group(group));
        }
        (!open).then_some(line.rect)
    }

    /// The piece at the right of a line of buttons, which takes them all: dropped on a Synapse, each gets a copy of
    /// its own (D100). `group` is one of eight, or all of them. Returns the line left of it.
    fn pull_off_all(
        &mut self,
        ui: &mut Ui,
        shown: &Shown,
        line: Rect,
        (group, count): (Option<u16>, u16),
    ) -> Rect {
        if count < 2 || shown.presence == Presence::Missing {
            return line;
        }
        let size = vec2(PULL_OFF, line.height().min(PULL_OFF));
        let at = pos2(line.right() - size.x / 2.0, line.center().y);
        let rect = Rect::from_center_size(at, size);
        let id = pull_off_id(self.vizlet, shown.id, group);
        let nib = signal_nib(SignalKind::Button);
        let piece = pieces::pull_off(ui, id, rect, nib);
        if piece.drag_started() {
            let dragged = DraggedPiece {
                piece: Piece::Buttons {
                    device: shown.id,
                    group,
                },
                label: format!("{count} buttons"),
                nib,
            };
            egui::DragAndDrop::set_payload(ui.ctx(), dragged);
        }
        piece.on_hover_text(format!(
            "Drag onto a Synapse: it draws its Engram once for each of these {count} buttons"
        ));
        line.with_max_x(rect.left())
    }

    /// A Signal: its number, what it does now, and its piece.
    fn signal_row(&mut self, ui: &mut Ui, snarl: &Snarl<GraphNode>, shown: &Shown, row: Row) {
        let line = ui.horizontal(|ui| {
            ui.scope(|ui| {
                if shown.presence == Presence::Unplugged {
                    // WHY: the last values of a device that is gone, and not its values now.
                    ui.multiply_opacity(0.5);
                }
                self.value(ui, shown, row);
            });
            let most = ui.available_width();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.output_piece(ui, snarl, row.pin, most)
            })
            .inner
        });
        let pin = (row.pin.node, Side::Out, row.pin.output);
        self.anchors.insert(pin, line.inner.anchor);
        if shown.presence == Presence::Missing {
            let target = Target {
                node: shown.id,
                port: Port::Signal(row.kind, row.number),
                kind: row.kind,
            };
            self.take_signal(ui, line.response.rect, target);
        }
    }

    fn value(&self, ui: &mut Ui, shown: &Shown, row: Row) {
        let number = RichText::new(row.number.to_string()).small().weak();
        ui.add_sized([20.0, 16.0], egui::Label::new(number));
        if shown.presence == Presence::Missing {
            question(ui, row.kind);
            return;
        }
        match row.kind {
            SignalKind::Axis => {
                let value = self.devices.axis(shown.device, row.number);
                bar(ui, value);
                ui.monospace(format!("{value:+.2}"));
            }
            SignalKind::Button if self.devices.is_pressed(shown.device, row.number) => {
                let on = theme::palette(ui.ctx()).on;
                dot(ui, Some(on));
                ui.colored_label(on, RichText::new("ON").strong());
            }
            SignalKind::Button => {
                dot(ui, None);
                ui.weak("off");
            }
        }
    }

    /// DEVICE INFO: which device it is, and its icon.
    fn device_info(&mut self, ui: &mut Ui, shown: &Shown) {
        if !self.section(ui, shown.id, Section::DeviceInfo, "").open {
            return;
        }
        for (label, value) in devices::info(shown.device) {
            ui.horizontal(|ui| {
                ui.add_sized([50.0, 16.0], egui::Label::new(RichText::new(label).weak()));
                ui.add(egui::Label::new(value).truncate());
            });
        }
        if shown.presence == Presence::Missing {
            return;
        }
        ui.label(RichText::new("Icon").weak());
        let picked = self.devices.icon(shown.device);
        ui.horizontal_wrapped(|ui| {
            for (icon, name) in ICONS {
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                let mut colour = ui.visuals().text_color();
                if icon == picked {
                    let fill = ui.visuals().selection.bg_fill;
                    ui.painter().rect_filled(rect, 4.0, fill);
                    colour = theme::palette(ui.ctx()).on_selection;
                }
                device_icon::paint(ui.painter(), rect.shrink(3.0), icon, colour);
                if response.on_hover_text(name).clicked() {
                    self.edits.icons.push((shown.id, icon));
                }
            }
        });
    }

    /// The × of a device's title bar, which takes the node off this graph with its wires.
    pub(super) fn remove_device(&mut self, ui: &mut Ui, shown: &GraphNode) {
        let Source::Node(node) = shown.source else {
            return;
        };
        let button = ui.small_button("×").on_hover_text("Remove from this graph");
        if shown.kind == Kind::Device && button.clicked() {
            let result = self.graph.remove_node(node);
            self.edits.merge(Edits::from_result(result));
            ui.ctx().request_repaint();
        }
    }

    /// " (6)", and how many are in use while not all of them are shown.
    fn count_note(&self, shown: &Shown, kind: SignalKind, count: u16) -> String {
        let section = match kind {
            SignalKind::Axis => Section::Axes,
            SignalKind::Button => Section::Buttons,
        };
        let folded = (self.graph.node(shown.id)).is_some_and(|n| n.folded.contains(&section));
        let mut note = format!(" ({count})");
        if folded || in_use_only(shown) {
            let in_use = self.graph.signals_in_use(shown.id);
            note += &in_use_note(in_use.iter().filter(|(used, _)| *used == kind).count());
        }
        note
    }

    /// The lamp at the right of a folded line, lit while one of the buttons in it is pressed.
    fn line_lamp(&self, ui: &Ui, line: Rect, shown: &Shown, buttons: RangeInclusive<u16>) {
        let lit = self.devices.any_pressed(shown.device, buttons);
        let at = pos2(line.right() - LAMP - 2.0, line.center().y);
        paint_dot(ui, at, lit.then_some(theme::palette(ui.ctx()).on));
    }

    /// Changes what the node keeps of how it is shown.
    fn change_view(&mut self, ui: &Ui, node: NodeId, change: impl FnOnce(&mut DeviceNode)) {
        if let Some(device) = self.graph.device_mut(node) {
            change(device);
            self.edits.graph_changed = true;
            // WHY: this frame still shows it as it was.
            ui.ctx().request_repaint();
        }
    }
}

/// Only the Signals with a wire are shown, as on every node of a missing device.
fn in_use_only(shown: &Shown) -> bool {
    shown.device.in_use_only || shown.presence == Presence::Missing
}

/// "? axis": in the place of what a Signal does now, where no device does it.
pub(super) fn question(ui: &mut Ui, kind: SignalKind) {
    ui.label(
        RichText::new("?")
            .strong()
            .color(theme::palette(ui.ctx()).mark),
    );
    ui.weak(match kind {
        SignalKind::Axis => "axis",
        SignalKind::Button => "button",
    });
}

/// The Signals the node shows, from its pieces.
fn rows(snarl: &Snarl<GraphNode>, node: SnarlId) -> Vec<Row> {
    let outputs = snarl[node].outputs.iter().enumerate();
    outputs
        .filter_map(|(output, pin)| match pin.role {
            PinRole::Port(Port::Signal(kind, number)) => Some(Row {
                kind,
                number,
                pin: OutPinId { node, output },
            }),
            _ => None,
        })
        .collect()
}

fn of_kind(rows: &[Row], kind: SignalKind) -> Vec<Row> {
    rows.iter()
        .copied()
        .filter(|row| row.kind == kind)
        .collect()
}

fn numbers(count: u16) -> impl Iterator<Item = NonZeroU16> {
    (1..=count).filter_map(NonZeroU16::new)
}

fn in_use_note(count: usize) -> String {
    if count == 0 {
        return String::new();
    }
    format!(" · {count} in use")
}

/// The id of the line of a group of buttons on the node `node` of `vizlet`.
fn group_id(vizlet: starvizion_model::VizletId, node: NodeId, group: u16) -> egui::Id {
    egui::Id::unique(("button_group", vizlet, node, group))
}

/// The id of the piece that takes all the buttons of a device, or of one `group` of them.
fn pull_off_id(vizlet: starvizion_model::VizletId, node: NodeId, group: Option<u16>) -> egui::Id {
    egui::Id::unique(("all_buttons", vizlet, node, group))
}

/// Whether the device is connected.
fn status_dot(ui: &mut Ui, connected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(LAMP * 2.0 + 2.0), Sense::hover());
    paint_status(ui, rect.center(), LAMP, connected);
    response
}

/// A lamp: `lit` in that colour, or dark.
fn dot(ui: &mut Ui, lit: Option<Color32>) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(LAMP * 2.0 + 2.0), Sense::hover());
    paint_dot(ui, rect.center(), lit);
    response
}

/// A lamp, in the colour `lit` while it is on.
pub(super) fn paint_dot(ui: &Ui, at: Pos2, lit: Option<Color32>) {
    let colour = lit.unwrap_or(ui.visuals().extreme_bg_color);
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().circle(at, LAMP, colour, stroke);
}

/// An axis's value, filled from the middle.
fn bar(ui: &mut Ui, value: f64) {
    let (rect, _) = ui.allocate_exact_size(BAR, Sense::hover());
    let end = egui::lerp(rect.left()..=rect.right(), fraction(value));
    let filled = Rect::from_x_y_ranges(ordered(rect.center().x, end), rect.y_range());
    paint_bar(ui, rect, filled);
}

/// Every axis as a small upright bar, at the right end of a folded line.
pub(super) fn small_bars(ui: &Ui, line: Rect, values: impl Iterator<Item = f64>) {
    let mut values: Vec<f64> = values.take(MOST_SMALL_BARS).collect();
    values.reverse();
    let mut right = line.right() - 2.0;
    for value in values {
        let rect = Rect::from_min_max(
            pos2(right - 5.0, line.top() + 1.0),
            pos2(right, line.bottom() - 1.0),
        );
        let end = egui::lerp(rect.bottom()..=rect.top(), fraction(value));
        let filled = Rect::from_x_y_ranges(rect.x_range(), ordered(rect.center().y, end));
        paint_bar(ui, rect, filled);
        right -= 8.0;
    }
}

const MOST_SMALL_BARS: usize = 12;

fn paint_bar(ui: &Ui, rect: Rect, filled: Rect) {
    let palette = theme::palette(ui.ctx());
    ui.painter().rect_filled(rect, 2.0, palette.track);
    ui.painter().rect_filled(filled, 0.0, palette.bar);
}

/// Where a value from -1 to 1 lies, from 0 to 1.
fn fraction(value: f64) -> f32 {
    ((value + 1.0) / 2.0).clamp(0.0, 1.0) as f32
}

fn ordered(a: f32, b: f32) -> RangeInclusive<f32> {
    a.min(b)..=a.max(b)
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Id};
    use starvizion_model::GraphPosition;

    use super::super::engram_node::section_id;
    use super::super::tests::{Bench, axis_of, stick};
    use super::super::{Edits, NameField};
    use super::*;
    use crate::graph_view::NameOf;

    /// The bench with the stick on it, the other nodes out of the way, drawn.
    fn bench() -> (Bench, NodeId) {
        let mut bench = Bench::new();
        let at = GraphPosition {
            x: -400.0,
            y: -400.0,
        };
        let graph = &mut bench.document.vizlet.graph;
        let others: Vec<NodeId> = graph.nodes().iter().map(|node| node.id).collect();
        for (away, other) in others.into_iter().enumerate() {
            let away = GraphPosition {
                x: -3000.0,
                y: 500.0 * away as f32,
            };
            graph.move_node(other, away).unwrap();
        }
        let kind = NodeKind::Device(stick());
        let node = graph.add_node(kind, at, &bench.library).unwrap();
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
        (bench, node)
    }

    fn shown_as(bench: &Bench, node: NodeId) -> SnarlId {
        let mut nodes = bench.document.snarl.node_ids();
        let found = nodes.find(|(_, shown)| shown.source == Source::Node(node));
        found.expect("the node is shown").0
    }

    /// The Signals whose pieces the node has.
    fn signals(bench: &Bench, node: NodeId) -> Vec<(SignalKind, u16)> {
        let rows = rows(&bench.document.snarl, shown_as(bench, node)).into_iter();
        rows.map(|row| (row.kind, row.number.get())).collect()
    }

    /// Where what has the id `id` was drawn, on screen.
    fn drawn_at(bench: &Bench, id: Id) -> Rect {
        let rect = bench.context.read_response(id).expect("it was drawn").rect;
        bench.document.view.to_screen() * rect
    }

    fn click(bench: &mut Bench, id: Id) {
        let rect = drawn_at(bench, id);
        bench.click_screen(pos2(rect.left() + 30.0, rect.center().y));
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
    }

    #[test]
    fn its_sections_and_groups_fold_and_open_and_a_wired_signal_stays() {
        let (mut bench, node) = bench();
        let vizlet = bench.document.vizlet.id();
        assert_eq!(signals(&bench, node).len(), 6 + 8);

        click(&mut bench, group_id(vizlet, node, 1));
        assert_eq!(signals(&bench, node).len(), 6 + 12, "9 to 12 are open too");

        bench.plug_on_row("PositionX", axis_of(node, 3), "Axis3");
        for section in [Section::Buttons, Section::Axes] {
            click(&mut bench, section_id(vizlet, node, section));
        }

        assert_eq!(signals(&bench, node), [(SignalKind::Axis, 3)]);
        let wires = bench.document.snarl.wires().count();
        assert_eq!(
            wires, 3,
            "still drawn, beside the Engram's and the Kinesis's"
        );
    }

    #[test]
    fn in_use_only_leaves_out_a_section_with_nothing_in_use() {
        let (mut bench, node) = bench();
        let vizlet = bench.document.vizlet.id();
        let has = |bench: &Bench, section| {
            let line = section_id(vizlet, node, section);
            bench.context.read_response(line).is_some()
        };
        let sections = |bench: &Bench| [Section::Axes, Section::Buttons].map(|of| has(bench, of));
        let only = |bench: &mut Bench, on| {
            let graph = &mut bench.document.vizlet.graph;
            graph.device_mut(node).unwrap().in_use_only = on;
            for _ in 0..3 {
                bench.frame(Vec::new());
            }
        };
        only(&mut bench, true);
        assert_eq!(sections(&bench), [false, false]);

        bench.plug_on_row("PositionX", axis_of(node, 3), "Axis3");
        only(&mut bench, true);
        assert_eq!(sections(&bench), [true, false]);
        assert_eq!(signals(&bench, node), [(SignalKind::Axis, 3)]);

        only(&mut bench, false);
        assert_eq!(sections(&bench), [true, true]);
    }

    #[test]
    fn its_cross_takes_it_off_the_graph_and_out_of_the_selection() {
        let (mut bench, node) = bench();
        let frame = Id::unique(("node_frame", bench.document.vizlet.id(), Source::Node(node)));
        let frame: Rect = (bench.context.data(|data| data.get_temp(frame))).expect("it was drawn");
        // WHY: where the × is depends on how wide the title is; this finds it as a pointer would.
        let is_gone = (0..60).any(|step| {
            let at = pos2(frame.left() + 5.0 * step as f32, frame.top() + 14.0);
            let at = bench.document.view.to_screen() * at;
            bench.click_screen(at);
            bench.document.vizlet.graph.node(node).is_none()
        });
        assert!(is_gone, "no × on the title bar");
        bench.frame(Vec::new());
        assert_eq!(bench.document.selected.last(), None);
    }

    #[test]
    fn a_piece_on_buttons_and_on_each_group_takes_them_all_and_folds_nothing() {
        let (mut bench, node) = bench();
        let vizlet = bench.document.vizlet.id();
        let shown = signals(&bench, node);
        for group in [None, Some(0), Some(1)] {
            let at = drawn_at(&bench, pull_off_id(vizlet, node, group)).center();
            bench.frame(vec![Event::PointerMoved(at)]);
            let button = |pos, pressed| Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            bench.frame(vec![button(at, true)]);
            let away = at + vec2(40.0, 0.0);
            bench.frame(vec![Event::PointerMoved(away)]);
            let dragged = egui::DragAndDrop::payload::<DraggedPiece>(&bench.context);
            let expected = Piece::Buttons {
                device: node,
                group,
            };
            assert_eq!(dragged.unwrap().piece, expected);
            bench.frame(vec![button(away, false)]);
            bench.frame(Vec::new());
        }
        assert_eq!(signals(&bench, node), shown);
    }

    #[test]
    fn a_signals_piece_opens_with_the_users_name_for_it() {
        let (mut bench, node) = bench();
        let (names, table) = (&mut bench.names, &bench.table);
        let (kind, number) = (SignalKind::Axis, NonZeroU16::MIN);
        names.set_signal_name(&stick().device, kind, number, table, "Roll (L)".to_owned());
        for _ in 0..2 {
            bench.frame(Vec::new());
        }
        let pin = OutPinId {
            node: shown_as(&bench, node),
            output: 1,
        };
        assert_eq!(bench.document.snarl[pin.node].outputs[1].label, "RollL");
        let field = NameField::Piece(pin);
        let piece = Id::unique(("piece", bench.document.vizlet.id(), field));
        let at = drawn_at(&bench, piece).center();

        bench.click_screen(at);

        let naming = bench.document.naming.take().expect("the piece is open");
        assert_eq!(naming.of, NameOf::Signal(node, kind, number));
        assert_eq!(naming.text, "Roll (L)");
    }

    #[test]
    fn a_stick_that_does_not_move_asks_for_no_frames_and_changes_nothing() {
        let (mut bench, _) = bench();
        let mut edits = Edits::default();
        for _ in 0..10 {
            edits.merge(bench.frame(Vec::<Event>::new()));
        }
        assert!(!edits.graph_changed && edits.items.is_empty());
        assert!(!bench.context.has_requested_repaint());
    }
}
