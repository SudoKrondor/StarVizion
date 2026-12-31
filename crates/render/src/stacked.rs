//! A Text whose letters stand under each other (D107). egui lays out letters beside each other only, so its lines are
//! taken apart here.

use std::ops::Range;
use std::sync::Arc;

use eframe::egui::{
    Align, Galley, Mesh, Pos2, Rect, Vec2,
    emath::GuiRounding,
    epaint::text::{Glyph, PlacedRow},
};

/// `galley`, laid out without wrapping, as lines of letters that each are turned back a quarter against the line. So
/// they stand upright once the line is turned to run down. Each takes as much of the line as the line is high, and is
/// centred on it.
///
/// A line is at most `wrap` long and breaks between words, or inside one that does not fit alone. `halign` lines the
/// lines up as egui does. Every letter is there in its order, a space too.
pub(crate) fn stacked(galley: &Galley, halign: Align, wrap: f32) -> Galley {
    let pixels = galley.pixels_per_point;
    let mut stacked = galley.clone();
    stacked.rows.clear();
    stacked.mesh_bounds = Rect::NOTHING;
    let (mut top, mut longest) = (0.0, 0.0_f32);
    for source in &galley.rows {
        let cell = source.rect().height();
        let letters = letters(&source.row.glyphs);
        // WHY: the cast cuts off, as part of a letter is no room, and an endless line has room for all of them.
        let most = ((wrap / cell + ROUNDING) as usize).max(1);
        let lines = lines(&source.row.glyphs, &letters, most);
        let last = lines.len() - 1;
        for (at, line) in lines.into_iter().enumerate() {
            let length = seen(&source.row.glyphs, &letters[line.clone()]) as f32 * cell;
            let mut row = stacked_row(source, &letters[line], (cell, length), pixels);
            let left = match halign {
                Align::Min => 0.0,
                Align::Center => -length / 2.0,
                Align::Max => -length,
            };
            row.pos = Pos2::new(left, top).round_to_pixels(pixels);
            row.ends_with_newline = source.ends_with_newline && at == last;
            stacked.mesh_bounds |= row.visuals.mesh_bounds.translate(row.pos.to_vec2());
            stacked.rows.push(row);
            top += cell;
            longest = longest.max(length);
        }
    }
    let left = match halign {
        Align::Min => 0.0,
        Align::Center => -longest / 2.0,
        Align::Max => -longest,
    };
    stacked.rect = Rect::from_min_size(Pos2::new(left, 0.0), Vec2::new(longest, top));
    stacked
}

/// How much of a letter a line may lack and still have room for it.
const ROUNDING: f32 = 1e-3;

/// The glyphs of each letter: one, and the marks after it that go on top of it and take no room.
fn letters(glyphs: &[Glyph]) -> Vec<Range<usize>> {
    let mut letters: Vec<Range<usize>> = Vec::new();
    for (at, glyph) in glyphs.iter().enumerate() {
        match letters.last_mut() {
            Some(letter) if glyph.advance_width <= 0.0 => letter.end = at + 1,
            _ => letters.push(at..at + 1),
        }
    }
    letters
}

/// Which `letters` go on each line, with `most` of them to a line. The spaces a line breaks at stay at its end and
/// take no room there.
fn lines(glyphs: &[Glyph], letters: &[Range<usize>], most: usize) -> Vec<Range<usize>> {
    let is_space = |at: usize| glyphs[letters[at].start].chr.is_whitespace();
    let mut lines = Vec::new();
    let mut from = 0;
    while seen(glyphs, &letters[from..]) > most {
        let full = from + most;
        let end = if is_space(full) {
            (full..letters.len()).find(|&at| !is_space(at))
        } else {
            (from..full)
                .rfind(|&at| is_space(at))
                .map(|space| space + 1)
        };
        let end = end.unwrap_or(full);
        lines.push(from..end);
        from = end;
    }
    lines.push(from..letters.len());
    lines
}

/// How many of `letters` there are up to the last one that is no space.
fn seen(glyphs: &[Glyph], letters: &[Range<usize>]) -> usize {
    let is_seen = |letter: &Range<usize>| !glyphs[letter.start].chr.is_whitespace();
    letters.iter().rposition(is_seen).map_or(0, |last| last + 1)
}

/// The line of `letters` out of `source`, `length` long, each letter in a square with sides of `cell`.
fn stacked_row(
    source: &PlacedRow,
    letters: &[Range<usize>],
    (cell, length): (f32, f32),
    pixels: f32,
) -> PlacedRow {
    let mut row = source.clone();
    let line = Arc::make_mut(&mut row.row);
    line.glyphs.clear();
    line.size = Vec2::new(length, cell);
    let mut mesh = Mesh::default();
    for (place, letter) in letters.iter().enumerate() {
        let along = place as f32 * cell;
        let first = &source.row.glyphs[letter.start];
        let middle = first.pos.x + first.advance_width / 2.0;
        // WHY: on a whole pixel, so an upright letter is as sharp as egui made it.
        let across = (cell / 2.0 + middle).round_to_pixels(pixels);
        for glyph in &source.row.glyphs[letter.clone()] {
            let mut glyph = *glyph;
            let from = glyph.first_vertex as usize;
            glyph.first_vertex = mesh.vertices.len() as u32;
            line.glyphs.push(glyph);
            // WHY: a glyph with nothing to draw, a space, has no vertices.
            if glyph.uv_rect.is_nothing() {
                continue;
            }
            let Some(corners) = source.row.visuals.mesh.vertices.get(from..from + 4) else {
                continue;
            };
            let at = glyph.first_vertex;
            mesh.vertices.extend(corners.iter().map(|&corner| {
                let mut turned = corner;
                turned.pos = Pos2::new(along + corner.pos.y, across - corner.pos.x);
                turned
            }));
            mesh.add_triangle(at, at + 1, at + 2);
            mesh.add_triangle(at + 2, at + 1, at + 3);
        }
    }
    let visuals = &mut line.visuals;
    visuals.glyph_index_start = 0;
    visuals.glyph_vertex_range = 0..mesh.vertices.len();
    visuals.mesh_bounds = mesh.calc_bounds();
    visuals.mesh = mesh;
    row
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Color32, Context, FontId, FontSelection, RawInput, text::LayoutJob};

    use super::*;

    /// `content` laid out as egui does, and as letters under each other.
    fn both(content: &str, halign: Align, cells: f32) -> (Arc<Galley>, Galley) {
        let context = Context::default();
        let mut laid_out = None;
        let mut output = context.run_ui(RawInput::default(), |ui| {
            let font = FontSelection::FontId(FontId::proportional(16.0));
            let font = font.resolve(ui.style());
            let mut job =
                LayoutJob::simple(content.to_owned(), font, Color32::WHITE, f32::INFINITY);
            job.halign = Align::LEFT;
            laid_out = Some(ui.painter().layout_job(job));
        });
        output.textures_delta.clear();
        let plain = laid_out.expect("laid out");
        let cell = plain.rows[0].rect().height();
        let stacked = stacked(&plain, halign, cells * cell);
        (plain, stacked)
    }

    fn lines_of(content: &str, cells: f32) -> Vec<String> {
        let (_, stacked) = both(content, Align::Min, cells);
        stacked.rows.iter().map(|row| row.row.text()).collect()
    }

    /// The box each letter with something to draw fills, once its line is turned to run down.
    fn boxes(galley: &Galley, turn: impl Fn(Pos2) -> Pos2) -> Vec<Rect> {
        let mut boxes = Vec::new();
        for row in &galley.rows {
            let vertices = &row.visuals.mesh.vertices;
            for glyph in row
                .glyphs
                .iter()
                .filter(|glyph| !glyph.uv_rect.is_nothing())
            {
                let first = glyph.first_vertex as usize;
                let corners = vertices[first..first + 4].iter();
                let corners: Vec<Pos2> = corners
                    .map(|corner| turn(corner.pos + row.pos.to_vec2()))
                    .collect();
                boxes.push(Rect::from_points(&corners));
            }
        }
        boxes
    }

    #[test]
    fn letters_stand_upright_under_each_other_centred_in_their_column() {
        let (plain, stacked) = both("Wi l", Align::Min, f32::INFINITY);
        let cell = plain.rows[0].rect().height();
        let beside = boxes(&plain, |at| at);
        // A quarter turn to the right: what is along the line goes down.
        let under = boxes(&stacked, |at| Pos2::new(-at.y, at.x));
        assert_eq!((beside.len(), under.len()), (3, 3));
        for ((beside, under), place) in beside.iter().zip(&under).zip([0.0, 1.0, 3.0]) {
            assert!((beside.size() - under.size()).length() < 0.01, "upright");
            let down = place * cell + beside.top();
            assert!((under.top() - down).abs() < 0.01, "a space is a gap");
            assert!((under.center().x + cell / 2.0).abs() <= 1.5, "{under:?}");
        }
        assert_eq!(stacked.rect.size(), Vec2::new(4.0 * cell, cell));
        assert_eq!(stacked.num_vertices, plain.num_vertices);
    }

    #[test]
    fn a_column_breaks_between_words_and_inside_one_only_when_it_must() {
        assert_eq!(lines_of("Fuel low", 8.0), ["Fuel low"]);
        assert_eq!(lines_of("Fuel low", 7.0), ["Fuel ", "low"]);
        assert_eq!(
            lines_of("Fuel low", 4.0),
            ["Fuel ", "low"],
            "a space needs no room"
        );
        assert_eq!(lines_of("Fuel low", 3.0), ["Fue", "l ", "low"]);
        assert_eq!(
            lines_of("Fuel", 0.1),
            ["F", "u", "e", "l"],
            "always a letter"
        );
        assert_eq!(lines_of("Up\n\nlow ", 3.0), ["Up", "", "low "]);
    }

    #[test]
    fn lines_are_lined_up_as_egui_does() {
        let (plain, _) = both("Fuel low", Align::Min, 7.0);
        let cell = plain.rows[0].rect().height();
        for (halign, lefts) in [
            (Align::Min, [0.0, 0.0]),
            (Align::Center, [-2.0, -1.5]),
            (Align::Max, [-4.0, -3.0]),
        ] {
            let (_, stacked) = both("Fuel low", halign, 7.0);
            for (row, left) in stacked.rows.iter().zip(lefts) {
                assert!((row.pos.x - left * cell).abs() <= 0.5, "{halign:?}");
            }
            assert_eq!(stacked.rect.left(), lefts[0] * cell);
            assert_eq!(stacked.rows[1].pos.y, cell);
        }
    }
}
