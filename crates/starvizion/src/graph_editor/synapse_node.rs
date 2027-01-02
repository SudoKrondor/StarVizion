//! A Synapse node as Mockup E draws it (D48, D66): the Synapse properties box, with the Synapse's own size and place and
//! the Vizlet's size (D108), then one row per property the Synapse may change, in groups by the node they come from
//! (`row_groups.rs`), each row a slot for its Signals, then the
//! notches of what is attached and the drop zone (D102). The draw piece, the one thing that comes out of it, sits in the title bar.
//!
//! egui-snarl draws a node's inputs, then its outputs, one pin at a time. The first input draws
//! all of the node under its title and notes where each Signal's and notch's wire attaches; every
//! other pin of the node only hands that place back.
//! The draw piece is drawn with the title, after the pins, so its place is kept from the frame
//! before, measured from the node's corner.

use std::collections::{HashMap, HashSet};

use eframe::egui::{
    self, Align, Color32, Id, Layout, Painter, Pos2, Rect, Response, RichText, Sense, Shape,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};
use egui_snarl::{InPinId, NodeId as SnarlId, OutPinId, Snarl};
use starvizion_model::{
    Endpoint, FIELD_CANVAS, FIELD_POSITION_X, FIELD_POSITION_Y, FIELD_ROTATION, FIELD_SHADOW_X,
    FIELD_SHADOW_Y, GradientProperty, Graph, Item, Library, NodeId, PinId, Port, Rgba, RowsView,
    Section, SignalKind, Units, ValueType, list_options,
};
use starvizion_starcalc::VIZLET_HEIGHT;

use super::engram_node::{self, section_id};
use super::title_bar::Needs;
use super::when_pressed_box::Pictures;
use super::{
    DraggedPiece, Dropped, Edits, NameField, Viewer, collapse, synapse_at, when_pressed_box,
};
use crate::button_values::{ButtonValues, When};
use crate::colour_picker;
use crate::gradient_bar::{self, Editing};
use crate::graph_view::{
    self, GraphNode, Nib, Piece, PinRole, Plugged, RowView, Source, SynapseView,
};
use crate::input_sources::DraggedInput;
use crate::multiplier;
use crate::number_box;
use crate::off_screen::OffScreen;
use crate::pieces::{self, NIB_SIZE, PieceLook, PinState};
use crate::plugins::{self, Plugins};
use crate::signal_reach::{self, Reach};
use crate::synapse_check::{ErrorCache, FormulaErrors};
use crate::synapse_rows::{self, NodeOf, NodeValue, PropertyRow, SizeRow};
use crate::theme::{self, POSTER};
use crate::{area_rows, glia_rows, kinesis_rows};

/// The narrowest the draw piece in the title bar gets, its name cut short.
pub(super) const SMALLEST_PIECE: f32 = 56.0;
/// How tall a property row is (D48).
pub(super) const ROW_HEIGHT: f32 = 36.0;
/// How tall the line of a second or later Signal on a row is, and how far in its chip starts.
pub(super) const SIGNAL_HEIGHT: f32 = 30.0;
pub(super) const SIGNAL_INDENT: f32 = 30.0;
/// How tall the line of a button's two values is, under a row's first, and the space between its items.
const VALUES_HEIGHT: f32 = 28.0;
const VALUES_SPACING: Vec2 = vec2(4.0, 4.0);
/// The narrowest a node's rows are with both values on one line.
const ROOM_FOR_BOTH_VALUES: f32 = 310.0;
/// How wide a row's name is, and how narrow it gets on a narrow node, as this part of a row.
const ROW_NAME: f32 = 108.0;
const SMALLEST_ROW_NAME: f32 = 76.0;
const ROW_NAME_PART: f32 = 0.33;
/// How wide the picker of a list row's value is.
const PICK_WIDTH: f32 = 64.0;
/// How strongly a value that follows its node is drawn: weaker than one that was set, but still easy to read.
const FOLLOWING: f32 = 0.75;
/// How much of a row is left of ƒ when it has the box of how far its Signal goes: the box and its unit, the
/// row's name, and enough of the Signal's.
const ROOM_FOR_AMOUNT: f32 = number_box::WIDTH + ROW_NAME + 30.0 + SMALLEST_CHIP;
/// What "New Square only" leaves for the chip of the Signal after it.
const SMALLEST_CHIP: f32 = 60.0;
/// A round bevelled button's size across.
pub const ROUND: f32 = 24.0;
/// The Fit / Pixels button's size across.
const SQUARE: f32 = 18.0;
/// What the numbers of the Vizlet's size carry.
const NUMBER: Nib = Nib::Value(ValueType::Number);
/// The space over the Synapse properties box, and in it over its heading, which is then as far under the title bar
/// as the first line of an Engram.
const ABOVE_BOX: f32 = 10.0;
const ABOVE_HEADING: f32 = 6.5;
/// Space between items in the node.
const SPACING: Vec2 = vec2(6.0, 4.0);
/// The ink of a bevelled button, as Mockup E's.
const INK: Color32 = Color32::from_rgb(0x1D, 0x23, 0x30);
/// A button's face.
const FACE: Color32 = Color32::from_rgb(0xF4, 0xF5, 0xF7);

/// What the Synapse nodes of one graph keep between frames: which ƒ lines are open, where each draw piece
/// sits, the formula errors and the pictures of WHEN PRESSED.
#[derive(Default)]
pub struct SynapseUi {
    /// The ƒ lines opened or closed since they were first drawn, by Synapse and field.
    toggled: HashSet<(NodeId, String)>,
    /// Where the nib tip of each piece drawn on a title bar was, from the node's corner: a
    /// Synapse's draw piece, an Engram's piece, and a collapsed node's.
    draw_pieces: HashMap<NodeId, Vec2>,
    errors: ErrorCache,
    /// Released and Pressed in each WHEN PRESSED.
    pub(super) pictures: Pictures,
}

impl SynapseUi {
    /// One whose pictures of WHEN PRESSED are drawn by `off_screen`.
    pub(super) fn new(off_screen: Option<OffScreen>) -> SynapseUi {
        SynapseUi {
            pictures: Pictures::new(off_screen),
            ..SynapseUi::default()
        }
    }

    /// Where the nib tip of the piece on the title bar of the node at `model` was last drawn,
    /// from the node's corner.
    pub(super) fn header_piece(&self, model: NodeId) -> Option<Vec2> {
        self.draw_pieces.get(&model).copied()
    }

    /// What is wrong with the formulas of the Synapse at `model`, and what its Multiplier box gives.
    pub(super) fn errors_of(
        &mut self,
        (graph, library, plugins): (&Graph, &Library, Plugins),
        model: NodeId,
    ) -> FormulaErrors {
        let Some(synapse) = synapse_at(graph, library, model) else {
            return FormulaErrors::default();
        };
        let engrams = synapse_rows::engrams_reaching(graph, model, library);
        let straight = multiplier::straight_engrams(graph, model, library);
        let plugged = synapse_rows::plugged_on(graph, model, library);
        let read = plugins::inputs_of(graph, model, plugins);
        self.errors
            .errors(model, synapse, (&engrams, &straight), (plugged, &read))
            .clone()
    }

    /// Whether the ƒ line of `field` on the Synapse at `model` is open. The Canvas one starts
    /// open, so it says what to drop there (D72); every other starts closed.
    pub(super) fn is_open(&self, model: NodeId, field: &str) -> bool {
        let toggled = self.toggled.contains(&(model, field.to_owned()));
        toggled != (field == FIELD_CANVAS)
    }

    pub(super) fn toggle(&mut self, model: NodeId, field: &str) {
        let key = (model, field.to_owned());
        if !self.toggled.remove(&key) {
            self.toggled.insert(key);
        }
    }

    pub(super) fn open(&mut self, model: NodeId, field: &str) {
        if !self.is_open(model, field) {
            self.toggle(model, field);
        }
    }
}

/// What the drop zone says on hover.
const ATTACHES: &str = "Drop an Engram, another Synapse's drawing, a Kinesis, a Glia, a plugin, an axis \
                        or a button. A Synapse takes one Kinesis and one Glia";

/// Whether something the drop zone takes is being dragged.
fn carries_attachable(context: &egui::Context) -> bool {
    let input = egui::DragAndDrop::payload::<DraggedInput>(context);
    let piece = egui::DragAndDrop::payload::<DraggedPiece>(context);
    super::carries_button(context)
        || super::carries_axis(context)
        || input.is_some_and(|input| matches!(*input, DraggedInput::Plugin(_)))
        || piece.is_some_and(|piece| {
            matches!(
                piece.nib,
                Nib::Engram | Nib::Drawing | Nib::Kinesis | Nib::Glia | Nib::Plugin
            )
        })
}

/// Which side of a node a pin is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    In,
    Out,
}

impl Viewer<'_> {
    /// Where the pin `index` on `side` of `node` was drawn this frame by the pin that draws the
    /// node, or the draw piece last frame; a hidden pin if it has no place.
    pub(super) fn placed_pin(
        &self,
        snarl: &Snarl<GraphNode>,
        node: SnarlId,
        side: Side,
        index: usize,
    ) -> PieceLook {
        let shown = &snarl[node];
        let pins = match side {
            Side::In => &shown.inputs,
            Side::Out => &shown.outputs,
        };
        let nib = pins[index].nib;
        let pin = InPinId { node, input: index };
        if side == Side::In
            && let Some(&zone) = self.zones.get(&pin)
        {
            return PieceLook::over(nib, zone);
        }
        if let Some(&anchor) = self.anchors.get(&(node, side, index)) {
            return PieceLook::at(nib, anchor);
        }
        let corner = snarl
            .get_node_info(node)
            .map_or(Pos2::ZERO, |info| info.pos);
        let draw_piece = match (shown.source, pins[index].role) {
            (Source::Node(model), PinRole::Port(starvizion_model::Port::Fixed)) => {
                self.synapse_ui.draw_pieces.get(&model).copied()
            }
            _ => None,
        };
        match draw_piece {
            Some(offset) => PieceLook::at(nib, corner + offset),
            None => PieceLook::hidden(nib, corner),
        }
    }

    /// The piece of a node at the right end of its title bar: dragged by its name it plugs in, clicked it renames the
    /// node. The row it is on starts at `left`. Returns how wide that row has to be; `None` without a piece there.
    pub(super) fn draw_piece(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        node: SnarlId,
        left: f32,
    ) -> Option<Needs> {
        let shown = &snarl[node];
        let Source::Node(model) = shown.source else {
            return None;
        };
        let index = collapse::header_piece(shown)?;
        let used = ui.cursor().min.x - left;
        let pin = shown.outputs[index].clone();
        let natural = pieces::natural_width(ui, &pin.label).ceil();
        let needs = Needs {
            least: used + SMALLEST_PIECE,
            names: used + natural.max(SMALLEST_PIECE),
        };
        // WHY: at the right end of the node's width, not of the space left in the title bar,
        // which is as wide as the node was last frame: filling that kept a node from narrowing.
        let room = self.node_width(shown).unwrap_or(needs.least) - used;
        let width = natural.min(room).max(SMALLEST_PIECE);
        ui.add_space((room - width).max(0.0));
        let out_pin = OutPinId {
            node,
            output: index,
        };
        let field = NameField::Piece(out_pin);
        let look = if self.naming_at(field) {
            let id = self.id("name_field", field);
            let naming = self.naming.as_mut().expect("a name is being typed here");
            let (output, look) =
                pieces::show_field(ui, &mut naming.text, id, pin.nib, PinState::Piece);
            self.typed(ui, field, output);
            look
        } else {
            let id = self.id("piece", field);
            let (body, look) =
                pieces::show_within(ui, id, &pin.label, pin.nib, PinState::Piece, width);
            let mut hint = Vec::new();
            if width < natural {
                hint.push(pin.label.as_str());
            }
            if shown.synapse.is_some() {
                hint.push("Drag onto the Vizlet node, or onto another Synapse's Engram notches");
            }
            if !hint.is_empty() {
                body.clone().on_hover_text(hint.join("\n"));
            }
            if body.clicked()
                && let Some(of) = pin.name_of.clone()
            {
                self.start_naming(field, of);
            } else if body.drag_started()
                && let Some(piece) = graph_view::piece(snarl, out_pin)
            {
                let dragged = DraggedPiece {
                    piece,
                    label: pin.label.clone(),
                    nib: pin.nib,
                };
                egui::DragAndDrop::set_payload(ui.ctx(), dragged);
            }
            look
        };
        let corner = snarl
            .get_node_info(node)
            .map_or(Pos2::ZERO, |info| info.pos);
        let offset = look.anchor - corner;
        if self.synapse_ui.draw_pieces.insert(model, offset) != Some(offset) {
            // WHY: the wire was laid from last frame's place, before the title was drawn.
            ui.ctx().request_repaint();
        }
        Some(needs)
    }

    /// The formula errors of the Synapse at `model`, checked again only when it or its Engrams
    /// changed.
    fn errors(&mut self, model: NodeId) -> FormulaErrors {
        let on = (&*self.graph, &*self.library, self.plugins);
        self.synapse_ui.errors_of(on, model)
    }

    /// All of a Synapse's node under its title: the Synapse properties box, the notches of what is
    /// attached, and the drop zone.
    pub(super) fn synapse_body(&mut self, ui: &mut Ui, snarl: &Snarl<GraphNode>, node: SnarlId) {
        let shown = snarl[node].clone();
        self.body_width = self.inner_width(ui, &shown);
        let (Source::Node(model), Some(view)) = (shown.source, shown.synapse.as_ref()) else {
            return;
        };
        let errors = self.errors(model);
        ui.vertical(|ui| {
            ui.set_width(self.body_width);
            ui.spacing_mut().item_spacing = SPACING;
            self.properties_box(ui, snarl, node, model, view, &errors);
            if !view.has_engram {
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Nothing to draw yet. Drop an Engram or another Synapse to get its \
                             properties.",
                        )
                        .small()
                        .weak(),
                    )
                    .wrap(),
                );
            }
            ui.add_space(4.0);
            for (index, pin) in shown.inputs.iter().enumerate() {
                let is_in_the_box =
                    pin.row.is_some() || matches!(pin.role, PinRole::WhenPressed(_));
                if is_in_the_box || pin.role == PinRole::Body {
                    continue;
                }
                let id = InPinId { node, input: index };
                if pin.role == PinRole::Socket {
                    self.drop_zone(ui, snarl, id, &pin.label);
                    continue;
                }
                // WHY: room for the × of a notch, a small button after it.
                let removable = matches!(
                    pin.role,
                    PinRole::Port(Port::Pin(_) | Port::Kinesis | Port::Glia) | PinRole::Plugin(_)
                );
                let width = self.body_width - if removable { remove_width(ui) } else { 0.0 };
                let look = ui.horizontal(|ui| self.slot(ui, snarl, id, width)).inner;
                self.anchors.insert((node, Side::In, index), look.anchor);
            }
        });
    }

    /// The drop zone `pin`, which attaches what is let go on it, a wire too.
    fn drop_zone(&mut self, ui: &mut Ui, snarl: &Snarl<GraphNode>, pin: InPinId, label: &str) {
        ui.add_space(4.0);
        let id = self.id("piece", NameField::Slot(pin));
        let is_held = carries_attachable(ui.ctx());
        let zone = pieces::show_zone(ui, id, label, self.body_width, |zone| {
            is_held && self.pointer_on(zone)
        });
        self.zones.insert(pin, zone.rect);
        self.take_drop(&zone, snarl, pin);
        zone.on_hover_text(ATTACHES);
    }

    fn properties_box(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        node: SnarlId,
        model: NodeId,
        view: &SynapseView,
        errors: &FormulaErrors,
    ) {
        ui.add_space(ABOVE_BOX);
        let frame = ui.painter().add(Shape::Noop);
        let top = ui.cursor().min;
        ui.add_space(ABOVE_HEADING);
        ui.label(
            RichText::new("Synapse properties")
                .small()
                .strong()
                .color(pieces::colour(ui.ctx(), Nib::Engram)),
        );
        self.when_pressed(ui, snarl, (node, model), view);
        self.area_group(ui, snarl, (node, model), view, errors);
        self.vizlet_line(ui, model, view);
        let rows_view = view.rows_view;
        self.row_groups(ui, snarl, (node, model), view, errors);
        let others = || view.rows.iter().filter(|row| !row.row.is_area());
        if view.has_engram && rows_view == RowsView::Filled && !others().any(|row| row.row.in_use())
        {
            ui.label(RichText::new("No rows in use yet").small().italics().weak());
        }
        if others().next().is_some() {
            self.filled_only_button(ui, model, rows_view);
        }
        self.copies(ui, model, &errors.copies);
        let rect = Rect::from_min_max(
            top - vec2(4.0, 2.0),
            pos2(top.x + self.body_width + 4.0, ui.cursor().min.y),
        );
        let outline = Shape::rect_stroke(
            rect,
            6.0,
            Stroke::new(1.5, pieces::colour(ui.ctx(), Nib::Engram)),
            StrokeKind::Outside,
        );
        ui.painter().set(frame, outline);
        ui.add_space(2.0);
    }

    /// A property row, and its formula if that is open.
    pub(super) fn row_and_formula(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        (node, model): (SnarlId, NodeId),
        (at, row): (usize, &RowView),
        errors: &FormulaErrors,
    ) {
        let wrong = errors.fields.contains(&row.row.field);
        self.property_row(ui, snarl, (node, model), (at, row), wrong);
        let canvas = row.row.field == FIELD_CANVAS;
        if canvas {
            self.canvas_buttons(ui, model, &row.row);
        }
        match (self.synapse_ui.is_open(model, &row.row.field), canvas) {
            (true, true) => self.canvas_formula(ui, model, &row.row, wrong),
            (true, false) => self.formula_line(ui, model, row, wrong),
            (false, _) => {}
        }
    }

    /// DRAWING SIZE AND PLACE (D108): the rows of the Synapse's own size and place and its Anchor. It is open until the
    /// user folds it, so that nobody has to know of it to find it (Krondor, D110), and "Filled only" never hides it.
    fn area_group(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        (node, model): (SnarlId, NodeId),
        view: &SynapseView,
        errors: &FormulaErrors,
    ) {
        let section = Section::Area;
        let title = self.section(ui, model, section, self.area_note(model, view, errors));
        if !title.open {
            self.wires_end_at(title.line, snarl, (node, view), PropertyRow::is_area);
            let name = engram_node::title(section);
            return self.open_for_a_drop(ui, (model, section, name), title.line);
        }
        for (at, row) in view.rows.iter().enumerate() {
            if row.row.is_area() {
                self.row_and_formula(ui, snarl, (node, model), (at, row), errors);
            }
        }
        let id = self.row_id("synapse_anchor", model, "Anchor");
        if let Some(anchor) = area_rows::anchor(ui, id, view.anchor) {
            self.edit_synapse(model, |synapse| synapse.area.anchor = anchor);
        }
    }

    /// What the title of DRAWING SIZE AND PLACE says while it is folded.
    fn area_note(&self, model: NodeId, view: &SynapseView, errors: &FormulaErrors) -> &'static str {
        let node = self.graph.node(model);
        if !node.is_some_and(|node| node.folded.contains(&Section::Area)) {
            return "";
        }
        let rows = view.rows.iter().map(|view| &view.row);
        let rows: Vec<&PropertyRow> = rows.filter(|row| row.is_area()).collect();
        let synapse = node.and_then(|node| match node.kind {
            starvizion_model::NodeKind::Synapse(id) => self.library.synapse(id),
            _ => None,
        });
        match state_of(&rows, errors) {
            "" if synapse.is_some_and(area_rows::is_whole_vizlet) => " (whole Vizlet)",
            "" => " (changed)",
            state => state,
        }
    }

    /// The Vizlet's size on one plain line (D66, D108): "The Vizlet is 600 x 300 pixels". It is words, as it is not
    /// set here (D110); its two numbers can still be dragged onto a row.
    /// "Filled only" never hides it, and nothing plugs into it.
    fn vizlet_line(&mut self, ui: &mut Ui, model: NodeId, view: &SynapseView) {
        let (rect, _) = ui.allocate_exact_size(vec2(self.body_width, ROUND), Sense::hover());
        let id = |name: &str| Id::unique(("vizlet_size", self.drawn_in, model, name));
        let ids = view.sizes.each_ref().map(|size| id(size.name));
        let row = ui.interact(rect, id("row"), Sense::hover());
        // WHY: with rows hidden, the whole node takes the drop and shows them again
        // (`drop_off_row`).
        let hides_rows = view.has_engram && view.rows_view == RowsView::Filled;
        let released = ui.input(|input| input.pointer.any_released());
        if self.pointer_on(&row) && released && !hides_rows {
            self.refuse_on_vizlet_line(ui.ctx());
        }
        let mut line = ui.new_child(
            UiBuilder::new()
                .max_rect(inside_row(rect))
                .layout(Layout::left_to_right(Align::Center))
                .id_salt("vizlet_size"),
        );
        line.spacing_mut().item_spacing = SPACING;
        line.label(RichText::new("The Vizlet is").small().weak())
            .on_hover_text("The size of the Vizlet's window, set on the Vizlet Window tab");
        for (size, id) in view.sizes.iter().zip(ids) {
            if size.name == VIZLET_HEIGHT {
                line.label(RichText::new("x").small().weak());
            }
            if size_chip(&mut line, id, size).drag_started() {
                let dragged = DraggedPiece {
                    piece: Piece::Size(size.name),
                    label: size.name.to_owned(),
                    nib: NUMBER,
                };
                egui::DragAndDrop::set_payload(line.ctx(), dragged);
            }
        }
        let unit = RichText::new("pixels").small().weak();
        line.add(egui::Label::new(unit).truncate());
    }

    /// Takes what was let go over the line of the Vizlet's size, which is only read, and says so.
    fn refuse_on_vizlet_line(&mut self, context: &egui::Context) {
        match super::take_dropped(context) {
            // WHY: a number let go where it was picked up is a drag the user gave up.
            Some(super::Dropped::Piece(dragged)) if matches!(dragged.piece, Piece::Size(_)) => {}
            Some(_) => self.edits.merge(Edits::refused(
                "The Vizlet's size is only read, nothing plugs into it: drop it on the row it should drive"
                    .to_owned(),
            )),
            None => {}
        }
    }

    /// "Filled only", which shows only the rows in use and, pressed again, every row. The view is
    /// kept in the graph, so it is saved.
    fn filled_only_button(&mut self, ui: &mut Ui, model: NodeId, current: RowsView) {
        let button = egui::Button::new(RichText::new("Filled only").small())
            .selected(current == RowsView::Filled);
        let size = vec2(self.body_width, ui.spacing().interact_size.y);
        let response = ui.add_sized(size, button).on_hover_text(
            "Show only the rows in use: with a Signal, a value or a formula on them. Click again \
             to show every row.",
        );
        // WHY: where the button is, for a test to click it; nothing else reads it.
        let place = Id::unique(("filled_only", self.drawn_in, model));
        ui.data_mut(|data| data.insert_temp(place, response.rect));
        if response.clicked() {
            let wanted = match current {
                RowsView::All => RowsView::Filled,
                RowsView::Filled => RowsView::All,
            };
            self.set_rows_view(model, wanted);
        }
    }

    /// Shows `view`'s rows on the Synapse at `model`, kept in the graph to be saved.
    pub(super) fn set_rows_view(&mut self, model: NodeId, view: RowsView) {
        let result = self.graph.set_rows_view(model, view);
        self.edits.merge(Edits::from_result(result));
    }

    /// The title of the rows of the Glia's gradient, one group that folds, and its bar if it is open
    /// (D88). Folded, the wires of its rows end at the title. Returns whether its rows show.
    pub(super) fn gradient_group(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        (node, model): (SnarlId, NodeId),
        view: &SynapseView,
        errors: &FormulaErrors,
    ) -> bool {
        let rows: Vec<&PropertyRow> = (view.rows.iter())
            .map(|view| &view.row)
            .filter(|row| row.gradient_part().is_some())
            .collect();
        if !rows.iter().any(|row| row.shown_in(view.rows_view)) {
            return false;
        }
        let section = Section::Gradient;
        let folded = (self.graph.node(model)).is_some_and(|node| node.folded.contains(&section));
        let note = if folded { state_of(&rows, errors) } else { "" };
        let title = self.section(ui, model, section, note);
        if title.open {
            self.gradient_bar(ui, model, &rows);
            return true;
        }
        self.wires_end_at(title.line, snarl, (node, view), |row| {
            row.gradient_part().is_some()
        });
        let name = engram_node::title(section);
        self.open_for_a_drop(ui, (model, section, name), title.line);
        false
    }

    /// The wires of those of `view`'s rows that are in a folded group end at `line`, its title.
    pub(super) fn wires_end_at(
        &mut self,
        line: Rect,
        snarl: &Snarl<GraphNode>,
        (node, view): (SnarlId, &SynapseView),
        is_in_it: impl Fn(&PropertyRow) -> bool,
    ) {
        let end = pos2(line.left(), line.center().y);
        for (input, pin) in snarl[node].inputs.iter().enumerate() {
            let row = pin.row.and_then(|at| view.rows.get(at));
            if row.is_some_and(|row| is_in_it(&row.row)) {
                self.anchors.insert((node, Side::In, input), end);
            }
        }
    }

    /// A Signal or a value let go on the folded title of `section`, called `name`, at `line`: the group opens, and
    /// says to drop it on a row.
    pub(super) fn open_for_a_drop(
        &mut self,
        ui: &Ui,
        (model, section, name): (NodeId, Section, &str),
        line: Rect,
    ) {
        let id = section_id(self.drawn_in, model, section).with("drop");
        let over = ui.interact(line, id, Sense::hover());
        let is_value = super::carries_value(ui.ctx());
        let released = ui.input(|input| input.pointer.any_released());
        if !(is_value && released && self.pointer_on(&over)) {
            return;
        }
        egui::DragAndDrop::clear_payload(ui.ctx());
        let result = self.graph.toggle_section(model, section);
        self.edits.merge(Edits::from_result(result));
        self.edits.merge(Edits::refused(format!(
            "{name} is open now: drop it on the row it should drive"
        )));
        // WHY: this frame still shows it folded.
        ui.ctx().request_repaint();
    }

    /// The bar of the gradient as `rows` have it: a stop moved or coloured on it is set on its row, for
    /// this Synapse only. One that a Signal or a formula drives is where the Glia has it.
    fn gradient_bar(&mut self, ui: &mut Ui, model: NodeId, rows: &[&PropertyRow]) {
        let Some(glia) = synapse_rows::glia_on(self.graph, model, self.library) else {
            return;
        };
        let before = synapse_rows::gradient_on(&glia.gradient, rows);
        let mut after = before.clone();
        let is_free = |part: GradientProperty| {
            let mut rows = rows.iter();
            let row = rows.find(|row| row.gradient_part() == Some(part));
            row.is_some_and(|row| row.signals.is_empty() && row.takes_a_first())
        };
        let id = self.row_id("gradient_bar", model, "Gradient");
        gradient_bar::show(ui, id, &mut after, Editing::Synapse(&is_free));
        if after != before {
            self.edit_synapse(model, |synapse| {
                synapse_rows::set_on_bar(synapse, rows, (&before, &after));
            });
        }
    }

    /// One property row: a line with its name or button, its "only" note, what drives it and, on
    /// the right, the picked colour, the Fit / Pixels button and ƒ; then a line for each further
    /// Signal. Every line has the hole of its Signal and takes one dropped on it.
    fn property_row(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        (node, model): (SnarlId, NodeId),
        (at, view): (usize, &RowView),
        wrong: bool,
    ) {
        let inputs = snarl[node].inputs.iter().enumerate();
        let mut pins = inputs
            .filter(|(_, pin)| pin.row == Some(at))
            .map(|(input, _)| InPinId { node, input });
        let Some(first) = pins.next() else {
            return;
        };
        let plugged = view.plugged.first();
        let mut line = self.row_line(ui, snarl, first, plugged, ROW_HEIGHT);
        self.first_line(&mut line, first, model, view, wrong);
        if let Some(values) = view.row.values {
            self.values_lines(ui, model, &view.row, values);
        }
        for (pin, plugged) in pins.zip(view.plugged.iter().skip(1)) {
            let mut line = self.row_line(ui, snarl, pin, Some(plugged), SIGNAL_HEIGHT);
            line.add_space(SIGNAL_INDENT);
            self.signal_chip(&mut line, pin, model, plugged);
        }
    }

    /// Under a row whose button has the formula StarVizion made for it: Released and Pressed, what the row is
    /// while that button is up and while it is pressed (D98), joined to the line above. On a node too narrow
    /// for both, each has a line of its own.
    fn values_lines(
        &mut self,
        ui: &mut Ui,
        model: NodeId,
        row: &PropertyRow,
        values: ButtonValues,
    ) {
        let on_a_line = if self.body_width < ROOM_FOR_BOTH_VALUES {
            1
        } else {
            2
        };
        let mut wanted = values;
        for whens in [When::Released, When::Pressed].chunks(on_a_line) {
            let mut line = self.joined_line(ui, ("values", &row.field, on_a_line == whens.len()));
            for &when in whens {
                self.value_at(&mut line, model, row, (when, &mut wanted));
            }
        }
        if wanted != values {
            self.edit_synapse(model, |synapse| {
                synapse_rows::set_values(synapse, row, wanted);
            });
        }
    }

    /// A line without a hole that belongs to the one above, to be filled.
    fn joined_line(&self, ui: &mut Ui, salt: impl std::hash::Hash + std::fmt::Debug) -> Ui {
        // WHY: it belongs to the line above, so no gap parts them.
        ui.add_space(-ui.spacing().item_spacing.y);
        let size = vec2(self.body_width, VALUES_HEIGHT);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let joined = Rect::from_min_max(rect.min - vec2(0.0, 4.0), rect.max);
        ui.painter()
            .rect_filled(joined, 4.0, ui.visuals().faint_bg_color);
        let mut line = ui.new_child(
            UiBuilder::new()
                .max_rect(inside_row(rect))
                .layout(Layout::left_to_right(Align::Center))
                .id_salt(salt),
        );
        line.spacing_mut().item_spacing = VALUES_SPACING;
        line
    }

    /// The word and the box of one of the two values of `row`, and after a Released that was set a × that
    /// lets it follow the node again.
    fn value_at(
        &self,
        ui: &mut Ui,
        model: NodeId,
        row: &PropertyRow,
        (when, wanted): (When, &mut ButtonValues),
    ) {
        let (word, what) = match when {
            When::Released => ("Released", "row_released"),
            When::Pressed => ("Pressed", "row_pressed"),
        };
        let set = wanted.at(when);
        let Some(value) = set.or(row.now) else {
            return;
        };
        ui.label(RichText::new(word).small());
        let id = self.row_id(what, model, &row.field);
        let shown = ui.scope(|ui| {
            if set.is_none() {
                ui.multiply_opacity(FOLLOWING);
            }
            button_value_box(ui, id, row, value)
        });
        shown.response.on_hover_text(value_tip(row, when, set));
        if let Some(changed) = shown.inner {
            wanted.set(when, Some(changed));
        }
        let unit = unit_of(row);
        if !unit.is_empty() {
            ui.label(RichText::new(unit).small().weak());
        }
        let can_follow = when == When::Released
            && row.list.is_none()
            && !row.is_area()
            && wanted.pressed.is_some();
        if can_follow && set.is_some() && self.follow_button(ui, model, row) {
            wanted.released = None;
        }
    }

    /// The × after a Released that was set. Returns whether it was clicked.
    fn follow_button(&self, ui: &mut Ui, model: NodeId, row: &PropertyRow) -> bool {
        let size = vec2(pieces::CLOSE_SIZE, pieces::CLOSE_SIZE);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let id = self.row_id("row_released_back", model, &row.field);
        let back = ui.interact(rect, id, Sense::click());
        pieces::paint_close(ui.painter(), rect, back.hovered());
        back.on_hover_text(format!("Back to the value on {}", node_of(row)))
            .clicked()
    }

    /// One line of a row, `height` tall, with the hole of `plugged` or of what the row takes. It
    /// takes a piece let go over it. Returns the line to fill.
    pub(super) fn row_line(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        pin: InPinId,
        plugged: Option<&Plugged>,
        height: f32,
    ) -> Ui {
        let (rect, _) = ui.allocate_exact_size(vec2(self.body_width, height), Sense::hover());
        let id = self.id("row", NameField::Slot(pin));
        let response = ui.interact(rect, id, Sense::hover());
        let dragging = egui::DragAndDrop::has_any_payload(ui.ctx());
        let swapped = plugged.and_then(|plugged| Some((plugged, self.swapped(ui, pin, plugged)?)));
        let hot = dragging && self.pointer_on(&response) && swapped.is_none();
        let fill = if hot {
            theme::palette(ui.ctx()).hot_fill
        } else {
            ui.visuals().faint_bg_color
        };
        let nib = snarl[pin.node].inputs[pin.input].nib;
        let wired = plugged.is_some_and(|plugged| plugged.from.is_some());
        let anchor = pieces::paint_row(ui.painter(), rect, nib, wired, fill);
        self.anchors.insert((pin.node, Side::In, pin.input), anchor);
        if hot {
            ui.painter().rect_stroke(
                rect.expand(1.0),
                4.0,
                Stroke::new(2.0, theme::palette(ui.ctx()).hot),
                StrokeKind::Outside,
            );
        }
        if let Some((_, chip)) = swapped {
            ui.painter().rect_stroke(
                chip.expand(1.0),
                4.0,
                Stroke::new(2.0, theme::palette(ui.ctx()).hot),
                StrokeKind::Outside,
            );
        }
        if self.pointer_on(&response) && ui.input(|input| input.pointer.any_released()) {
            match swapped {
                Some((plugged, _)) => self.swap_at(ui.ctx(), snarl, pin, plugged),
                None => self.take_drop_at(ui.ctx(), snarl, pin),
            }
        }
        let mut line = ui.new_child(
            UiBuilder::new()
                .max_rect(inside_row(rect))
                .layout(Layout::left_to_right(Align::Center))
                .id_salt(("row", pin.input)),
        );
        line.spacing_mut().item_spacing = SPACING;
        line
    }

    fn first_line(
        &mut self,
        ui: &mut Ui,
        pin: InPinId,
        model: NodeId,
        view: &RowView,
        wrong: bool,
    ) {
        let row = &view.row;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let formula_open = self.synapse_ui.is_open(model, &row.field);
            let mut sign = RichText::new("ƒ");
            let mut tip = "Show or change the formula";
            if wrong {
                if theme::palette(ui.ctx()).patterns {
                    sign = RichText::new("⚠ƒ");
                }
                sign = sign.color(ui.visuals().error_fg_color);
                tip = "This formula has an error; click to see it";
            }
            let fx = ui
                .add(egui::Button::new(sign.italics()).selected(formula_open))
                .on_hover_text(tip);
            if fx.clicked() {
                self.synapse_ui.toggle(model, &row.field);
            }
            if let Some(units) = row.units {
                ui.add_space(6.0);
                let id = self.row_id("row_units", model, &row.field);
                let clicked = units_button(ui, id, units).clicked();
                if clicked && row.is_area() {
                    let size = self.size();
                    self.edit_synapse(model, |synapse| {
                        area_rows::switch_units(synapse, &row.field, size);
                    });
                } else if clicked {
                    let half = synapse_rows::half_window(&row.field, self.size());
                    self.edit_kinesis_on(model, |kinesis| kinesis.switch_units(&row.field, half));
                }
            }
            if let Some(mut picked) = row.picked
                && colour_picker::button(ui, &mut picked, glia_rows::alpha(&row.field))
            {
                self.edit_synapse(model, |synapse| {
                    synapse_rows::set_picked(synapse, row, picked);
                });
            }
            // WHY: a node too narrow for it leaves it out, so the Signal's name still fits.
            if let Some(reach) = Reach::of(&row.field).zip(row.amount)
                && ui.available_width() >= ROOM_FOR_AMOUNT
            {
                self.amount_box(ui, model, row, reach);
            }
            self.live_value(ui, model, row);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                self.row_button(ui, model, row);
                if let Some(only) = &row.only {
                    let text = RichText::new(only)
                        .small()
                        .color(theme::palette(ui.ctx()).note);
                    // WHY: a scope of its own, so a long name is cut short and the Signal still fits.
                    ui.scope(|ui| {
                        ui.set_max_width((ui.available_width() - SMALLEST_CHIP).max(0.0));
                        ui.add(egui::Label::new(text).truncate());
                    });
                }
                match view.plugged.first() {
                    Some(plugged) => self.signal_chip(ui, pin, model, plugged),
                    None if row.when_pressed => when_pressed_box::follows(ui, row),
                    None => self.resting(ui, model, row),
                }
            });
        });
    }

    /// How far the Signal on a row in degrees or pixels goes: a box and its unit (D95).
    fn amount_box(
        &mut self,
        ui: &mut Ui,
        model: NodeId,
        row: &PropertyRow,
        (reach, amount): (Reach, f64),
    ) {
        let id = self.row_id("row_amount", model, &row.field);
        let mut wanted = amount;
        let (unit, numbers) = match &row.numbers {
            Some(numbers) if row.is_area() => (unit_of(row), numbers.clone()),
            _ => (
                signal_reach::unit(&row.field),
                signal_reach::numbers(&row.field),
            ),
        };
        ui.label(RichText::new(unit).small().weak());
        let (response, changed) = number_box::show(ui, id, &mut wanted, &numbers, None);
        response.on_hover_text(reach.help());
        if changed {
            self.edit_synapse(model, |synapse| {
                synapse_rows::set_amount(synapse, row, wanted);
            });
        }
    }

    /// The row's name in words (D110), or while an axis is on it the list of what that does (D112), and after it on Position X and Y and Rotation a round button that turns their
    /// Signal the other way, once there is one, and on Fill colour its colour.
    fn row_button(&mut self, ui: &mut Ui, model: NodeId, row: &PropertyRow) {
        let units = match row.units {
            Some(Units::Fit) => "Fit",
            Some(Units::Pixels) => "Pixels",
            None => "",
        };
        // WHY: in the gradient's own group, a name need not say it is the gradient's.
        let label = match row.gradient_part() {
            Some(_) => glia_rows::label(&row.field),
            None => row.label.clone(),
        };
        let name = match self.movement_of(model, row) {
            Some(movement) => self.movement_list(ui, model, movement),
            None => {
                let label = egui::Label::new(RichText::new(label).small()).truncate();
                let width = (self.body_width * ROW_NAME_PART).clamp(SMALLEST_ROW_NAME, ROW_NAME);
                ui.add_sized(vec2(width, ROUND), label)
            }
        };
        if let Some(on_node) = (row.on_node.as_ref()).filter(|on| on.of != NodeOf::Synapse) {
            name.on_hover_text(format!(
                "The value on {}. Changed here, it counts in this Synapse only, and {} keeps its \
                 own. So does a Signal or a formula.",
                on_node.name, on_node.name
            ));
        }
        // WHY: without a Signal there is nothing to turn round, and the arrows look like a width and a height.
        let turns = !row.signals.is_empty() || row.when_pressed;
        match row.field.as_str() {
            FIELD_POSITION_X | FIELD_POSITION_Y if turns => {
                let vertical = row.field == FIELD_POSITION_Y;
                let state = if row.inverted { "Inverted" } else { "Normal" };
                let response = round_button(ui, row.inverted, |painter, rect, ink| {
                    paint_double_arrow(painter, rect, ink, vertical);
                })
                .on_hover_text(format!("{} ({units}): {state}", row.label));
                if response.clicked() {
                    self.edit_synapse(model, |synapse| {
                        synapse_rows::toggle_inverted(synapse, row);
                    });
                }
            }
            FIELD_ROTATION if turns => {
                let way = if row.inverted {
                    "counterclockwise"
                } else {
                    "clockwise"
                };
                let response = round_button(ui, row.inverted, |painter, rect, ink| {
                    paint_turn_arrow(painter, rect, ink, row.inverted);
                })
                .on_hover_text(format!("{}: {way}", row.label));
                if response.clicked() {
                    self.edit_synapse(model, |synapse| {
                        synapse_rows::toggle_inverted(synapse, row);
                    });
                }
            }
            "Colour" => {
                let set = row.formula.as_deref().or(row.own.as_deref());
                let colour = set.and_then(synapse_rows::literal_colour);
                let tip = match (colour, &row.formula) {
                    (Some(colour), _) => format!("Fill colour: {colour}"),
                    (None, Some(_)) => "Fill colour: set by its formula".to_owned(),
                    (None, None) => "Fill colour: each Engram keeps its own".to_owned(),
                };
                round_button(ui, false, |painter, rect, _| {
                    paint_colour_disc(painter, rect, colour)
                })
                .on_hover_text(tip);
            }
            _ => {}
        }
    }

    /// A Signal on a row, as a chip with × (drag it to pull it off, click its name to rename it).
    pub(super) fn signal_chip(
        &mut self,
        ui: &mut Ui,
        pin: InPinId,
        model: NodeId,
        plugged: &Plugged,
    ) {
        let field = NameField::Slot(pin);
        if self.naming_at(field) {
            let id = self.id("name_field", field);
            let naming = self.naming.as_mut().expect("a name is being typed here");
            let output = egui::TextEdit::singleline(&mut naming.text)
                .id(id)
                .desired_width(110.0)
                .show(ui);
            self.typed(ui, field, output);
            return;
        }
        let id = self.id("piece", field);
        let (body, close) = chip(ui, id, plugged);
        if close.clicked() {
            self.unplug_signal(model, plugged.input);
        } else if body.drag_started()
            && let Some(from) = plugged.from
        {
            let dragged = DraggedPiece {
                piece: Piece::Output(from),
                label: plugged.label.clone(),
                nib: plugged.nib,
            };
            egui::DragAndDrop::set_payload(ui.ctx(), dragged);
            self.unplug_signal(model, plugged.input);
        } else if body.clicked()
            && let Some(of) = plugged.name_of.clone()
        {
            self.start_naming(field, of);
        }
    }

    /// The id of `what` on the row driving `field` of the Synapse at `model`.
    pub(super) fn row_id(&self, what: &str, model: NodeId, field: &str) -> Id {
        Id::unique((what, self.drawn_in, model, field))
    }

    /// What a row without a Signal shows: the value of its Kinesis or Glia (a number, the shadow's
    /// colour or the side it slides from), or the one set here in its place, in a box that sets it for
    /// this Synapse only (D88); the Synapse's own size or place in one that sets it; else its formula's start, or the
    /// value its Engrams keep.
    fn resting(&mut self, ui: &mut Ui, model: NodeId, row: &PropertyRow) {
        let shown = match (&row.on_node, row.only_here, &row.formula) {
            (Some(on_node), Some(here), _) => Some((on_node, here)),
            (Some(on_node), None, None) => Some((on_node, on_node.value)),
            _ => None,
        };
        let Some((on_node, value)) = shown else {
            resting(ui, row);
            return;
        };
        let changed = self.value_box(ui, model, row, (on_node.of, value));
        if let Some(units) = row.units {
            kinesis_rows::unit_sign(ui, units);
        }
        if on_node.of == NodeOf::Synapse {
            if let Some(NodeValue::Number(number)) = changed {
                self.edit_synapse(model, |synapse| {
                    area_rows::set_number(synapse, &row.field, number);
                });
            }
            return;
        }
        if row.only_here.is_some() {
            self.only_here(ui, model, row, &on_node.name);
        }
        if let Some(value) = changed {
            self.edit_synapse(model, |synapse| {
                synapse_rows::set_only_here(synapse, row, value);
            });
        }
    }

    /// The box of `value` on a row of the Synapse itself, the Kinesis or the Glia, as on that node. Returns what it was
    /// changed to.
    fn value_box(
        &self,
        ui: &mut Ui,
        model: NodeId,
        row: &PropertyRow,
        (of, value): (NodeOf, NodeValue),
    ) -> Option<NodeValue> {
        match value {
            NodeValue::Number(mut value) => {
                let id = self.row_id("row_number", model, &row.field);
                let numbers = match of {
                    NodeOf::Synapse => row.numbers.clone()?,
                    NodeOf::Kinesis => kinesis_rows::numbers(&row.field, row.units),
                    NodeOf::Glia => glia_rows::numbers(&row.field),
                };
                let (_, changed) = number_box::show(ui, id, &mut value, &numbers, None);
                changed.then_some(NodeValue::Number(value))
            }
            NodeValue::Colour(mut colour) => {
                let alpha = glia_rows::alpha(&row.field);
                let changed = colour_picker::button(ui, &mut colour, alpha);
                changed.then_some(NodeValue::Colour(colour))
            }
            NodeValue::Option(now) => {
                let id = self.row_id("row_option", model, &row.field);
                let picked = match of {
                    NodeOf::Synapse => None,
                    NodeOf::Kinesis => kinesis_rows::side_buttons(ui, id, now),
                    NodeOf::Glia => {
                        let options = list_options(&row.field).unwrap_or_default();
                        // WHY: the four blend modes side by side would push "only here" off a narrow row.
                        if options.len() > 2 {
                            option_list(ui, id, options, now)
                        } else {
                            glia_rows::option_buttons(ui, id, options, now)
                        }
                    }
                };
                picked.map(NodeValue::Option)
            }
        }
    }

    /// After a value set on this row only: a × that takes it off, so the row has the value on the
    /// node called `name` again, and "only here".
    fn only_here(&mut self, ui: &mut Ui, model: NodeId, row: &PropertyRow, name: &str) {
        let size = vec2(pieces::CLOSE_SIZE, pieces::CLOSE_SIZE);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let id = self.row_id("row_back", model, &row.field);
        let back = ui.interact(rect, id, Sense::click());
        pieces::paint_close(ui.painter(), rect, back.hovered());
        if back
            .on_hover_text(format!("Back to the value on {name}"))
            .clicked()
        {
            self.edit_synapse(model, |synapse| {
                synapse.slots.set_formula(&row.field, None);
            });
        }
        let note = RichText::new("only here")
            .small()
            .color(theme::palette(ui.ctx()).note);
        ui.add(egui::Label::new(note).truncate())
            .on_hover_text(format!(
                "Set on this row, for this Synapse only. {name} keeps its own value."
            ));
    }

    /// The row's ƒ line: `PositionX =` and its formula, red when it is wrong (D48, answer 2).
    fn formula_line(&mut self, ui: &mut Ui, model: NodeId, view: &RowView, wrong: bool) {
        let row = &view.row;
        ui.horizontal(|ui| {
            ui.add_space(NIB_SIZE);
            ui.label(RichText::new(format!("{} =", row.field)).monospace().weak());
            let mut notes = Vec::new();
            if row.typed {
                notes.push("changed by hand");
            }
            match row.units {
                Some(Units::Fit) => notes.push("fit"),
                Some(Units::Pixels) => notes.push("px"),
                None => {}
            }
            let note = (!notes.is_empty()).then(|| format!("({})", notes.join(", ")));
            let note_width = note.as_ref().map_or(0.0, |_| 90.0);
            let current = row.formula.clone().unwrap_or_default();
            let id = self.row_id("row_formula", model, &row.field);
            let width = ui.available_width() - note_width;
            if let Some(typed) = committed_text(ui, id, &current, width, wrong) {
                self.edit_synapse(model, |synapse| {
                    synapse_rows::set_row_formula(synapse, row, &typed);
                });
            }
            if let Some(note) = note {
                ui.label(RichText::new(note).small().weak());
            }
        });
    }

    /// Plugs whatever was dragged and let go over the row `pin` onto it.
    fn take_drop_at(&mut self, context: &egui::Context, snarl: &Snarl<GraphNode>, pin: InPinId) {
        if let Some(dropped) = super::take_dropped(context) {
            self.drop(snarl, dropped, pin);
        }
    }

    /// Where the chip of `plugged` is, if a Signal is dragged over it that can take its place, empty or not:
    /// another one of the same type (Refactor 38, 34c). Beside the chip, a Signal is added to the row.
    fn swapped(&self, ui: &Ui, pin: InPinId, plugged: &Plugged) -> Option<Rect> {
        let same_type = if let Some(dragged) = egui::DragAndDrop::payload::<DraggedPiece>(ui.ctx())
        {
            let is_other =
                matches!(dragged.piece, Piece::Output(from) if Some(from) != plugged.from);
            is_other && dragged.nib == plugged.nib
        } else if let Some(input) = egui::DragAndDrop::payload::<DraggedInput>(ui.ctx()) {
            let nib = match &*input {
                DraggedInput::Signal { kind, .. } => Nib::Value(match kind {
                    SignalKind::Axis => ValueType::Number,
                    SignalKind::Button => ValueType::Boolean,
                }),
                DraggedInput::Device(_) | DraggedInput::Plugin(_) => return None,
            };
            nib == plugged.nib
        } else {
            false
        };
        if !same_type {
            return None;
        }
        // WHY: the chip is drawn after its row takes the drop, so this is where it was last.
        let chip = ui
            .ctx()
            .read_response(self.id("piece", NameField::Slot(pin)))?;
        self.pointer_on(&chip).then_some(chip.rect)
    }

    /// Puts the Signal let go over the chip of `plugged` in the place of that one, on every row of the Synapse.
    fn swap_at(
        &mut self,
        context: &egui::Context,
        snarl: &Snarl<GraphNode>,
        pin: InPinId,
        plugged: &Plugged,
    ) {
        let Source::Node(model) = snarl[pin.node].source else {
            return;
        };
        let at = (model, plugged.input);
        let swap =
            |viewer: &mut Self, from: Endpoint, label: &str| viewer.swap_signal(at, from, label);
        let edits = match super::take_dropped(context) {
            Some(Dropped::Piece(dragged)) => match dragged.piece {
                Piece::Output(from) => swap(self, from, &dragged.label),
                _ => return,
            },
            Some(Dropped::Input(input)) => self.plug_input(snarl, (&input, pin), swap),
            _ => return,
        };
        self.edits.merge(edits);
    }

    /// Takes the Signal on `input` off its row of the Synapse at `model`.
    pub(super) fn unplug_signal(&mut self, model: NodeId, input: PinId) {
        if let Some(synapse) = synapse_rows::unplug_signal(self.graph, self.library, model, input) {
            self.synapses_changed(vec![synapse]);
        }
    }

    /// Hands Synapses changed on the graph back to be saved, with the Vizlet, whose wires may
    /// have changed too.
    fn synapses_changed(&mut self, synapses: Vec<starvizion_model::Synapse>) {
        if synapses.is_empty() {
            return;
        }
        self.edits.merge(Edits {
            graph_changed: true,
            items: synapses.into_iter().map(Item::Synapse).collect(),
            ..Edits::default()
        });
    }

    /// Edits the Synapse at `model` with `edit` and hands it back to be saved, if it changed.
    pub(super) fn edit_synapse(
        &mut self,
        model: NodeId,
        edit: impl FnOnce(&mut starvizion_model::Synapse),
    ) {
        let Some(before) = synapse_at(self.graph, self.library, model) else {
            return;
        };
        let mut after = before.clone();
        edit(&mut after);
        if after == *before {
            return;
        }
        self.library.insert_synapse(after.clone());
        self.edits.merge(Edits {
            items: vec![Item::Synapse(after)],
            ..Edits::default()
        });
    }
}

/// The box of `value`, one of a button's two on `row`. Returns what it was changed to.
/// What the folded title of a group says of its `rows`.
pub(super) fn state_of(rows: &[&PropertyRow], errors: &FormulaErrors) -> &'static str {
    if rows.iter().any(|row| errors.fields.contains(&row.field)) {
        " (⚠ an error in a formula)"
    } else if rows.iter().any(|row| row.in_use()) {
        " (in use)"
    } else {
        ""
    }
}

fn button_value_box(ui: &mut Ui, id: Id, row: &PropertyRow, value: NodeValue) -> Option<NodeValue> {
    match value {
        NodeValue::Number(mut number) => {
            let numbers = row.numbers.as_ref()?;
            let (_, changed) = number_box::show(ui, id, &mut number, numbers, None);
            changed.then_some(NodeValue::Number(number))
        }
        NodeValue::Colour(mut colour) => {
            let alpha = glia_rows::alpha(&row.field);
            let changed = colour_picker::button(ui, &mut colour, alpha);
            changed.then_some(NodeValue::Colour(colour))
        }
        NodeValue::Option(now) => {
            let options = row.list.map_or(&[][..], |list| list.options);
            option_list(ui, id, options, now).map(NodeValue::Option)
        }
    }
}

/// A list of `options` that opens, showing the one it is `now`. Returns another one picked.
fn option_list(
    ui: &mut Ui,
    id: Id,
    options: &[&'static str],
    now: &'static str,
) -> Option<&'static str> {
    let mut picked = now;
    egui::ComboBox::from_id_salt(id)
        .selected_text(now)
        .width(PICK_WIDTH)
        .show_ui(ui, |ui| {
            for &option in options {
                ui.selectable_value(&mut picked, option, option);
            }
        });
    (picked != now).then_some(picked)
}

/// What one of a button's two values says when hovered; `set` is `None` while it follows the node.
fn value_tip(row: &PropertyRow, when: When, set: Option<NodeValue>) -> String {
    let state = match when {
        When::Released => "while the button is up",
        When::Pressed => "while the button is pressed",
    };
    if set.is_some() {
        return format!("{} {state}, in this Synapse only", row.label);
    }
    let several = row.own.as_deref().filter(|own| own.contains(", "));
    let several = several.map_or(String::new(), |own| {
        format!(" Each Engram has its own here: {own}.")
    });
    format!(
        "{} {state}: as on {}. Change it here to set another, in this Synapse only.{several}",
        row.label,
        node_of(row)
    )
}

/// What the node a row's own value is on is called.
fn node_of(row: &PropertyRow) -> &str {
    let on_node = row.on_node.as_ref();
    on_node.map_or("the Engram", |on_node| on_node.name.as_str())
}

/// The unit of the number `row` drives, as beside its box on its node; "" if it has none.
fn unit_of(row: &PropertyRow) -> &'static str {
    let Some(numbers) = &row.numbers else {
        return "";
    };
    match row.units {
        Some(Units::Pixels) => "px",
        _ if numbers.percent => "%",
        _ if Reach::of(&row.field).is_some() => signal_reach::unit(&row.field),
        _ if matches!(row.field.as_str(), FIELD_SHADOW_X | FIELD_SHADOW_Y) => "px",
        _ => kinesis_rows::effect_unit(&row.field),
    }
}

/// What a row holds: all of `rect` but the hole at its left and a little at its right.
fn inside_row(rect: Rect) -> Rect {
    Rect::from_min_max(
        pos2(rect.left() + NIB_SIZE + 6.0, rect.top()),
        pos2(rect.right() - 6.0, rect.bottom()),
    )
}

/// The Vizlet's width or height now, as plain words that can be dragged onto a row.
fn size_chip(ui: &mut Ui, id: Id, size: &SizeRow) -> Response {
    let text = format!("{}", (size.value * 100.0).round() / 100.0);
    let galley = pieces::elided(ui, &text, 80.0);
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x, ROUND - 2.0), Sense::hover());
    let text_at = pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    let colour = ui.visuals().weak_text_color();
    ui.painter()
        .galley_with_override_text_color(text_at, galley, colour);
    let used = match &size.used_by[..] {
        [] => "not used here".to_owned(),
        readers => format!("used by {}", readers.join(", ")),
    };
    let measure = size.label.trim_start_matches("Vizlet ").to_lowercase();
    ui.interact(rect, id, Sense::click_and_drag())
        .on_hover_text(format!(
            "{}: the Vizlet's {measure} now, in pixels, {used}. Drag the number onto a row, or type {} in a formula.",
            size.name, size.name
        ))
}

/// What a row without a Signal shows: its formula's start, or the value its Engrams keep.
fn resting(ui: &mut Ui, row: &PropertyRow) {
    if let Some(formula) = &row.formula {
        let text = format!("ƒ {}", short(formula));
        let text = RichText::new(text)
            .monospace()
            .color(theme::palette(ui.ctx()).note);
        ui.add(egui::Label::new(text).truncate())
            .on_hover_text(formula);
        return;
    }
    let text = match &row.own {
        Some(own) => RichText::new(own).weak(),
        None => RichText::new("No Signal Connected").italics().weak(),
    };
    ui.add(egui::Label::new(text).truncate());
}

/// The first words of a formula, for its row.
fn short(formula: &str) -> String {
    const LONGEST: usize = 16;
    let formula = formula.trim();
    if formula.chars().count() <= LONGEST {
        return formula.to_owned();
    }
    let mut cut: String = formula.chars().take(LONGEST).collect();
    cut.push('…');
    cut
}

/// A text field that hands back what was typed only when the user is done: Enter or a
/// click elsewhere. Escape puts the text back. `wrong` shows the text red.
pub fn committed_text(
    ui: &mut Ui,
    id: Id,
    current: &str,
    width: f32,
    wrong: bool,
) -> Option<String> {
    let mut text = ui
        .data_mut(|data| data.get_temp::<String>(id))
        .unwrap_or_else(|| current.to_owned());
    let mut field = egui::TextEdit::singleline(&mut text)
        .id(id)
        .code_editor()
        .desired_width(width.max(40.0));
    if wrong {
        field = field.text_color(ui.visuals().error_fg_color);
    }
    let response = ui.add(field);
    if response.has_focus() {
        ui.data_mut(|data| data.insert_temp(id, text));
        return None;
    }
    ui.data_mut(|data| data.remove::<String>(id));
    let escaped = ui.input(|input| input.key_pressed(egui::Key::Escape));
    (response.lost_focus() && !escaped && text != current).then_some(text)
}

/// A chip for a Signal on a row: its name on its colour, × at its end; grey once its source has
/// gone.
///
/// The name is cut short with "…" where the chip would be wider than the room left in the row.
fn chip(ui: &mut Ui, id: Id, plugged: &Plugged) -> (Response, Response) {
    let chrome = 12.0 + pieces::CLOSE_SIZE;
    let galley = pieces::elided(
        ui,
        &plugged.label,
        (ui.available_width() - chrome).max(16.0),
    );
    let size = vec2(galley.size().x + chrome, ROUND - 2.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let body = ui.interact(rect, id, Sense::click_and_drag());
    let (colour, tip) = match plugged.from {
        Some(_) => (
            pieces::colour(ui.ctx(), plugged.nib),
            "Drag to pull it off; click to rename. Drop another Signal on it to put that in its place",
        ),
        None => (
            Color32::GRAY,
            "Nothing feeds it, so it counts as 0 or off. Drop a Signal on it: the formula stays",
        ),
    };
    let dark = pieces::body_fill(theme::palette(ui.ctx()), colour);
    ui.painter().rect(
        rect,
        4.0,
        dark,
        Stroke::new(1.0, colour),
        StrokeKind::Inside,
    );
    let text_at = pos2(rect.left() + 5.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(text_at, galley, Color32::WHITE);
    let close_rect = Rect::from_center_size(
        pos2(
            rect.right() - 3.0 - pieces::CLOSE_SIZE / 2.0,
            rect.center().y,
        ),
        vec2(pieces::CLOSE_SIZE, pieces::CLOSE_SIZE),
    );
    let close = ui.interact(close_rect, id.with("unplug"), Sense::click());
    pieces::paint_close(ui.painter(), close_rect, close.hovered());
    let close = close.on_hover_text("Unplug; the row stays");
    let body = body.on_hover_text(tip);
    (body, close)
}

/// How much of a row the × after a removable input takes: the small button, and the space
/// before it.
pub(super) fn remove_width(ui: &Ui) -> f32 {
    button_width(ui, "×")
}

/// How wide a button that says `label` is, with the space beside it.
pub(super) fn button_width(ui: &Ui, label: &str) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let words = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER)
        .size()
        .x;
    words + 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x
}

/// A round bevelled button (Mockup E): light, with a dark ring, raised; `pressed` fills it dark.
/// `paint` draws its icon in the ink colour.
fn round_button(
    ui: &mut Ui,
    pressed: bool,
    paint: impl FnOnce(&Painter, Rect, Color32),
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ROUND, ROUND), Sense::click());
    paint_round(ui, rect, &response, pressed, paint);
    response
}

/// Paints a [`round_button`] at `rect`, `ROUND` across, which `response` is the click of.
pub fn paint_round(
    ui: &Ui,
    rect: Rect,
    response: &Response,
    pressed: bool,
    paint: impl FnOnce(&Painter, Rect, Color32),
) {
    let (face, ink) = if pressed { (INK, FACE) } else { (FACE, INK) };
    let face = if response.hovered() && !pressed {
        Color32::WHITE
    } else {
        face
    };
    paint_round_in(ui, rect, response, (face, ink), paint);
}

/// As [`paint_round`], for something that is on or off: green while it is on, and white while it is off, with a dark
/// sign (D120).
pub fn paint_round_switch(
    ui: &Ui,
    rect: Rect,
    response: &Response,
    is_on: bool,
    paint: impl FnOnce(&Painter, Rect, Color32),
) {
    let face = match (is_on, response.hovered()) {
        (true, false) => POSTER.on,
        (true, true) => POSTER.on.lerp_to_gamma(Color32::WHITE, 0.3),
        (false, false) => FACE,
        (false, true) => Color32::WHITE,
    };
    paint_round_in(ui, rect, response, (face, INK), paint);
    if response.has_focus() {
        let ring = (2.0, theme::palette(ui.ctx()).hot);
        ui.painter().circle_stroke(rect.center(), ROUND / 2.0, ring);
    }
}

/// As [`paint_round_switch`], for one that cannot be used (D125): flat, a dimmed green disc with a dark sign while it
/// is on, and an empty ring with a light sign while it is off.
///
/// WHY: the two dimmed colours alone are too close for those who cannot tell green from white.
pub fn paint_round_grayed(
    painter: &Painter,
    rect: Rect,
    is_on: bool,
    paint: impl FnOnce(&Painter, Rect, Color32),
) {
    const DIMMED: f32 = 0.6;
    let (centre, radius) = (rect.center(), ROUND / 2.0 - 1.5);
    let ink = if is_on {
        painter.circle_filled(centre, radius, POSTER.on.gamma_multiply(DIMMED));
        INK
    } else {
        let light = FACE.gamma_multiply(DIMMED);
        painter.circle_stroke(centre, radius - 0.75, Stroke::new(1.5, light));
        light
    };
    let icon = Rect::from_center_size(centre, vec2(radius * 1.3, radius * 1.3));
    paint(painter, icon, ink);
}

fn paint_round_in(
    ui: &Ui,
    rect: Rect,
    response: &Response,
    (face, ink): (Color32, Color32),
    paint: impl FnOnce(&Painter, Rect, Color32),
) {
    let down = response.is_pointer_button_down_on();
    let lift = if down { 0.0 } else { -1.5 };
    let centre = rect.center() + vec2(0.0, lift);
    let radius = ROUND / 2.0 - 1.5;
    let painter = ui.painter();
    if !down {
        painter.circle_filled(
            rect.center() + vec2(0.0, 1.5),
            radius,
            Color32::from_gray(0x7A),
        );
    }
    painter.circle(centre, radius, face, Stroke::new(2.0, INK));
    let icon = Rect::from_center_size(centre, vec2(radius * 1.3, radius * 1.3));
    paint(painter, icon, ink);
}

/// The small square bevelled button of Position X and Y (D48, answer 3; D69), on a Synapse's row and
/// on the Kinesis: Fit shows a frame with
/// 8 arrows out from the centre, Pixels a 4 × 4 dot grid. Its tooltip names the state.
pub fn units_button(ui: &mut Ui, id: Id, units: Units) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(SQUARE, SQUARE), Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
    let down = response.is_pointer_button_down_on();
    let painter = ui.painter();
    let face = rect.translate(vec2(0.0, if down { 0.0 } else { -1.0 }));
    if !down {
        painter.rect_filled(
            rect.translate(vec2(0.0, 1.0)),
            3.0,
            Color32::from_gray(0x7A),
        );
    }
    let fill = if response.hovered() {
        Color32::WHITE
    } else {
        FACE
    };
    painter.rect(face, 3.0, fill, Stroke::new(1.5, INK), StrokeKind::Inside);
    let inner = face.shrink(4.0);
    let stroke = Stroke::new(1.0, INK);
    match units {
        Units::Fit => {
            let c = inner.center();
            for (dx, dy) in [
                (1.0, 0.0),
                (-1.0, 0.0),
                (0.0, 1.0),
                (0.0, -1.0),
                (1.0, 1.0),
                (1.0, -1.0),
                (-1.0, 1.0),
                (-1.0, -1.0),
            ] {
                let tip = c + vec2(dx * inner.width() / 2.0, dy * inner.height() / 2.0);
                painter.line_segment([c, tip], stroke);
                painter.circle_filled(tip, 1.0, INK);
            }
        }
        Units::Pixels => {
            for i in 0..4 {
                for j in 0..4 {
                    let at = inner.min
                        + vec2(
                            inner.width() * (i as f32 + 0.5) / 4.0,
                            inner.height() * (j as f32 + 0.5) / 4.0,
                        );
                    painter.circle_filled(at, 0.9, INK);
                }
            }
        }
    }
    let tip = match units {
        Units::Fit => {
            "Fit: 0 = the centre, 100% = the edge. In a formula the edge is 1, so 50% is 0.5"
        }
        Units::Pixels => "Pixels: 1 = 1 pixel from the centre",
    };
    response.on_hover_text(format!(
        "{tip}\nSwitching keeps the drawing where it is. The Kinesis and its Synapse always show \
         the same choice."
    ))
}

/// A line with an arrow head at each end, across or down.
fn paint_double_arrow(painter: &Painter, rect: Rect, ink: Color32, vertical: bool) {
    let stroke = Stroke::new(1.8, ink);
    let (a, b) = if vertical {
        (rect.center_top(), rect.center_bottom())
    } else {
        (rect.left_center(), rect.right_center())
    };
    painter.line_segment([a, b], stroke);
    let head = rect.width() * 0.25;
    let along = (b - a).normalized();
    let across = vec2(-along.y, along.x);
    for (tip, back) in [(a, along), (b, -along)] {
        painter.line_segment([tip, tip + back * head + across * head], stroke);
        painter.line_segment([tip, tip + back * head - across * head], stroke);
    }
}

/// Most of a circle with an arrowhead at its end, going clockwise, or `counter` clockwise.
fn paint_turn_arrow(painter: &Painter, rect: Rect, ink: Color32, counter: bool) {
    let stroke = Stroke::new(1.8, ink);
    let radius = rect.width() * 0.45;
    let side = if counter { -1.0 } else { 1.0 };
    let at = |angle: f32| rect.center() + radius * vec2(side * angle.cos(), angle.sin());
    let (start, sweep) = (-0.25 * std::f32::consts::PI, 1.5 * std::f32::consts::PI);
    let points: Vec<Pos2> = (0..=16)
        .map(|step| at(start + sweep * step as f32 / 16.0))
        .collect();
    let tip = points[16];
    let back = (points[14] - tip).normalized();
    let across = vec2(-back.y, back.x);
    painter.add(Shape::line(points, stroke));
    let head = rect.width() * 0.3;
    for across in [across, -across] {
        painter.line_segment([tip, tip + back * head + across * head], stroke);
    }
}

/// The Fill colour button's face: the colour picked, or half red, half blue for "each Engram's
/// own colour" (Mockup E).
fn paint_colour_disc(painter: &Painter, rect: Rect, colour: Option<Rgba>) {
    let radius = rect.width() / 2.0 + 1.0;
    match colour {
        Some(Rgba { r, g, b, a }) => {
            painter.circle_filled(
                rect.center(),
                radius,
                Color32::from_rgba_unmultiplied(r, g, b, a),
            );
        }
        None => {
            let half = |from: f32, colour: Color32| {
                let points: Vec<Pos2> = std::iter::once(rect.center())
                    .chain((0..=16).map(|step| {
                        let angle = from + std::f32::consts::PI * step as f32 / 16.0;
                        rect.center() + vec2(angle.cos(), angle.sin()) * radius
                    }))
                    .collect();
                painter.add(Shape::convex_polygon(points, colour, Stroke::NONE));
            };
            half(
                -std::f32::consts::FRAC_PI_2,
                Color32::from_rgb(0xE3, 0x1B, 0x1B),
            );
            half(
                std::f32::consts::FRAC_PI_2,
                Color32::from_rgb(0x3B, 0x82, 0xF6),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use starvizion_model::{GraphPosition, NodeKind, Synapse};

    use super::super::tests::{Bench, row, synapse, words_at};
    use super::super::{NewNode, add_node};
    use super::*;

    /// A graph with one Synapse, without an Engram.
    struct Alone {
        bench: Bench,
        synapse: NodeId,
    }

    impl Alone {
        fn new() -> Alone {
            let mut bench = Bench::new();
            let old = bench.document.vizlet.graph.nodes().to_vec();
            for node in old {
                bench.document.vizlet.graph.remove_node(node.id).unwrap();
            }
            let graph = &mut bench.document.vizlet.graph;
            let at = GraphPosition {
                x: -100.0,
                y: -300.0,
            };
            let added = add_node(graph, NewNode::Synapse, at, &mut bench.library);
            let synapse = added.1.unwrap();
            let mut alone = Alone { bench, synapse };
            alone.settle();
            alone
        }

        fn settle(&mut self) {
            for _ in 0..3 {
                self.bench.frame(Vec::new());
            }
        }

        fn on_row(&self, what: &str, field: &str) -> Id {
            let vizlet = self.bench.document.vizlet.id();
            Id::unique((what, vizlet, self.synapse, field))
        }

        fn title(&self) -> Id {
            section_id(self.bench.document.vizlet.id(), self.synapse, Section::Area)
        }

        fn is_folded(&self) -> bool {
            let graph = &self.bench.document.vizlet.graph;
            let node = graph.node(self.synapse).unwrap();
            node.folded.contains(&Section::Area)
        }

        /// Whether the folded title says `note`.
        fn says(&mut self, note: &str) -> bool {
            let words = format!("DRAWING SIZE AND PLACE ({note})");
            words_at(&mut self.bench, &words).is_some()
        }

        fn now(&self) -> &Synapse {
            synapse(&self.bench, self.synapse)
        }

        /// The middle of the part with this id, on screen.
        fn at(&self, id: Id) -> Pos2 {
            let response = self.bench.context.read_response(id).expect("it was drawn");
            self.bench.document.view.to_screen() * response.rect.center()
        }

        fn click(&mut self, id: Id) {
            self.bench.click_screen(self.at(id));
            self.settle();
        }

        fn type_at(&mut self, id: Id, typed: &str) {
            self.click(id);
            self.bench.type_text(typed);
            self.bench.press(egui::Key::Enter);
            self.settle();
        }
    }

    #[test]
    fn size_and_place_show_without_a_click_also_with_filled_only() {
        let mut alone = Alone::new();
        for view in [RowsView::All, RowsView::Filled] {
            let (synapse, graph) = (alone.synapse, &mut alone.bench.document.vizlet.graph);
            graph.set_rows_view(synapse, view).unwrap();
            alone.settle();
            let rows = ["Synapse Width", "Synapse Height", "Synapse X", "Synapse Y"];
            for words in rows.into_iter().chain(["DRAWING SIZE AND PLACE", "Anchor"]) {
                assert!(words_at(&mut alone.bench, words).is_some(), "{words}");
            }
        }
        assert_eq!(alone.now().area, starvizion_model::Area::default());
    }

    #[test]
    fn size_and_place_fold_with_a_click_and_the_title_says_what_is_set() {
        let mut alone = Alone::new();
        assert!(!alone.is_folded(), "open on a new Synapse");
        alone.click(alone.title());
        assert!(alone.is_folded() && alone.says("whole Vizlet"));
        assert!(words_at(&mut alone.bench, "Synapse Width").is_none());
        alone.click(alone.title());
        assert!(!alone.is_folded());

        alone.type_at(alone.on_row("row_number", "SynapseWidth"), "50");
        alone.click(alone.title());
        assert!(alone.says("changed"));
    }

    #[test]
    fn a_signal_let_go_on_the_folded_size_opens_it() {
        let mut alone = Alone::new();
        alone.click(alone.title());
        let (axis, title) = (alone.bench.axis(1), alone.at(alone.title()));
        let said = alone.bench.drop_at(axis, title).refused;
        let said = said.expect("it says where to drop it");
        assert!(
            said.starts_with("DRAWING SIZE AND PLACE is open now"),
            "{said}"
        );
        assert!(!alone.is_folded() && alone.now().inputs().is_empty());
        alone.settle();

        let on = row(&alone.bench, alone.synapse, "SynapseX");
        let (axis, at) = (alone.bench.axis(1), alone.bench.row_rect(on).center());
        assert_eq!(alone.bench.drop_at(axis, at).refused, None);
        alone.settle();
        alone.click(alone.title());
        assert!(alone.says("in use"));
    }

    #[test]
    fn a_width_is_typed_as_a_percentage_and_goes_to_pixels_and_back() {
        let mut alone = Alone::new();
        let whole = f64::from(alone.bench.document.vizlet.window.size.width());
        let width = |alone: &Alone| alone.now().area.width;
        alone.type_at(alone.on_row("row_number", "SynapseWidth"), "50");
        assert_eq!(
            (width(&alone).value, width(&alone).units),
            (0.5, Units::Fit)
        );
        alone.click(alone.on_row("row_units", "SynapseWidth"));
        let pixels = (whole / 2.0, Units::Pixels);
        assert_eq!((width(&alone).value, width(&alone).units), pixels);
        alone.click(alone.on_row("row_units", "SynapseWidth"));
        assert_eq!(
            (width(&alone).value, width(&alone).units),
            (0.5, Units::Fit)
        );
        assert_eq!(alone.now().slots.formula("SynapseWidth"), None);
    }

    #[test]
    fn a_dot_of_the_anchor_is_picked_with_a_click_and_moves_no_number() {
        let mut alone = Alone::new();
        let before = alone.now().area;
        let anchor = alone.on_row("synapse_anchor", "Anchor");
        alone.click(crate::kinesis_rows::dot_id(anchor, -1.0, 1.0));
        let area = alone.now().area;
        assert_eq!(area.anchor, starvizion_model::Anchor { x: -1, y: 1 });
        assert_eq!(
            (area.width, area.x, area.y),
            (before.width, before.x, before.y)
        );
    }

    #[test]
    fn a_signal_let_go_on_a_row_of_the_size_drives_it() {
        let mut alone = Alone::new();
        let on = row(&alone.bench, alone.synapse, "SynapseX");
        let (axis, at) = (alone.bench.axis(1), alone.bench.row_rect(on).center());
        let edits = alone.bench.drop_at(axis, at);
        assert_eq!(edits.refused, None);
        assert_eq!(alone.now().slots.formula("SynapseX"), Some("Axis1"));
    }

    #[test]
    fn a_text_says_whose_edge_it_wraps_at() {
        use crate::engram_rows::Edge;
        let mut alone = Alone::new();
        let graph = &mut alone.bench.document.vizlet.graph;
        let at = GraphPosition { x: 400.0, y: 0.0 };
        let engram = add_node(graph, NewNode::Engram, at, &mut alone.bench.library).1;
        let engram = engram.unwrap();
        let NodeKind::Engram(id) = graph.node(engram).unwrap().kind else {
            panic!("not an Engram");
        };
        assert_eq!(Edge::of(id, graph), Edge::Vizlet);
        let from = Endpoint {
            node: engram,
            port: Port::Fixed,
        };
        let added = super::super::add_pin(graph, &mut alone.bench.library, from, alone.synapse);
        assert_eq!(added.refused, None);
        assert_eq!(Edge::of(id, graph), Edge::Synapse);
    }
}
