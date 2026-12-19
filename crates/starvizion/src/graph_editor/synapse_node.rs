//! A Synapse node as Mockup E draws it (D48), in two sides. On the left the Engram properties box,
//! one row per property of the Engrams plugged in, each row a slot for one Signal, then the Engram
//! notches and "drop an Engram here"; on the right the Outputs box and the narrow "Output" column
//! that adds outputs. The Outputs side is only as wide as it needs; the left side gets the rest
//! (Alan, 2026-12-18). The draw piece sits in the title bar.
//!
//! egui-snarl draws a node's inputs, then its outputs, one pin at a time. The first input draws
//! the whole left half and the first output the whole right half; they note where each row's,
//! notch's and piece's wire attaches, and every other pin of the node only hands that place back.
//! The draw piece is drawn with the title, after the pins, so its place is kept from the frame
//! before, measured from the node's corner.

use std::collections::{HashMap, HashSet};

use eframe::egui::{
    self, Align, Color32, Id, Layout, Painter, Pos2, Rect, Response, RichText, Sense, Shape,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};
use egui_snarl::{InPinId, NodeId as SnarlId, OutPinId, Snarl};
use starvizion_model::{Item, NodeId, PinId, Rgba, RowsView, Units, ValueType};

use super::{DraggedPiece, Edits, NameField, Viewer, synapse_at};
use crate::graph_view::{
    self, GraphNode, NameOf, Nib, OutputView, Piece, PinRole, RowView, Source,
};
use crate::pieces::{self, NIB_SIZE, PieceLook, PinState};
use crate::synapse_check::{ErrorCache, FormulaErrors};
use crate::synapse_rows::{self, Drive};

/// How wide the Engram properties side of a Synapse node is until it is resized. The Outputs side
/// is only as wide as its rows and the "Output" column need (Alan, 2026-12-18; was D48's two
/// equal halves).
pub const PROPERTIES_WIDTH: f32 = 330.0;
/// The narrowest the Engram properties side gets when the Synapse is dragged smaller: a row's
/// hole, its round button, a short chip, the Fit / Pixels button and ƒ still fit.
pub const SMALLEST_PROPERTIES: f32 = 180.0;
/// The least and the most an output's text takes in its row.
const OUTPUT_TEXT: (f32, f32) = (60.0, 180.0);
/// The most an output's piece takes in its row; a longer name is cut short.
const OUTPUT_PIECE: f32 = 140.0;
/// Space inside the "Output" column, around its word and buttons.
const COLUMN_PAD: f32 = 4.0;
/// The narrowest the draw piece in the title bar gets, its name cut short.
const SMALLEST_PIECE: f32 = 56.0;
/// How tall a property row and an output row are (D48: the same).
const ROW_HEIGHT: f32 = 34.0;
/// A round bevelled button's size across.
pub const ROUND: f32 = 24.0;
/// The Fit / Pixels button's size across.
const SQUARE: f32 = 18.0;
/// Space between items in a half.
const SPACING: Vec2 = vec2(6.0, 4.0);
/// The ink of a bevelled button, as Mockup E's.
const INK: Color32 = Color32::from_rgb(0x1D, 0x23, 0x30);
/// A button's face.
const FACE: Color32 = Color32::from_rgb(0xF4, 0xF5, 0xF7);
/// An "only" note (Mockup E).
const ONLY: Color32 = Color32::from_rgb(0xE0, 0x9A, 0x3A);

/// What the Synapse nodes of one graph keep between frames: which ƒ lines and formula
/// editors are open, where each draw piece sits, and the formula errors.
#[derive(Debug, Default)]
pub struct SynapseUi {
    formulas: HashSet<(NodeId, String)>,
    editors: HashSet<(NodeId, PinId)>,
    /// Where each draw piece's nib tip was, from the node's corner.
    draw_pieces: HashMap<NodeId, Vec2>,
    /// How wide each title bar needs to be, as last drawn: title, kind tag and the smallest draw
    /// piece. The halves are drawn before the title, so they go by the frame before.
    titles: HashMap<NodeId, f32>,
    errors: ErrorCache,
}

/// Which side of a node a pin is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    In,
    Out,
}

impl Viewer<'_> {
    /// Where the pin `index` on `side` of `node` was drawn this frame by its half, or the draw
    /// piece last frame; a hidden pin if it has no place.
    pub(super) fn half_pin(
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

    /// The draw piece in a drawing Synapse's title bar, at its right end: dragged by its name it
    /// takes the drawing, clicked it renames the Synapse.
    ///
    /// Also notes how wide the title bar needs to be, from its left at `left`.
    pub(super) fn draw_piece(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        node: SnarlId,
        left: f32,
    ) {
        let shown = &snarl[node];
        let Source::Node(model) = shown.source else {
            return;
        };
        let used = ui.cursor().min.x - left;
        let index = shown
            .outputs
            .iter()
            .position(|pin| pin.role == PinRole::Port(starvizion_model::Port::Fixed));
        let needed = used + index.map_or(0.0, |_| SMALLEST_PIECE);
        if self.synapse_ui.titles.insert(model, needed) != Some(needed) {
            // WHY: the halves were drawn before the title, at the width from the frame before.
            ui.ctx().request_repaint();
        }
        let Some(index) = index else {
            return;
        };
        let pin = shown.outputs[index].clone();
        let font = egui::TextStyle::Body.resolve(ui.style());
        let natural = ui
            .painter()
            .layout_no_wrap(pin.label.clone(), font, Color32::PLACEHOLDER)
            .size()
            .x
            + 12.0
            + NIB_SIZE;
        // WHY: at the right end of the node's width, not of the space left in the title bar,
        // which is as wide as the node was last frame: filling that kept a node from narrowing.
        let room = self.synapse_width(ui, shown, ui.spacing().item_spacing.x) - used;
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
            body.clone()
                .on_hover_text("Drag onto a NeuroNode, or onto another Synapse's Engram notches");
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
    }

    /// How wide the Synapse `shown` is inside its frame, with `between` the space between its
    /// sides: the width it was dragged to, or [`PROPERTIES_WIDTH`] beside its Outputs side; never
    /// narrower than its title bar needs or [`SMALLEST_PROPERTIES`] beside its Outputs side.
    pub(super) fn synapse_width(&self, ui: &Ui, shown: &GraphNode, between: f32) -> f32 {
        let outputs = outputs_width(ui, shown) + between;
        let title = match shown.source {
            Source::Node(model) => self.synapse_ui.titles.get(&model).copied(),
            Source::Vizlet => None,
        };
        shown
            .size
            .map_or(PROPERTIES_WIDTH + outputs, |size| size.width)
            .max(SMALLEST_PROPERTIES + outputs)
            .max(title.unwrap_or(0.0))
    }

    /// Makes the title bar of the Synapse `shown`, its left at `left`, as wide as the Synapse.
    pub(super) fn widen_synapse(&self, ui: &mut Ui, shown: &GraphNode, left: f32) {
        let width = self.synapse_width(ui, shown, ui.spacing().item_spacing.x);
        // WHY: `set_min_width` counts from where the next widget goes, after the space egui-snarl
        // keeps at the start of the title bar; the width is from its left.
        let top = pos2(left, ui.min_rect().top());
        ui.expand_to_include_rect(Rect::from_min_size(top, vec2(width, 0.0)));
    }

    /// How wide the Engram properties side of the Synapse `shown` is: what its Outputs side and
    /// the space between leave.
    fn properties_width(&self, ui: &Ui, shown: &GraphNode, between: f32) -> f32 {
        self.synapse_width(ui, shown, between) - between - outputs_width(ui, shown)
    }

    /// The formula errors of the Synapse at `model`, checked again only when it or its Engrams
    /// changed.
    fn errors(&mut self, model: NodeId) -> FormulaErrors {
        let Some(synapse) = synapse_at(self.graph, self.library, model) else {
            return FormulaErrors::default();
        };
        let engrams = synapse_rows::engrams_reaching(self.graph, model, self.library);
        self.synapse_ui
            .errors
            .errors(model, synapse, &engrams)
            .clone()
    }

    /// The left half: the Engram properties box, the Engram notches, "drop an Engram here" and
    /// any input on no row.
    pub(super) fn left_half(&mut self, ui: &mut Ui, snarl: &Snarl<GraphNode>, node: SnarlId) {
        let shown = snarl[node].clone();
        self.side_width = self.properties_width(ui, &shown, ui.spacing().item_spacing.x);
        let (Source::Node(model), Some(view)) = (shown.source, shown.synapse.as_ref()) else {
            return;
        };
        let errors = self.errors(model);
        ui.vertical(|ui| {
            ui.set_width(self.side_width);
            ui.spacing_mut().item_spacing = SPACING;
            if view.has_engram {
                self.properties_box(ui, snarl, node, model, view, &errors);
            } else {
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Nothing to draw yet. Drop an Engram to get its properties, or add \
                             outputs to use this as a constants Synapse.",
                        )
                        .small()
                        .weak(),
                    )
                    .wrap(),
                );
            }
            ui.add_space(4.0);
            let mut loose_caption = false;
            for (index, pin) in shown.inputs.iter().enumerate() {
                if pin.row.is_some() || pin.role == PinRole::Half {
                    continue;
                }
                let loose = matches!(pin.nib, Nib::Value(_));
                if loose && !loose_caption {
                    loose_caption = true;
                    ui.label(
                        RichText::new("Other inputs, read by formulas")
                            .small()
                            .weak(),
                    );
                }
                let id = InPinId { node, input: index };
                // WHY: room for the × of an input that can be removed, a small button after it.
                let removable = matches!(pin.role, PinRole::Port(starvizion_model::Port::Pin(_)));
                let width = self.side_width - if removable { remove_width(ui) } else { 0.0 };
                let look = ui.horizontal(|ui| self.slot(ui, snarl, id, width)).inner;
                self.anchors.insert((node, Side::In, index), look.anchor);
            }
        });
    }

    fn properties_box(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        node: SnarlId,
        model: NodeId,
        view: &graph_view::SynapseView,
        errors: &FormulaErrors,
    ) {
        let frame = ui.painter().add(Shape::Noop);
        let top = ui.cursor().min;
        ui.label(
            RichText::new("Engram properties")
                .small()
                .strong()
                .color(pieces::colour(Nib::Engram)),
        );
        let rows_view = view.rows_view;
        let shown = &snarl[node];
        for (at, row) in view.rows.iter().enumerate() {
            if !row.row.shown_in(rows_view) {
                continue;
            }
            let Some(index) = shown.inputs.iter().position(|pin| pin.row == Some(at)) else {
                continue;
            };
            let pin = InPinId { node, input: index };
            self.property_row(ui, snarl, pin, model, row);
            let open = (model, row.row.field.clone());
            if self.synapse_ui.formulas.contains(&open) {
                self.formula_line(ui, model, row, errors.fields.contains(&row.row.field));
            }
        }
        if rows_view == RowsView::Filled && !view.rows.iter().any(|row| row.row.in_use()) {
            ui.label(RichText::new("No rows in use yet").small().italics().weak());
        }
        if !view.rows.is_empty() {
            self.rows_view_buttons(ui, model, view);
        }
        let rect = Rect::from_min_max(
            top - vec2(4.0, 2.0),
            pos2(top.x + self.side_width + 4.0, ui.cursor().min.y),
        );
        let outline = Shape::rect_stroke(
            rect,
            6.0,
            Stroke::new(1.5, pieces::colour(Nib::Engram)),
            StrokeKind::Outside,
        );
        ui.painter().set(frame, outline);
        ui.add_space(2.0);
    }

    /// "More" and "Filled only", side by side, each half the box's width. More shows every row
    /// and, pressed again, the usual ones; Filled only shows the rows in use and, pressed again,
    /// every row. The view is kept in the graph, so it is saved.
    fn rows_view_buttons(&mut self, ui: &mut Ui, model: NodeId, view: &graph_view::SynapseView) {
        let current = view.rows_view;
        let width = (self.side_width - 8.0 - ui.spacing().item_spacing.x) / 2.0;
        let more_text = if current == RowsView::All {
            "− Fewer".to_owned()
        } else {
            let names: Vec<String> = view
                .rows
                .iter()
                .filter(|row| !row.row.shown_in(current))
                .take(4)
                .map(|row| row.row.label.to_lowercase())
                .collect();
            if names.is_empty() {
                "+ More".to_owned()
            } else {
                format!("+ More ({}…)", names.join(", "))
            }
        };
        let mut wanted = None;
        ui.horizontal(|ui| {
            let more = egui::Button::new(RichText::new(more_text).small())
                .truncate()
                .selected(current == RowsView::All);
            let size = vec2(width, ui.spacing().interact_size.y);
            if ui
                .add_sized(size, more)
                .on_hover_text("Show every Engram property row")
                .clicked()
            {
                wanted = Some(after_click(current, ViewButton::More));
            }
            let filled = egui::Button::new(RichText::new("Filled only").small())
                .truncate()
                .selected(current == RowsView::Filled);
            if ui
                .add_sized(size, filled)
                .on_hover_text(
                    "Show only the rows in use: with a Signal, a value or a typed formula on \
                     them. Click again to show every row.",
                )
                .clicked()
            {
                wanted = Some(after_click(current, ViewButton::FilledOnly));
            }
        });
        if let Some(wanted) = wanted {
            self.set_rows_view(model, wanted);
        }
    }

    /// Shows `view`'s rows on the Synapse at `model`, kept in the graph to be saved.
    pub(super) fn set_rows_view(&mut self, model: NodeId, view: RowsView) {
        let result = self.graph.set_rows_view(model, view);
        self.edits.merge(Edits::from_result(result));
    }

    /// One property row: the hole for its Signal, its button, its "only" note, what drives it,
    /// and on the right the Fit / Pixels button and ƒ.
    fn property_row(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        pin: InPinId,
        model: NodeId,
        view: &RowView,
    ) {
        let row = &view.row;
        let (rect, _) = ui.allocate_exact_size(vec2(self.side_width, ROW_HEIGHT), Sense::hover());
        let id = self.id("row", NameField::Slot(pin));
        let response = ui.interact(rect, id, Sense::hover());
        let dragging = egui::DragAndDrop::has_any_payload(ui.ctx());
        let hot = dragging && response.contains_pointer();
        let fill = if hot {
            ui.visuals().selection.bg_fill.gamma_multiply(0.5)
        } else {
            ui.visuals().faint_bg_color
        };
        let nib = snarl[pin.node].inputs[pin.input].nib;
        let anchor = pieces::paint_row(ui.painter(), rect, nib, view.plugged.is_some(), fill);
        self.anchors.insert((pin.node, Side::In, pin.input), anchor);
        if hot {
            ui.painter().rect_stroke(
                rect.expand(1.0),
                4.0,
                Stroke::new(2.0, Color32::from_rgb(0x7C, 0xC4, 0xFF)),
                StrokeKind::Outside,
            );
        }
        if response.contains_pointer() && ui.input(|input| input.pointer.any_released()) {
            self.take_drop_at(ui.ctx(), snarl, pin);
        }
        let inner = Rect::from_min_max(
            pos2(rect.left() + NIB_SIZE + 6.0, rect.top()),
            pos2(rect.right() - 6.0, rect.bottom()),
        );
        let mut content = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::left_to_right(Align::Center))
                .id_salt(("row", pin.input)),
        );
        content.spacing_mut().item_spacing = SPACING;
        let ui = &mut content;
        let open = (model, row.field.clone());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let formula_open = self.synapse_ui.formulas.contains(&open);
            let fx = ui
                .add(egui::Button::new(RichText::new("ƒ").italics()).selected(formula_open))
                .on_hover_text("Show or change the formula");
            if fx.clicked() && !self.synapse_ui.formulas.remove(&open) {
                self.synapse_ui.formulas.insert(open.clone());
            }
            if let Some(units) = row.units {
                ui.add_space(6.0);
                if units_button(ui, units).clicked() {
                    self.edit_synapse(model, |synapse| {
                        synapse_rows::toggle_units(synapse, &row.field);
                        true
                    });
                }
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                self.row_button(ui, model, row);
                if let Some(only) = &row.only {
                    ui.add(egui::Label::new(RichText::new(only).small().color(ONLY)).truncate());
                }
                self.drive_chip(ui, pin, model, view);
            });
        });
    }

    /// The row's round button: X and Y turn their Signal the other way, Fill colour shows its
    /// colour; the rest show their name until they get icons (Render 13f).
    fn row_button(&mut self, ui: &mut Ui, model: NodeId, row: &synapse_rows::PropertyRow) {
        let units = match row.units {
            Some(Units::Fit) => "Fit",
            Some(Units::Pixels) => "Pixels",
            None => "",
        };
        match row.field.as_str() {
            "X" | "Y" => {
                let vertical = row.field == "Y";
                let state = if row.inverted { "Inverted" } else { "Normal" };
                let response = round_button(ui, row.inverted, |painter, rect, ink| {
                    paint_double_arrow(painter, rect, ink, vertical);
                })
                .on_hover_text(format!("{} ({units}): {state}", row.label));
                if response.clicked() {
                    self.edit_synapse(model, |synapse| {
                        synapse_rows::toggle_inverted(synapse, &row.field)
                    });
                }
            }
            "Colour" => {
                let colour = row
                    .formula
                    .as_deref()
                    .and_then(synapse_rows::literal_colour);
                let tip = match colour {
                    Some(colour) => format!("Fill colour: {colour}"),
                    None if row.formula.is_some() => "Fill colour: set by its formula".to_owned(),
                    None => "Fill colour: each Engram keeps its own".to_owned(),
                };
                round_button(ui, false, |painter, rect, _| {
                    paint_colour_disc(painter, rect, colour)
                })
                .on_hover_text(tip);
            }
            _ => {
                ui.add_sized(
                    vec2(70.0, ROUND),
                    egui::Label::new(RichText::new(&row.label).small()).truncate(),
                );
            }
        }
    }

    /// What drives the row: the piece plugged on, as a chip with × (drag it to pull the piece
    /// off, click its name to rename it), "ƒ" and the formula's start, or "No Signal Connected".
    fn drive_chip(&mut self, ui: &mut Ui, pin: InPinId, model: NodeId, view: &RowView) {
        let row = &view.row;
        match (&row.drive, &view.plugged) {
            (Drive::Plugged { .. }, Some(plugged)) => {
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
                let (body, close) = chip(ui, id, &plugged.label, plugged.nib);
                if close.clicked() {
                    self.unplug_row(model, &row.field);
                } else if body.drag_started() {
                    let dragged = DraggedPiece {
                        piece: Piece::Output(plugged.from),
                        label: plugged.label.clone(),
                        nib: plugged.nib,
                    };
                    egui::DragAndDrop::set_payload(ui.ctx(), dragged);
                    self.unplug_row(model, &row.field);
                } else if body.clicked()
                    && let Some(of) = plugged.name_of.clone()
                {
                    self.start_naming(field, of);
                }
            }
            (Drive::Formula(formula), _) => {
                let text = format!("ƒ {}", short(formula));
                ui.add(egui::Label::new(RichText::new(text).monospace().color(ONLY)).truncate())
                    .on_hover_text(formula.clone());
            }
            _ => {
                let empty = RichText::new("No Signal Connected").italics().weak();
                ui.add(egui::Label::new(empty).truncate());
            }
        }
    }

    /// The row's ƒ line: `X =` and its formula, red when it is wrong (D48, answer 2).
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
            let id = Id::unique(("row_formula", self.vizlet, model, &row.field));
            let width = ui.available_width() - note_width;
            if let Some(typed) = committed_text(ui, id, &current, width, wrong, false) {
                self.edit_synapse(model, |synapse| {
                    synapse_rows::set_row_formula(synapse, row, &typed);
                    true
                });
            }
            if let Some(note) = note {
                ui.label(RichText::new(note).small().weak());
            }
        });
    }

    /// The Outputs side: the Outputs box when there are outputs, then the "Output" column.
    pub(super) fn right_half(&mut self, ui: &mut Ui, snarl: &Snarl<GraphNode>, node: SnarlId) {
        let shown = snarl[node].clone();
        self.side_width = outputs_width(ui, &shown);
        let (Source::Node(model), Some(view)) = (shown.source, shown.synapse.as_ref()) else {
            return;
        };
        let errors = self.errors(model);
        let layout = Layout::top_down(Align::Min);
        ui.allocate_ui_with_layout(vec2(self.side_width, 0.0), layout, |ui| {
            ui.set_width(self.side_width);
            ui.spacing_mut().item_spacing = SPACING;
            if !view.outputs.is_empty() {
                let frame = ui.painter().add(Shape::Noop);
                let top = ui.cursor().min;
                let blue = pieces::colour(Nib::Value(ValueType::Number));
                ui.label(RichText::new("Outputs").small().strong().color(blue));
                for (at, output) in view.outputs.iter().enumerate() {
                    // WHY: output 0 is this half's own hidden pin.
                    let index = at + 1;
                    self.output_row(
                        ui,
                        snarl,
                        OutPinId {
                            node,
                            output: index,
                        },
                        model,
                        output,
                        &errors,
                    );
                    if self.synapse_ui.editors.contains(&(model, output.pin)) {
                        self.output_editor(ui, model, output, errors.outputs.contains(&output.pin));
                    }
                }
                let rect = Rect::from_min_max(
                    top - vec2(4.0, 2.0),
                    pos2(top.x + self.side_width - NIB_SIZE + 4.0, ui.cursor().min.y),
                );
                let outline =
                    Shape::rect_stroke(rect, 6.0, Stroke::new(1.5, blue), StrokeKind::Outside);
                ui.painter().set(frame, outline);
                ui.add_space(4.0);
            }
            self.add_output_box(ui, model);
        });
    }

    /// One output row: the type button, `name = value or formula`, ƒ, and the pull-off piece with
    /// × in it.
    fn output_row(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        pin: OutPinId,
        model: NodeId,
        output: &OutputView,
        errors: &FormulaErrors,
    ) {
        let (rect, _) = ui.allocate_exact_size(vec2(self.side_width, ROW_HEIGHT), Sense::hover());
        let body = Rect::from_min_max(rect.min, pos2(rect.right() - NIB_SIZE, rect.bottom()));
        ui.painter()
            .rect_filled(body, 4.0, ui.visuals().faint_bg_color);
        let mut content = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink2(vec2(0.0, 2.0)))
                .layout(Layout::right_to_left(Align::Center))
                .id_salt(("output", pin.output)),
        );
        content.spacing_mut().item_spacing = SPACING;
        let ui = &mut content;
        let field = NameField::Piece(pin);
        let nib = Nib::Value(output.value_type);
        let look = if self.naming_at(field) {
            let id = self.id("name_field", field);
            let naming = self.naming.as_mut().expect("a name is being typed here");
            let (typed, look) = pieces::show_field(ui, &mut naming.text, id, nib, PinState::Piece);
            self.typed(ui, field, typed);
            look
        } else {
            let id = self.id("piece", field);
            // WHY: the side is measured for a piece of at most this width; a longer name is cut
            // short.
            let (body, close, look) =
                pieces::show_removable(ui, id, &output.name, nib, OUTPUT_PIECE);
            close.clone().on_hover_text("Remove this output");
            if close.clicked() {
                let changed =
                    synapse_rows::delete_output(self.graph, self.library, model, output.pin);
                self.synapses_changed(changed);
            } else if body.clicked() {
                self.start_naming(field, NameOf::Output(model, output.pin));
            } else if body.drag_started()
                && let Some(piece) = graph_view::piece(snarl, pin)
            {
                let dragged = DraggedPiece {
                    piece,
                    label: output.name.clone(),
                    nib,
                };
                egui::DragAndDrop::set_payload(ui.ctx(), dragged);
            }
            look
        };
        self.anchors
            .insert((pin.node, Side::Out, pin.output), look.anchor);
        let open = (model, output.pin);
        let editor_open = self.synapse_ui.editors.contains(&open);
        let fx = ui
            .add(egui::Button::new(RichText::new("ƒ").italics()).selected(editor_open))
            .on_hover_text("Open the bigger formula editor");
        if fx.clicked() && !self.synapse_ui.editors.remove(&open) {
            self.synapse_ui.editors.insert(open);
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add_space(4.0);
            self.type_button(ui, model, output);
            let id = Id::unique(("output_text", self.vizlet, model, output.pin));
            let current = synapse_rows::output_text(&output.name, &output.expression);
            let wrong = errors.outputs.contains(&output.pin);
            let width = ui.available_width();
            if let Some(typed) = committed_text(ui, id, &current, width, wrong, false) {
                self.edit_synapse(model, |synapse| {
                    synapse_rows::set_output_text(synapse, output.pin, &typed)
                });
            }
        });
    }

    /// The output's round button: # for a number, the switch itself for on/off, the colour for a
    /// colour, A for text (their flyouts and picker come in Render 13f).
    fn type_button(&mut self, ui: &mut Ui, model: NodeId, output: &OutputView) {
        match output.value_type {
            ValueType::Number => {
                round_button(ui, false, |painter, rect, ink| {
                    paint_text(painter, rect, "#", ink)
                })
                .on_hover_text("Number");
            }
            ValueType::Boolean => {
                let state = synapse_rows::switch_state(&output.expression);
                let tip = match state {
                    Some(true) => "On/off: On (click to flip)",
                    Some(false) => "On/off: Off (click to flip)",
                    None => "On/off: set by its formula",
                };
                let on = state == Some(true);
                let response = round_button(ui, on, paint_power).on_hover_text(tip);
                if response.clicked() {
                    self.edit_synapse(model, |synapse| {
                        synapse_rows::flip_switch(synapse, output.pin)
                    });
                }
            }
            ValueType::Color => {
                let colour = synapse_rows::literal_colour(&output.expression);
                let tip = colour.map_or_else(
                    || "Colour: set by its formula".to_owned(),
                    |colour| format!("Colour: {colour}"),
                );
                round_button(ui, false, |painter, rect, _| match colour {
                    Some(colour) => paint_colour_disc(painter, rect, Some(colour)),
                    None => paint_wheel(painter, rect),
                })
                .on_hover_text(tip);
            }
            ValueType::Text => {
                round_button(ui, false, |painter, rect, ink| {
                    paint_text(painter, rect, "A", ink)
                })
                .on_hover_text("Text");
            }
        }
    }

    /// The bigger formula editor ƒ opens under an output row: the same text, with room to write.
    fn output_editor(&mut self, ui: &mut Ui, model: NodeId, output: &OutputView, wrong: bool) {
        let id = Id::unique(("output_editor", self.vizlet, model, output.pin));
        let current = synapse_rows::output_text(&output.name, &output.expression);
        let width = self.side_width - NIB_SIZE;
        if let Some(typed) = committed_text(ui, id, &current, width, wrong, true) {
            let typed = typed.replace('\n', " ");
            self.edit_synapse(model, |synapse| {
                synapse_rows::set_output_text(synapse, output.pin, &typed)
            });
        }
        ui.label(
            RichText::new("Before = is your name for this output; after it a value or a formula.")
                .small()
                .weak(),
        );
    }

    /// The "Output" column: a narrow dashed box with the word "Output" and one round button per
    /// type stacked under it (D48; made narrow, Alan, 2026-12-18). A click adds an output row
    /// above it.
    fn add_output_box(&mut self, ui: &mut Ui, model: NodeId) {
        let frame = ui.painter().add(Shape::Noop);
        let width = column_width(ui);
        let layout = Layout::top_down(Align::Center);
        let column = ui.allocate_ui_with_layout(vec2(width, 0.0), layout, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = COLUMN_PAD;
            ui.add_space(COLUMN_PAD);
            ui.label(RichText::new("Output").small().weak());
            for value_type in [
                ValueType::Number,
                ValueType::Boolean,
                ValueType::Color,
                ValueType::Text,
            ] {
                let (tip, mark) = match value_type {
                    ValueType::Number => ("New number output", "#"),
                    ValueType::Boolean => ("New on/off output", ""),
                    ValueType::Color => ("New colour output", ""),
                    ValueType::Text => ("New text output", "A"),
                };
                let response = round_button(ui, false, |painter, rect, ink| match value_type {
                    ValueType::Color => paint_wheel(painter, rect),
                    ValueType::Boolean => paint_power(painter, rect, ink),
                    _ => paint_text(painter, rect, mark, ink),
                })
                .on_hover_text(tip);
                if response.clicked() {
                    self.edit_synapse(model, |synapse| {
                        synapse_rows::add_output(synapse, value_type);
                        true
                    });
                }
            }
            ui.add_space(COLUMN_PAD);
        });
        let rect = column.response.rect;
        // WHY: where the column is, for a test to find its buttons; nothing else reads it.
        let place = Id::unique(("output_column", self.vizlet, model));
        ui.data_mut(|data| data.insert_temp(place, rect));
        let colour = ui.visuals().weak_text_color();
        let mut dashed = Vec::new();
        let corners = [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
            rect.left_top(),
        ];
        Shape::dashed_line_many(&corners, Stroke::new(1.0, colour), 4.0, 3.0, &mut dashed);
        ui.painter().set(frame, Shape::Vec(dashed));
    }

    /// Plugs whatever was dragged and let go over the row `pin` onto it.
    fn take_drop_at(&mut self, context: &egui::Context, snarl: &Snarl<GraphNode>, pin: InPinId) {
        if let Some(dropped) = super::take_dropped(context) {
            self.drop(snarl, dropped, pin);
        }
    }

    /// Takes the piece off the row driving `field` of the Synapse at `model`.
    pub(super) fn unplug_row(&mut self, model: NodeId, field: &str) {
        if let Some(synapse) = synapse_rows::unplug_row(self.graph, self.library, model, field) {
            self.synapses_changed(vec![synapse]);
        }
    }

    /// Hands Synapses changed on the graph back to be saved, with the Vizlet, whose wires may
    /// have changed too.
    pub(super) fn synapses_changed(&mut self, synapses: Vec<starvizion_model::Synapse>) {
        if synapses.is_empty() {
            return;
        }
        self.edits.merge(Edits {
            graph_changed: true,
            items: synapses.into_iter().map(Item::Synapse).collect(),
            ..Edits::default()
        });
    }

    /// Edits the Synapse at `model` with `edit`, which says whether it changed anything, and hands
    /// it back to be saved.
    pub(super) fn edit_synapse(
        &mut self,
        model: NodeId,
        edit: impl FnOnce(&mut starvizion_model::Synapse) -> bool,
    ) {
        let Some(before) = synapse_at(self.graph, self.library, model) else {
            return;
        };
        let mut after = before.clone();
        if !edit(&mut after) || after == *before {
            return;
        }
        self.library.insert_synapse(after.clone());
        self.edits.merge(Edits {
            items: vec![Item::Synapse(after)],
            ..Edits::default()
        });
    }
}

/// The first words of a formula, for a row's chip.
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

/// A text field that hands back what was typed only when the user is done: Enter (on one line) or
/// a click elsewhere. Escape puts the text back. `wrong` shows the text red.
pub fn committed_text(
    ui: &mut Ui,
    id: Id,
    current: &str,
    width: f32,
    wrong: bool,
    multiline: bool,
) -> Option<String> {
    let mut text = ui
        .data_mut(|data| data.get_temp::<String>(id))
        .unwrap_or_else(|| current.to_owned());
    let field = if multiline {
        egui::TextEdit::multiline(&mut text).desired_rows(3)
    } else {
        egui::TextEdit::singleline(&mut text)
    };
    let mut field = field.id(id).code_editor().desired_width(width.max(40.0));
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

/// A chip for the piece on a row: its name on its colour, × at its end.
///
/// The name is cut short with "…" where the chip would be wider than the room left in the row.
fn chip(ui: &mut Ui, id: Id, label: &str, nib: Nib) -> (Response, Response) {
    let chrome = 12.0 + pieces::CLOSE_SIZE;
    let galley = pieces::elided(ui, label, (ui.available_width() - chrome).max(16.0));
    let size = vec2(galley.size().x + chrome, ROUND - 2.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let body = ui.interact(rect, id, Sense::click_and_drag());
    let colour = pieces::colour(nib);
    let dark = Color32::from_rgb(
        (f32::from(colour.r()) * 0.32) as u8,
        (f32::from(colour.g()) * 0.32) as u8,
        (f32::from(colour.b()) * 0.32) as u8,
    );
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
    let body = body.on_hover_text("Drag to pull it off; click to rename");
    (body, close)
}

/// How wide the Outputs side of the Synapse `shown` is: its widest output row, or the "Output"
/// column if that is wider.
fn outputs_width(ui: &Ui, shown: &GraphNode) -> f32 {
    let outputs = shown
        .synapse
        .as_ref()
        .map_or(&[][..], |view| &view.outputs[..]);
    outputs
        .iter()
        .map(|output| output_row_width(ui, output))
        .fold(column_width(ui), f32::max)
}

/// How much of a row the × after a removable input takes: the small button, and the space
/// before it.
fn remove_width(ui: &Ui) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let cross = ui
        .painter()
        .layout_no_wrap("×".to_owned(), font, Color32::PLACEHOLDER)
        .size()
        .x;
    cross + 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x
}

/// How wide the "Output" column is: its word or a round button, whichever is wider, and the
/// space around.
fn column_width(ui: &Ui) -> f32 {
    let font = egui::TextStyle::Small.resolve(ui.style());
    let word = ui
        .painter()
        .layout_no_wrap("Output".to_owned(), font, Color32::PLACEHOLDER)
        .size()
        .x;
    word.max(ROUND) + 2.0 * COLUMN_PAD
}

/// How wide an output row needs to be: its type button, its text (within [`OUTPUT_TEXT`]), ƒ
/// and its piece, with the space between them.
fn output_row_width(ui: &Ui, output: &OutputView) -> f32 {
    let measure = |text: &str, style: egui::TextStyle| {
        let font = style.resolve(ui.style());
        ui.painter()
            .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER)
            .size()
            .x
    };
    let padding = 2.0 * ui.spacing().button_padding.x;
    let typed = synapse_rows::output_text(&output.name, &output.expression);
    let (fewest, most) = OUTPUT_TEXT;
    let text = (measure(&typed, egui::TextStyle::Monospace) + padding + 8.0).clamp(fewest, most);
    let fx = measure("ƒ", egui::TextStyle::Button) + padding;
    let piece = pieces::removable_width(ui, &output.name, OUTPUT_PIECE);
    4.0 + ROUND + text + fx + piece + 4.0 * SPACING.x
}

/// One of the two buttons under the Engram properties box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewButton {
    More,
    FilledOnly,
}

/// The rows a Synapse shows after `button` is clicked in `current`: More shows every row, or
/// the usual ones when they all show; Filled only shows the rows in use, or every row when only
/// those show.
pub fn after_click(current: RowsView, button: ViewButton) -> RowsView {
    match (button, current) {
        (ViewButton::More, RowsView::All) => RowsView::Usual,
        (ViewButton::More, RowsView::Usual | RowsView::Filled)
        | (ViewButton::FilledOnly, RowsView::Filled) => RowsView::All,
        (ViewButton::FilledOnly, RowsView::Usual | RowsView::All) => RowsView::Filled,
    }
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
    let (face, ink) = if pressed { (INK, FACE) } else { (FACE, INK) };
    let face = if response.hovered() && !pressed {
        Color32::WHITE
    } else {
        face
    };
    painter.circle(centre, radius, face, Stroke::new(2.0, INK));
    let icon = Rect::from_center_size(centre, vec2(radius * 1.3, radius * 1.3));
    paint(painter, icon, ink);
}

/// The small square bevelled button beside ƒ on X and Y (D48, answer 3): Fit shows a frame with
/// 8 arrows out from the centre, Pixels a 4 × 4 dot grid. Its tooltip names the state.
fn units_button(ui: &mut Ui, units: Units) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(SQUARE, SQUARE), Sense::click());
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
        Units::Fit => "Fit: 1 = edge of NeuroNode",
        Units::Pixels => "Pixels: 1 = 1 pixel from centre",
    };
    response.on_hover_text(tip)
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

/// A colour wheel: the new-colour-output button's face.
fn paint_wheel(painter: &Painter, rect: Rect) {
    let colours = [
        (0xE3, 0x1B, 0x1B),
        (0xF2, 0xC0, 0x18),
        (0x22, 0xA0, 0x52),
        (0x18, 0xB8, 0xC9),
        (0x3B, 0x82, 0xF6),
        (0x7C, 0x4D, 0xDB),
        (0xE0, 0x47, 0x9E),
    ];
    let radius = rect.width() / 2.0 + 1.0;
    let step = std::f32::consts::TAU / colours.len() as f32;
    for (at, (r, g, b)) in colours.into_iter().enumerate() {
        let from = step * at as f32;
        let points: Vec<Pos2> = std::iter::once(rect.center())
            .chain((0..=4).map(|part| {
                let angle = from + step * part as f32 / 4.0;
                rect.center() + vec2(angle.cos(), angle.sin()) * radius
            }))
            .collect();
        painter.add(Shape::convex_polygon(
            points,
            Color32::from_rgb(r, g, b),
            Stroke::NONE,
        ));
    }
}

/// The power symbol: a ring open at the top with a bar through the gap.
fn paint_power(painter: &Painter, rect: Rect, ink: Color32) {
    let stroke = Stroke::new(1.8, ink);
    let radius = rect.width() * 0.4;
    let centre = rect.center() + vec2(0.0, rect.height() * 0.06);
    let gap = 0.7_f32;
    let start = -std::f32::consts::FRAC_PI_2 + gap;
    let sweep = std::f32::consts::TAU - 2.0 * gap;
    let points: Vec<Pos2> = (0..=24)
        .map(|step| {
            let angle = start + sweep * step as f32 / 24.0;
            centre + vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();
    painter.add(Shape::line(points, stroke));
    painter.line_segment(
        [
            pos2(centre.x, rect.top()),
            pos2(centre.x, centre.y - radius * 0.1),
        ],
        stroke,
    );
}

/// A short mark in the middle of a button.
fn paint_text(painter: &Painter, rect: Rect, text: &str, ink: Color32) {
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(rect.height() * 0.95),
        ink,
    );
}
