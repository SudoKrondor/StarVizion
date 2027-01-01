//! How StarVizion's own screens look: the four themes (D62), and what every window shares. A theme
//! never changes what a Vizlet draws: the Vizlet windows only get [`shared_look`].
//!
//! egui's own widgets take their colours from its `Visuals`; what StarVizion paints itself takes
//! them from the [`Palette`]. The values of the three newer themes are the mockups'
//! (`docs/mockups/device-nodes/StarVizion_Common.js`); dark is egui's own, with lighter words (D122).
//!
//! Fonts are egui's bundled set with its monochrome emoji fonts (the `monochrome_emoji_fonts`
//! feature in the workspace manifest), so the symbols the UI uses (⏺, ⚙, ⚠, ▶ and the like) draw
//! the same on every machine instead of as empty boxes. A test below checks that every symbol in
//! this crate's source has a glyph.

use eframe::egui::{self, Color32, FontId, Id, Stroke, TextStyle, Visuals, style::ScrollStyle};
use serde::{Deserialize, Serialize};

/// The look of the main window, picked in the Settings dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    Dark,
    Light,
    ColourBlind,
    HighContrast,
}

/// The colours StarVizion paints with itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// What a connection carries: its piece and its wire (D43).
    pub number: Color32,
    pub boolean: Color32,
    pub text: Color32,
    pub colour: Color32,
    pub engram: Color32,
    pub kinesis: Color32,
    /// A Glia's piece and its wire (D70).
    pub glia: Color32,
    /// A plugin's piece and its wire (D83).
    pub plugin: Color32,
    pub drawing: Color32,
    /// The frame of a Cortex (D75).
    pub cortex: Color32,
    /// How much of its colour a piece's body has, so a white name reads clearly on it.
    pub body: f32,
    /// Connected, pressed, on.
    pub on: Color32,
    /// Not connected, off.
    pub off: Color32,
    /// What needs a look: a device's question mark.
    pub mark: Color32,
    /// What a row does or shows that its name does not say.
    pub note: Color32,
    /// Around the selected node and a line being dragged.
    pub selected: Color32,
    /// A row that takes the piece held over it: its edge and its fill.
    pub hot: Color32,
    pub hot_fill: Color32,
    /// Around the drop zone of a Synapse, which takes pieces of several colours (D102).
    pub attach: Color32,
    /// An axis's bar, and what it runs in.
    pub bar: Color32,
    pub track: Color32,
    /// An icon on the selection's colour.
    pub on_selection: Color32,
    pub switch_on: Color32,
    pub switch_off: Color32,
    /// The graph's background, where it is not that of a text field.
    pub canvas: Option<Color32>,
    /// Nothing is told apart by colour alone: each kind of wire has a line pattern, pieces of one
    /// shape have a sign, and a state has a shape.
    pub patterns: bool,
}

/// The colours over the picture on a card. The same in every theme: a Vizlet is made to be seen
/// over a game, and its light lines would be lost on a light card.
pub struct Poster {
    pub back: Color32,
    /// Behind ON and OFF.
    pub badge: Color32,
    /// Behind the kind of a card in the Library, and its words.
    pub kind: Color32,
    pub kind_words: Color32,
    pub on: Color32,
    pub off: Color32,
    /// The round button that uses a copy, and the + on it.
    pub use_button: Color32,
    pub use_sign: Color32,
    /// The "···", and what is behind it under the pointer.
    pub sign: Color32,
    pub hovered: Color32,
}

pub const POSTER: Poster = Poster {
    back: rgb(0x10161F),
    badge: Color32::from_black_alpha(140),
    kind: rgb(0xC98A00),
    kind_words: rgb(0xFFFFFF),
    on: rgb(0x5FE05F),
    off: rgb(0xAAAAAA),
    use_button: Color32::from_rgba_premultiplied(235, 235, 235, 235),
    use_sign: rgb(0x222222),
    sign: rgb(0xDDDDDD),
    hovered: Color32::from_rgba_premultiplied(51, 51, 51, 51),
};

const DARK: Palette = Palette {
    number: rgb(0x3D9BFF),
    boolean: rgb(0xFFB31A),
    text: rgb(0xFF6FB5),
    colour: rgb(0xFF7F6B),
    engram: rgb(0x4FC56B),
    kinesis: rgb(0xC77DFF),
    glia: rgb(0x2EC4B6),
    plugin: rgb(0xFF8A3D),
    drawing: rgb(0xA86BFF),
    cortex: rgb(0xA8496F),
    body: 0.32,
    on: rgb(0x4CC36E),
    off: rgb(0x8A8A8A),
    mark: rgb(0xFFB31A),
    note: rgb(0xE09A3A),
    selected: rgb(0xFF7100),
    hot: rgb(0x7CC4FF),
    hot_fill: Color32::from_rgba_premultiplied(0, 46, 64, 128),
    attach: rgb(0x6FA8DC),
    bar: rgb(0x005C80),
    track: rgb(0x0A0A0A),
    on_selection: Color32::WHITE,
    switch_on: rgb(0x2F8A47),
    switch_off: rgb(0x3C3C3C),
    canvas: None,
    patterns: false,
};

const LIGHT: Palette = Palette {
    number: rgb(0x1668C7),
    boolean: rgb(0xA86200),
    text: rgb(0xC2347F),
    colour: rgb(0xC24A33),
    engram: rgb(0x23803D),
    kinesis: rgb(0x9238C4),
    glia: rgb(0x127D73),
    plugin: rgb(0xBB520A),
    drawing: rgb(0x7440D0),
    cortex: rgb(0xA8496F),
    // WHY: less than the mockup's 0.9, which hid the filled hole in the body.
    body: 0.7,
    on: rgb(0x1F7A3D),
    off: rgb(0x6A6A6A),
    mark: rgb(0x9A5A00),
    note: rgb(0x9A5A00),
    selected: rgb(0xD65A00),
    hot: rgb(0x1F7FD0),
    hot_fill: rgb(0xD8EDFB),
    attach: rgb(0x2F6DB5),
    bar: rgb(0x3A9BE0),
    track: rgb(0xD2D5D8),
    on_selection: rgb(0x0A3F78),
    switch_on: rgb(0x23803D),
    switch_off: rgb(0x8A8A8A),
    canvas: Some(rgb(0xECEEF0)),
    patterns: false,
};

const COLOUR_BLIND: Palette = Palette {
    number: rgb(0x56B4E9),
    boolean: rgb(0xE69F00),
    text: rgb(0xE08FBD),
    colour: rgb(0xE8702A),
    engram: rgb(0x00B384),
    kinesis: rgb(0x9D8CFF),
    glia: rgb(0x9FE0D0),
    plugin: rgb(0xC08A5A),
    drawing: rgb(0xF0E442),
    cortex: rgb(0xB06A8A),
    on: rgb(0x7CC8F5),
    off: rgb(0x8C8C8C),
    mark: rgb(0xE69F00),
    note: rgb(0xE69F00),
    switch_on: rgb(0x1F78A8),
    patterns: true,
    ..DARK
};

const HIGH_CONTRAST: Palette = Palette {
    number: rgb(0x5CB8FF),
    boolean: rgb(0xFFC21A),
    text: rgb(0xFF9CCF),
    colour: rgb(0xFF9A7A),
    engram: rgb(0x5CFF85),
    kinesis: rgb(0xE3B3FF),
    glia: rgb(0x4DFFF0),
    plugin: rgb(0xFFAB66),
    drawing: rgb(0xC9A6FF),
    cortex: rgb(0xFF9CC4),
    body: 0.2,
    on: rgb(0x7DFFA0),
    off: rgb(0xD6D6D6),
    mark: rgb(0xFFC14D),
    note: rgb(0xFFC14D),
    selected: rgb(0xFFE100),
    hot: rgb(0x5CD6FF),
    hot_fill: rgb(0x3A3500),
    attach: rgb(0x9CCBFF),
    bar: rgb(0xFFE100),
    track: rgb(0x3A3A3A),
    on_selection: Color32::BLACK,
    patterns: true,
    ..DARK
};

const fn rgb(hex: u32) -> Color32 {
    let [_, r, g, b] = hex.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

impl Theme {
    /// In the order the Settings dialog shows them.
    pub const ALL: [Theme; 4] = [
        Theme::Dark,
        Theme::Light,
        Theme::ColourBlind,
        Theme::HighContrast,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Theme::Dark => "Dark",
            Theme::Light => "Light",
            Theme::ColourBlind => "Colour-blind friendly",
            Theme::HighContrast => "High contrast",
        }
    }

    pub fn palette(self) -> &'static Palette {
        match self {
            Theme::Dark => &DARK,
            Theme::Light => &LIGHT,
            Theme::ColourBlind => &COLOUR_BLIND,
            Theme::HighContrast => &HIGH_CONTRAST,
        }
    }

    fn visuals(self) -> Visuals {
        match self {
            Theme::Dark => dark(),
            Theme::Light => light(),
            Theme::ColourBlind => Visuals {
                error_fg_color: rgb(0xFF9147),
                warn_fg_color: rgb(0xE69F00),
                ..dark()
            },
            Theme::HighContrast => high_contrast(),
        }
    }

    /// Gives the main window this theme, from the next frame on.
    pub fn apply(self, context: &egui::Context) {
        let base = match self {
            Theme::Light => egui::Theme::Light,
            Theme::Dark | Theme::ColourBlind | Theme::HighContrast => egui::Theme::Dark,
        };
        // WHY: not the system's theme, which egui follows by itself.
        context.set_theme(base);
        context.set_visuals_of(base, self.visuals());
        context.data_mut(|data| data.insert_temp(theme_id(), self));
        context.request_repaint();
    }
}

fn theme_id() -> Id {
    Id::unique("starvizion_theme")
}

/// The colours of the theme `context` has; the dark ones if it was given none.
pub fn palette(context: &egui::Context) -> &'static Palette {
    let theme: Option<Theme> = context.data(|data| data.get_temp(theme_id()));
    theme.unwrap_or_default().palette()
}

/// egui's dark colours, with words that read clearly on a node and its rows, and weak ones that do too (D122).
fn dark() -> Visuals {
    let mut visuals = Visuals::dark();
    visuals.widgets.noninteractive.fg_stroke.color = WORDS;
    visuals.widgets.inactive.fg_stroke.color = WORDS;
    visuals.weak_text_color = Some(WEAK_WORDS);
    visuals
}

fn light() -> Visuals {
    let mut visuals = Visuals::light();
    visuals.widgets.noninteractive.fg_stroke.color = rgb(0x3C3C3C);
    visuals.weak_text_color = Some(rgb(0x606060));
    visuals.faint_bg_color = rgb(0xEFF1F3);
    visuals.window_fill = Color32::WHITE;
    visuals.error_fg_color = rgb(0xC62828);
    visuals.warn_fg_color = rgb(0x9A4D00);
    visuals.hyperlink_color = rgb(0x1668C7);
    visuals.selection.bg_fill = rgb(0x90D1FF);
    visuals.selection.stroke.color = rgb(0x0A3F78);
    visuals
}

fn high_contrast() -> Visuals {
    let mut visuals = Visuals::dark();
    let edge = |colour| Stroke::new(1.0, colour);
    let widgets = &mut visuals.widgets;
    for (widget, fill, line) in [
        (&mut widgets.noninteractive, 0x000000, 0x8A8A8A),
        (&mut widgets.inactive, 0x2E2E2E, 0x8A8A8A),
        (&mut widgets.hovered, 0x555555, 0xFFFFFF),
        (&mut widgets.active, 0x3A3A3A, 0xFFFFFF),
        (&mut widgets.open, 0x2E2E2E, 0xFFFFFF),
    ] {
        widget.bg_fill = rgb(fill);
        widget.weak_bg_fill = rgb(fill);
        widget.bg_stroke = edge(rgb(line));
        widget.fg_stroke.color = Color32::WHITE;
    }
    visuals.weak_text_color = Some(rgb(0xD6D6D6));
    visuals.faint_bg_color = rgb(0x161616);
    visuals.extreme_bg_color = Color32::BLACK;
    visuals.panel_fill = Color32::BLACK;
    visuals.window_fill = Color32::BLACK;
    visuals.window_stroke = edge(rgb(0xD0D0D0));
    visuals.error_fg_color = rgb(0xFF8A8A);
    visuals.warn_fg_color = rgb(0xFFC14D);
    visuals.selection.bg_fill = rgb(0xFFE100);
    visuals.selection.stroke.color = Color32::BLACK;
    visuals
}

/// Normal and weak words on dark.
const WORDS: Color32 = rgb(0xD2D2D2);
const WEAK_WORDS: Color32 = rgb(0xB0B0B0);

/// How large small text is, such as headings and the names under icons, and normal text and formulas. egui's own are
/// 9 and 13, which are hard to read (D115, D122).
const SMALL_TEXT: f32 = 13.0;
const TEXT: f32 = 14.0;
/// How tall a box or a button in a row is, and the space between two rows: a little more than egui's 18 and 3, for the
/// larger text.
const ROW: f32 = 20.0;
const BETWEEN_ROWS: f32 = 4.0;

/// What only the main window has, whatever the theme.
pub fn main_window_look(context: &egui::Context) {
    shared_look(context);
    context.all_styles_mut(|style| {
        style.text_styles.extend([
            (TextStyle::Small, FontId::proportional(SMALL_TEXT)),
            (TextStyle::Body, FontId::proportional(TEXT)),
            (TextStyle::Button, FontId::proportional(TEXT)),
            (TextStyle::Monospace, FontId::monospace(TEXT)),
        ]);
        style.spacing.interact_size.y = ROW;
        style.spacing.item_spacing.y = BETWEEN_ROWS;
    });
}

/// A context with the look of the main window, for the tests of what is in it.
#[cfg(test)]
pub fn main_window_context() -> egui::Context {
    let context = egui::Context::default();
    main_window_look(&context);
    context
}

/// What every window shares, the Vizlets' too, whatever the theme.
pub fn shared_look(context: &egui::Context) {
    context.all_styles_mut(|style| style.spacing.scroll = scroll_bars());
    // WHY: egui's own Ctrl and + is forgotten at a restart, and enlarges what a Vizlet draws if its window has the
    // focus. In the main window `text_size.rs` has those keys.
    context.options_mut(|options| options.zoom_with_keyboard = false);
}

/// Thin, low-contrast scroll bars beside the content, never over it. Hidden until the pointer is
/// over the scroll area or it scrolls, a little wider while the bar itself is hovered.
fn scroll_bars() -> ScrollStyle {
    const BAR_WIDTH: f32 = 6.0;
    const GAP: f32 = 4.0;
    ScrollStyle {
        floating: true,
        bar_width: BAR_WIDTH,
        floating_width: 3.0,
        // WHY: egui's floating bars take no room, so they cover the end of each row (a
        // value in Input sources). Reserving their width keeps every row fully readable.
        floating_allocated_width: BAR_WIDTH + GAP,
        // WHY: the track is egui's darkest colour, which reads as a heavy black bar; the handle
        // alone shows the position.
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.0,
        dormant_handle_opacity: 0.0,
        active_handle_opacity: 0.5,
        interact_handle_opacity: 1.0,
        foreground_color: false,
        ..ScrollStyle::solid()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::Path;

    use eframe::egui::epaint::text::{FontDefinitions, FontFamily, FontId, Fonts, TextOptions};

    use super::*;

    /// How well `one` reads on `other`, from 1 to 21 (WCAG).
    pub(crate) fn contrast(one: Color32, other: Color32) -> f32 {
        let linear = |channel: u8| {
            let c = f32::from(channel) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        let luminance =
            |c: Color32| 0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b());
        let (one, other) = (luminance(one) + 0.05, luminance(other) + 0.05);
        one.max(other) / one.min(other)
    }

    #[test]
    fn dark_is_eguis_own_dark_with_lighter_words_and_the_one_at_first() {
        assert_eq!(Theme::default(), Theme::Dark);
        let (own, mut eguis) = (Theme::Dark.visuals(), Visuals::dark());
        assert!(
            contrast(own.text_color(), own.panel_fill)
                > contrast(own.weak_text_color(), own.panel_fill)
        );
        eguis.widgets.noninteractive.fg_stroke = own.widgets.noninteractive.fg_stroke;
        eguis.widgets.inactive.fg_stroke = own.widgets.inactive.fg_stroke;
        eguis.weak_text_color = own.weak_text_color;
        assert_eq!(own, eguis, "nothing else differs");
    }

    #[test]
    fn words_and_signs_read_clearly_in_every_theme() {
        for theme in Theme::ALL {
            let (visuals, palette) = (theme.visuals(), theme.palette());
            let words = [
                ("text", visuals.text_color()),
                ("strong", visuals.strong_text_color()),
                ("weak", visuals.weak_text_color()),
                ("error", visuals.error_fg_color),
                ("warning", visuals.warn_fg_color),
                ("link", visuals.hyperlink_color),
                ("on", palette.on),
                ("off", palette.off),
                ("mark", palette.mark),
                ("note", palette.note),
                ("attach", palette.attach),
            ];
            for (name, colour) in words {
                if (theme, name) == (Theme::Dark, "error") {
                    // WHY: egui's own red, a little below it: 4.3.
                    continue;
                }
                for ground in [visuals.panel_fill, visuals.window_fill] {
                    let contrast = contrast(colour, ground);
                    assert!(contrast >= 4.5, "{theme:?} {name}: {contrast}");
                }
            }
            let selection = contrast(visuals.selection.stroke.color, visuals.selection.bg_fill);
            assert!(selection >= 4.5, "{theme:?} selection: {selection}");
            let icon = contrast(palette.on_selection, visuals.selection.bg_fill);
            assert!(icon >= 4.5, "{theme:?} icon: {icon}");
        }
    }

    #[test]
    fn a_theme_applies_to_the_main_window_only() {
        let (main, vizlet) = (egui::Context::default(), egui::Context::default());
        for theme in Theme::ALL {
            theme.apply(&main);
            assert_eq!(palette(&main), theme.palette());
            assert_eq!(main.global_style().visuals, theme.visuals());
            assert_eq!(palette(&vizlet), Theme::Dark.palette());
            assert_eq!(vizlet.global_style().visuals, Visuals::dark());
        }
    }

    #[test]
    fn text_is_larger_in_the_main_window_only() {
        let (main, vizlet) = (egui::Context::default(), egui::Context::default());
        main_window_look(&main);
        shared_look(&vizlet);
        let sizes = |context: &egui::Context| {
            let styles = [
                TextStyle::Small,
                TextStyle::Body,
                TextStyle::Button,
                TextStyle::Monospace,
            ];
            styles.map(|style| style.resolve(&context.global_style()).size)
        };
        assert_eq!(sizes(&main), [SMALL_TEXT, TEXT, TEXT, TEXT]);
        assert_eq!(
            sizes(&vizlet),
            sizes(&egui::Context::default()),
            "as egui has it"
        );
    }

    #[test]
    fn ctrl_and_plus_does_not_enlarge_what_a_vizlet_draws() {
        let vizlet = egui::Context::default();
        shared_look(&vizlet);
        for events in [vec![plus_pressed()], Vec::new()] {
            let input = egui::RawInput {
                events,
                ..egui::RawInput::default()
            };
            vizlet.run_ui(input, |_| {}).textures_delta.clear();
        }
        assert_eq!(vizlet.zoom_factor(), 1.0);
    }

    fn plus_pressed() -> egui::Event {
        egui::Event::Key {
            key: egui::Key::Plus,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }
    }

    #[test]
    fn scroll_bars_never_cover_the_content() {
        let style = scroll_bars();
        assert!(style.floating_allocated_width >= style.bar_width);
    }

    /// Any non-ASCII character in a string or char literal of this crate is assumed to be shown,
    /// so a symbol added later without a glyph fails here instead of drawing as an empty box.
    #[test]
    fn every_symbol_in_the_ui_has_a_glyph() {
        let mut fonts = Fonts::new(TextOptions::default(), FontDefinitions::default());
        let mut fonts = fonts.with_pixels_per_point(1.0);
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut missing = Vec::new();
        for (file, symbol) in symbols_in(&source) {
            for family in [FontFamily::Proportional, FontFamily::Monospace] {
                let font = FontId::new(14.0, family.clone());
                if !fonts.has_glyph(&font, symbol) {
                    missing.push(format!(
                        "{symbol:?} (U+{:04X}) in {file}, {family:?}",
                        symbol as u32
                    ));
                }
            }
        }
        assert!(missing.is_empty(), "no glyph for:\n{}", missing.join("\n"));
    }

    #[test]
    fn symbols_are_found_in_literals_only() {
        let source = "// ⏺ comment\n/* ⚙ */ let a = \"▶ x\"; let b = '⚠'; let c = '\"'; \
                      let d = \"\\\"✔\"; fn f<'a>(x: &'a str) {} // ↺";
        assert_eq!(literal_symbols(source), BTreeSet::from(['▶', '⚠', '✔']));
    }

    /// Every non-ASCII character in a literal of a `.rs` file under `folder`, with its file name.
    fn symbols_in(folder: &Path) -> BTreeSet<(String, char)> {
        let mut found = BTreeSet::new();
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                found.extend(symbols_in(&path));
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                let text = fs::read_to_string(&path).unwrap();
                found.extend(
                    literal_symbols(&text)
                        .into_iter()
                        .map(|c| (name.clone(), c)),
                );
            }
        }
        found
    }

    /// The non-ASCII characters inside string and char literals, skipping comments. Enough of a
    /// Rust lexer for this crate: it has no raw strings.
    fn literal_symbols(source: &str) -> BTreeSet<char> {
        let chars: Vec<char> = source.chars().collect();
        let mut found = BTreeSet::new();
        let mut i = 0;
        while i < chars.len() {
            match (chars[i], chars.get(i + 1).copied()) {
                ('/', Some('/')) => {
                    while i < chars.len() && chars[i] != '\n' {
                        i += 1;
                    }
                }
                ('/', Some('*')) => {
                    i += 2;
                    while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                        i += 1;
                    }
                    i += 2;
                }
                ('"', _) => {
                    i += 1;
                    while i < chars.len() && chars[i] != '"' {
                        if chars[i] == '\\' {
                            i += 1;
                        } else if !chars[i].is_ascii() {
                            found.insert(chars[i]);
                        }
                        i += 1;
                    }
                    i += 1;
                }
                ('\'', Some('\\')) => {
                    i += 2;
                    while i < chars.len() && chars[i] != '\'' {
                        i += 1;
                    }
                    i += 1;
                }
                ('\'', Some(c)) if chars.get(i + 2) == Some(&'\'') => {
                    if !c.is_ascii() {
                        found.insert(c);
                    }
                    i += 3;
                }
                _ => i += 1,
            }
        }
        found
    }
}
