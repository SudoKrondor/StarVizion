//! The rows an Engram's own values are edited in: WHAT IT DRAWS and LOOK. Its node on the graph
//! and the Selected Node panel both draw these, so neither can say something the other does not
//! (Refactor 4). Each edits the Engram it is given in place.

use std::collections::HashSet;
use std::ops::RangeInclusive;

use eframe::egui::{
    self, Color32, Id, RichText, Sense, StrokeKind, TextEdit, Ui, Vec2, pos2, vec2,
};
use starvizion_model::{
    EndCaps, Engram, FIELD_CANVAS, FIELD_COLOUR, FIELD_FILL, FIELD_FILL_ALPHA, FIELD_OUTLINE,
    FIELD_OUTLINE_ALPHA, FIELD_OUTLINE_COLOUR, FIELD_OUTLINE_ON, FIELD_TEXT, FIELD_VISIBLE, Look,
    PRESETS, Paint, Rgba, Setting, SettingValue, Shape, ShapeKind, Text, TextAlignment, TextGrowth,
    point_of_coordinate,
};
use starvizion_starcalc::VizletSize;

use crate::engram_formulas::{self, WorkedOut};
use crate::fonts::SystemFonts;
use crate::number_box::{self, Entered, Formula, Numbers};
use crate::theme;

/// Where the rows are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place {
    /// On the Engram's node, which has no explanations and leaves glow, shadow and opacity to the panel.
    Node,
    /// In the Selected Node panel.
    Panel,
}

/// The rows of one Engram in one place.
pub struct EngramRows<'a> {
    place: Place,
    /// What the ids of the number boxes are under: the same every frame.
    id: Id,
    /// The fonts a Text can be drawn in.
    fonts: &'a SystemFonts,
    /// The Vizlet's size, which the formulas on its numbers read.
    size: VizletSize,
}

/// The settings that are buttons on the Style row, with what each button says.
const STYLES: [(&str, &str); 2] = [("Bold", "B"), ("Italic", "I")];

impl EngramRows<'_> {
    pub fn new<'a>(
        engram: &Engram,
        place: Place,
        fonts: &'a SystemFonts,
        size: VizletSize,
    ) -> EngramRows<'a> {
        EngramRows {
            place,
            id: rows_id(engram, place),
            fonts,
            size,
        }
    }

    /// The shape picked, its settings and the values only that shape has.
    pub fn what_it_draws(&self, ui: &mut Ui, engram: &mut Engram) {
        self.with_switches(engram, |engram, switches| {
            self.grid(ui, "draws", |ui| {
                shape_choice(ui, engram);
                let now = engram_formulas::worked_out(engram, self.size);
                for index in 0..engram.settings().len() {
                    self.setting_row(ui, engram, index, &now, switches);
                }
                self.point_rows(ui, engram, &now, switches);
                if engram.shape().text().is_some() {
                    style_row(ui, engram, switches);
                }
                let is_canvas = matches!(engram.shape(), Shape::TextCanvas(_));
                if let Some(text) = engram.text_mut() {
                    words_row(ui, text, is_canvas, switches);
                    self.text_rows(ui, text);
                }
                if let Some(line) = engram.line_mut() {
                    let caps = [
                        (EndCaps::Flat, "flat", ""),
                        (EndCaps::Round, "round", ""),
                        (EndCaps::Square, "square", ""),
                    ];
                    choice_row(ui, "End caps", &mut line.end_caps, caps);
                }
            });
        });
        if self.place == Place::Node {
            return;
        }
        if engram.shape().kind() == ShapeKind::Points {
            ui.weak(
                "Its points are in logical pixels from its own origin, X to the right and Y down.",
            );
        }
        ui.weak(
            "A number can be a formula on its other settings and the Vizlet's size, such as \
             VizletWidth / 2.",
        );
        if matches!(engram.shape(), Shape::TextCanvas(_)) {
            ui.weak("Its words come only from the Canvas formula in a Synapse.");
        }
        ui.weak("Settings are in logical pixels and degrees (0 right, 90 down).");
    }

    /// The fill and the outline, each with its switch, colour and alpha.
    pub fn look(&self, ui: &mut Ui, engram: &mut Engram) {
        self.with_switches(engram, |engram, switches| {
            let look = &mut engram.look;
            self.grid(ui, "look", |ui| {
                ui.label("Fill");
                ui.checkbox(&mut look.fill, "");
                switches.end_row(ui, FIELD_FILL);
                self.fill_colour(ui, &mut look.color, switches);
                let whole = Numbers::fraction();
                self.number_row(ui, "Fill alpha", &mut look.fill_alpha, &whole);
                switches.end_row(ui, FIELD_FILL_ALPHA);
                ui.label("Outline");
                ui.checkbox(&mut look.outline, "");
                switches.end_row(ui, FIELD_OUTLINE_ON);
                let thickness = Numbers::within(0.0..=LONGEST);
                let value = &mut look.outline_thickness;
                self.number_row(ui, "Outline thickness", value, &thickness);
                switches.end_row(ui, FIELD_OUTLINE);
                outline_colour(ui, look);
                switches.end_row(ui, FIELD_OUTLINE_COLOUR);
                self.number_row(ui, "Outline alpha", &mut look.outline_alpha, &whole);
                switches.end_row(ui, FIELD_OUTLINE_ALPHA);
            });
        });
    }

    /// Whether anything of the Engram is drawn, with its In Synapse switch beside it.
    pub fn visible(&self, ui: &mut Ui, engram: &mut Engram) {
        self.with_switches(engram, |engram, switches| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut engram.look.shown, "Visible")
                    .on_hover_text("Unticked, nothing of this Engram is drawn");
                switches.show(ui, FIELD_VISIBLE);
            });
        });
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

    fn grid(&self, ui: &mut Ui, name: &str, rows: impl FnOnce(&mut Ui)) {
        egui::Grid::new(self.id.with(name))
            .num_columns(3)
            .show(ui, |ui| {
                ui.label("");
                ui.label("");
                ui.weak(RichText::new("In Synapse").small());
                ui.end_row();
                rows(ui);
            });
    }

    fn number_row(&self, ui: &mut Ui, label: &str, value: &mut f64, numbers: &Numbers) {
        ui.label(label);
        number_box::show(ui, self.id.with(label), value, numbers, None);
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
    ) {
        let setting = &mut engram.settings_mut()[index];
        let name = setting.name().to_owned();
        if STYLES.iter().any(|(style, _)| *style == name) {
            return;
        }
        ui.monospace(&name);
        match setting.value() {
            SettingValue::Number(_) => self.number_or_formula(ui, engram, &name, now),
            SettingValue::OnOff(mut on) => {
                ui.checkbox(&mut on, "");
                set(setting, SettingValue::OnOff(on));
            }
        }
        switches.end_row(ui, &name);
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
            ui.horizontal(|ui| {
                for axis in ["X", "Y"] {
                    ui.weak(axis);
                    self.number_or_formula(ui, engram, &format!("{point}{axis}"), now);
                }
            });
            switches.end_row(ui, &point);
        }
    }

    /// The box of the number called `name`, which shows what its formula gives if it has one.
    fn number_or_formula(&self, ui: &mut Ui, engram: &mut Engram, name: &str, now: &WorkedOut) {
        let (Some(stored), Some(shown)) = (engram.number(name), now.engram.number(name)) else {
            return;
        };
        let value = shown.value;
        let error = stored.formula.and_then(|_| now.error(name));
        let formula = stored.formula.map(|text| Formula {
            text,
            error: error.as_deref(),
        });
        let words = (name == "WrapWidth" && value <= 0.0).then_some("window edge");
        let (numbers, help) = (setting_numbers(name), setting_help(name));
        let id = self.id.with(name);
        let (response, entered) =
            number_box::show_with_formula(ui, id, value, &numbers, words, formula);
        if let Some(help) = help {
            response.on_hover_text(help);
        }
        match entered {
            Some(Entered::Number(number)) => {
                engram.set_number(name, number);
            }
            Some(Entered::Formula(text)) => self.set_formula(engram, name, &text, value),
            None => {}
        }
    }

    /// Gives the number called `name` the formula `text`, and what it gives now to fall back on; a
    /// wrong one leaves `shown`, the number the box had.
    fn set_formula(&self, engram: &mut Engram, name: &str, text: &str, shown: f64) {
        engram.set_number(name, shown);
        engram.set_formula(name, text);
        let now = engram_formulas::at_size(engram, self.size);
        if let Some(number) = now.number(name) {
            engram.set_result(name, number.value);
        }
    }

    fn text_rows(&self, ui: &mut Ui, text: &mut Text) {
        let alignments = [
            (TextAlignment::Left, "left", ALIGN_HELP),
            (TextAlignment::Center, "centre", ALIGN_HELP),
            (TextAlignment::Right, "right", ALIGN_HELP),
        ];
        choice_row(ui, "Lines align", &mut text.alignment, alignments);
        let ways = [
            (
                TextGrowth::Up,
                "⬆",
                "Up: the last line stays put and older lines rise above it, as in a chat history",
            ),
            (TextGrowth::Both, "↕", "Both ways"),
            (TextGrowth::Down, "⬇", "Down: the first line stays put"),
        ];
        choice_row(ui, "Lines grow", &mut text.grows, ways);
        ui.label("Font");
        font_choice(ui, self.id.with("font"), &mut text.font_family, self.fonts);
        ui.end_row();
    }

    /// The fill's colour, or a gradient's stop colours, which only the panel has.
    fn fill_colour(&self, ui: &mut Ui, paint: &mut Paint, switches: &mut Switches) {
        match paint {
            Paint::Solid(color) => {
                ui.label("Fill colour");
                colour_button(ui, color);
                switches.end_row(ui, FIELD_COLOUR);
            }
            Paint::Gradient(_) if self.place == Place::Node => {
                ui.label("Fill colour");
                ui.weak("gradient");
                switches.end_row(ui, FIELD_COLOUR);
            }
            Paint::Gradient(gradient) => {
                for (index, color) in gradient.colors_mut().enumerate() {
                    ui.label(format!("Stop {}", index + 1));
                    ui.push_id(("stop", index), |ui| see_through_colour_button(ui, color));
                    if index == 0 {
                        switches.show(ui, FIELD_COLOUR);
                    }
                    ui.end_row();
                }
            }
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

    fn show(&mut self, ui: &mut Ui, name: &str) {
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
        let state = if on { "a row" } else { "not a row" };
        let tip = format!("{name}: {state} in the Synapse (click to switch)");
        if response.on_hover_text(tip).clicked() {
            self.flipped = Some(name.to_owned());
        }
    }
}

/// The size of an In Synapse switch.
const SWITCH: Vec2 = vec2(28.0, 15.0);

/// The longest a setting or an outline can be set to.
const LONGEST: f64 = 10_000.0;
/// How wide the field for a Text box's words and its font list are.
const TEXT_WIDTH: f32 = 200.0;

const ALIGN_HELP: &str = "Where the lines sit in the Text's box: as wide as WrapWidth, or the \
                          window when that is 0, placed by its Kinesis.";

fn rows_id(engram: &Engram, place: Place) -> Id {
    Id::unique(("engram_rows", engram.id(), place))
}

/// The id of the number box called `label` of `engram` in `place`.
#[cfg(test)]
pub fn number_id(engram: &Engram, place: Place, label: &str) -> Id {
    rows_id(engram, place).with(label)
}

/// The id of the In Synapse switch of the property `name` of `engram` in `place`.
#[cfg(test)]
pub fn switch_id(engram: &Engram, place: Place, name: &str) -> Id {
    rows_id(engram, place).with("in_synapse").with(name)
}

fn shape_choice(ui: &mut Ui, engram: &mut Engram) {
    let mut picked = None;
    ui.label("Shape");
    egui::ComboBox::from_id_salt("shape")
        .selected_text(engram.preset())
        .height(400.0)
        .show_ui(ui, |ui| {
            for preset in PRESETS {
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

/// The words: typed here on a Text box, and only a switch on a Text canvas (D68).
fn words_row(ui: &mut Ui, text: &mut Text, is_canvas: bool, switches: &mut Switches) {
    if is_canvas {
        ui.label("Canvas");
        ui.label("");
        switches.end_row(ui, FIELD_CANVAS);
        return;
    }
    ui.label("Text");
    ui.add(TextEdit::singleline(&mut text.content).desired_width(TEXT_WIDTH));
    switches.end_row(ui, FIELD_TEXT);
}

/// Bold and italic, as buttons that stay down, each with its In Synapse switch after it.
fn style_row(ui: &mut Ui, engram: &mut Engram, switches: &mut Switches) {
    ui.label("Style");
    ui.horizontal(|ui| {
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

fn set(setting: &mut Setting, value: SettingValue) {
    if (value != setting.value() || setting.formula().is_some())
        && let Err(error) = setting.set(value)
    {
        tracing::warn!("{error}; the setting keeps its value");
    }
}

/// A row of buttons, one for each choice, with what it says when hovered; the one picked is down.
fn choice_row<T: PartialEq + Copy, const N: usize>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    choices: [(T, &str, &str); N],
) {
    ui.label(label);
    ui.horizontal(|ui| {
        for (choice, name, help) in choices {
            let response = ui.selectable_value(value, choice, name);
            if !help.is_empty() {
                response.on_hover_text(help);
            }
        }
    });
    ui.end_row();
}

/// The outline's colour: the fill's until another is picked, and again with "same as fill".
fn outline_colour(ui: &mut Ui, look: &mut Look) {
    ui.label("Outline colour");
    let fill = match &look.color {
        Paint::Solid(color) => *color,
        Paint::Gradient(gradient) => gradient.stops()[0].color,
    };
    ui.horizontal(|ui| {
        let mut color = look.outline_color.unwrap_or(fill);
        if colour_button(ui, &mut color) {
            look.outline_color = Some(color);
        }
        if look.outline_color.is_some() && ui.small_button("same as fill").clicked() {
            look.outline_color = None;
        }
    });
}

/// A button that picks a colour. Its alpha is left alone: it has a number box of its own.
/// Returns whether it changed.
pub fn colour_button(ui: &mut Ui, color: &mut Rgba) -> bool {
    let mut channels = [color.r, color.g, color.b];
    let changed = ui.color_edit_button_srgb(&mut channels).changed();
    if changed {
        let [r, g, b] = channels;
        *color = Rgba { r, g, b, ..*color };
    }
    changed
}

/// A button that picks a colour and its alpha, for the colours without an alpha of their own.
pub fn see_through_colour_button(ui: &mut Ui, color: &mut Rgba) {
    ui.horizontal(|ui| {
        let mut channels = [color.r, color.g, color.b, color.a];
        let button = ui.color_edit_button_srgba_unmultiplied(&mut channels);
        if button.changed() {
            let [r, g, b, a] = channels;
            *color = Rgba { r, g, b, a };
        }
        ui.monospace(color.to_string());
    });
}

/// What a setting's field says when hovered; most say nothing more than their name.
fn setting_help(name: &str) -> Option<&'static str> {
    Some(match name {
        "WrapWidth" => {
            "How wide a line gets before its words go on to the next, in logical pixels. 0 wraps at \
             the window's edge, so words never run off it."
        }
        "TypeWriterSpeed" => "Characters a second. 0 shows the whole text at once.",
        _ => return None,
    })
}

fn setting_numbers(name: &str) -> Numbers {
    let range = setting_range(name);
    match name {
        "Sides" | "PointCount" | "Count" => Numbers {
            whole: true,
            ..Numbers::within(range)
        },
        "TopPointPosition" | "WidthToHeightRatio" => Numbers {
            step: 0.05,
            ..Numbers::within(range)
        },
        _ => Numbers::within(range),
    }
}

/// The values a setting's field takes, by the setting's name: counts from 3 (Tick marks from 0)
/// to 100, angles up to a turn either way, a Triangle's top point and the Heart's ratio in their
/// own ranges, lengths that may run either way (an offset, a bend, a point's X or Y) signed, every
/// other length from 0. Each ends well inside what a window can draw.
fn setting_range(name: &str) -> RangeInclusive<f64> {
    match name {
        "Sides" | "PointCount" => 3.0..=100.0,
        "Count" => 0.0..=100.0,
        "StartAngle" | "Angle" | "Sweep" => -360.0..=360.0,
        "TopPointPosition" => -1.0..=1.0,
        "WidthToHeightRatio" => 0.05..=20.0,
        "TopOffset" | "BendAmount" => -LONGEST..=LONGEST,
        name if point_of_coordinate(name).is_some() => -LONGEST..=LONGEST,
        _ => 0.0..=LONGEST,
    }
}

/// What the font list calls the bundled font.
const BUNDLED_FONT: &str = "Bundled font";

/// The font picker: the bundled font, then every installed family, narrowed by what is typed in
/// its search field. A family not installed on this computer says it is drawn in the bundled
/// font (`docs/vizlet-and-node-system.md`, Text Properties).
fn font_choice(ui: &mut Ui, id: Id, family: &mut Option<String>, fonts: &SystemFonts) {
    ui.vertical(|ui| {
        let search_id = id.with("search");
        egui::ComboBox::from_id_salt("font_family")
            .selected_text(family.as_deref().unwrap_or(BUNDLED_FONT))
            .width(TEXT_WIDTH)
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
}
