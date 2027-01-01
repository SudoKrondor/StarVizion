//! An Engram's editor (Refactor 23a; plan 1.5a, D59, D76): a tab beside its Vizlet's, with the
//! Engram's node in the middle and its preview on the right, and the shapes in the left pane. A
//! change goes into the library at once, so the graph, Selected Node and the Vizlet's window show it
//! too. Under the preview is the StarCalc area, with the Engram's pieces (Refactor 23b). The points
//! of a Line or a Path are placed in the preview (Refactor 23c), and its stretches
//! bent (Refactor 23d). The preview is the Engram alone: the end result is the Vizlet's own window,
//! open while the Engram is edited (D86).

use std::collections::BTreeSet;

use eframe::egui::{
    self, Color32, Id, LayerId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
    emath::TSTransform, vec2,
};
use starvizion_model::{
    Engram, EngramId, LIST_PROPERTIES, Look, PRESETS, Preset, Renumbered, Rgba, Section,
    SettingValue, Shape, WindowSize,
};

use super::engram_node::{fold_line, title};
use super::point_handles::{self, Dragged, Handles};
use super::room;
use crate::engram_rows::{Edge, EngramRows, Place};
use crate::engram_starcalc::PointsTyped;
use crate::fonts::{self, SystemFonts};
use crate::starcalc_area::{self, Area};
use crate::vizlet_picture::{self, Picture};
use crate::{engram_formulas, engram_starcalc, theme};

/// What one Engram's tab keeps between frames. Nothing of it is saved (ours).
#[derive(Debug, Clone, PartialEq)]
pub struct EngramEditor {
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

/// How wide the node starts: a point's two numbers and its switch fit on a line.
const NODE_WIDTH: f32 = 360.0;
/// The most the Engram alone is enlarged.
pub(super) const MOST_ENLARGED: f32 = 8.0;
/// The space around what the preview shows.
pub(super) const MARGIN: f32 = 16.0;
/// How tall the StarCalc area under the preview starts.
const STARCALC_HEIGHT: f32 = 280.0;
/// What PREVIEW keeps over it.
const ABOVE_STARCALC: f32 = 160.0;
/// What "Back to" the preset says on hover.
const BACK_HINT: &str = "Throw the formula away and draw the preset again, with these values";

/// What the preview draws in a Text canvas, which has no words of its own, as in the mockup.
const SAMPLE_WORDS: &str = "Sample";

impl Default for EngramEditor {
    fn default() -> EngramEditor {
        EngramEditor {
            folded: BTreeSet::from([Section::StarCalc]),
            starcalc: StarCalc::default(),
            dragging: None,
        }
    }
}

impl EngramEditor {
    /// The tab: the node, then the preview. `engram` is changed in place. Returns what was done to
    /// the names of a Path's points, in the order it was done, for the Synapses that name them.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        (engram, edge): (&mut Engram, Edge),
        fonts: &SystemFonts,
    ) -> Vec<Renumbered> {
        let id = editor_id(engram.id());
        egui::Panel::left(id.with("node"))
            .resizable(true)
            .default_size(NODE_WIDTH)
            .max_size(room::for_node(ui))
            .show(ui, |ui| {
                // WHY: two numbers and a switch on a line do not get narrower, and the switch has to be reached.
                egui::ScrollArea::both().show(ui, |ui| {
                    self.node(ui, id, (engram, edge), fonts);
                });
            });
        let renumbered =
            egui::CentralPanel::default().show(ui, |ui| self.preview(ui, id, engram, fonts));
        let renumbered = renumbered.inner.into_iter().filter(|done| !done.is_empty());
        renumbered.collect()
    }

    /// The Engram's node: its name and kind, Visible, then its sections, which fold.
    fn node(
        &mut self,
        ui: &mut Ui,
        id: Id,
        (engram, edge): (&mut Engram, Edge),
        fonts: &SystemFonts,
    ) {
        ui.horizontal(|ui| {
            ui.strong(&engram.name);
            let kind = RichText::new("ENGRAM")
                .small()
                .color(theme::palette(ui.ctx()).engram);
            ui.label(kind);
        });
        let rows = EngramRows::new(engram, Place::Editor, fonts).inside(edge);
        if !engram.is_drawn() {
            ui.separator();
            rows.what_it_draws(ui, engram);
            return;
        }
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

    /// PREVIEW: the Engram alone, with the StarCalc area under it. Returns what the StarCalc
    /// area, then the preview, did to the names of a Path's points.
    fn preview(
        &mut self,
        ui: &mut Ui,
        id: Id,
        engram: &mut Engram,
        fonts: &SystemFonts,
    ) -> [Renumbered; 2] {
        let typed = egui::Panel::bottom(id.with("starcalc_panel"))
            .resizable(true)
            .default_size(STARCALC_HEIGHT)
            .max_size(room::for_starcalc(ui, ABOVE_STARCALC))
            .show(ui, |ui| {
                ui.label(RichText::new("STARCALC").small().strong());
                self.starcalc(ui, id, engram, fonts)
            });
        ui.strong("PREVIEW");
        let (area, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        [
            typed.inner,
            self.alone(ui, id, engram, (area, &response), fonts),
        ]
    }

    /// The Engram fitted into `area`, with the handles of its points, which are placed there
    /// (Refactor 23c), and under it how large it is shown. Returns what placing them did to the names
    /// of a Path's points.
    fn alone(
        &mut self,
        ui: &Ui,
        id: Id,
        engram: &mut Engram,
        (area, response): (Rect, &egui::Response),
        fonts: &SystemFonts,
    ) -> Renumbered {
        let shown = previewed(engram);
        let (picture, window) = vizlet_picture::of_engram(&shown);
        let fitted = match self.dragging {
            Some((_, held)) => held,
            None => Fitted::new(window, area.shrink(MARGIN), MOST_ENLARGED),
        };
        paint_fitted(ui, id.with("alone"), (&picture, window), fitted, fonts);
        if !shown.is_drawn() {
            return Renumbered::default();
        }
        let centre = fitted.on_screen.center();
        centre_cross(ui, centre);
        say_scale(ui, area, fitted.scale);
        if engram.points().is_empty() {
            return Renumbered::default();
        }
        let handles = Handles::new(engram, &shown, (centre, fitted.scale));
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
        let starcalc = &mut self.starcalc;
        if !typing {
            starcalc.text = engram_starcalc::text(engram, &starcalc.pins);
            starcalc.wrong = None;
            starcalc.points = PointsTyped::new(engram);
        }
        let check = engram_starcalc::check(engram, &starcalc.text);
        let groups = engram_starcalc::pieces(engram);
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
            let done = engram_starcalc::type_text(engram, kept, typed, fonts);
            starcalc.wrong = done.wrong;
            if let Some(text) = done.text {
                let field = starcalc_area::field_id(area_id);
                starcalc_area::keep_cursor(ui.ctx(), field, &starcalc.text, &text);
                starcalc.text = text;
            }
            renumbered = done.renumbered;
        }
        if back {
            engram.back_to_preset();
            starcalc.pins.clear();
        }
        renumbered
    }
}

/// The id the editor of `engram` keeps its boxes under.
pub fn editor_id(engram: EngramId) -> Id {
    Id::unique(("engram_editor", engram))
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

/// `engram` as the preview draws it: its formulas worked out, and sample words in a Text canvas.
pub(super) fn previewed(engram: &Engram) -> Engram {
    let mut shown = engram_formulas::resolved(engram);
    let is_canvas = matches!(shown.shape(), Shape::TextCanvas(_));
    if let Some(text) = shown.text_mut().filter(|_| is_canvas) {
        text.content = SAMPLE_WORDS.to_owned();
    }
    shown
}

/// How large what a preview shows is, at the bottom of `area`.
// WHY: the preview always fits the Engram, so without it a Square of 100 and one of 200 look the
// same (Krondor, 2026-12-27).
pub(super) fn say_scale(ui: &Ui, area: Rect, scale: f32) {
    let says = format!("shown at {:.0}%", scale * 100.0);
    let font = egui::TextStyle::Small.resolve(ui.style());
    let colour = ui.visuals().weak_text_color();
    let bottom = area.center_bottom();
    ui.painter()
        .text(bottom, egui::Align2::CENTER_BOTTOM, says, font, colour);
}

/// A faint cross where the centre of what a preview shows is.
pub(super) fn centre_cross(ui: &Ui, at: Pos2) {
    let colour = ui.visuals().weak_text_color().gamma_multiply(0.5);
    let stroke = Stroke::new(1.0, colour);
    let painter = ui.painter();
    painter.line_segment([at - vec2(8.0, 0.0), at + vec2(8.0, 0.0)], stroke);
    painter.line_segment([at - vec2(0.0, 8.0), at + vec2(0.0, 8.0)], stroke);
}

/// Where a window is drawn when it is fitted into a rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Fitted {
    pub(super) scale: f32,
    pub(super) on_screen: Rect,
}

impl Fitted {
    /// `window` in the middle of `into`, as large as fits, enlarged at most `most` times.
    fn new(window: WindowSize, into: Rect, most: f32) -> Fitted {
        Fitted::of(vec2(window.width(), window.height()), into, most)
    }

    /// The same for anything of `size`.
    pub(super) fn of(size: Vec2, into: Rect, most: f32) -> Fitted {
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
    let whole = Rect::from_min_size(Pos2::ZERO, vec2(window.width(), window.height()));
    paint_part(ui, (id, true), (picture, whole), fitted, fonts);
}

/// Paints the part `shown` of `picture`, in the points of its window, where `fitted` puts it, as
/// [`paint_fitted`]. Returns whether a line of text in it goes by, which it also tells if it is not `seen`.
/// Its soft effects are left out.
pub(super) fn paint_part(
    ui: &Ui,
    (id, seen): (Id, bool),
    (picture, shown): (&Picture, Rect),
    fitted: Fitted,
    fonts: &SystemFonts,
) -> bool {
    let corner = fitted.on_screen.min.to_vec2() - shown.min.to_vec2() * fitted.scale;
    let to_screen = TSTransform::new(corner, fitted.scale);
    let layer = LayerId::new(ui.layer_id().order, id);
    let context = ui.ctx();
    context.set_sublayer(ui.layer_id(), layer);
    context.set_transform_layer(layer, to_screen);
    let clip = shown.intersect(to_screen.inverse().mul_rect(ui.clip_rect()));
    let mut painter = context.layer_painter(layer).with_clip_rect(clip);
    if !seen {
        painter.set_invisible();
    }
    let face_of = |font: &_| fonts::face(context, fonts, font);
    let mut goes_by = false;
    for drawn in &picture.layers {
        goes_by |= starvizion_render::paint(&painter, drawn, &face_of);
    }
    goes_by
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

/// The groups of the shapes pane, as in the mockup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Shapes,
    FamiliarNames,
    TextGridFormulaAndSound,
}

impl Group {
    const ALL: [Group; 3] = [
        Group::Shapes,
        Group::FamiliarNames,
        Group::TextGridFormulaAndSound,
    ];

    fn title(self) -> &'static str {
        match self {
            Group::Shapes => "SHAPES",
            Group::FamiliarNames => "FAMILIAR NAMES",
            Group::TextGridFormulaAndSound => "TEXT, GRID, FORMULA AND SOUND",
        }
    }
}

/// The most tiles a row has, as in the mockup.
const PER_ROW: usize = 5;
const TILE_HEIGHT: f32 = 48.0;
/// The narrowest a tile gets, a square. A pane too narrow for five of these has fewer in a row.
const TILE_MIN_WIDTH: f32 = TILE_HEIGHT;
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
            soft: Vec::new(),
        },
        window: WindowSize::new(1.0, 1.0).expect("a window of one point is one"),
    };
    tiles.push((Group::TextGridFormulaAndSound, bitmap));
    tiles
}

/// The text shapes, every grid and the custom formula have their own group. A familiar name is another
/// shape whose preset comes before it.
fn group_of(preset: &Preset) -> Group {
    match tile_engram(preset).shape() {
        Shape::TextBox(_)
        | Shape::TextCanvas(_)
        | Shape::Grid(_)
        | Shape::Custom(_)
        | Shape::Audio(_) => Group::TextGridFormulaAndSound,
        shape if first_of(shape).name() != preset.name() => Group::FamiliarNames,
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
    let (picture, window) = vizlet_picture::of_engram(&engram);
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
    let options = (LIST_PROPERTIES.iter())
        .filter(|list| engram.option(list) != own.option(list))
        .filter_map(|list| engram.option(list))
        .map(str::to_owned);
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
    words.extend(options.chain(values));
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
        let (per_row, width) = tile_columns(ui.available_width());
        for group in Group::ALL {
            ui.add_space(4.0);
            ui.label(RichText::new(group.title()).small().strong());
            let in_group = tiles.iter().filter(|(of, _)| *of == group);
            let all: Vec<&Tile> = in_group.map(|(_, tile)| tile).collect();
            for row in all.chunks(per_row) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = TILE_GAP;
                    for tile in row {
                        if let Some(preset) = tile_button(ui, tile, width, picked, fonts) {
                            clicked = Some(preset);
                        }
                    }
                });
            }
        }
    });
    clicked
}

/// How many tiles a row has in a pane with this much room, and how wide each of them is: the same
/// for every tile in the pane.
fn tile_columns(room: f32) -> (usize, f32) {
    let fit = ((room + TILE_GAP) / (TILE_MIN_WIDTH + TILE_GAP)).floor() as usize;
    let per_row = fit.clamp(1, PER_ROW);
    let gaps = TILE_GAP * (per_row - 1) as f32;
    let width = ((room - gaps) / per_row as f32).floor();
    (per_row, width.max(TILE_MIN_WIDTH))
}

/// One tile, so wide. Returns its preset if it was clicked.
fn tile_button(
    ui: &mut Ui,
    tile: &Tile,
    width: f32,
    picked: &str,
    fonts: &SystemFonts,
) -> Option<&'static Preset> {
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
            count(Group::TextGridFormulaAndSound),
            9,
            "Text box, Text canvas, the four grids, Custom formula, Audio, Bitmap"
        );
        assert_eq!(tiles.len(), PRESETS.len() + 1);
        let (_, last) = tiles.last().unwrap();
        assert!(last.preset.is_none());
    }

    #[test]
    fn every_tile_draws_its_preset_as_the_app_draws_it() {
        for (_, tile) in tiles().iter().filter(|(_, tile)| tile.preset.is_some()) {
            let preset = tile.preset.unwrap();
            let expected = vizlet_picture::of_engram(&tile_engram(preset));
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
        assert_eq!(hint_of("Grid"), "Grid");
        assert_eq!(
            hint_of("Dot grid"),
            "Dot grid = Grid, Dots, Columns 8, Rows 8"
        );
        assert_eq!(hint_of("Polar grid"), "Polar grid = Grid, Polar");
        assert_eq!(
            hint_of("Radar"),
            "Radar = Grid, Polar, Pixels, Width 160, Height 100, Rings 3, Spokes 12, CentreLines on"
        );
    }

    /// Where each tile is, in order, in a shapes pane so wide.
    fn tile_rects(pane: f32) -> Vec<Rect> {
        let context = crate::theme::main_window_context();
        let (tiles, fonts) = (tiles(), SystemFonts::none());
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(pane, 2000.0))),
                ..egui::RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                shape_tiles(ui, &tiles, "Circle", &fonts);
            });
            output.textures_delta.clear();
        }
        let name = |tile: &Tile| tile.preset.map_or("Bitmap", Preset::name);
        let ids = tiles.iter().map(|(_, tile)| tile_id(name(tile)));
        ids.map(|id| context.read_response(id).unwrap().rect)
            .collect()
    }

    #[test]
    fn every_tile_is_as_wide_as_the_others_and_a_narrow_pane_has_fewer_in_a_row() {
        let mut widths = Vec::new();
        for (pane, per_row) in [(600.0, 5), (388.0, 5), (240.0, 4), (150.0, 2), (30.0, 1)] {
            let rects = tile_rects(pane);
            let first = rects[0];
            for rect in &rects {
                assert_eq!(rect.width(), first.width(), "in a pane of {pane}");
                assert!(rect.right() <= pane || per_row == 1, "in a pane of {pane}");
            }
            let in_first_row = rects.iter().filter(|rect| rect.top() == first.top());
            assert_eq!(in_first_row.count(), per_row, "in a pane of {pane}");
            assert!(first.width() >= TILE_MIN_WIDTH, "in a pane of {pane}");
            widths.push(first.width());
        }
        assert!(widths[0] > widths[1], "they grow with the pane");
    }

    #[test]
    fn a_fitted_window_is_enlarged_at_most_so_much() {
        let into = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 200.0));
        let fitted = |side: f32| Fitted::new(WindowSize::new(side, side).unwrap(), into, 8.0);
        assert_eq!(fitted(400.0).scale, 0.5);
        assert_eq!(fitted(400.0).on_screen, into);
        assert_eq!(fitted(10.0).scale, 8.0);
        assert_eq!(fitted(10.0).on_screen.center(), into.center());
    }

    #[test]
    fn a_text_box_is_previewed_with_its_own_words_and_a_text_canvas_with_sample_ones() {
        let words = |name: &str| {
            let look = Look::solid(TILE_COLOUR);
            let engram = Engram::new("", Preset::named(name).unwrap(), look);
            let shown = previewed(&engram);
            shown.shape().text().unwrap().content.clone()
        };
        assert_eq!(words("Text box"), "Text");
        assert_eq!(words("Text canvas"), SAMPLE_WORDS);
    }
}
