//! The StarCalc area (plan 1.5, D76): the text, what its lines give beside them, the first thing
//! wrong under it, and a pane of pieces on its right, which are dragged into the text or
//! double-clicked. Both editors have it, each offering its own pieces: the Engram's since Refactor
//! 23b, the Synapse's with slice 25. What a line means is the editor's; the area only edits text.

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
    /// What it writes inside a formula: `Width`, `sin(`, ` + `.
    pub inside: String,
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
/// How wide the column of results beside the text is.
const RESULTS_WIDTH: f32 = 110.0;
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
    let mut double_clicked = None;
    egui::Panel::right(id.with("pieces"))
        .resizable(true)
        .default_size(PIECES_WIDTH)
        .show(ui, |ui| double_clicked = pane(ui, id, area.groups));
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
        let at = cursor(ui.ctx(), field_id(id));
        put_and_focus(ui, id, area.text, at, &piece);
        changed = true;
    }
    changed
}

/// The text, which takes a piece let go on it, with the results in a column on its right.
/// Returns whether it changed.
fn text_and_results(ui: &mut Ui, id: Id, text: &mut String, results: &[(usize, String)]) -> bool {
    let mut changed = false;
    ui.horizontal_top(|ui| {
        let width = (ui.available_width() - RESULTS_WIDTH).max(RESULTS_WIDTH);
        let output = TextEdit::multiline(text)
            .id(field_id(id))
            .code_editor()
            .desired_rows(TEXT_ROWS)
            .desired_width(width)
            .lock_focus(true)
            .show(ui);
        changed = output.response.changed();
        let field = output.response.rect;
        let (column, _) =
            ui.allocate_exact_size(vec2(RESULTS_WIDTH, field.height()), Sense::hover());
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
    if !egui::DragAndDrop::has_payload_of_type::<Dragged>(ui.ctx()) {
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
    let (with, after) = put(text, at, piece);
    *text = with;
    let field = field_id(id);
    let context = ui.ctx();
    let mut state = egui::TextEdit::load_state(context, field).unwrap_or_default();
    let after = CCursor::new(after);
    state.cursor.set_char_range(Some(CCursorRange::one(after)));
    state.store(context, field);
    context.memory_mut(|memory| memory.request_focus(field));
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
fn cursor(context: &egui::Context, field: Id) -> Option<usize> {
    let state = egui::TextEdit::load_state(context, field)?;
    Some(state.cursor.char_range()?.primary.index.0)
}

/// `text` with `piece` put in at the character `at`, and the character after it. On a line with
/// nothing on it, a piece writes its line where it has one (`Width = 40`), and elsewhere what it
/// writes inside a formula, never inside a name. Without `at` it goes on a line of its own at the
/// end.
pub fn put(text: &str, at: Option<usize>, piece: &Piece) -> (String, usize) {
    let mut letters: Vec<char> = text.chars().collect();
    let at = match at {
        Some(at) => at.min(letters.len()),
        None => {
            if letters.last().is_some_and(|last| *last != '\n') {
                letters.push('\n');
            }
            letters.len()
        }
    };
    let start = letters[..at]
        .iter()
        .rposition(|c| *c == '\n')
        .map_or(0, |at| at + 1);
    let end = letters[at..]
        .iter()
        .position(|c| *c == '\n')
        .map_or(letters.len(), |end| at + end);
    let line_is_empty = letters[start..end].iter().all(|c| c.is_whitespace());
    let (from, to, written) = match (&piece.alone, line_is_empty) {
        (Some(alone), true) => (start, end, alone.as_str()),
        _ => {
            let in_name = |c: char| c.is_alphanumeric() || c == '_';
            let mut at = at;
            while at > 0 && at < letters.len() && in_name(letters[at - 1]) && in_name(letters[at]) {
                at += 1;
            }
            (at, at, piece.inside.as_str())
        }
    };
    let written: Vec<char> = written.chars().collect();
    let after = from + written.len();
    letters.splice(from..to, written);
    (letters.into_iter().collect(), after)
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
            inside: "Width".to_owned(),
            alone: Some("Width = 40".to_owned()),
        }
    }

    #[test]
    fn a_piece_on_an_empty_line_writes_its_line_and_inside_a_formula_its_name() {
        let text = "x = 1\n\ny = 2";
        assert_eq!(
            put(text, Some(6), &width()),
            ("x = 1\nWidth = 40\ny = 2".to_owned(), 16)
        );
        assert_eq!(
            put(text, Some(4), &width()),
            ("x = Width1\n\ny = 2".to_owned(), 9)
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
            inside: "sin(".to_owned(),
            alone: None,
            ..width()
        };
        assert_eq!(put("x = 1\n", None, &sin).0, "x = 1\nsin(");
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
}
