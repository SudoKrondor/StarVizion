//! The StarCalc area (plan 1.5, D76): the text, what its lines give beside them, the first thing
//! wrong under it, and a pane of pieces on its right, which are dragged into the text or
//! double-clicked. Both editors have it, each offering its own pieces: the Engram's since Refactor
//! 23b, the Synapse's since 25b. What a line means is the editor's; the area only edits text.
//!
//! What a piece writes can have gaps to fill in, `clamp(‹value›, ‹min›, ‹max›)`. One is selected as a
//! whole, so that what is typed or dropped next takes its place.

use std::ops::Range;
use std::sync::Arc;

use eframe::egui::{
    self, Color32, Galley, Id, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, pos2,
    text::CCursor, text::CCursorRange, vec2,
};
use starvizion_model::ValueType;

use crate::graph_view::Nib;
use crate::pieces;
use crate::theme;

/// One piece in the pane.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// What it says.
    pub label: String,
    /// What it says on hover, such as `Width = 40`.
    pub hint: String,
    /// The colour of what it holds; `None` for a function or a sign.
    pub value_type: Option<ValueType>,
    /// What it writes inside a formula: `Width`, `sin(`, ` + `; `None` if it only goes on a line of
    /// its own.
    pub inside: Option<String>,
    /// What it writes on a line with nothing on it, such as `Width = 40`; `None` if it writes the
    /// same as inside a formula.
    pub alone: Option<String>,
}

/// A titled group of pieces.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub title: &'static str,
    pub pieces: Vec<Piece>,
}

/// What one area shows. The text is changed in place.
pub struct Area<'a> {
    pub text: &'a mut String,
    pub groups: &'a [Group],
    /// Beside the line of each index, what it gives.
    pub results: &'a [(usize, String)],
    pub error: Option<&'a str>,
}

/// A piece being dragged out of the pane.
#[derive(Debug, Clone)]
struct Dragged(Piece);

/// How wide the pane of pieces starts.
const PIECES_WIDTH: f32 = 260.0;
/// What it always leaves for the text and its results, and the narrowest it gets for that.
const BESIDE_PIECES: f32 = 300.0;
const NARROWEST_PIECES: f32 = 140.0;
/// How wide the column of results beside the text is, and the most it takes of the room for both.
const RESULTS_WIDTH: f32 = 110.0;
const MOST_FOR_RESULTS: f32 = 0.3;
const PIECE_HEIGHT: f32 = 20.0;
/// How many lines the text shows at least.
const TEXT_ROWS: usize = 8;

/// The id of the text field of the area `area`.
pub fn field_id(area: Id) -> Id {
    area.with("text")
}

/// The id of the piece `label` in the group `group` of the area `area`.
pub fn piece_id(area: Id, group: &str, label: &str) -> Id {
    area.with(("piece", group, label))
}

/// Draws `area`, with `bar` after the error line, for what the editor adds there. Returns whether
/// the text changed: typed, or a piece let go in it or double-clicked.
pub fn show(ui: &mut Ui, id: Id, area: Area<'_>, bar: impl FnOnce(&mut Ui)) -> bool {
    let double_clicked = pieces_at_right(ui, id, area.groups);
    let mut changed = false;
    egui::CentralPanel::default().show(ui, |ui| {
        egui::Panel::bottom(id.with("bar")).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if let Some(error) = area.error {
                    let words = RichText::new(format!("⚠ {error}")).small();
                    ui.label(words.color(ui.visuals().error_fg_color));
                }
                bar(ui);
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                changed = text_and_results(ui, id, area.text, area.results);
            });
        });
    });
    if let Some(piece) = double_clicked {
        put_at_cursor(ui, id, area.text, &piece);
        changed = true;
    }
    changed
}

/// The pane of pieces, at the right of `ui`. Returns the piece double-clicked.
pub fn pieces_at_right(ui: &mut Ui, id: Id, groups: &[Group]) -> Option<Piece> {
    let pane_at_right = egui::Panel::right(id.with("pieces"))
        .resizable(true)
        .default_size(PIECES_WIDTH)
        .max_size((ui.available_width() - BESIDE_PIECES).max(NARROWEST_PIECES));
    pane_at_right.show(ui, |ui| pane(ui, id, groups)).inner
}

/// Puts `piece` into `text` where the cursor of the area `id` is, and goes on typing after it.
pub fn put_at_cursor(ui: &Ui, id: Id, text: &mut String, piece: &Piece) {
    let at = cursor(ui.ctx(), field_id(id));
    put_and_focus(ui, id, text, at, piece);
}

/// Whether a piece of a pane is being dragged.
pub fn is_dragging(context: &egui::Context) -> bool {
    egui::DragAndDrop::has_payload_of_type::<Dragged>(context)
}

/// Takes the piece being dragged, let go outside the text.
pub fn take_dragged(context: &egui::Context) -> Option<Piece> {
    if !is_dragging(context) {
        return None;
    }
    let dragged = egui::DragAndDrop::take_payload::<Dragged>(context)?;
    Some(dragged.0.clone())
}

/// The text, which takes a piece let go on it, with the results in a column on its right.
/// Returns whether it changed.
fn text_and_results(ui: &mut Ui, id: Id, text: &mut String, results: &[(usize, String)]) -> bool {
    let mut changed = false;
    ui.horizontal_top(|ui| {
        let room = ui.available_width();
        let results_width = RESULTS_WIDTH.min(room * MOST_FOR_RESULTS);
        let width = room - results_width;
        let output = TextEdit::multiline(text)
            .id(field_id(id))
            .code_editor()
            .desired_rows(TEXT_ROWS)
            .desired_width(width)
            .lock_focus(true)
            .show(ui);
        changed = output.response.changed();
        if output.response.gained_focus()
            && let Some(range) = output.cursor_range
        {
            // WHY: a line gone to from elsewhere can be out of sight.
            let cursor = output.galley.pos_from_cursor(range.primary);
            ui.scroll_to_rect(cursor.translate(output.galley_pos.to_vec2()), None);
        }
        if let Some(range) = output.cursor_range.filter(|_| output.response.clicked())
            && range.is_empty()
            && let Some(gap) = gap_at(text, range.primary.index.0)
        {
            select(ui.ctx(), field_id(id), gap);
        }
        let field = output.response.rect;
        let (column, _) =
            ui.allocate_exact_size(vec2(results_width, field.height()), Sense::hover());
        paint_results(ui, (&output.galley, output.galley_pos), column, results);
        if let Some(at) = let_go_on(ui, field, (&output.galley, output.galley_pos)) {
            changed |= put_dragged(ui, id, text, at);
        }
    });
    changed
}

/// What each line gives, level with its line.
fn paint_results(
    ui: &Ui,
    (galley, at): (&Arc<Galley>, Pos2),
    column: Rect,
    results: &[(usize, String)],
) {
    let tops = line_tops(galley);
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let colour = theme::palette(ui.ctx()).note;
    let painter = ui.painter().with_clip_rect(column);
    for (line, words) in results {
        let Some(top) = tops.get(*line) else {
            continue;
        };
        let place = pos2(column.left() + 6.0, at.y + top);
        painter.text(place, egui::Align2::LEFT_TOP, words, font.clone(), colour);
    }
}

/// Where each line of the text starts, from the top of its galley; a line that wraps has more rows.
fn line_tops(galley: &Galley) -> Vec<f32> {
    let mut tops = Vec::new();
    let mut starts_a_line = true;
    for row in &galley.rows {
        if starts_a_line {
            tops.push(row.pos.y);
        }
        starts_a_line = row.ends_with_newline;
    }
    tops
}

/// Where a dragged piece is let go in the field at `field`, if one is let go there now: on a
/// character, or `None` below the last line, which puts it on a line of its own at the end (ours).
fn let_go_on(ui: &Ui, field: Rect, (galley, at): (&Arc<Galley>, Pos2)) -> Option<Option<usize>> {
    if !is_dragging(ui.ctx()) {
        return None;
    }
    let (released, pointer) =
        ui.input(|input| (input.pointer.any_released(), input.pointer.interact_pos()));
    let pointer = pointer.filter(|pointer| released && field.contains(*pointer))?;
    let below = pointer.y > at.y + galley.rect.bottom();
    Some((!below).then(|| galley.cursor_from_pos(pointer - at).index.0))
}

/// Puts the piece being dragged into `text` at the character `at`, or on a line of its own at the
/// end. Returns whether there was one.
fn put_dragged(ui: &Ui, id: Id, text: &mut String, at: Option<usize>) -> bool {
    let Some(dragged) = egui::DragAndDrop::take_payload::<Dragged>(ui.ctx()) else {
        return false;
    };
    put_and_focus(ui, id, text, at, &dragged.0);
    true
}

/// Puts `piece` into `text` at the character `at`, or on a line of its own at the end, and goes on
/// typing after it.
fn put_and_focus(ui: &Ui, id: Id, text: &mut String, at: Option<usize>, piece: &Piece) {
    let (with, selected) = put(text, at, piece);
    *text = with;
    let field = field_id(id);
    select(ui.ctx(), field, selected);
    ui.ctx().memory_mut(|memory| memory.request_focus(field));
}

/// Selects these characters of the text field `field`; an empty range puts the cursor there.
pub fn select(context: &egui::Context, field: Id, characters: Range<usize>) {
    let mut state = egui::TextEdit::load_state(context, field).unwrap_or_default();
    let range = CCursorRange::two(CCursor::new(characters.start), CCursor::new(characters.end));
    state.cursor.set_char_range(Some(range));
    state.store(context, field);
}

/// Keeps the cursor of the field `field` where it is among the same words, when its text `before` is
/// changed to `now` somewhere else.
pub fn keep_cursor(context: &egui::Context, field: Id, before: &str, now: &str) {
    let Some(mut state) = egui::TextEdit::load_state(context, field) else {
        return;
    };
    let Some(range) = state.cursor.char_range() else {
        return;
    };
    let moved = |cursor: CCursor| CCursor::new(moved_cursor(cursor.index.0, before, now));
    let range = CCursorRange::two(moved(range.secondary), moved(range.primary));
    state.cursor.set_char_range(Some(range));
    state.store(context, field);
}

/// Where the character `at` of `before` is in `now`: what comes after the part that differs moves with
/// its end.
fn moved_cursor(at: usize, before: &str, now: &str) -> usize {
    let (before, now): (Vec<char>, Vec<char>) = (before.chars().collect(), now.chars().collect());
    let same = |(a, b): &(&char, &char)| a == b;
    let head = before.iter().zip(&now).take_while(same).count();
    let tails = before[head..].iter().rev().zip(now[head..].iter().rev());
    let tail = tails.take_while(same).count();
    if at >= before.len() - tail && at > head {
        return at + now.len() - before.len();
    }
    at.min(now.len())
}

/// Where the cursor of the field `field` is, if it has one.
pub fn cursor(context: &egui::Context, field: Id) -> Option<usize> {
    let state = egui::TextEdit::load_state(context, field)?;
    Some(state.cursor.char_range()?.primary.index.0)
}

/// The gap, `‹value›`, that the character `at` of `text` is in or beside.
fn gap_at(text: &str, at: usize) -> Option<Range<usize>> {
    let mut start = None;
    for (index, letter) in text.chars().enumerate() {
        match letter {
            '‹' => start = Some(index),
            '\n' => start = None,
            '›' => {
                if let Some(gap) = start.take().map(|start| start..index + 1)
                    && (gap.start..=gap.end).contains(&at)
                {
                    return Some(gap);
                }
            }
            _ => {}
        }
    }
    None
}

/// The first gap of `text`, as it is written there.
pub fn first_gap(text: &str) -> Option<&str> {
    let start = text.find('‹')?;
    let length = text[start..].find('›')? + '›'.len_utf8();
    Some(&text[start..start + length])
}

/// `text` with `piece` put in at the character `at`, and the characters to select after it: the
/// first gap it wrote, or else where it ends. On a line with nothing on it, a piece writes its line
/// where it has one (`Width = 40`), as far in as the line was, and elsewhere what it writes inside a
/// formula, in place of a gap there and never inside a name. Without `at`, or if it has nothing to write inside a formula, it goes on a line of its own
/// at the end.
pub fn put(text: &str, at: Option<usize>, piece: &Piece) -> (String, Range<usize>) {
    let mut letters: Vec<char> = text.chars().collect();
    let line_around = |letters: &[char], at: usize| {
        let start = letters[..at].iter().rposition(|c| *c == '\n');
        let end = letters[at..].iter().position(|c| *c == '\n');
        start.map_or(0, |at| at + 1)..end.map_or(letters.len(), |end| at + end)
    };
    let is_blank = |line: &[char]| line.iter().all(|c| c.is_whitespace());
    let at = at
        .map(|at| at.min(letters.len()))
        .filter(|&at| piece.inside.is_some() || is_blank(&letters[line_around(&letters, at)]));
    let at = at.unwrap_or_else(|| {
        if letters.last().is_some_and(|last| *last != '\n') {
            letters.push('\n');
        }
        letters.len()
    });
    let line = line_around(&letters, at);
    let (replaced, written) = match (&piece.alone, &piece.inside) {
        (Some(alone), _) if is_blank(&letters[line.clone()]) => match line.is_empty() {
            true => (line, alone.as_str()),
            false => (line.end..line.end, alone.trim_start()),
        },
        (_, Some(inside)) => match gap_at(text, at) {
            Some(gap) => (gap, inside.as_str()),
            None => {
                let at = after_name(&letters, at);
                (at..at, inside.as_str())
            }
        },
        (_, None) => (at..at, ""),
    };
    let written: Vec<char> = written.chars().collect();
    let after = replaced.start + written.len();
    let filled_a_gap = !replaced.is_empty();
    letters.splice(replaced.clone(), written);
    // WHY: with one gap of a function filled in, the next one is what is typed next.
    let until = match filled_a_gap {
        true => line_around(&letters, after).end,
        false => after,
    };
    let gap = (replaced.start..until).find(|&at| letters[at] == '‹');
    let text: String = letters.into_iter().collect();
    let gap = gap.and_then(|at| gap_at(&text, at + 1));
    (text, gap.unwrap_or(after..after))
}

/// `formula` with what `written` says at its end, or in place of its first gap: a sign as it is, and
/// anything else after a `+` where it would run into what is there (ours).
pub fn at_the_end(formula: &str, written: &str) -> String {
    let formula = formula.trim_end();
    if let Some(gap) = first_gap(formula) {
        return formula.replacen(gap, written, 1);
    }
    let is_name = |c: char| c.is_alphanumeric() || c == '_';
    let is_value = |c: char| is_name(c) || matches!(c, '"' | '#' | '‹');
    let starts_a_value = written.starts_with(|c| is_value(c) || c == '(') && written != "()";
    let ends_a_value = formula.ends_with(|c| is_name(c) || matches!(c, '"' | ')'));
    match (starts_a_value, ends_a_value) {
        (true, true) => format!("{formula} + {written}"),
        (true, false) if !formula.is_empty() && !formula.ends_with(['(', '!']) => {
            format!("{formula} {written}")
        }
        _ => format!("{formula}{written}"),
    }
}

/// `at`, or the end of the name it is inside.
fn after_name(letters: &[char], mut at: usize) -> usize {
    let in_name = |c: char| c.is_alphanumeric() || c == '_';
    while at > 0 && at < letters.len() && in_name(letters[at - 1]) && in_name(letters[at]) {
        at += 1;
    }
    at
}

/// The pane: each group's title and its pieces. Returns the piece double-clicked.
fn pane(ui: &mut Ui, id: Id, groups: &[Group]) -> Option<Piece> {
    let mut double_clicked = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        for group in groups.iter().filter(|group| !group.pieces.is_empty()) {
            ui.add_space(4.0);
            ui.label(RichText::new(group.title).small().strong());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for piece in &group.pieces {
                    if chip(ui, piece_id(id, group.title, &piece.label), piece) {
                        double_clicked = Some(piece.clone());
                    }
                }
            });
        }
    });
    paint_while_dragged(ui.ctx());
    double_clicked
}

/// One piece, in the colour of what it holds. Dragging it starts carrying it; returns whether it
/// was double-clicked.
fn chip(ui: &mut Ui, id: Id, piece: &Piece) -> bool {
    let galley = pieces::elided(ui, &piece.label, ui.available_width().max(40.0) - 12.0);
    let size = vec2(galley.size().x + 12.0, PIECE_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let (fill, edge, words) = match piece.value_type {
        Some(value_type) => {
            let colour = pieces::colour(ui.ctx(), Nib::Value(value_type));
            let fill = pieces::body_fill(theme::palette(ui.ctx()), colour);
            (fill, colour, Color32::WHITE)
        }
        None => {
            let widgets = &ui.visuals().widgets.inactive;
            (
                widgets.weak_bg_fill,
                widgets.bg_stroke.color,
                widgets.fg_stroke.color,
            )
        }
    };
    let width = if response.hovered() { 2.0 } else { 1.0 };
    let painter = ui.painter();
    painter.rect(
        rect,
        4.0,
        fill,
        Stroke::new(width, edge),
        StrokeKind::Inside,
    );
    let text_at = pos2(rect.left() + 6.0, rect.center().y - galley.size().y / 2.0);
    painter.galley(text_at, galley, words);
    let response = response.on_hover_text(&piece.hint);
    if response.drag_started() {
        egui::DragAndDrop::set_payload(ui.ctx(), Dragged(piece.clone()));
    }
    response.double_clicked()
}

/// The piece being carried, at the pointer.
fn paint_while_dragged(context: &egui::Context) {
    let Some(dragged) = egui::DragAndDrop::payload::<Dragged>(context) else {
        return;
    };
    let Some(at) = context.pointer_interact_pos() else {
        return;
    };
    let nib = Nib::Value(dragged.0.value_type.unwrap_or(ValueType::Number));
    pieces::paint_dragged(context, at, &dragged.0.label, nib);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn width() -> Piece {
        Piece {
            label: "Width".to_owned(),
            hint: String::new(),
            value_type: Some(ValueType::Number),
            inside: Some("Width".to_owned()),
            alone: Some("Width = 40".to_owned()),
        }
    }

    #[test]
    fn a_piece_on_an_empty_line_writes_its_line_and_inside_a_formula_its_name() {
        let text = "x = 1\n\ny = 2";
        assert_eq!(
            put(text, Some(6), &width()),
            ("x = 1\nWidth = 40\ny = 2".to_owned(), 16..16)
        );
        assert_eq!(
            put(text, Some(4), &width()),
            ("x = Width1\n\ny = 2".to_owned(), 9..9)
        );
        let (inside_a_name, _) = put("x = Height", Some(6), &width());
        assert_eq!(
            inside_a_name, "x = HeightWidth",
            "after the name, not inside it"
        );
    }

    #[test]
    fn without_a_cursor_a_piece_goes_on_a_line_of_its_own_at_the_end() {
        assert_eq!(put("x = 1", None, &width()).0, "x = 1\nWidth = 40");
        assert_eq!(put("", None, &width()).0, "Width = 40");
        let sin = Piece {
            inside: Some("sin(".to_owned()),
            alone: None,
            ..width()
        };
        assert_eq!(put("x = 1\n", None, &sin).0, "x = 1\nsin(");
    }

    #[test]
    fn a_function_leaves_gaps_which_the_next_pieces_fill_in_one_by_one() {
        let smooth = Piece {
            inside: Some("smooth(‹value›, ‹speed›)".to_owned()),
            alone: None,
            ..width()
        };
        let (text, gap) = put("x = ", Some(4), &smooth);
        assert_eq!(
            (text.as_str(), gap.clone()),
            ("x = smooth(‹value›, ‹speed›)", 11..18)
        );
        let (text, gap) = put(&text, Some(gap.end), &width());
        assert_eq!((text.as_str(), gap), ("x = smooth(Width, ‹speed›)", 18..25));
        assert_eq!(first_gap(&text), Some("‹speed›"));
    }

    #[test]
    fn a_line_starts_as_far_in_as_it_was_and_a_piece_for_a_line_never_goes_inside_a_formula() {
        assert_eq!(
            put("Dot * 4\n  ", Some(10), &width()).0,
            "Dot * 4\n  Width = 40"
        );
        let only_a_line = Piece {
            inside: None,
            ..width()
        };
        assert_eq!(
            put("x = 1\ny = 2", Some(4), &only_a_line).0,
            "x = 1\ny = 2\nWidth = 40"
        );
    }

    #[test]
    fn the_cursor_stays_among_its_words_when_another_line_changes() {
        let before = "Height = 20\nWidth = 100";
        let now = "Height = 100\nWidth = 100";
        let end = before.chars().count();
        assert_eq!(moved_cursor(end, before, now), end + 1);
        assert_eq!(moved_cursor(3, before, now), 3);
        let below = "Width = 100\nHeight = 5";
        assert_eq!(moved_cursor(11, "Width = 100\nHeight = 20", below), 11);
    }

    #[test]
    fn a_piece_let_go_on_a_row_goes_at_the_end_or_into_the_first_gap() {
        for (formula, written, both) in [
            ("", "time", "time"),
            ("Axis1", "time", "Axis1 + time"),
            ("Axis1", " * ", "Axis1 * "),
            ("Axis1 * ", "time", "Axis1 * time"),
            ("(", "time", "(time"),
            ("clamp(‹value›, ‹min›, 1)", "time", "clamp(time, ‹min›, 1)"),
            ("Axis1", "sin(‹radians›)", "Axis1 + sin(‹radians›)"),
        ] {
            assert_eq!(at_the_end(formula, written), both);
        }
    }
}
