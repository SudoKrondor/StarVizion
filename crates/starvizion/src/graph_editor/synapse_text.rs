//! STARCALC in a Synapse's editor (Refactor 25b): the whole Synapse as one text, under its preview.
//! What the text means is `synapse_starcalc.rs`'s; here it is kept between frames, follows the Synapse
//! when that is changed elsewhere, and goes into it as it is typed.

use eframe::egui::{self, Id, Key, Rect, RichText, Ui};
use starvizion_model::{Item, Library, NodeId, Synapse, VizletId};

use super::{Document, Edits, synapse_at};
use crate::multiplier;
use crate::plugins::Plugins;
use crate::runtime::Runtime;
use crate::starcalc_area::{self, Area};
use crate::synapse_rows::{PropertyRow, take_rows_off};
use crate::synapse_starcalc::{self as starcalc, Line, On, Read, Sets};
use crate::synapse_step::LineNow;

/// The text of one Synapse's tab. It is not saved: opened again, it is written from the Synapse.
#[derive(Default)]
pub struct SynapseText {
    text: String,
    /// The Synapse the text was last put into or written from.
    synapse: Option<Synapse>,
    /// The library as it was then ([`Runtime::revision`]).
    revision: u64,
    /// The rows there were then.
    fields: Vec<String>,
    /// The lines put in and not changed, with the value of the node they say, which they follow.
    pins: Vec<(String, String)>,
    /// It was changed, and what is wrong in it is still held back.
    typing: bool,
    /// The rows whose formula was taken away with their line, while typing: their Signals are unplugged
    /// when the user is done.
    taken: Vec<String>,
    errors: Vec<(usize, String)>,
    /// Where the area was, to tell a click in it from one elsewhere.
    area: Option<Rect>,
}

/// A line of the text, its formula, and what that gave.
type Given<'a> = (usize, &'a str, LineNow<'a>);

/// How tall the area starts.
const HEIGHT: f32 = 280.0;

/// The id of the StarCalc area of the editor `editor`.
pub fn starcalc_id(editor: Id) -> Id {
    editor.with("starcalc")
}

impl SynapseText {
    /// STARCALC, at the bottom of `ui`. `previewed` is the run of the preview, which has what each line
    /// gives, and `revision` that of the library. Returns what was done.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        editor: Id,
        (document, node): (&mut Document, NodeId),
        library: &mut Library,
        (plugins, previewed, revision): (Plugins, &Runtime, u64),
    ) -> Edits {
        let id = starcalc_id(editor);
        let mut edits = self.follow(ui, id, (document, node), library, (plugins, revision));
        let panel = egui::Panel::bottom(editor.with("starcalc_panel"))
            .resizable(true)
            .default_size(HEIGHT)
            .show(ui, |ui| {
                ui.label(RichText::new("STARCALC").small().strong());
                self.area(ui, id, (document, node), library, (plugins, previewed))
            });
        self.area = Some(panel.response.rect);
        if panel.inner {
            self.typing = true;
            edits.merge(self.put_in((document, node), library, plugins, false));
            // WHY: what the lines give, and the node, are of the Synapse as it was.
            ui.ctx().request_repaint();
        }
        edits
    }

    /// Brings the text up to date with what was done elsewhere, and finishes typing when the user has
    /// left the area.
    fn follow(
        &mut self,
        ui: &Ui,
        id: Id,
        (document, node): (&mut Document, NodeId),
        library: &mut Library,
        (plugins, revision): (Plugins, u64),
    ) -> Edits {
        let graph = &document.vizlet.graph;
        let Some(synapse) = synapse_at(graph, library, node) else {
            return Edits::default();
        };
        let field = starcalc_area::field_id(id);
        let before = self.text.clone();
        let is_same = self.synapse.as_ref() == Some(synapse);
        if !is_same {
            let on = On::new(graph, node, library, plugins);
            let rows = on.rows(synapse);
            let pins: Vec<String> = self.pins.iter().map(|(field, _)| field.clone()).collect();
            self.text = starcalc::text(synapse, &rows, &pins, &on);
            self.typing = false;
            self.taken.clear();
            self.settle(synapse.clone(), &on);
        } else if self.revision != revision {
            let on = On::new(graph, node, library, plugins);
            self.follow_nodes(synapse, &on);
        }
        if self.text != before {
            starcalc_area::keep_cursor(ui.ctx(), field, &before, &self.text);
        }
        let is_new = is_same && self.revision != revision;
        self.revision = revision;
        let has_left = self.typing && self.has_left(ui, field);
        if !is_new && !has_left {
            return Edits::default();
        }
        // WHY: a switch turned on elsewhere can make a line count that did not.
        let done = has_left || !self.typing;
        self.typing &= !has_left;
        self.put_in((document, node), library, plugins, done)
    }

    /// Whether the user is done typing: the text has lost the cursor, and not to a piece on its way
    /// into it.
    fn has_left(&self, ui: &Ui, field: Id) -> bool {
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let is_here = pointer
            .zip(self.area)
            .is_some_and(|(at, area)| area.contains(at));
        !is_here && !ui.memory(|memory| memory.has_focus(field))
    }

    /// Lets the lines that were put in and not changed say what the nodes have now, and gives each row
    /// that has come with a formula its line: a Text canvas keeps one while its switch is off.
    fn follow_nodes(&mut self, synapse: &Synapse, on: &On) {
        let rows = on.rows(synapse);
        for (field, said) in &mut self.pins {
            let Some(row) = rows.iter().find(|row| row.field == *field) else {
                continue;
            };
            let now = starcalc::own(row, on);
            let read = starcalc::read(&self.text, synapse, &rows, on);
            if let Some(line) = read.property(field).filter(|line| line.formula == *said) {
                self.text = starcalc::with_formula(&self.text, (line.index, field), &now);
                *said = now;
            }
        }
        let is_new =
            |row: &&PropertyRow| row.formula.is_some() && !self.fields.contains(&row.field);
        for row in rows.iter().filter(is_new) {
            let read = starcalc::read(&self.text, synapse, &rows, on);
            if read.property(&row.field).is_none() {
                self.text = starcalc::with_row(&self.text, &read, row);
            }
        }
    }

    /// Puts the text into the Synapse; once it is `done`, what is wrong too, and the Signals of the
    /// lines taken away are unplugged.
    fn put_in(
        &mut self,
        (document, node): (&mut Document, NodeId),
        library: &mut Library,
        plugins: Plugins,
        done: bool,
    ) -> Edits {
        let graph = &mut document.vizlet.graph;
        let Some(before) = synapse_at(graph, library, node).cloned() else {
            return Edits::default();
        };
        let (mut after, off) = {
            let on = On::new(graph, node, library, plugins);
            let rows = on.rows(&before);
            let read = starcalc::read(&self.text, &before, &rows, &on);
            let after = starcalc::apply(&before, &read, (&rows, &on), done);
            self.taken = self.taken_away(&read, &rows, &after);
            let off = match done {
                true => {
                    self.fill_emptied(&read, &on.rows(&after), &on);
                    std::mem::take(&mut self.taken)
                }
                false => Vec::new(),
            };
            (after, off)
        };
        let mut edits = Edits::default();
        if after != before {
            library.insert_synapse(after.clone());
        }
        if !off.is_empty()
            && let Some(synapse) = take_rows_off(graph, library, node, &off)
        {
            after = synapse;
            edits.graph_changed = true;
        }
        if after != before {
            edits.items.push(Item::Synapse(after.clone()));
        }
        let on = On::new(graph, node, library, plugins);
        self.settle(after, &on);
        edits
    }

    /// The rows with a Signal whose line was taken away, now or before while typing, and is not back.
    fn taken_away(&self, read: &Read, rows: &[PropertyRow], after: &Synapse) -> Vec<String> {
        // WHY: a row can have a Signal and no formula without a line ever taken away. It stays.
        let gone = rows.iter().filter(|row| {
            !row.signals.is_empty()
                && (row.formula.is_some() || self.taken.contains(&row.field))
                && read.property(&row.field).is_none()
                && after.slots.formula(&row.field).is_none()
        });
        gone.map(|row| row.field.clone()).collect()
    }

    /// Gives each line left without a formula the one its row has now: its Signal's, or the node's
    /// value.
    fn fill_emptied(&mut self, read: &Read, rows: &[PropertyRow], on: &On) {
        for row in rows {
            let line = read.property(&row.field);
            let Some(line) = line.filter(|line| line.formula.is_empty()) else {
                continue;
            };
            let formula = row
                .formula
                .clone()
                .unwrap_or_else(|| starcalc::own(row, on));
            self.text = starcalc::with_formula(&self.text, (line.index, &row.field), &formula);
        }
    }

    /// Keeps what the text was put into or written from, and what is wrong in it.
    fn settle(&mut self, synapse: Synapse, on: &On) {
        let rows = on.rows(&synapse);
        let read = starcalc::read(&self.text, &synapse, &rows, on);
        let own_lines = rows.iter().filter_map(|row| {
            let line = read.property(&row.field)?;
            let own = starcalc::own(row, on);
            (row.formula.is_none() && line.formula == own).then(|| (row.field.clone(), own))
        });
        self.pins = own_lines.collect();
        self.errors = starcalc::errors(&self.text, &synapse, &read, (&rows, on));
        self.fields = rows.into_iter().map(|row| row.field).collect();
        self.synapse = Some(synapse);
    }

    /// The area itself. Returns whether the text was changed.
    fn area(
        &mut self,
        ui: &mut Ui,
        id: Id,
        (document, node): (&Document, NodeId),
        library: &Library,
        (plugins, previewed): (Plugins, &Runtime),
    ) -> bool {
        let graph = &document.vizlet.graph;
        let Some(synapse) = synapse_at(graph, library, node) else {
            return false;
        };
        let on = On::new(graph, node, library, plugins);
        let rows = on.rows(synapse);
        let read = starcalc::read(&self.text, synapse, &rows, &on);
        let field = starcalc_area::field_id(id);
        let line = starcalc_area::cursor(ui.ctx(), field).map(|at| line_at(&self.text, at));
        let groups = starcalc::pieces(synapse, &read, (&rows, &on), line);

        let now = self.given(
            (synapse, &read, &on),
            previewed,
            (document.vizlet.id(), node),
        );
        let results: Vec<(usize, String)> = (now.iter())
            .filter_map(|(index, formula, now)| {
                let shown = starcalc::shown(*now.as_ref().ok()?);
                (shown != *formula).then(|| (*index, format!("= {shown}")))
            })
            .collect();
        let error = self.first_error(&now);

        let copies_are_off = !synapse.copies.on && !read.copies.text.is_empty();
        let area = Area {
            text: &mut self.text,
            groups: &groups,
            results: &results,
            error: error.as_deref(),
        };
        let changed = starcalc_area::show(ui, id, area, |ui| {
            if copies_are_off {
                ui.weak("Copies is off: its lines are kept and do nothing");
            }
        });
        if changed && ui.input(|input| input.key_pressed(Key::Enter)) {
            let read = starcalc::read(&self.text, synapse, &rows, &on);
            self.start_further_in(ui, field, &read);
        }
        changed
    }

    /// What each right line of the text gave in the preview, by its line and with its formula. A line
    /// that is held back gives nothing: what ran is not what it says.
    fn given<'a>(
        &self,
        (synapse, read, on): (&Synapse, &'a Read, &On),
        previewed: &'a Runtime,
        (vizlet, node): (VizletId, NodeId),
    ) -> Vec<Given<'a>> {
        let given = |line: &Line| match line.sets {
            Sets::Variable => previewed.variable(vizlet, node, &line.name),
            Sets::Property => {
                let now = previewed.row(vizlet, node, &line.name)?;
                Some(now.failure.map_or(Ok(now.value), Err))
            }
        };
        let lines = read.lines.iter();
        let lines = lines.filter(|line| starcalc::is_in(line, synapse));
        let mut now: Vec<Given> = lines
            .filter_map(|line| Some((line.index, line.formula.as_str(), given(line)?)))
            .collect();
        if synapse.copies.on {
            let copies = starcalc::lines_in_box(read, synapse, on).into_iter();
            now.extend(copies.filter_map(|(index, in_box)| {
                Some((index, "", previewed.copy_line(vizlet, node, in_box)?))
            }));
        }
        now.retain(|(index, ..)| self.errors.iter().all(|(wrong, _)| wrong != index));
        now
    }

    /// The first thing wrong, from the top, with its line: in what is typed, or in what it gave.
    fn first_error(&self, now: &[Given]) -> Option<String> {
        let failures = now.iter().filter_map(|(index, _, now)| {
            let failure = now.as_ref().err()?;
            Some((*index, failure.to_string()))
        });
        let errors = self.errors.iter().cloned().chain(failures);
        let (index, says) = errors.min_by_key(|(index, _)| *index)?;
        Some(format!("line {}: {says}", index + 1))
    }

    /// After Enter on a line for copies, starts the new line as far in as those are.
    fn start_further_in(&mut self, ui: &Ui, field: Id, read: &Read) {
        let Some(at) = starcalc_area::cursor(ui.ctx(), field) else {
            return;
        };
        let line = line_at(&self.text, at);
        if !(line.checked_sub(1)).is_some_and(|above| read.copies.lines.contains(&above)) {
            return;
        }
        if let Some((text, at)) = multiplier::indented(&self.text, at) {
            self.text = text;
            starcalc_area::select(ui.ctx(), field, at..at);
        }
    }
}

/// The line of `text`, from 0, that the character `at` is on.
fn line_at(text: &str, at: usize) -> usize {
    text.chars().take(at).filter(|c| *c == '\n').count()
}
