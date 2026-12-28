//! ALL FORMULAS in a Synapse's editor (Refactor 25c; plan 1.6): every Variable, the copies and every
//! property row, each with its formula and what it gives now. A click on one goes to its line in
//! STARCALC, and a piece let go on one goes into its formula.

use eframe::egui::{self, Align, Id, Layout, Rect, RichText, Sense, Ui, UiBuilder, vec2};

use crate::starcalc_area::{self, Piece};
use crate::{pieces, theme};

/// One line of the list.
pub struct Entry {
    pub is: Is,
    /// What it shows before its formula, `Width =`; empty for a line for copies.
    pub name: String,
    /// `None` while the row has none: the node's own value counts.
    pub formula: Option<String>,
    /// What it gives now, or what is wrong with it.
    pub now: Option<Result<String, String>>,
}

/// What a line of the list is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Is {
    /// The Variable at this place among the Synapse's.
    Variable(usize),
    /// This line of the Multiplier box.
    Copies(usize),
    /// The row driving this property.
    Row(String),
}

/// What was asked for in the list.
pub enum Asked {
    GoTo(Is),
    AddVariable,
    TakeAway(usize),
    Put(Is, Piece),
}

const NAME_WIDTH: f32 = 130.0;
const NOW_WIDTH: f32 = 110.0;
const LINE_HEIGHT: f32 = 21.0;

/// The id of the line `is` of the list of the area `area`; the × of a Variable is under it, as "close".
pub fn entry_id(area: Id, is: &Is) -> Id {
    match is {
        Is::Variable(at) => area.with(("variable", at)),
        Is::Copies(at) => area.with(("copies", at)),
        Is::Row(field) => area.with(("row", field)),
    }
}

/// The list of `entries`, under a title for each kind.
pub fn show(ui: &mut Ui, area: Id, entries: &[Entry]) -> Option<Asked> {
    let mut asked = None;
    let of = |wanted: fn(&Is) -> bool| entries.iter().filter(move |entry| wanted(&entry.is));
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.horizontal(|ui| {
            title(ui, "VARIABLES");
            if ui.small_button("+ Add a Variable").clicked() {
                asked = Some(Asked::AddVariable);
            }
        });
        for entry in of(|is| matches!(is, Is::Variable(_))) {
            asked = line(ui, area, entry).or(asked.take());
        }
        if of(|is| matches!(is, Is::Copies(_))).next().is_some() {
            title(ui, "COPIES");
        }
        for entry in of(|is| matches!(is, Is::Copies(_))) {
            asked = line(ui, area, entry).or(asked.take());
        }
        title(ui, "ROWS");
        for entry in of(|is| matches!(is, Is::Row(_))) {
            asked = line(ui, area, entry).or(asked.take());
        }
    });
    asked
}

fn title(ui: &mut Ui, words: &str) {
    ui.label(RichText::new(words).small().strong());
}

fn line(ui: &mut Ui, area: Id, entry: &Entry) -> Option<Asked> {
    let size = vec2(ui.available_width(), LINE_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let id = entry_id(area, &entry.is);
    let body = ui.interact(rect, id, Sense::click());
    let takes = !matches!(entry.is, Is::Copies(_)) && starcalc_area::is_dragging(ui.ctx());
    let is_over = takes && ui.rect_contains_pointer(rect);
    let fill = if is_over {
        theme::palette(ui.ctx()).hot_fill
    } else if body.hovered() {
        ui.visuals().widgets.hovered.weak_bg_fill
    } else {
        ui.visuals().faint_bg_color
    };
    ui.painter().rect_filled(rect, 4.0, fill);
    let mut asked = body.clicked().then(|| Asked::GoTo(entry.is.clone()));
    let mut inside = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(vec2(6.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center))
            .id_salt(id),
    );
    let ui = &mut inside;
    if !entry.name.is_empty() {
        let name = RichText::new(format!("{} =", entry.name)).monospace();
        cell(ui, NAME_WIDTH, name.strong());
    }
    let close = matches!(entry.is, Is::Variable(_)).then_some(pieces::CLOSE_SIZE + 4.0);
    let rest = ui.available_width() - NOW_WIDTH - close.unwrap_or(0.0) - 16.0;
    let formula = match &entry.formula {
        Some(formula) => RichText::new(formula).monospace(),
        None => RichText::new("own value").weak(),
    };
    cell(ui, rest.max(40.0), formula);
    match &entry.now {
        Some(Ok(now)) => {
            let words = RichText::new(format!("= {now}")).monospace();
            cell(ui, NOW_WIDTH, words.color(theme::palette(ui.ctx()).note));
        }
        Some(Err(wrong)) => {
            let words = RichText::new(format!("⚠ {wrong}")).small();
            cell(ui, NOW_WIDTH, words.color(ui.visuals().error_fg_color)).on_hover_text(wrong);
        }
        None => {}
    }
    if let Is::Variable(at) = entry.is {
        let size = vec2(pieces::CLOSE_SIZE, pieces::CLOSE_SIZE);
        let middle = rect.right_center() - vec2(size.x / 2.0 + 4.0, 0.0);
        let place = Rect::from_center_size(middle, size);
        let close = ui.interact(place, id.with("close"), Sense::click());
        pieces::paint_close(ui.painter(), place, close.hovered());
        if close.on_hover_text("Take this Variable away").clicked() {
            asked = Some(Asked::TakeAway(at));
        }
    }
    if is_over
        && ui.input(|input| input.pointer.any_released())
        && let Some(piece) = starcalc_area::take_dragged(ui.ctx())
    {
        asked = Some(Asked::Put(entry.is.clone(), piece));
    }
    asked
}

/// `words` in a column `width` wide, cut short.
fn cell(ui: &mut Ui, width: f32, words: RichText) -> egui::Response {
    let layout = Layout::left_to_right(Align::Center);
    let cell = ui.allocate_ui_with_layout(vec2(width, LINE_HEIGHT), layout, |ui| {
        ui.set_width(width);
        // WHY: a label that can be selected would take the click from the line.
        ui.add(egui::Label::new(words).truncate().selectable(false))
    });
    cell.inner
}
