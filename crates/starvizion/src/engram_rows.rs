//! The rows an Engram's own values are edited in: WHAT IT DRAWS and LOOK. Its node on the graph
//! and the Selected Node panel both draw these, so neither can say something the other does not
//! (Refactor 4). Each edits the Engram it is given in place.

use std::ops::RangeInclusive;

use eframe::egui::{self, Id, RichText, TextEdit, Ui};
use starvizion_model::{
    EndCaps, Engram, Look, PRESETS, Paint, Rgba, Setting, SettingValue, Shape, ShapeKind, Text,
    TextAlignment, TextGrowth,
};

use crate::fonts::SystemFonts;
use crate::number_box::{self, Numbers};

/// Where the rows are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place {
    /// On the Engram's node, which has no explanations and leaves the effects to the panel.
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
}

/// The settings that are buttons on the Style row, with what each button says.
const STYLES: [(&str, &str); 2] = [("Bold", "B"), ("Italic", "I")];

impl EngramRows<'_> {
    pub fn new<'a>(engram: &Engram, place: Place, fonts: &'a SystemFonts) -> EngramRows<'a> {
        EngramRows {
            place,
            id: rows_id(engram, place),
            fonts,
        }
    }

    /// The shape picked, its settings and the values only that shape has.
    pub fn what_it_draws(&self, ui: &mut Ui, engram: &mut Engram) {
        self.grid(ui, "draws", |ui| {
            shape_choice(ui, engram);
            for setting in engram.settings_mut() {
                self.setting_row(ui, setting);
            }
            if matches!(engram.shape(), Shape::Text(_)) {
                style_row(ui, engram);
            }
            if let Some(text) = engram.text_mut() {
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
        if self.place == Place::Node {
            return;
        }
        if engram.shape().kind() == ShapeKind::Points {
            ui.weak("Its points are placed in the Engram editor, which comes later.");
        }
        ui.weak("Settings are in logical pixels and degrees (0 right, 90 down).");
    }

    /// The fill and the outline, each with its switch, colour and alpha.
    pub fn look(&self, ui: &mut Ui, look: &mut Look) {
        self.grid(ui, "look", |ui| {
            ui.label("Fill");
            ui.checkbox(&mut look.fill, "");
            ui.end_row();
            self.fill_colour(ui, &mut look.color);
            self.number_row(ui, "Fill alpha", &mut look.fill_alpha, &Numbers::fraction());
            ui.label("Outline");
            ui.checkbox(&mut look.outline, "");
            ui.end_row();
            let thickness = Numbers::within(0.0..=LONGEST);
            self.number_row(
                ui,
                "Outline thickness",
                &mut look.outline_thickness,
                &thickness,
            );
            outline_colour(ui, look);
            let alpha = &mut look.outline_alpha;
            self.number_row(ui, "Outline alpha", alpha, &Numbers::fraction());
        });
    }

    fn grid(&self, ui: &mut Ui, name: &str, rows: impl FnOnce(&mut Ui)) {
        egui::Grid::new(self.id.with(name))
            .num_columns(2)
            .show(ui, rows);
    }

    fn number_row(&self, ui: &mut Ui, label: &str, value: &mut f64, numbers: &Numbers) {
        ui.label(label);
        number_box::show(ui, self.id.with(label), value, numbers, None);
        ui.end_row();
    }

    /// A setting's row, by the name formulas read it by. The Style row has Bold and Italic; the
    /// typewriter is an effect, so only the panel has it.
    fn setting_row(&self, ui: &mut Ui, setting: &mut Setting) {
        let name = setting.name().to_owned();
        let is_effect = name.starts_with("TypeWriter");
        if STYLES.iter().any(|(style, _)| *style == name)
            || (is_effect && self.place == Place::Node)
        {
            return;
        }
        ui.monospace(&name);
        let edited = match setting.value() {
            SettingValue::Number(mut value) => {
                let words = (name == "WrapWidth" && value <= 0.0).then_some("window edge");
                let numbers = setting_numbers(&name);
                let id = self.id.with(&name);
                let (response, _) = number_box::show(ui, id, &mut value, &numbers, words);
                if let Some(help) = setting_help(&name) {
                    response.on_hover_text(help);
                }
                SettingValue::Number(value)
            }
            SettingValue::OnOff(mut on) => {
                ui.checkbox(&mut on, "");
                SettingValue::OnOff(on)
            }
        };
        set(setting, edited);
        ui.end_row();
    }

    fn text_rows(&self, ui: &mut Ui, text: &mut Text) {
        ui.label("Text");
        ui.add(TextEdit::singleline(&mut text.content).desired_width(TEXT_WIDTH));
        ui.end_row();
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
    fn fill_colour(&self, ui: &mut Ui, paint: &mut Paint) {
        match paint {
            Paint::Solid(color) => {
                ui.label("Fill colour");
                colour_button(ui, color);
                ui.end_row();
            }
            Paint::Gradient(_) if self.place == Place::Node => {
                ui.label("Fill colour");
                ui.weak("gradient");
                ui.end_row();
            }
            Paint::Gradient(gradient) => {
                for (index, color) in gradient.colors_mut().enumerate() {
                    ui.label(format!("Stop {}", index + 1));
                    ui.push_id(("stop", index), |ui| see_through_colour_button(ui, color));
                    ui.end_row();
                }
            }
        }
    }
}

/// The longest a setting or an outline can be set to.
const LONGEST: f64 = 10_000.0;
/// How wide the field for a Text's words and its font list are.
const TEXT_WIDTH: f32 = 200.0;

const ALIGN_HELP: &str = "Where the lines sit in the Text's box: as wide as WrapWidth, or the \
                          window when that is 0, placed by X and Y.";

fn rows_id(engram: &Engram, place: Place) -> Id {
    Id::unique(("engram_rows", engram.id(), place))
}

/// The id of the number box called `label` of `engram` in `place`.
#[cfg(test)]
pub fn number_id(engram: &Engram, place: Place, label: &str) -> Id {
    rows_id(engram, place).with(label)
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

/// Bold and italic, as buttons that stay down.
fn style_row(ui: &mut Ui, engram: &mut Engram) {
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
        }
    });
    ui.end_row();
}

fn set(setting: &mut Setting, value: SettingValue) {
    if value != setting.value()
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
    ui.end_row();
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
/// own ranges, lengths that may run either way (an offset, a bend) signed, every other length
/// from 0. Each ends well inside what a window can draw.
fn setting_range(name: &str) -> RangeInclusive<f64> {
    match name {
        "Sides" | "PointCount" => 3.0..=100.0,
        "Count" => 0.0..=100.0,
        "StartAngle" | "Angle" | "Sweep" => -360.0..=360.0,
        "TopPointPosition" => -1.0..=1.0,
        "WidthToHeightRatio" => 0.05..=20.0,
        "TopOffset" | "BendAmount" => -LONGEST..=LONGEST,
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
