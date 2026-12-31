//! The rows an Engram's own values are edited in: WHAT IT DRAWS and LOOK. Its node on the graph
//! and the Selected Node panel both draw these, so neither can say something the other does not
//! (Refactor 4). Each edits the Engram it is given in place.

use std::collections::HashSet;
use std::ops::RangeInclusive;

use eframe::egui::{
    self, Color32, CursorIcon, Id, Key, Label, Rect, RichText, Role, Sense, Stroke, StrokeKind,
    TextEdit, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use starvizion_model::{
    EndCaps, Engram, EngramId, FIELD_CANVAS, FIELD_COLOUR, FIELD_DASH_SPACING, FIELD_DIRECTION,
    FIELD_END_CAPS, FIELD_FILL, FIELD_FILL_ALPHA, FIELD_GRID_SIZE, FIELD_GRID_STYLE,
    FIELD_LINES_ALIGN, FIELD_LINES_GROW, FIELD_OUTLINE, FIELD_OUTLINE_ALIGN, FIELD_OUTLINE_ALPHA,
    FIELD_OUTLINE_COLOUR, FIELD_OUTLINE_ON, FIELD_OUTLINE_STYLE, FIELD_TEXT, FIELD_VISIBLE, Graph,
    GridSize, GridStyle, Look, NodeId, NodeKind, OutlineAlign, OutlineStyle, PRESETS, Preset,
    Setting, SettingValue, Shape, ShapeKind, Size, Text, TextAlignment, TextGrowth,
    point_of_coordinate,
};

use crate::colour_picker::{self, Alpha};
use crate::custom_shape;
use crate::direction_row;
use crate::engram_formulas::{self, WorkedOut};
use crate::fonts::SystemFonts;
use crate::number_box::{self, Entered, FORMULA_WIDTH, Formula, Numbers};
use crate::pieces;
use crate::size_lock;
use crate::sounds::{Shown, Sounds};
use crate::starcalc_area;
use crate::theme;

/// Where the rows are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place {
    /// On the Engram's node, which has no explanations and leaves glow to the panel.
    Node,
    /// In the Selected Node panel.
    Panel,
    /// In the Engram's own editor, which has the panel's rows under ids of its own, so both can be
    /// seen at once.
    Editor,
}

/// The rows of one Engram in one place.
pub struct EngramRows<'a> {
    place: Place,
    /// What the ids of the number boxes are under: the same every frame.
    id: Id,
    /// The fonts a Text can be drawn in.
    fonts: &'a SystemFonts,
    /// The right edge the rows stay inside; infinite in the panel, which is not that narrow.
    right: f32,
    /// What a Text without a Wrap Width wraps at.
    edge: Edge,
}

/// The edge of what an Engram is drawn in (D108).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Synapse,
    Vizlet,
}

impl Edge {
    /// Of `engram` in `graph`: the Synapse's if it goes into one there.
    pub fn of(engram: EngramId, graph: &Graph) -> Edge {
        let is_it = |node: NodeId| {
            let kind = graph.node(node).map(|node| &node.kind);
            matches!(kind, Some(NodeKind::Engram(id)) if *id == engram)
        };
        let into_a_synapse = |to: NodeId| {
            let kind = graph.node(to).map(|node| &node.kind);
            matches!(kind, Some(NodeKind::Synapse(_)))
        };
        let mut wires = graph.wires().iter();
        match wires.any(|wire| is_it(wire.from.node) && into_a_synapse(wire.to.node)) {
            true => Edge::Synapse,
            false => Edge::Vizlet,
        }
    }

    fn words(self) -> &'static str {
        match self {
            Edge::Synapse => "Synapse edge",
            Edge::Vizlet => "Vizlet edge",
        }
    }
}

/// The settings that are buttons on the Style row, with what each button says.
const STYLES: [(&str, &str); 2] = [("Bold", "B"), ("Italic", "I")];

impl EngramRows<'_> {
    pub fn new<'a>(engram: &Engram, place: Place, fonts: &'a SystemFonts) -> EngramRows<'a> {
        EngramRows {
            place,
            id: rows_id(engram, place),
            fonts,
            right: f32::INFINITY,
            edge: Edge::Vizlet,
        }
    }

    /// The same rows, of an Engram that is drawn inside `edge`.
    pub fn inside(self, edge: Edge) -> Self {
        EngramRows { edge, ..self }
    }

    /// The same rows, which stay left of `right`.
    pub fn up_to(self, right: f32) -> Self {
        EngramRows { right, ..self }
    }

    /// The shape picked, its settings and the values only that shape has.
    pub fn what_it_draws(&self, ui: &mut Ui, engram: &mut Engram) {
        let before = with_formula(engram);
        let locked = engram.size_lock().is_some().then(|| engram.clone());
        let mut removed = None;
        self.with_switches(engram, |engram, switches| {
            self.grid(ui, "draws", |ui| {
                self.shape_choice(ui, engram);
                self.grid_rows(ui, engram, switches);
                self.sound_rows(ui, engram);
                let now = engram_formulas::worked_out(engram);
                let mut sizes = Vec::new();
                for index in 0..engram.settings().len() {
                    if !engram.uses_setting(engram.settings()[index].name()) {
                        continue;
                    }
                    let row = self.setting_row(ui, engram, index, &now, switches);
                    if row.removed {
                        removed = Some(engram.settings()[index].name().to_owned());
                    }
                    sizes.extend(row.size);
                }
                self.chain(ui, engram, &sizes);
                if engram.custom_formula().is_some() {
                    self.your_value_row(ui, engram);
                }
                self.point_rows(ui, engram, &now, switches);
                if engram.shape().text().is_some() {
                    self.style_row(ui, engram, switches);
                }
                let is_canvas = matches!(engram.shape(), Shape::TextCanvas(_));
                if let Some(text) = engram.text_mut() {
                    self.words_row(ui, text, is_canvas, switches);
                    self.text_rows(ui, text, switches);
                }
                if let Some(line) = engram.line_mut() {
                    let caps = [
                        (EndCaps::Flat, "flat", ""),
                        (EndCaps::Round, "round", ""),
                        (EndCaps::Square, "square", ""),
                    ];
                    let caps_row = ("End caps", FIELD_END_CAPS);
                    self.choice_row(ui, caps_row, &mut line.end_caps, caps, switches);
                }
            });
        });
        if let Some(name) = removed {
            size_lock::remove_value(engram, &name);
        }
        if locked.is_some_and(|locked| locked != *engram) {
            size_lock::settle(engram);
        }
        if let Some(before) = before {
            custom_shape::follow_boxes(engram, &before);
        }
        if let Some(wrong) = sound_shown(ui, engram).wrong {
            let text = RichText::new(format!("⚠ {wrong}")).small();
            let text = text.color(ui.visuals().error_fg_color);
            ui.add(Label::new(text).wrap());
        }
        if self.place == Place::Node {
            return;
        }
        if !engram.is_drawn() {
            ui.weak(SOUND_HELP);
            return;
        }
        if engram.shape().kind() == ShapeKind::Points {
            ui.weak(
                "Its points are in logical pixels from its own origin, X to the right and Y down.",
            );
        }
        ui.weak("A number can be a formula on its other settings, such as Height * 2.");
        if matches!(engram.shape(), Shape::TextCanvas(_)) {
            ui.weak("Its words come only from the Canvas formula in a Synapse.");
        }
        ui.weak("Settings are in logical pixels and degrees (0 right, 90 down).");
    }

    /// The formula the shape is drawn by. A custom shape's is typed in the panel; on a node, in the
    /// editor, whose StarCalc area has it (Refactor 23b), and for a preset, it is only shown.
    pub fn starcalc(&self, ui: &mut Ui, engram: &mut Engram) {
        let is_custom = engram.custom_formula().is_some();
        if is_custom && self.place == Place::Panel {
            let mut typed = engram.custom_formula().unwrap_or_default().to_owned();
            let field = TextEdit::multiline(&mut typed)
                .id(self.id.with("starcalc"))
                .code_editor()
                .desired_rows(6)
                .desired_width(f32::INFINITY);
            if ui.add(field).changed() {
                custom_shape::type_formula(engram, &typed);
                let now = engram.custom_formula().unwrap_or_default();
                if now != typed {
                    starcalc_area::keep_cursor(ui.ctx(), self.id.with("starcalc"), &typed, now);
                }
            }
        } else if let Some(formula) = custom_shape::formula(engram.shape()) {
            // WHY: a node is dragged by its empty space, and text that can be selected takes the drag.
            let selectable = self.place != Place::Node;
            let text = RichText::new(formula).monospace().size(FORMULA_SIZE);
            ui.add(Label::new(text).wrap().selectable(selectable));
        }
        if let Some(note) = custom_shape::note(engram.shape()) {
            ui.add(Label::new(RichText::new(note).weak().small()).wrap());
        }
        if !is_custom {
            return;
        }
        let now = engram_formulas::resolved(engram);
        if let Some(error) = custom_shape::error(&now) {
            let text = RichText::new(format!("⚠ {error}")).small();
            let text = text.color(ui.visuals().error_fg_color);
            ui.add(Label::new(text).wrap());
        }
        match self.place {
            Place::Node => {
                let typed = RichText::new("Typed in Selected Node.").weak().small();
                ui.add(Label::new(typed).wrap());
                return;
            }
            Place::Editor => return,
            Place::Panel => {}
        }
        ui.weak(
            "x and y say where the outline is as t goes from 0 to 1, in Steps steps. A line can use \
             the ones above it and the settings. A line such as Size = 40 sets that setting.",
        );
    }

    /// The fill and the outline, each with its switch, colour and alpha.
    pub fn look(&self, ui: &mut Ui, engram: &mut Engram) {
        let before = with_formula(engram);
        self.with_switches(engram, |engram, switches| {
            let look = &mut engram.look;
            self.grid(ui, "look", |ui| {
                ui.label("Fill");
                ui.checkbox(&mut look.fill, "");
                switches.end_row(ui, FIELD_FILL);
                ui.label("Fill colour");
                colour_picker::button(ui, &mut look.color, Alpha::OwnBox);
                switches.end_row(ui, FIELD_COLOUR);
                let whole = Numbers::fraction();
                self.number_row(ui, "Fill alpha", &mut look.fill_alpha, &whole)
                    .on_hover_text(FILL_ALPHA_HELP);
                switches.end_row(ui, FIELD_FILL_ALPHA);
                ui.label("Outline");
                ui.checkbox(&mut look.outline, "");
                switches.end_row(ui, FIELD_OUTLINE_ON);
                let thickness = Numbers::within(0.0..=LONGEST);
                let value = &mut look.outline_thickness;
                self.number_row(ui, "Outline thickness", value, &thickness);
                switches.end_row(ui, FIELD_OUTLINE);
                self.outline_align_row(ui, &mut look.outline_align);
                switches.end_row(ui, FIELD_OUTLINE_ALIGN);
                self.outline_style_row(ui, &mut look.outline_style);
                switches.end_row(ui, FIELD_OUTLINE_STYLE);
                let spacing = Numbers::within(0.0..=LONGEST);
                self.number_row(ui, "Dash spacing", &mut look.dash_spacing, &spacing);
                switches.end_row(ui, FIELD_DASH_SPACING);
                self.outline_colour(ui, look);
                switches.end_row(ui, FIELD_OUTLINE_COLOUR);
                self.number_row(ui, "Outline alpha", &mut look.outline_alpha, &whole);
                switches.end_row(ui, FIELD_OUTLINE_ALPHA);
            });
        });
        if let Some(before) = before {
            custom_shape::follow_boxes(engram, &before);
        }
    }

    /// Whether anything of the Engram is drawn, with its In Synapse switch beside it.
    pub fn visible(&self, ui: &mut Ui, engram: &mut Engram) {
        let before = with_formula(engram);
        self.with_switches(engram, |engram, switches| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut engram.look.shown, "Visible")
                    .on_hover_text("Unticked, nothing of this Engram is drawn");
                switches.show(ui, FIELD_VISIBLE);
            });
        });
        if let Some(before) = before {
            custom_shape::follow_boxes(engram, &before);
        }
    }

    /// Draws rows of `engram` that hold In Synapse switches, and flips the one clicked.
    fn with_switches(&self, engram: &mut Engram, draw: impl FnOnce(&mut Engram, &mut Switches)) {
        let mut switches = Switches::new(
            self.id.with("in_synapse"),
            engram.properties_in_synapse().map(str::to_owned),
        );
        draw(engram, &mut switches);
        if let Some(name) = switches.flipped() {
            engram.set_in_synapse(name, !engram.in_synapse(name));
        }
    }

    /// How wide a field at the cursor is: on a node, which is resized, all the room its row has
    /// left beside the switch. In the panel it is `in_panel`.
    fn field_width(&self, ui: &Ui, in_panel: f32) -> f32 {
        if !self.right.is_finite() {
            return in_panel;
        }
        let right = self.right - SWITCH.x - ui.spacing().item_spacing.x;
        // WHY: widgets are laid out on whole points, rounded up.
        (right - ui.cursor().min.x - 1.0).max(SMALLEST_TEXT)
    }

    fn grid(&self, ui: &mut Ui, name: &str, rows: impl FnOnce(&mut Ui)) {
        let narrowest = match self.place {
            // WHY: egui makes a column at least as wide as a button, and a switch is narrower.
            Place::Node => 0.0,
            Place::Panel | Place::Editor => ui.spacing().interact_size.x,
        };
        egui::Grid::new(self.id.with(name))
            .num_columns(3)
            .min_col_width(narrowest)
            .show(ui, |ui| {
                ui.label("");
                ui.label("");
                self.over_switches(ui);
                ui.end_row();
                rows(ui);
            });
    }

    /// The words over the switches. On a node they reach over the empty cell beside them, so the
    /// column is no wider than a switch.
    fn over_switches(&self, ui: &mut Ui) {
        let words = RichText::new("In Synapse").small();
        if self.place != Place::Node {
            ui.weak(words);
            return;
        }
        let height = ui.text_style_height(&egui::TextStyle::Small);
        let (cell, _) = ui.allocate_exact_size(vec2(SWITCH.x, height), Sense::hover());
        let font = egui::TextStyle::Small.resolve(ui.style());
        let colour = ui.visuals().weak_text_color();
        let at = cell.right_center();
        ui.painter()
            .text(at, egui::Align2::RIGHT_CENTER, words.text(), font, colour);
    }

    fn number_row(
        &self,
        ui: &mut Ui,
        label: &str,
        value: &mut f64,
        numbers: &Numbers,
    ) -> egui::Response {
        let name = ui.label(label);
        let (number, _) = number_box::show(ui, self.id.with(label), value, numbers, None);
        name.union(number)
    }

    /// The row of the setting at `index`, by the name formulas read it by. The Style row has Bold
    /// and Italic. `now` is the Engram with its formulas worked out.
    fn setting_row(
        &self,
        ui: &mut Ui,
        engram: &mut Engram,
        index: usize,
        now: &WorkedOut,
        switches: &mut Switches,
    ) -> SettingRow {
        let mut row = SettingRow::default();
        let name = engram.settings()[index].name().to_owned();
        if STYLES.iter().any(|(style, _)| *style == name) {
            return row;
        }
        let is_size = Size::named(&name).is_some() && engram.sizes().is_some();
        let beside = if is_size { CHAIN } else { 0.0 };
        let is_added = engram.is_added_value(&name);
        if is_added && self.place == Place::Node {
            // WHY: the user picks this name, and a long one must not push the box off the node.
            ui.scope(|ui| {
                ui.set_max_width(LONGEST_NAME);
                ui.add(Label::new(RichText::new(&name).monospace()).truncate());
            });
        } else {
            ui.monospace(&name);
        }
        let setting = &mut engram.settings_mut()[index];
        match setting.value() {
            SettingValue::Number(_) if is_added => {
                let room = self.field_width(ui, FORMULA_WIDTH + REMOVE + beside);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let widths = (number_box::WIDTH, room - REMOVE - beside);
                    self.number_or_formula(ui, engram, &name, now, widths);
                    row.removed = self.remove_button(ui, &name);
                    if is_size {
                        row.size = Some(ui.min_rect());
                        ui.add_space(beside);
                    }
                });
            }
            SettingValue::Number(_) => {
                let width = self.field_width(ui, FORMULA_WIDTH + beside);
                let widths = (number_box::WIDTH, width - beside);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    self.number_or_formula(ui, engram, &name, now, widths);
                    if is_size {
                        row.size = Some(ui.min_rect());
                        ui.add_space(beside);
                    }
                });
            }
            SettingValue::OnOff(mut on) => {
                ui.checkbox(&mut on, "");
                set(setting, SettingValue::OnOff(on));
            }
        }
        switches.end_row(ui, &name);
        row
    }

    /// The chain between the boxes of Width and Height, at `boxes`, and the line that joins them, which
    /// locks and unlocks the two (D87).
    fn chain(&self, ui: &Ui, engram: &mut Engram, boxes: &[Rect]) {
        let (Some(chain), [first, last]) = (size_lock::chain(engram), boxes) else {
            return;
        };
        let left = first.right().max(last.right()) + 3.0;
        let top = first.center().y;
        let rect = Rect::from_min_max(pos2(left, top), pos2(left + LINK, last.center().y));
        let response = ui.interact(
            rect.expand2(vec2(1.0, 4.0)),
            self.id.with("chain"),
            Sense::click(),
        );
        let is_locked = chain.is_locked();
        response.widget_info(|| {
            let says = "Lock Width and Height together";
            WidgetInfo::selected(Role::CheckBox, chain.is_live(), is_locked, says)
        });
        let colour = match (chain.is_live(), is_locked) {
            (false, _) => ui.visuals().weak_text_color().gamma_multiply(0.45),
            (true, _) if response.hovered() => ui.visuals().strong_text_color(),
            (true, true) => theme::palette(ui.ctx()).selected,
            (true, false) => ui.visuals().weak_text_color(),
        };
        paint_chain(ui, rect, is_locked, colour);
        // WHY: the hand is only for what a click does something to.
        let response = match chain.is_live() {
            true => response.on_hover_cursor(CursorIcon::PointingHand),
            false => response,
        };
        if response.on_hover_text(chain.tip()).clicked() {
            size_lock::click(engram);
        }
    }

    /// The × that takes the value called `name` off the shape. Returns whether it was clicked.
    fn remove_button(&self, ui: &mut Ui, name: &str) -> bool {
        let side = REMOVE - 2.0;
        let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        let response = ui.interact(rect, self.id.with(("remove", name)), Sense::click());
        let colour = ui.style().interact(&response).text_color();
        let font = egui::TextStyle::Body.resolve(ui.style());
        let middle = egui::Align2::CENTER_CENTER;
        ui.painter().text(rect.center(), middle, "×", font, colour);
        let help = format!("Take {name} off this shape");
        response.on_hover_text(help).clicked()
    }

    /// Where a value of the user's own is added to a custom shape, by name.
    fn your_value_row(&self, ui: &mut Ui, engram: &mut Engram) {
        let id = self.id.with("your_value");
        let mut typed: String = ui.data(|data| data.get_temp(id)).unwrap_or_default();
        ui.label("Your value");
        let room = self.field_width(ui, FORMULA_WIDTH);
        let mut wrong = None;
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let around = 2.0 * ui.spacing().button_padding.x + 4.0;
                let add = pieces::elided(ui, "Add", f32::INFINITY).size().x + around;
                let margin = ui.spacing().button_padding.x * 2.0;
                let field = TextEdit::singleline(&mut typed)
                    .id(id.with("name"))
                    .hint_text("name")
                    .char_limit(LONGEST_VALUE_NAME)
                    .desired_width(room - add - margin);
                let field = ui.add(field);
                let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                let name = typed.trim().to_owned();
                let clicked = ui
                    .add_enabled(!name.is_empty(), egui::Button::new("Add"))
                    .on_hover_text("Add a number of your own, which the formula reads by this name")
                    .clicked();
                if name.is_empty() {
                    return;
                }
                let mut with = engram.clone();
                match custom_shape::add_value(&mut with, &name) {
                    Ok(()) if entered || clicked => {
                        *engram = with;
                        typed.clear();
                    }
                    Ok(()) => {}
                    Err(error) => wrong = Some(error),
                }
            });
            if let Some(error) = wrong {
                let text = RichText::new(error).small();
                let text = text.color(ui.visuals().error_fg_color);
                ui.set_max_width(room);
                ui.add(Label::new(text).wrap());
            }
        });
        ui.end_row();
        ui.data_mut(|data| data.insert_temp(id, typed));
    }

    /// A row for each point of a Line or a Path: a box for its X and one for its Y, and one switch
    /// for both.
    fn point_rows(
        &self,
        ui: &mut Ui,
        engram: &mut Engram,
        now: &WorkedOut,
        switches: &mut Switches,
    ) {
        for index in 0..engram.points().len() {
            let point = engram.point_name(index);
            ui.monospace(&point);
            let room = self.field_width(ui, f32::INFINITY);
            ui.horizontal(|ui| {
                if self.place == Place::Node {
                    ui.spacing_mut().item_spacing.x = BESIDE_AXIS;
                }
                let gap = ui.spacing().item_spacing.x;
                let letter = pieces::elided(ui, "Y", f32::INFINITY).size().x;
                // WHY: both boxes stay on the node, also while a formula is typed in one of them.
                let boxes = room - 2.0 * letter - 3.0 * gap;
                let each = (boxes / 2.0).clamp(SMALLEST_BOX, number_box::WIDTH);
                let typed = match self.place {
                    Place::Node => boxes - each,
                    Place::Panel | Place::Editor => FORMULA_WIDTH,
                };
                for axis in ["X", "Y"] {
                    ui.weak(axis);
                    let name = format!("{point}{axis}");
                    self.number_or_formula(ui, engram, &name, now, (each, typed));
                }
            });
            switches.end_row(ui, &point);
        }
    }

    /// The box of the number called `name`, which shows what its formula gives if it has one. Its
    /// `widths` are as it is, and while a formula is typed in it.
    fn number_or_formula(
        &self,
        ui: &mut Ui,
        engram: &mut Engram,
        name: &str,
        now: &WorkedOut,
        widths: (f32, f32),
    ) {
        let (Some(stored), Some(shown)) = (engram.number(name), now.engram.number(name)) else {
            return;
        };
        let value = shown.value;
        let id = self.id.with(name);
        if let Some(size) = engram.follower().filter(|size| size.name() == name) {
            let tip = format!(
                "{} Unlock the chain to type here.",
                size_lock::follows(size)
            );
            return number_box::show_following(ui, id, value, widths.0, &tip);
        }
        let error = stored.formula.and_then(|_| now.error(name));
        let formula = stored.formula.map(|text| Formula {
            text,
            error: error.as_deref(),
        });
        let words = (name == "WrapWidth" && value <= 0.0).then_some(self.edge.words());
        let mut numbers = if engram.is_added_value(name) {
            added_numbers(value)
        } else {
            setting_numbers(name)
        };
        if Size::named(name).is_some() {
            let largest = size_lock::largest(engram, name);
            numbers.range = numbers.range.start().max(-largest)..=largest;
        }
        let help = setting_help(name);
        let (response, entered) =
            number_box::show_with_formula(ui, id, value, &numbers, words, (formula, widths));
        if let Some(help) = help {
            response.on_hover_text(help);
        }
        match entered {
            Some(Entered::Number(number)) => {
                size_lock::set_number(engram, name, number);
            }
            Some(Entered::Formula(text)) => {
                size_lock::set_formula(engram, (name, &text), value);
            }
            None => {}
        }
    }

    /// The shape's name in a list of every shape.
    fn shape_choice(&self, ui: &mut Ui, engram: &mut Engram) {
        let mut picked = None;
        ui.label("Shape");
        let usual = ui.spacing().combo_width;
        let room = self.field_width(ui, f32::INFINITY);
        let shown = match engram.made_from() {
            Some(from) => format!("{} (from {from})", engram.preset()),
            None => engram.preset().to_owned(),
        };
        egui::ComboBox::from_id_salt("shape")
            .width(usual.min(room))
            .selected_text(pieces::fitting(ui, &shown, room))
            .height(400.0)
            .show_ui(ui, |ui| {
                for preset in by_name() {
                    let selected = preset.name() == engram.preset();
                    if ui.selectable_label(selected, preset.name()).clicked() {
                        picked = Some(preset);
                    }
                }
            });
        ui.end_row();
        if let Some(preset) = picked {
            engram.apply_preset(preset);
        }
    }

    /// What a Grid is made of and how big it is; nothing for another shape.
    fn grid_rows(&self, ui: &mut Ui, engram: &mut Engram, switches: &mut Switches) {
        let Shape::Grid(mut grid) = *engram.shape() else {
            return;
        };
        let styles = [
            (GridStyle::Lines, "lines", ""),
            (GridStyle::Dots, "dots", ""),
            (GridStyle::Polar, "polar", "Rings and spokes"),
        ];
        let style_row = ("Style", FIELD_GRID_STYLE);
        self.choice_row(ui, style_row, &mut grid.style, styles, switches);
        let sizes = [
            (
                GridSize::Fill,
                "fill",
                "As big as the Synapse it goes into, or the Vizlet",
            ),
            (GridSize::Pixels, "pixels", "As big as its Width and Height"),
        ];
        let size_row = ("Size", FIELD_GRID_SIZE);
        self.choice_row(ui, size_row, &mut grid.size, sizes, switches);
        engram.set_option(FIELD_GRID_STYLE, grid.style.option_name());
        engram.set_option(FIELD_GRID_SIZE, grid.size.option_name());
    }

    /// The file of an Audio, with the buttons to choose one and to listen to it; nothing for another shape.
    fn sound_rows(&self, ui: &mut Ui, engram: &Engram) {
        if engram.is_drawn() {
            return;
        }
        let shown = sound_shown(ui, engram);
        ui.label("File");
        let width = self.field_width(ui, FORMULA_WIDTH);
        ui.scope(|ui| {
            ui.set_max_width(width);
            let name = match engram.sound_file() {
                Some(file) => RichText::new(file.name()),
                None => RichText::new("none chosen").weak(),
            };
            ui.add(Label::new(name).truncate());
        });
        ui.end_row();
        ui.label("");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let choose = ui.add_enabled(shown.can_choose, egui::Button::new("Choose file"));
            let (words, can_click) = match shown.is_playing {
                true => ("Stop", true),
                false => ("Listen", shown.can_listen),
            };
            let mut listen = ui.add_enabled(can_click, egui::Button::new(words));
            if shown.is_muted {
                listen = listen.on_disabled_hover_text("Sounds are muted, with 🔇 in the top bar");
            }
            let Some(sounds) = Sounds::shared(ui.ctx()) else {
                return;
            };
            if choose.clicked() {
                sounds.choose(engram.id());
            }
            if listen.clicked() && shown.is_playing {
                sounds.stop();
            } else if listen.clicked() {
                sounds.listen(engram);
            }
        });
        ui.end_row();
    }

    /// Bold and italic, as buttons that stay down, each with its In Synapse switch after it.
    fn style_row(&self, ui: &mut Ui, engram: &mut Engram, switches: &mut Switches) {
        ui.label("Style");
        ui.horizontal(|ui| {
            if self.place == Place::Node {
                ui.spacing_mut().item_spacing.x = 3.0;
            }
            for (name, letter) in STYLES {
                let mut settings = engram.settings_mut().iter_mut();
                let Some(setting) = settings.find(|setting| setting.name() == name) else {
                    continue;
                };
                let on = setting.value() == SettingValue::OnOff(true);
                let letter = if name == "Bold" {
                    RichText::new(letter).strong()
                } else {
                    RichText::new(letter).italics()
                };
                let button = egui::Button::selectable(on, letter);
                if ui.add(button).on_hover_text(name).clicked() {
                    set(setting, SettingValue::OnOff(!on));
                }
                switches.show(ui, name);
            }
        });
        ui.end_row();
    }

    /// The words: typed here on a Text box, and only a switch on a Text canvas (D68).
    fn words_row(&self, ui: &mut Ui, text: &mut Text, is_canvas: bool, switches: &mut Switches) {
        if is_canvas {
            ui.label("Canvas");
            ui.label("");
            switches.end_row(ui, FIELD_CANVAS);
            return;
        }
        ui.label("Text");
        let width = self.field_width(ui, TEXT_WIDTH);
        let field = TextEdit::singleline(&mut text.content);
        let margin = ui.spacing().button_padding.x * 2.0;
        ui.add(field.desired_width(width - margin));
        switches.end_row(ui, FIELD_TEXT);
    }

    fn text_rows(&self, ui: &mut Ui, text: &mut Text, switches: &mut Switches) {
        ui.label("Direction");
        let room = self.field_width(ui, f32::INFINITY);
        direction_row::show(ui, self.id, room, &mut text.direction);
        switches.end_row(ui, FIELD_DIRECTION);
        let alignments = [
            (TextAlignment::Left, "left", ALIGN_HELP),
            (TextAlignment::Center, "centre", ALIGN_HELP),
            (TextAlignment::Right, "right", ALIGN_HELP),
        ];
        let align_row = ("Lines align", FIELD_LINES_ALIGN);
        self.choice_row(ui, align_row, &mut text.alignment, alignments, switches);
        let (up, side) = direction_row::older_lines(text.direction);
        let [both, down] = direction_row::other_arrows(text.direction);
        let up_help = format!(
            "Up: the last line stays put and older lines go {side} it, as in a chat history"
        );
        let ways = [
            (TextGrowth::Up, up, up_help.as_str()),
            (TextGrowth::Both, both, "Both ways"),
            (TextGrowth::Down, down, "Down: the first line stays put"),
        ];
        let grow_row = ("Lines grow", FIELD_LINES_GROW);
        self.choice_row(ui, grow_row, &mut text.grows, ways, switches);
        ui.label("Font");
        let width = self.field_width(ui, TEXT_WIDTH);
        let id = self.id.with("font");
        font_choice(ui, id, &mut text.font_family, (self.fonts, width));
        ui.end_row();
    }

    /// The outline's colour: the fill's until another is picked, and again with "same as fill".
    fn outline_colour(&self, ui: &mut Ui, look: &mut Look) {
        ui.label("Outline colour");
        // WHY: a node is narrower than the panel.
        let same = match self.place {
            Place::Node => "as fill",
            Place::Panel | Place::Editor => "same as fill",
        };
        ui.horizontal(|ui| {
            let mut color = look.outline_color.unwrap_or(look.color);
            if colour_picker::button(ui, &mut color, Alpha::OwnBox) {
                look.outline_color = Some(color);
            }
            if look.outline_color.is_some()
                && ui
                    .small_button(same)
                    .on_hover_text("Give the outline the fill's colour")
                    .clicked()
            {
                look.outline_color = None;
            }
        });
    }

    /// A row of buttons, one for each choice, with what it says when hovered; the one picked is
    /// down. Where the words do not fit, their first letters stand for them. The In Synapse switch
    /// of the setting called `name` ends it.
    fn choice_row<T: PartialEq + Copy, const N: usize>(
        &self,
        ui: &mut Ui,
        (label, property): (&str, &str),
        value: &mut T,
        choices: [(T, &str, &str); N],
        switches: &mut Switches,
    ) {
        ui.label(label);
        let room = self.field_width(ui, f32::INFINITY);
        ui.horizontal(|ui| {
            if self.place == Place::Node {
                // WHY: three words beside each other, on a node that starts narrow.
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.spacing_mut().button_padding.x = 3.0;
            }
            let around = 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x;
            let width = |name| pieces::elided(ui, name, f32::INFINITY).size().x + around;
            let fits = choices.iter().map(|(_, name, _)| width(name)).sum::<f32>() <= room;
            for (choice, name, help) in choices {
                let first = name.chars().next().unwrap_or_default();
                let initial = first.to_uppercase().to_string();
                let words = if fits { name } else { initial.as_str() };
                let mut response = ui.selectable_value(value, choice, words);
                if !fits {
                    response = response.on_hover_text(name);
                }
                if !help.is_empty() {
                    response.on_hover_text(help);
                }
            }
        });
        switches.end_row(ui, property);
    }

    /// Where the outline lies: three dots over a line that stands for the edge, with the shape's
    /// inside shaded on its left (plan 1.4, LOOK, as in the mockup). Its switch ends the row.
    fn outline_align_row(&self, ui: &mut Ui, align: &mut OutlineAlign) {
        ui.label("Outline alignment");
        let width = self.field_width(ui, ALIGN_PICKER.x).min(ALIGN_PICKER.x);
        let (rect, _) = ui.allocate_exact_size(vec2(width, ALIGN_PICKER.y), Sense::hover());
        let visuals = ui.visuals().clone();
        let painter = ui.painter();
        let corner = 3.0;
        let inside = Rect::from_min_max(rect.min, pos2(rect.center().x, rect.max.y));
        painter.rect_filled(rect, corner, visuals.extreme_bg_color);
        painter.rect_filled(
            inside,
            corner,
            visuals.selection.bg_fill.gamma_multiply(0.35),
        );
        let border = visuals.widgets.inactive.bg_stroke;
        painter.rect_stroke(rect, corner, border, StrokeKind::Inside);
        let edge = [
            pos2(rect.center().x, rect.top() - 2.0),
            pos2(rect.center().x, rect.bottom() + 2.0),
        ];
        painter.line_segment(edge, Stroke::new(2.0, visuals.weak_text_color()));
        for (i, (choice, name)) in OUTLINE_ALIGNMENTS.into_iter().enumerate() {
            let at = pos2(rect.left() + width * (i + 1) as f32 / 4.0, rect.center().y);
            let dot = Rect::from_center_size(at, Vec2::splat(ALIGN_DOT));
            let response = ui.interact(dot, self.id.with(("outline_align", name)), Sense::click());
            let response = response.on_hover_text(name);
            if response.clicked() {
                *align = choice;
            }
            let picked = *align == choice;
            let fill = if picked {
                visuals.selection.bg_fill
            } else {
                visuals.panel_fill
            };
            let ring = if picked || response.hovered() {
                visuals.strong_text_color()
            } else {
                visuals.widgets.inactive.fg_stroke.color
            };
            let painter = ui.painter();
            painter.circle(at, ALIGN_DOT / 2.0 - 1.0, fill, Stroke::new(1.5, ring));
        }
    }

    /// The outline's style: three buttons, each with its line drawn on it. Its switch ends the row.
    fn outline_style_row(&self, ui: &mut Ui, style: &mut OutlineStyle) {
        ui.label("Outline style");
        let room = self.field_width(ui, f32::INFINITY);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let gaps = 2.0 * ui.spacing().item_spacing.x;
            let width = ((room - gaps) / 3.0).clamp(SMALLEST_STYLE_BUTTON, STYLE_BUTTON.x);
            for (choice, name) in OUTLINE_STYLES {
                let size = vec2(width, STYLE_BUTTON.y);
                let id = self.id.with(("outline_style", name));
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let response = ui.interact(rect, id, Sense::click()).on_hover_text(name);
                if response.clicked() {
                    *style = choice;
                }
                let picked = *style == choice;
                let look = ui.style().interact_selectable(&response, picked);
                let painter = ui.painter();
                painter.rect_filled(rect, 3.0, look.weak_bg_fill);
                let color = look.fg_stroke.color;
                let (from, to) = (rect.left() + 5.0, rect.right() - 5.0);
                let y = rect.center().y;
                match choice {
                    OutlineStyle::Solid => {
                        painter.line_segment([pos2(from, y), pos2(to, y)], Stroke::new(2.0, color));
                    }
                    OutlineStyle::Dashed => {
                        let mut x = from;
                        while x < to {
                            let end = (x + 5.0).min(to);
                            painter
                                .line_segment([pos2(x, y), pos2(end, y)], Stroke::new(2.0, color));
                            x += 8.0;
                        }
                    }
                    OutlineStyle::Dotted => {
                        let mut x = from + 1.0;
                        while x <= to {
                            painter.circle_filled(pos2(x, y), 1.2, color);
                            x += 4.0;
                        }
                    }
                }
            }
        });
    }
}

/// What a row of a setting was, for the rows around it.
#[derive(Default)]
struct SettingRow {
    /// The × of a value the user added was clicked.
    removed: bool,
    /// Where the box is, for a size the chain joins to the other.
    size: Option<Rect>,
}

/// The line that joins two boxes, at `rect`, and the chain on it, as in the mockup: two links joined,
/// or apart.
fn paint_chain(ui: &Ui, rect: Rect, is_locked: bool, colour: Color32) {
    let painter = ui.painter();
    let line = Stroke::new(1.3, colour);
    let middle = pos2(rect.left() + LINK / 2.0, rect.center().y);
    for (end, beside) in [(rect.top(), -LINK / 2.0), (rect.bottom(), LINK / 2.0)] {
        let corner = pos2(middle.x, end);
        let half = [pos2(rect.left(), end), corner, middle + vec2(0.0, beside)];
        painter.add(egui::Shape::line(half.to_vec(), line));
    }
    let link = Stroke::new(1.5, colour);
    let (away, height) = if is_locked { (3.0, 5.0) } else { (4.0, 4.0) };
    for up in [-1.0, 1.0] {
        let at = middle + vec2(0.0, up * away);
        let ring = Rect::from_center_size(at, vec2(6.0, height));
        painter.rect_stroke(ring, height / 2.0, link, StrokeKind::Middle);
    }
    if is_locked {
        painter.line_segment([middle - vec2(0.0, 2.4), middle + vec2(0.0, 2.4)], link);
    } else {
        for side in [-1.0, 1.0] {
            let from = middle + vec2(side * 2.5, 0.0);
            painter.line_segment([from, from + vec2(side * 2.0, 0.0)], link);
        }
    }
}

/// The In Synapse switches of an Engram or a Kinesis while its rows are drawn (D66): each says whether a
/// Synapse has a row for that property, and may change it.
pub struct Switches {
    id: Id,
    on: HashSet<String>,
    /// The property whose switch was clicked.
    flipped: Option<String>,
}

impl Switches {
    /// The switches under `id`, those of the properties `on` switched on.
    pub fn new(id: Id, on: impl Iterator<Item = String>) -> Switches {
        Switches {
            id,
            on: on.collect(),
            flipped: None,
        }
    }

    /// The property whose switch was clicked.
    pub fn flipped(&self) -> Option<&str> {
        self.flipped.as_deref()
    }

    /// The switch of the property called `name`, as formulas read it, at the end of its row.
    pub fn end_row(&mut self, ui: &mut Ui, name: &str) {
        self.show(ui, name);
        ui.end_row();
    }

    /// The switch of `name` at the end of its row, saying `tip` when hovered.
    pub fn end_row_saying(&mut self, ui: &mut Ui, name: &str, tip: &str) {
        self.show_saying(ui, name, tip);
        ui.end_row();
    }

    fn show(&mut self, ui: &mut Ui, name: &str) {
        let state = if self.on.contains(name) {
            "a row"
        } else {
            "not a row"
        };
        let tip = format!("{name}: {state} in the Synapse (click to switch)");
        self.show_saying(ui, name, &tip);
    }

    /// The switch of `name`, saying `tip` when hovered.
    pub fn show_saying(&mut self, ui: &mut Ui, name: &str, tip: &str) {
        let on = self.on.contains(name);
        let (rect, _) = ui.allocate_exact_size(SWITCH, Sense::hover());
        let response = ui.interact(rect, self.id.with(name), Sense::click());
        let palette = theme::palette(ui.ctx());
        let (track, knob_x) = if on {
            (palette.switch_on, rect.right() - rect.height() / 2.0)
        } else {
            (palette.switch_off, rect.left() + rect.height() / 2.0)
        };
        let radius = rect.height() / 2.0;
        let painter = ui.painter();
        let edge = ui.style().interact(&response).fg_stroke;
        painter.rect(rect, radius, track, edge, StrokeKind::Inside);
        let knob = pos2(knob_x, rect.center().y);
        painter.circle_filled(knob, radius - 3.0, Color32::WHITE);
        let response = response.on_hover_text(tip);
        if response.clicked() {
            self.flipped = Some(name.to_owned());
        }
    }
}

/// How wide the two boxes of a point get on a narrow node.
const SMALLEST_BOX: f32 = 56.0;
/// The outline's three alignments, with what each dot says on hover.
const OUTLINE_ALIGNMENTS: [(OutlineAlign, &str); 3] = [
    (OutlineAlign::Inside, "Inside"),
    (OutlineAlign::Centre, "Centre"),
    (OutlineAlign::Outside, "Outside"),
];
/// The outline's three styles, with what each button says on hover.
const OUTLINE_STYLES: [(OutlineStyle, &str); 3] = [
    (OutlineStyle::Solid, "Solid"),
    (OutlineStyle::Dashed, "Dashed"),
    (OutlineStyle::Dotted, "Dotted"),
];
/// The strip the alignment's dots lie on, as in the mockup.
const ALIGN_PICKER: Vec2 = vec2(80.0, 20.0);
/// How wide one of its dots is, and the place it takes a click in.
const ALIGN_DOT: f32 = 13.0;
/// A button of the outline's style, as in the mockup, and the narrowest it gets on a narrow node.
const STYLE_BUTTON: Vec2 = vec2(32.0, 20.0);
const SMALLEST_STYLE_BUTTON: f32 = 22.0;
/// How big the formula of a shape is where it is only shown.
const FORMULA_SIZE: f32 = 11.0;
/// How wide the × beside a value the user added is, with the space before it.
const REMOVE: f32 = 18.0;
/// How wide the chain between Width and Height is, and the room it has beside their boxes.
const LINK: f32 = 14.0;
const CHAIN: f32 = LINK + 4.0;
/// The widest the name of such a value gets on a node.
const LONGEST_NAME: f32 = 90.0;
/// The most letters such a name has.
const LONGEST_VALUE_NAME: usize = 32;
/// Between a point's X or Y and its box on a node.
const BESIDE_AXIS: f32 = 4.0;
/// The size of an In Synapse switch.
const SWITCH: Vec2 = vec2(28.0, 15.0);

/// The longest a setting or an outline can be set to.
pub(crate) const LONGEST: f64 = 10_000.0;
/// How wide the field for a Text box's words and its font list are in the panel.
const TEXT_WIDTH: f32 = 200.0;
/// The narrowest they get on a node.
const SMALLEST_TEXT: f32 = 60.0;

const ALIGN_HELP: &str = "Where the lines sit in the Text's box: as wide as WrapWidth, or as its \
                          Synapse when that is 0, placed by its Kinesis. Left is where a line \
                          starts, whatever the Direction.";

/// `engram` as it is before its rows are drawn, for a custom shape, whose formula has lines that
/// follow the boxes.
fn with_formula(engram: &Engram) -> Option<Engram> {
    engram.custom_formula().map(|_| engram.clone())
}

fn rows_id(engram: &Engram, place: Place) -> Id {
    Id::unique(("engram_rows", engram.id(), place))
}

/// The id of the dot or button called `name` ("Inside", "Dashed") on the outline's row `row`
/// (`outline_align` or `outline_style`) of `engram` in `place`.
#[cfg(test)]
pub fn outline_choice_id(engram: &Engram, place: Place, row: &str, name: &str) -> Id {
    rows_id(engram, place).with((row, name))
}

/// The id of the button of `direction` of `engram` in `place`.
#[cfg(test)]
pub fn direction_id(
    engram: &Engram,
    place: Place,
    direction: starvizion_model::TextDirection,
) -> Id {
    direction_row::button_id(rows_id(engram, place), direction)
}

/// The id of the number box called `label` of `engram` in `place`.
#[cfg(test)]
pub fn number_id(engram: &Engram, place: Place, label: &str) -> Id {
    rows_id(engram, place).with(label)
}

/// The id of the chain between Width and Height of `engram` in `place`.
#[cfg(test)]
pub fn chain_id(engram: &Engram, place: Place) -> Id {
    rows_id(engram, place).with("chain")
}

/// The id of the field for the name of a value of the user's own.
#[cfg(test)]
pub fn your_value_id(engram: &Engram, place: Place) -> Id {
    rows_id(engram, place).with("your_value").with("name")
}

/// The id of the × of the value called `name`.
#[cfg(test)]
pub fn remove_id(engram: &Engram, place: Place, name: &str) -> Id {
    rows_id(engram, place).with(("remove", name))
}

/// The id of the field the formula of a custom shape is typed in.
#[cfg(test)]
pub fn starcalc_id(engram: &Engram) -> Id {
    rows_id(engram, Place::Panel).with("starcalc")
}

/// The id of the In Synapse switch of the property `name` of `engram` in `place`.
#[cfg(test)]
pub fn switch_id(engram: &Engram, place: Place, name: &str) -> Id {
    rows_id(engram, place).with("in_synapse").with(name)
}

fn set(setting: &mut Setting, value: SettingValue) {
    if (value != setting.value() || setting.formula().is_some())
        && let Err(error) = setting.set(value)
    {
        tracing::warn!("{error}; the setting keeps its value");
    }
}

/// What Fill alpha says when hovered.
const FILL_ALPHA_HELP: &str = "How solid the fill is: 1 is solid. At 0 the shape has no fill, so \
                               without an outline it has no glow.";

/// What a setting's field says when hovered; most say nothing more than their name.
fn setting_help(name: &str) -> Option<&'static str> {
    Some(match name {
        "WrapWidth" => {
            "How wide a line gets before its words go on to the next, in logical pixels. 0 wraps at \
             the edge of the Synapse it goes into, or of the Vizlet, so words never run off it."
        }
        "Steps" => "How many points the outline has. More are smoother and take longer to draw.",
        "Subdivisions" => "How many fainter lines divide each cell, across and down.",
        "TypeWriterSpeed" => "Characters a second. 0 shows the whole text at once.",
        _ => return None,
    })
}

/// What an Audio's rows say under them.
const SOUND_HELP: &str = "WAV, MP3, Ogg Vorbis or FLAC, up to 10 MB. StarVizion keeps a copy of its own, so the file \
                          you choose can be moved or deleted afterwards. A plugin's event on WHEN PRESSED of its \
                          Synapse, such as a Super Chat, plays it once.";

/// What to show of the sound of `engram`; nothing for another shape than an Audio.
fn sound_shown(ui: &Ui, engram: &Engram) -> Shown {
    let sounds = Sounds::shared(ui.ctx()).filter(|_| !engram.is_drawn());
    sounds.map_or_else(Shown::default, |sounds| sounds.shown(engram))
}

/// The numbers a value the user added takes: any, in steps that fit how big it is now, as only the
/// user knows what it is for.
pub(crate) fn added_numbers(value: f64) -> Numbers {
    let step = match value.abs() {
        small if small < 2.0 => 0.05,
        small if small < 10.0 => 0.25,
        _ => 1.0,
    };
    Numbers {
        step,
        ..Numbers::within(-LONGEST..=LONGEST)
    }
}

/// The numbers the box of the setting called `name` takes.
pub(crate) fn setting_numbers(name: &str) -> Numbers {
    let range = setting_range(name);
    match name {
        "Sides" | "PointCount" | "Count" | "Steps" | "Columns" | "Rows" | "Subdivisions"
        | "Rings" | "Spokes" => Numbers {
            whole: true,
            ..Numbers::within(range)
        },
        "TopPointPosition" | "WidthToHeightRatio" | "Volume" => Numbers {
            step: 0.05,
            ..Numbers::within(range)
        },
        _ => Numbers::within(range),
    }
}

/// The values a setting's field takes, by the setting's name: counts from 3 (Tick marks and spokes from 0,
/// columns, rows and rings from 1) to 100, the lines that divide a Grid's cell to 20, a custom shape's
/// steps to 1000, angles up to a turn either way, a Triangle's top point and the Heart's ratio in
/// their own ranges, lengths that may run either way (an offset, a bend, a point's X or Y) signed,
/// every other length from 0. Each ends well inside what a window can draw.
fn setting_range(name: &str) -> RangeInclusive<f64> {
    match name {
        "Sides" | "PointCount" => 3.0..=100.0,
        "Count" | "Spokes" => 0.0..=100.0,
        "Columns" | "Rows" | "Rings" => 1.0..=100.0,
        "Subdivisions" => 0.0..=20.0,
        "Steps" => f64::from(custom_shape::FEWEST_STEPS)..=f64::from(custom_shape::MOST_STEPS),
        "StartAngle" | "Angle" | "Sweep" => -360.0..=360.0,
        "TopPointPosition" => -1.0..=1.0,
        "Volume" => 0.0..=1.0,
        "WidthToHeightRatio" => 0.05..=20.0,
        "TopOffset" | "BendAmount" => -LONGEST..=LONGEST,
        name if point_of_coordinate(name).is_some() => -LONGEST..=LONGEST,
        _ => 0.0..=LONGEST,
    }
}

/// Every shape and familiar name, from A to Z, as the shape list has them.
fn by_name() -> Vec<&'static Preset> {
    let mut presets: Vec<&Preset> = PRESETS.iter().collect();
    presets.sort_by_key(|preset| preset.name());
    presets
}

/// What the font list calls the bundled font.
pub(crate) const BUNDLED_FONT: &str = "Bundled font";

/// The font picker: the bundled font, then every installed family, narrowed by what is typed in
/// its search field. A family not installed on this computer says it is drawn in the bundled
/// font (`docs/vizlet-and-node-system.md`, Text Properties).
///
/// The list is `width` wide.
fn font_choice(
    ui: &mut Ui,
    id: Id,
    family: &mut Option<String>,
    (fonts, width): (&SystemFonts, f32),
) {
    ui.vertical(|ui| {
        let search_id = id.with("search");
        egui::ComboBox::from_id_salt("font_family")
            .selected_text(pieces::fitting(
                ui,
                family.as_deref().unwrap_or(BUNDLED_FONT),
                width,
            ))
            .width(width)
            .height(400.0)
            // WHY: a click in the search field must not close the list.
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                let mut search: String =
                    ui.data(|data| data.get_temp(search_id)).unwrap_or_default();
                let field = TextEdit::singleline(&mut search).hint_text("search fonts");
                if ui.add(field).changed() {
                    ui.data_mut(|data| data.insert_temp(search_id, search.clone()));
                }
                if ui
                    .selectable_label(family.is_none(), BUNDLED_FONT)
                    .clicked()
                {
                    *family = None;
                    ui.close();
                }
                let Some(installed) = fonts.families() else {
                    ui.weak("Looking for the installed fonts…");
                    return;
                };
                let search = search.to_lowercase();
                let matching = installed
                    .iter()
                    .filter(|name| name.to_lowercase().contains(&search));
                for name in matching {
                    let picked = family.as_deref() == Some(name.as_str());
                    if ui.selectable_label(picked, name).clicked() {
                        *family = Some(name.clone());
                        ui.close();
                    }
                }
            });
        if let Some(name) = family.as_deref()
            && fonts.has(name) == Some(false)
        {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!("⚠ {name} is not installed on this computer: drawn in the bundled font"),
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use starvizion_model::Rgba;

    use super::*;

    #[test]
    fn every_presets_starting_values_lie_inside_their_fields_ranges() {
        for preset in PRESETS {
            let engram = Engram::new(preset.name(), preset, Look::solid(Rgba::WHITE));
            for setting in engram.settings() {
                if let SettingValue::Number(value) = setting.value() {
                    let range = setting_range(setting.name());
                    assert!(
                        range.contains(&value),
                        "{} {} = {value} is outside {range:?}",
                        preset.name(),
                        setting.name()
                    );
                }
            }
        }
    }

    #[test]
    fn the_shape_list_has_every_shape_from_a_to_z() {
        let names: Vec<&str> = by_name().into_iter().map(Preset::name).collect();
        assert_eq!(names.len(), PRESETS.len());
        assert!(names.is_sorted());
        assert_eq!(names[..2], ["Arc", "Arc band"]);
    }
}
