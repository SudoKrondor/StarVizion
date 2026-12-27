//! An Engram's editor (Refactor 23a; plan 1.5a, D59, D76): a tab beside its Vizlet's, with the
//! Engram's node in the middle and its preview on the right, and the shapes in the left pane. A
//! change goes into the library at once, so the graph, Selected Node and the Vizlet's window show it
//! too. Under the preview is the StarCalc area, with the Engram's pieces (Refactor 23b). The points
//! of a Line or a Path are placed in the preview (Refactor 23c), and its stretches bent (Refactor 23d). Seeing it through a Synapse comes in
//! 23e.

use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use eframe::egui::{
    self, Color32, Id, LayerId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
    emath::TSTransform, vec2,
};
use starvizion_model::{
    Engram, EngramId, Look, PRESETS, Preset, Renumbered, Rgba, Section, SettingValue, Shape,
    WindowSize,
};
use starvizion_starcalc::VizletSize;

use super::engram_node::{fold_line, title};
use super::point_handles::{self, Dragged, Handles};
use crate::engram_rows::{EngramRows, Place};
use crate::engram_starcalc::PointsTyped;
use crate::fonts::{self, SystemFonts};
use crate::number_box::{self, Numbers};
use crate::starcalc_area::{self, Area};
use crate::vizlet_picture::{self, Picture};
use crate::{engram_formulas, engram_starcalc, theme};

/// What one Engram's tab keeps between frames. Nothing of it is saved (ours).
#[derive(Debug, Clone, PartialEq)]
pub struct EngramEditor {
    preview: Preview,
    /// The preview's window, which the Engram's formulas read as `VizletWidth` and `VizletHeight`.
    width: f64,
    height: f64,
    /// The sections of the node here that are folded, apart from those of its node on the graph.
    folded: BTreeSet<Section>,
    starcalc: StarCalc,
    /// The point or the bend being dragged in the preview, and where the preview was then: it holds
    /// still while that moves (ours, as in the mockup).
    dragging: Option<(Dragged, Fitted)>,
}

/// The StarCalc area's text between frames.
#[derive(Debug, Clone, Default, PartialEq)]
struct StarCalc {
    /// As it is shown: as typed while it has the focus, and otherwise as the Engram has it.
    text: String,
    /// The properties whose lines were dropped in or typed, for a shape that is not custom. They
    /// belong to the tab (ours, Refactor 23b).
    pins: Vec<String>,
    /// What was wrong with the text as typed last.
    wrong: Option<String>,
    /// A Path's points as they were when typing began, which the text names.
    points: PointsTyped,
}

/// How the preview shows the Engram (plan 1.5a). Through a Synapse comes in 23e.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preview {
    /// The Engram by itself, as large as the preview has room for.
    Alone,
    /// In a window of the preview's size, as a NeuroNode it is plugged straight into draws it.
    StraightIn,
}

/// The sides the preview's window can have, as in the mockup.
const SIDES: RangeInclusive<f64> = 40.0..=4000.0;
/// How wide the node starts, as wide as the Selected Node panel.
const NODE_WIDTH: f32 = 340.0;
/// The most the Engram alone is enlarged.
const MOST_ENLARGED: f32 = 8.0;
/// The space around what the preview shows.
const MARGIN: f32 = 16.0;
/// How tall the small tabs under the preview start.
const STARCALC_HEIGHT: f32 = 280.0;
/// What "Back to" the preset says on hover.
const BACK_HINT: &str = "Throw the formula away and draw the preset again, with these values";

impl EngramEditor {
    /// The editor of an Engram on a Vizlet whose window is `window`: its preview starts at that size,
    /// kept from 40 to 4000.
    pub fn new(window: WindowSize) -> EngramEditor {
        EngramEditor {
            preview: Preview::Alone,
            width: side(window.width()),
            height: side(window.height()),
            folded: BTreeSet::from([Section::StarCalc]),
            starcalc: StarCalc::default(),
            dragging: None,
        }
    }

    /// The tab: the node, then the preview. `engram` is changed in place. Returns what was done to
    /// the names of a Path's points, in the order it was done, for the Synapses that name them.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        engram: &mut Engram,
        fonts: &SystemFonts,
    ) -> Vec<Renumbered> {
        let id = editor_id(engram.id());
        egui::Panel::left(id.with("node"))
            .resizable(true)
            .default_size(NODE_WIDTH)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.node(ui, id, engram, fonts));
            });
        let renumbered =
            egui::CentralPanel::default().show(ui, |ui| self.preview(ui, id, engram, fonts));
        let renumbered = renumbered.inner.into_iter().filter(|done| !done.is_empty());
        renumbered.collect()
    }

    /// The size the formulas are worked out for.
    fn size(&self) -> VizletSize {
        VizletSize {
            width: self.width,
            height: self.height,
        }
    }

    fn window(&self) -> WindowSize {
        WindowSize::new(self.width as f32, self.height as f32)
            .expect("both sides are kept from 40 to 4000")
    }

    /// The Engram's node: its name and kind, Visible, then its sections, which fold.
    fn node(&mut self, ui: &mut Ui, id: Id, engram: &mut Engram, fonts: &SystemFonts) {
        ui.horizontal(|ui| {
            ui.strong(&engram.name);
            let kind = RichText::new("ENGRAM")
                .small()
                .color(theme::palette(ui.ctx()).engram);
            ui.label(kind);
        });
        let rows = EngramRows::new(engram, Place::Editor, fonts, self.size());
        rows.visible(ui, engram);
        for section in [Section::Draws, Section::Look, Section::StarCalc] {
            let open = !self.folded.contains(&section);
            ui.separator();
            let line = fold_line(
                ui,
                id.with(section),
                open,
                RichText::new(title(section)).small().strong(),
            );
            if line.clicked() && !self.folded.remove(&section) {
                self.folded.insert(section);
            }
            if !open {
                continue;
            }
            match section {
                Section::Draws => rows.what_it_draws(ui, engram),
                Section::Look => rows.look(ui, engram),
                _ => rows.starcalc(ui, engram),
            }
        }
    }

    /// PREVIEW: which way, the window's size, and the Engram drawn, with the small tabs under it.
    /// Returns what the StarCalc area, then the preview, did to the names of a Path's points.
    fn preview(
        &mut self,
        ui: &mut Ui,
        id: Id,
        engram: &mut Engram,
        fonts: &SystemFonts,
    ) -> [Renumbered; 2] {
        let typed = egui::Panel::bottom(id.with("tabs"))
            .resizable(true)
            .default_size(STARCALC_HEIGHT)
            .show(ui, |ui| {
                // WHY: the only small tab until Into a Synapse and Into a NeuroNode join it (23e).
                ui.label(RichText::new("STARCALC").small().strong());
                self.starcalc(ui, id, engram, fonts)
            });
        ui.horizontal(|ui| {
            ui.strong("PREVIEW");
            ui.selectable_value(&mut self.preview, Preview::Alone, "Engram alone");
            let straight = "Straight into a NeuroNode";
            ui.selectable_value(&mut self.preview, Preview::StraightIn, straight);
            ui.separator();
            let sides = Numbers {
                whole: true,
                ..Numbers::within(SIDES)
            };
            ui.label("W");
            number_box::show(ui, width_id(id), &mut self.width, &sides, None);
            ui.label("H");
            number_box::show(ui, height_id(id), &mut self.height, &sides, None);
        });
        let (area, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let into = area.shrink(MARGIN);
        let size = self.size();
        let worked_out = engram_formulas::at_size(engram, size);
        let placed = match self.preview {
            Preview::Alone => self.alone(ui, (id, &response), engram, (&worked_out, into), fonts),
            Preview::StraightIn => {
                self.in_window(ui, id, &worked_out, into, fonts);
                Renumbered::default()
            }
        };
        [typed.inner, placed]
    }

    /// Engram alone, fitted into `into`, with the handles of its points, which are placed there
    /// (Refactor 23c). `worked_out` is `engram` with its formulas worked out. Returns what that did
    /// to the names of a Path's points.
    fn alone(
        &mut self,
        ui: &Ui,
        (id, response): (Id, &egui::Response),
        engram: &mut Engram,
        (worked_out, into): (&Engram, Rect),
        fonts: &SystemFonts,
    ) -> Renumbered {
        let (picture, window) = vizlet_picture::of_engram(worked_out, self.size());
        let fitted = match self.dragging {
            Some((_, held)) => held,
            None => Fitted::new(window, into, MOST_ENLARGED),
        };
        paint_fitted(ui, id.with("alone"), (&picture, window), fitted, fonts);
        let centre = fitted.on_screen.center();
        centre_cross(ui, centre);
        if engram.points().is_empty() {
            return Renumbered::default();
        }
        let handles = Handles::new(engram, worked_out, (centre, fitted.scale));
        handles.paint(ui, preview_id(id));
        let mut dragging = self.dragging.map(|(dragged, _)| dragged);
        let renumbered = point_handles::place(ui, response, &handles, &mut dragging, engram);
        self.dragging = dragging.map(|dragged| (dragged, fitted));
        renumbered
    }

    /// The StarCalc area with the Engram's pieces. What is typed goes into the Engram at once, and
    /// while it is not being typed in, the text is the Engram's. Returns what typing did to the
    /// names of a Path's points.
    fn starcalc(
        &mut self,
        ui: &mut Ui,
        id: Id,
        engram: &mut Engram,
        fonts: &SystemFonts,
    ) -> Renumbered {
        let area_id = starcalc_id(id);
        let typing = ui.memory(|memory| memory.has_focus(starcalc_area::field_id(area_id)));
        let size = self.size();
        let starcalc = &mut self.starcalc;
        if !typing {
            starcalc.text = engram_starcalc::text(engram, &starcalc.pins);
            starcalc.wrong = None;
            starcalc.points = PointsTyped::new(engram);
        }
        let check = engram_starcalc::check(engram, &starcalc.text, size);
        let groups = engram_starcalc::pieces(engram, size);
        let area = Area {
            text: &mut starcalc.text,
            groups: &groups,
            results: &check.results,
            error: starcalc.wrong.as_deref().or(check.error.as_deref()),
        };
        let mut back = false;
        let made_from = engram.made_from().map(str::to_owned);
        let changed = starcalc_area::show(ui, area_id, area, |ui| {
            if let Some(from) = made_from {
                let button = ui.small_button(format!("Back to {from}"));
                back = button.on_hover_text(BACK_HINT).clicked();
            }
        });
        let mut renumbered = Renumbered::default();
        if changed {
            let (typed, kept) = (&starcalc.text, (&mut starcalc.pins, &mut starcalc.points));
            let done = engram_starcalc::type_text(engram, kept, typed, (size, fonts));
            starcalc.wrong = done.wrong;
            renumbered = done.renumbered;
        }
        if back {
            engram.back_to_preset();
            starcalc.pins.clear();
        }
        renumbered
    }

    /// The Engram in the middle of the preview's window, fitted into `into` and never enlarged, with
    /// the window's size under it.
    fn in_window(&self, ui: &Ui, id: Id, worked_out: &Engram, into: Rect, fonts: &SystemFonts) {
        let window = self.window();
        let picture = vizlet_picture::straight_in(worked_out, window);
        let fitted = Fitted::new(window, into, 1.0);
        let painter = ui.painter();
        painter.rect_filled(fitted.on_screen, 0.0, theme::POSTER.back);
        paint_fitted(ui, id.with("window"), (&picture, window), fitted, fonts);
        let edge = ui.visuals().widgets.noninteractive.bg_stroke;
        painter.rect_stroke(fitted.on_screen, 0.0, edge, StrokeKind::Outside);
        let says = format!(
            "Vizlet window {} × {}, shown at {:.0}%",
            self.width,
            self.height,
            fitted.scale * 100.0
        );
        let under = fitted.on_screen.center_bottom() + vec2(0.0, 4.0);
        let font = egui::TextStyle::Small.resolve(ui.style());
        let colour = ui.visuals().weak_text_color();
        painter.text(under, egui::Align2::CENTER_TOP, says, font, colour);
    }
}

/// The id the editor of `engram` keeps its boxes under.
pub fn editor_id(engram: EngramId) -> Id {
    Id::unique(("engram_editor", engram))
}

/// A side of a Vizlet's window, kept to the sides the preview's window can have.
fn side(of_window: f32) -> f64 {
    f64::from(of_window)
        .round()
        .clamp(*SIDES.start(), *SIDES.end())
}

/// The id of the StarCalc area of the editor `editor`.
pub fn starcalc_id(editor: Id) -> Id {
    editor.with("starcalc")
}

/// The id the preview of the editor `editor` knows the handles of its points by
/// ([`point_handles::handle_id`]).
pub fn preview_id(editor: Id) -> Id {
    editor.with("preview")
}

/// The id of the preview's W box.
pub fn width_id(editor: Id) -> Id {
    editor.with("width")
}

/// The id of the preview's H box.
pub fn height_id(editor: Id) -> Id {
    editor.with("height")
}

/// A faint cross where the Engram's own centre is.
fn centre_cross(ui: &Ui, at: Pos2) {
    let colour = ui.visuals().weak_text_color().gamma_multiply(0.5);
    let stroke = Stroke::new(1.0, colour);
    let painter = ui.painter();
    painter.line_segment([at - vec2(8.0, 0.0), at + vec2(8.0, 0.0)], stroke);
    painter.line_segment([at - vec2(0.0, 8.0), at + vec2(0.0, 8.0)], stroke);
}

/// Where a window is drawn when it is fitted into a rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fitted {
    scale: f32,
    on_screen: Rect,
}

impl Fitted {
    /// `window` in the middle of `into`, as large as fits, enlarged at most `most` times.
    fn new(window: WindowSize, into: Rect, most: f32) -> Fitted {
        let size = vec2(window.width(), window.height());
        let scale = (into.width() / size.x)
            .min(into.height() / size.y)
            .min(most)
            .max(0.0);
        Fitted {
            scale,
            on_screen: Rect::from_center_size(into.center(), size * scale),
        }
    }
}

/// Paints `picture`, of a window of `window`, where `fitted` puts it, with the same painting as the
/// Vizlet's window. Its own layer, just above `ui`'s, is moved and scaled there, as egui-snarl
/// scales the graph; `id` keeps it apart from other pictures.
fn paint_fitted(
    ui: &Ui,
    id: Id,
    (picture, window): (&Picture, WindowSize),
    fitted: Fitted,
    fonts: &SystemFonts,
) {
    let to_screen = TSTransform::new(fitted.on_screen.min.to_vec2(), fitted.scale);
    let layer = LayerId::new(ui.layer_id().order, id);
    let context = ui.ctx();
    context.set_sublayer(ui.layer_id(), layer);
    context.set_transform_layer(layer, to_screen);
    let whole = Rect::from_min_size(Pos2::ZERO, vec2(window.width(), window.height()));
    let clip = whole.intersect(to_screen.inverse().mul_rect(ui.clip_rect()));
    let painter = context.layer_painter(layer).with_clip_rect(clip);
    let face_of = |font: &_| fonts::face(context, fonts, font);
    for drawn in &picture.layers {
        starvizion_render::paint(&painter, drawn, &face_of);
    }
}

/// One tile of the shapes pane.
#[derive(Debug, Clone)]
pub struct Tile {
    /// `None` for Bitmap, which comes later.
    preset: Option<&'static Preset>,
    /// What it says on hover: its name, and for a familiar name its shape and values.
    hint: String,
    picture: Picture,
    window: WindowSize,
}

/// The groups of the shapes pane, as in the mockup. The grids come in slice 24.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Shapes,
    FamiliarNames,
    TextAndFormula,
}

impl Group {
    const ALL: [Group; 3] = [Group::Shapes, Group::FamiliarNames, Group::TextAndFormula];

    fn title(self) -> &'static str {
        match self {
            Group::Shapes => "SHAPES",
            Group::FamiliarNames => "FAMILIAR NAMES",
            Group::TextAndFormula => "TEXT AND FORMULA",
        }
    }
}

/// How many tiles a row has, as in the mockup.
const PER_ROW: usize = 5;
const TILE_HEIGHT: f32 = 48.0;
const TILE_GAP: f32 = 4.0;
/// What a tile is drawn in: one look for all (ours), light grey at 85%, as in the mockup.
const TILE_COLOUR: Rgba = Rgba {
    r: 0xCF,
    g: 0xD6,
    b: 0xDF,
    a: 0xFF,
};
const TILE_ALPHA: f64 = 0.85;
/// The words a tile of text shows.
const TILE_WORDS: &str = "Abc";
const TILE_FONT_SIZE: f64 = 22.0;

/// Every tile, in their groups: each preset drawn by the app's own drawing, and Bitmap.
pub fn tiles() -> Vec<(Group, Tile)> {
    let mut tiles: Vec<(Group, Tile)> = PRESETS
        .iter()
        .map(|preset| (group_of(preset), tile(preset)))
        .collect();
    let bitmap = Tile {
        preset: None,
        hint: "Bitmap: an image file. Comes later.".to_owned(),
        picture: Picture {
            layers: Vec::new(),
            background: Color32::TRANSPARENT,
            effects: Vec::new(),
        },
        window: WindowSize::new(1.0, 1.0).expect("a window of one point is one"),
    };
    tiles.push((Group::TextAndFormula, bitmap));
    tiles
}

/// A familiar name is a shape whose preset comes before it; the text shapes and the custom
/// formula have their own group.
fn group_of(preset: &Preset) -> Group {
    let shape = tile_engram(preset).shape().clone();
    if first_of(&shape).name() != preset.name() {
        return Group::FamiliarNames;
    }
    match shape {
        Shape::TextBox(_) | Shape::TextCanvas(_) | Shape::Custom(_) => Group::TextAndFormula,
        _ => Group::Shapes,
    }
}

/// The preset that is the shape itself, which comes first among those of its kind.
fn first_of(shape: &Shape) -> &'static Preset {
    let kind = std::mem::discriminant(shape);
    PRESETS
        .iter()
        .find(|preset| std::mem::discriminant(tile_engram(preset).shape()) == kind)
        .expect("every shape is a preset")
}

fn tile(preset: &'static Preset) -> Tile {
    let engram = tile_engram(preset);
    let size = vizlet_picture::TEMPLATE_VIZLET;
    let (picture, window) = vizlet_picture::of_engram(&engram, size);
    Tile {
        preset: Some(preset),
        hint: hint(preset, &engram),
        picture,
        window,
    }
}

/// The preset as a tile draws it.
fn tile_engram(preset: &Preset) -> Engram {
    let look = Look {
        fill_alpha: TILE_ALPHA,
        ..Look::solid(TILE_COLOUR)
    };
    let mut engram = Engram::new(preset.name(), preset, look);
    if let Some(text) = engram.text_mut() {
        text.content = TILE_WORDS.to_owned();
        engram.set_number("FontSize", TILE_FONT_SIZE);
    }
    engram
}

/// "Bar = Rectangle, Width 100, Height 10": a familiar name with its shape and the values it
/// changes. A shape itself is only its name.
fn hint(preset: &Preset, engram: &Engram) -> String {
    let shape = first_of(engram.shape());
    if shape.name() == preset.name() {
        return preset.name().to_owned();
    }
    let own = Engram::new("", shape, Look::solid(TILE_COLOUR));
    let changed = engram.settings().iter().filter(|setting| {
        own.settings()
            .iter()
            .find(|other| other.name() == setting.name())
            .is_none_or(|other| other.value() != setting.value())
    });
    let values = changed.map(|setting| match setting.value() {
        SettingValue::Number(number) => format!("{} {number}", setting.name()),
        SettingValue::OnOff(on) => format!("{} {}", setting.name(), if on { "on" } else { "off" }),
    });
    let mut words = vec![shape.name().to_owned()];
    words.extend(values);
    format!("{} = {}", preset.name(), words.join(", "))
}

/// The id of the tile of the preset `name`.
pub fn tile_id(name: &str) -> Id {
    Id::unique(("shape_tile", name))
}

/// The shapes pane: each group's title and its tiles, the one `picked` outlined. Returns the
/// preset clicked.
pub fn shape_tiles(
    ui: &mut Ui,
    tiles: &[(Group, Tile)],
    picked: &str,
    fonts: &SystemFonts,
) -> Option<&'static Preset> {
    let mut clicked = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        for group in Group::ALL {
            ui.add_space(4.0);
            ui.label(RichText::new(group.title()).small().strong());
            let in_group = tiles.iter().filter(|(of, _)| *of == group);
            let all: Vec<&Tile> = in_group.map(|(_, tile)| tile).collect();
            for row in all.chunks(PER_ROW) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = TILE_GAP;
                    for tile in row {
                        if let Some(preset) = tile_button(ui, tile, picked, fonts) {
                            clicked = Some(preset);
                        }
                    }
                });
            }
        }
    });
    clicked
}

/// One tile. Returns its preset if it was clicked.
fn tile_button(
    ui: &mut Ui,
    tile: &Tile,
    picked: &str,
    fonts: &SystemFonts,
) -> Option<&'static Preset> {
    let gaps = TILE_GAP * (PER_ROW - 1) as f32;
    let width = ((ui.available_width().max(PER_ROW as f32 * 30.0) - gaps) / PER_ROW as f32).floor();
    let name = tile.preset.map_or("Bitmap", Preset::name);
    let sense = if tile.preset.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, TILE_HEIGHT), Sense::hover());
    let response = ui.interact(rect, tile_id(name), sense);
    let palette = theme::palette(ui.ctx());
    let edge = if name == picked {
        Stroke::new(2.0, palette.selected)
    } else if response.hovered() && tile.preset.is_some() {
        ui.visuals().widgets.hovered.bg_stroke
    } else {
        ui.visuals().widgets.noninteractive.bg_stroke
    };
    ui.painter().rect_filled(rect, 4.0, theme::POSTER.back);
    ui.painter()
        .rect_stroke(rect, 4.0, edge, StrokeKind::Inside);
    match tile.preset {
        Some(_) => {
            let fitted = Fitted::new(tile.window, rect.shrink(6.0), MOST_ENLARGED);
            let picture = (&tile.picture, tile.window);
            paint_fitted(ui, tile_id(name).with("picture"), picture, fitted, fonts);
        }
        None => bitmap_sign(ui, rect.shrink(12.0)),
    }
    let clicked = response.on_hover_text(&tile.hint).clicked();
    clicked.then_some(tile.preset).flatten()
}

/// Bitmap's tile: a picture frame with hills, greyed, as in the mockup.
fn bitmap_sign(ui: &Ui, rect: Rect) {
    let colour = ui.visuals().weak_text_color().gamma_multiply(0.6);
    let stroke = Stroke::new(1.5, colour);
    let painter = ui.painter();
    painter.rect_stroke(rect, 2.0, stroke, StrokeKind::Inside);
    let at = |x: f32, y: f32| rect.lerp_inside(vec2(x, y));
    let hills = [
        at(0.1, 0.9),
        at(0.4, 0.45),
        at(0.6, 0.7),
        at(0.75, 0.55),
        at(0.9, 0.85),
    ];
    painter.line(hills.to_vec(), stroke);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_has_a_tile_in_its_group_and_bitmap_is_last() {
        let tiles = tiles();
        let count = |group| tiles.iter().filter(|(of, _)| *of == group).count();
        assert_eq!(count(Group::Shapes), 15);
        assert_eq!(count(Group::FamiliarNames), 20);
        assert_eq!(
            count(Group::TextAndFormula),
            4,
            "Text box, Text canvas, Custom formula, Bitmap"
        );
        assert_eq!(tiles.len(), PRESETS.len() + 1);
        let (_, last) = tiles.last().unwrap();
        assert!(last.preset.is_none());
    }

    #[test]
    fn every_tile_draws_its_preset_as_the_app_draws_it() {
        for (_, tile) in tiles().iter().filter(|(_, tile)| tile.preset.is_some()) {
            let preset = tile.preset.unwrap();
            let expected =
                vizlet_picture::of_engram(&tile_engram(preset), vizlet_picture::TEMPLATE_VIZLET);
            assert_eq!(
                (&tile.picture, tile.window),
                (&expected.0, expected.1),
                "{}",
                preset.name()
            );
            assert_eq!(
                tile.picture.layers.len(),
                1,
                "{} draws something",
                preset.name()
            );
        }
    }

    #[test]
    fn a_familiar_name_says_its_shape_and_what_it_changes() {
        let hint_of = |name| {
            let preset = Preset::named(name).unwrap();
            hint(preset, &tile_engram(preset))
        };
        assert_eq!(hint_of("Bar"), "Bar = Rectangle, Width 100, Height 10");
        assert_eq!(hint_of("Chevron"), "Chevron = Arrow, Shaft off");
        assert_eq!(hint_of("Rectangle"), "Rectangle");
        assert_eq!(hint_of("Text canvas"), "Text canvas");
    }

    #[test]
    fn the_preview_window_fits_and_is_not_enlarged_past_its_size() {
        let window = WindowSize::new(400.0, 100.0).unwrap();
        let into = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0));
        let fitted = Fitted::new(window, into, 1.0);
        assert_eq!(fitted.scale, 0.5);
        assert_eq!(fitted.on_screen.size(), vec2(200.0, 50.0));
        assert_eq!(fitted.on_screen.center(), into.center());

        let small = WindowSize::new(50.0, 50.0).unwrap();
        assert_eq!(Fitted::new(small, into, 1.0).scale, 1.0);
    }
}
