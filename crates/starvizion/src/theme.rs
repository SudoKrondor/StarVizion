//! The look every StarVizion window shares, set once on the egui context at start.
//!
//! Fonts are egui's bundled set with its monochrome emoji fonts (the `monochrome_emoji_fonts`
//! feature in the workspace manifest), so the symbols the UI uses (⏺, ⚙, ⚠, ▶ and the like) draw
//! the same on every machine instead of as empty boxes. A test below checks that every symbol in
//! this crate's source has a glyph.

use eframe::egui::{self, style::ScrollStyle};

/// Applies the shared look to the dark and the light theme.
pub fn apply(context: &egui::Context) {
    context.all_styles_mut(|style| style.spacing.scroll = scroll_bars());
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
        // WHY: egui's floating bars take no room, so they cover the end of each row (an axis
        // value in the Signals panel). Reserving their width keeps every row fully readable.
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
mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::Path;

    use eframe::egui::epaint::text::{FontDefinitions, FontFamily, FontId, Fonts, TextOptions};

    use super::*;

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
