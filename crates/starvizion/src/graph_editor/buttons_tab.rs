//! BUTTONS in a Synapse's editor (D101), beside STARCALC and ALL FORMULAS while the Synapse draws a copy for each of
//! many buttons: a line for each, with its lamp, its Engram, its place and its angle. Lines are picked, and what is
//! changed on a picked one is changed on all of them. Arrange puts the picked ones in a ring, a row, a column or a
//! grid around where they are. What that does to the Multiplier box is in `each_button.rs`.

use std::collections::BTreeSet;

use eframe::egui::{
    self, Align, Button, ComboBox, Id, Layout, Rect, RichText, ScrollArea, Sense, Ui, UiBuilder,
    pos2, vec2,
};
use starvizion_model::{
    Endpoint, Engram, FIELD_POSITION_X, FIELD_POSITION_Y, FIELD_ROTATION, Graph, Library, NodeId,
    Port, Synapse, Units, WindowSize,
};

use super::device_node::{LAMP, paint_dot};
use super::synapse_node::units_button;
use super::{Document, Edits, Viewer, synapse_at};
use crate::arrangement::{Arrangement, Kind};
use crate::button_blocks::in_pixels;
use crate::each_button::{self, ButtonCopy, Buttons, Change};
use crate::number_box::{self, Numbers};
use crate::synapse_area::{PlacedArea, Sizes};
use crate::{kinesis_rows, many_buttons, multiplier, synapse_rows, theme, when_pressed};

const LINE_HEIGHT: f32 = 23.0;
const LAMP_WIDTH: f32 = 20.0;
const NAME_WIDTH: f32 = 120.0;
const ENGRAM_WIDTH: f32 = 130.0;
/// How wide a place or an angle is, its box and its unit.
const NUMBER_WIDTH: f32 = 94.0;
/// How far apart, in pixels, a copy may be from where an arrangement puts it and still be in it: places are rounded.
const NEAR: f64 = 0.5;
/// The part of the window that some of the buttons are arranged in; all of them get the whole of it.
const ROOM_FOR_SOME: f32 = 0.5;

/// What the tab keeps between frames. Nothing of it is saved.
#[derive(Default)]
pub struct ButtonsTab {
    /// The names of the picked buttons.
    picked: BTreeSet<String>,
    /// The one clicked last, from which Shift picks a range.
    last: Option<String>,
    /// How the picked ones were arranged last, and around what.
    arranged: Option<(Arrangement, [f64; 2])>,
}

/// What the tab shows of one Synapse.
pub struct View<'a> {
    synapse: &'a Synapse,
    pub(super) buttons: Buttons,
    /// Whether each of them is pressed.
    pub(super) pressed: Vec<bool>,
    /// The Engrams plugged straight in, and what each goes by.
    engrams: Vec<&'a Engram>,
    called: Vec<String>,
    /// How large the Synapse and the Vizlet are.
    pub(super) sizes: Sizes,
    /// The part of the window that the Synapse draws in.
    pub(super) area: Rect,
}

/// What was asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    Units(Units),
    /// A change of the buttons with these names.
    Change(Vec<String>, Change),
}

/// The id of the line of the button called `name` in the editor `editor`; its boxes are under it, as "x", "y" and
/// "angle".
pub fn line_id(editor: Id, name: &str) -> Id {
    editor.with(("button", name))
}

/// The id of the button that arranges the picked ones in `kind`; the box of a number of it is under it, by name.
pub fn kind_id(editor: Id, kind: Kind) -> Id {
    editor.with(("arrange", kind))
}

/// Whether the button or the trigger from this output of the graph is pressed now.
pub(super) type IsPressed<'a> = &'a dyn Fn(&Graph, Endpoint) -> bool;

impl<'a> View<'a> {
    /// Of the Synapse at `node`, which was `drawn` there last; `None` if it draws no copy for each button.
    /// `is_pressed` says so of the button or the trigger from an output of its graph.
    pub(super) fn of(
        (document, node): (&Document, NodeId),
        library: &'a Library,
        drawn: Option<PlacedArea>,
        is_pressed: IsPressed,
    ) -> Option<View<'a>> {
        let (graph, size) = (&document.vizlet.graph, document.vizlet.window.size);
        let synapse = synapse_at(graph, library, node)?;
        let inputs: Vec<_> = when_pressed::buttons_on(synapse).collect();
        let names: Vec<&str> = inputs.iter().map(|input| input.name.as_str()).collect();
        let sizes = Sizes::of(synapse, size, drawn);
        let vizlet = synapse_rows::vizlet_size(size);
        let drawn = drawn.filter(|drawn| drawn.vizlet == vizlet);
        let placed = drawn.unwrap_or_else(|| PlacedArea::of(&synapse.area, [None; 4], vizlet));
        let buttons = each_button::read(synapse, &names, sizes)?;
        let pressed = buttons.copies.iter().map(|copy| {
            let input = inputs.iter().find(|input| input.name == copy.button)?;
            let port = Port::Pin(input.id());
            let to = Endpoint { node, port };
            let wire = graph.wires().iter().find(|wire| wire.to == to)?;
            Some(is_pressed(graph, wire.from))
        });
        let pressed = pressed.map(|pressed| pressed == Some(true)).collect();
        let engrams = multiplier::straight_engrams(graph, node, library);
        let called = multiplier::box_names(&engrams);
        // WHY: a sound cannot be what a button draws, but it has its name in the box.
        let drawn = engrams.into_iter().zip(called);
        let drawn = drawn.filter(|(engram, _)| engram.is_drawn());
        let (engrams, called) = drawn.unzip();
        Some(View {
            called,
            synapse,
            buttons,
            pressed,
            engrams,
            sizes,
            area: placed.in_window(),
        })
    }

    fn position(&self, name: &str) -> Option<usize> {
        let mut copies = self.buttons.copies.iter();
        copies.position(|copy| copy.button == name)
    }
}

impl ButtonsTab {
    /// The tab, in the editor `editor`. Returns what was asked for.
    pub fn show(&mut self, ui: &mut Ui, editor: Id, view: &View) -> Option<Asked> {
        self.follow(view);
        let mut asked = self.over_the_lines(ui, editor, view);
        asked = self.arrange(ui, editor, view).or(asked);
        ui.separator();
        titles(ui);
        // WHY: as wide as the lines at least, so in a narrow pane they scroll and are not cut off.
        let lines = ScrollArea::both().auto_shrink([false, false]);
        lines.show(ui, |ui| {
            for (copy, pressed) in view.buttons.copies.iter().zip(&view.pressed) {
                asked = self
                    .line(ui, editor, view, (copy, *pressed))
                    .or(asked.take());
            }
        });
        if asked.is_some() {
            // WHY: this frame still shows it as it was.
            ui.ctx().request_repaint();
        }
        asked
    }

    /// Lets go of the picked buttons that are not there any more.
    pub(super) fn follow(&mut self, view: &View) {
        self.picked.retain(|name| view.position(name).is_some());
    }

    pub(super) fn is_picked(&self, name: &str) -> bool {
        self.picked.contains(name)
    }

    /// How many are picked, All, and what the places are in.
    fn over_the_lines(&mut self, ui: &mut Ui, editor: Id, view: &View) -> Option<Asked> {
        let copies = &view.buttons.copies;
        let mut asked = None;
        ui.horizontal(|ui| {
            let are_all = self.picked.len() == copies.len();
            let all = Button::new("All").small().selected(are_all);
            if ui.add(all).on_hover_text("Picks every button, or none").clicked() {
                self.picked = match are_all {
                    true => BTreeSet::new(),
                    false => copies.iter().map(|copy| copy.button.clone()).collect(),
                };
            }
            ui.weak(match self.picked.len() {
                0 => "Click a line to pick a button, with Ctrl or Shift for more".to_owned(),
                picked => format!("{picked} of {} picked", copies.len()),
            });
            if copies.iter().all(|copy| copy.place.is_err()) {
                // WHY: there is no place that StarVizion may put in other units.
                return;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let units = view.buttons.units;
                let id = editor.with("button_units");
                let word = match units {
                    Units::Fit => "Fit",
                    Units::Pixels => "Pixels",
                };
                ui.weak(word).on_hover_text(
                    "In Fit the buttons go along when the Synapse is resized. In Pixels they keep their distance from \
                     the middle",
                );
                if units_button(ui, id, units).clicked() {
                    asked = Some(Asked::Units(match units {
                        Units::Fit => Units::Pixels,
                        Units::Pixels => Units::Fit,
                    }));
                }
            });
        });
        asked
    }

    /// Ring, Row, Column and Grid for the picked ones, and the numbers of the one they are in.
    fn arrange(&mut self, ui: &mut Ui, editor: Id, view: &View) -> Option<Asked> {
        let picked: Vec<&ButtonCopy> = self.picked_of(view).collect();
        let now = self.arrangement_now(view, &picked);
        let blocked = picked.iter().find_map(|copy| copy.place.err());
        let refused = match (picked.is_empty(), blocked) {
            (true, _) => Some("Pick the buttons to arrange first, under this or with All"),
            (false, blocked) => blocked,
        };
        let mut wanted = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Arrange").small().weak());
            for kind in Kind::ALL {
                let is_on = now.is_some_and(|(now, _)| now.kind() == kind);
                let look = Button::new(RichText::new(kind.name()).small()).selected(is_on);
                let shown = ui
                    .add_enabled_ui(refused.is_none(), |ui| ui.add(look))
                    .inner;
                // WHY: where the button is, for a test to click it; nothing else reads it.
                ui.data_mut(|data| data.insert_temp(kind_id(editor, kind), shown.rect));
                let shown = shown.on_disabled_hover_text(refused.unwrap_or_default());
                if shown.clicked() && !is_on {
                    wanted = Some(arranged_in(kind, view, &picked));
                }
            }
            if let Some((arrangement, middle)) = now {
                let changed = arrangement_numbers(ui, editor, arrangement);
                wanted = changed.map(|changed| (changed, middle)).or(wanted);
            }
        });
        let (arrangement, middle) = wanted?;
        self.arranged = wanted;
        let names = picked.iter().map(|copy| copy.button.clone()).collect();
        Some(Asked::Change(names, Change::Arrange(arrangement, middle)))
    }

    fn picked_of<'v>(&self, view: &'v View) -> impl Iterator<Item = &'v ButtonCopy> {
        let copies = view.buttons.copies.iter();
        copies.filter(|copy| self.picked.contains(&copy.button))
    }

    /// The arrangement the picked ones are in, and around what.
    fn arrangement_now(
        &self,
        view: &View,
        picked: &[&ButtonCopy],
    ) -> Option<(Arrangement, [f64; 2])> {
        if picked.is_empty() {
            return None;
        }
        let of_box = || {
            let are_all = picked.len() == view.buttons.copies.len();
            let arranged = many_buttons::arranged(view.synapse).filter(|_| are_all)?;
            Some((arranged.now?, [0.0; 2]))
        };
        let is_in = |(arrangement, middle): &(Arrangement, [f64; 2])| {
            let places = arrangement.places(picked.len());
            picked.iter().zip(places).all(|(copy, place)| {
                let now = copy.place.ok();
                let now = now.map(|now| in_pixels(now, view.buttons.units, view.sizes.synapse));
                now.is_some_and(|now| {
                    let off = |axis: usize| (now[axis] - place[axis] - middle[axis]).abs();
                    off(0) < NEAR && off(1) < NEAR
                })
            })
        };
        self.arranged.filter(is_in).or_else(of_box)
    }

    /// The line of one button.
    fn line(
        &mut self,
        ui: &mut Ui,
        editor: Id,
        view: &View,
        (copy, pressed): (&ButtonCopy, bool),
    ) -> Option<Asked> {
        let id = line_id(editor, &copy.button);
        let needed = LAMP_WIDTH + NAME_WIDTH + ENGRAM_WIDTH + 3.0 * NUMBER_WIDTH;
        let gaps = 6.0 * ui.spacing().item_spacing.x;
        let size = vec2(ui.available_width().max(needed + gaps), LINE_HEIGHT);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let body = ui.interact(rect, id, Sense::click());
        if body.clicked() {
            let modifiers = ui.input(|input| input.modifiers);
            self.pick(view, &copy.button, modifiers);
        }
        let is_picked = self.is_picked(&copy.button);
        let fill = if is_picked {
            ui.visuals().selection.bg_fill.gamma_multiply(0.5)
        } else if body.hovered() {
            ui.visuals().widgets.hovered.weak_bg_fill
        } else {
            ui.visuals().faint_bg_color
        };
        ui.painter().rect_filled(rect, 4.0, fill);
        let lamp = pos2(rect.left() + LAMP + 4.0, rect.center().y);
        paint_dot(ui, lamp, pressed.then_some(theme::palette(ui.ctx()).on));
        let mut inside = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.with_min_x(rect.left() + LAMP_WIDTH))
                .layout(Layout::left_to_right(Align::Center))
                .id_salt(id),
        );
        let change = cells(&mut inside, id, view, copy)?;
        let names = match is_picked {
            true => self
                .picked_of(view)
                .map(|copy| copy.button.clone())
                .collect(),
            false => vec![copy.button.clone()],
        };
        Some(Asked::Change(names, change))
    }

    /// Picks the button called `name`: only that one, or with Ctrl also or not any more, or with Shift all from the
    /// one clicked before.
    pub(super) fn pick(&mut self, view: &View, name: &str, modifiers: egui::Modifiers) {
        let at = view.position(name);
        let from = self.last.as_deref().and_then(|last| view.position(last));
        if modifiers.shift
            && let (Some(at), Some(from)) = (at, from)
        {
            let range = &view.buttons.copies[at.min(from)..=at.max(from)];
            self.picked = range.iter().map(|copy| copy.button.clone()).collect();
            return;
        }
        self.last = Some(name.to_owned());
        if !modifiers.command {
            self.picked = BTreeSet::from([name.to_owned()]);
        } else if !self.picked.remove(name) {
            self.picked.insert(name.to_owned());
        }
    }
}

/// The boxes of the numbers of `arrangement`. Returns it as changed.
fn arrangement_numbers(
    ui: &mut Ui,
    editor: Id,
    mut arrangement: Arrangement,
) -> Option<Arrangement> {
    let id = kind_id(editor, arrangement.kind());
    let mut any_changed = false;
    for mut setting in arrangement.numbers() {
        ui.label(setting.name);
        let mut value = setting.get();
        let id = id.with(setting.name);
        if number_box::show(ui, id, &mut value, &setting.takes(), None).1 {
            setting.set(value);
            any_changed = true;
        }
    }
    any_changed.then_some(arrangement)
}

/// `kind` for the `picked` ones: all of them around the middle of the Synapse, or some around where they are.
fn arranged_in(kind: Kind, view: &View, picked: &[&ButtonCopy]) -> (Arrangement, [f64; 2]) {
    let engrams = view.engrams.iter().zip(&view.called);
    let engrams = engrams.filter(|(_, called)| picked.iter().any(|copy| copy.engram == **called));
    let engrams: Vec<&Engram> = engrams.map(|(engram, _)| *engram).collect();
    let size = view.sizes.synapse;
    let fitting = |size| each_button::fitting(kind, picked.len(), &engrams, size);
    if picked.len() == view.buttons.copies.len() {
        return (fitting(size), [0.0; 2]);
    }
    let names: Vec<&str> = picked.iter().map(|copy| copy.button.as_str()).collect();
    let [width, height] = [size.width(), size.height()].map(|side| side * ROOM_FOR_SOME);
    let room = WindowSize::new(width, height).unwrap_or(size);
    let middle = each_button::middle(view.synapse, &names, view.sizes);
    (fitting(room), middle)
}

/// What the columns are.
fn titles(ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.add_space(LAMP_WIDTH);
        for (width, title) in [
            (NAME_WIDTH, "Button"),
            (ENGRAM_WIDTH, "Engram"),
            (NUMBER_WIDTH, "X"),
            (NUMBER_WIDTH, "Y"),
            (NUMBER_WIDTH, "Angle"),
        ] {
            cell(ui, width, |ui| {
                ui.label(RichText::new(title).small().weak());
            });
        }
    });
}

/// The name of `copy`, then what can be changed of it. Returns what was.
fn cells(ui: &mut Ui, id: Id, view: &View, copy: &ButtonCopy) -> Option<Change> {
    let mut change = None;
    cell(ui, NAME_WIDTH, |ui| {
        // WHY: a label that can be selected would take the click from the line.
        ui.add(egui::Label::new(&copy.button).truncate().selectable(false));
    });
    cell(ui, ENGRAM_WIDTH, |ui| {
        change = engram_picker(ui, id, view, copy);
    });
    for (axis, field, name) in [(0, FIELD_POSITION_X, "x"), (1, FIELD_POSITION_Y, "y")] {
        cell(ui, NUMBER_WIDTH, |ui| {
            let units = view.buttons.units;
            let numbers = kinesis_rows::numbers(field, Some(units));
            let value = copy.place.map(|place| place[axis]);
            if let Some(new) = number(ui, id.with(name), value, &numbers) {
                change = Some(Change::Place(axis, new));
            }
            if value.is_ok() {
                kinesis_rows::unit_sign(ui, units);
            }
        });
    }
    cell(ui, NUMBER_WIDTH, |ui| {
        let numbers = kinesis_rows::numbers(FIELD_ROTATION, None);
        if let Some(new) = number(ui, id.with("angle"), copy.angle, &numbers) {
            change = Some(Change::Angle(new));
        }
        if copy.angle.is_ok() {
            ui.weak("°");
        }
    });
    change
}

/// The list of the Engrams plugged into the Synapse, for the button of `copy`.
fn engram_picker(ui: &mut Ui, id: Id, view: &View, copy: &ButtonCopy) -> Option<Change> {
    let is_there = view.called.contains(&copy.engram);
    let now = match is_there {
        true => RichText::new(&copy.engram),
        false => {
            RichText::new(format!("{} (taken out)", copy.engram)).color(ui.visuals().error_fg_color)
        }
    };
    let mut picked = None;
    let list = ComboBox::from_id_salt(id.with("engram"))
        .selected_text(now)
        .width(ENGRAM_WIDTH - 12.0)
        .truncate();
    let shown = list.show_ui(ui, |ui| {
        for called in &view.called {
            if ui
                .selectable_label(*called == copy.engram, called)
                .clicked()
            {
                picked = Some(called.clone());
            }
        }
    });
    shown.response.on_hover_text(match is_there {
        true => "Another Engram plugged into this Synapse can be picked",
        false => "This Engram is not plugged in any more: pick another, or plug it in again",
    });
    let picked = picked.filter(|picked| *picked != copy.engram);
    picked.map(Change::Engram)
}

/// The box of `value`, or why there is none. Returns what it was changed to.
fn number(ui: &mut Ui, id: Id, value: Result<f64, &'static str>, numbers: &Numbers) -> Option<f64> {
    match value {
        Ok(mut value) => {
            let (_, changed) = number_box::show(ui, id, &mut value, numbers, None);
            changed.then_some(value)
        }
        Err(reason) => {
            ui.weak("in the box").on_hover_text(reason);
            None
        }
    }
}

/// A column `width` wide.
fn cell(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui)) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, LINE_HEIGHT), Sense::hover());
    let mut inside = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(rect.min, rect.size()))
            .layout(Layout::left_to_right(Align::Center)),
    );
    inside.spacing_mut().item_spacing.x = 3.0;
    add(&mut inside);
}

impl Viewer<'_> {
    /// Does what was asked for in BUTTONS, on the Synapse at `model`.
    pub(super) fn change_buttons(&mut self, model: NodeId, asked: Asked) {
        let size = self.sizes_of(model);
        let (names, change) = match asked {
            Asked::Change(names, change) => (names, change),
            Asked::Units(units) => {
                self.edit_synapse(model, |synapse| {
                    each_button::set_units(synapse, units, size)
                });
                return;
            }
        };
        let Some(before) = synapse_at(self.graph, self.library, model) else {
            return;
        };
        let are_all = names.len() == when_pressed::buttons_on(before).count();
        match change {
            Change::Arrange(arrangement, _)
                if are_all && many_buttons::is_arranged_by_formula(before) =>
            {
                self.arrange_as(model, arrangement);
            }
            change => self.change_each(model, &names, &change),
        }
    }

    /// Does `change` to the buttons called `names` of the Synapse at `model`, with what it needs on other nodes.
    fn change_each(&mut self, model: NodeId, names: &[String], change: &Change) {
        let Some(before) = synapse_at(self.graph, self.library, model) else {
            return;
        };
        let mut synapse = before.clone();
        let engrams = multiplier::straight_engrams(self.graph, model, self.library);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let on = (&engrams[..], self.sizes_of(model));
        if let Err(reason) = each_button::change(&mut synapse, &names, change, on) {
            self.edits.merge(Edits::refused(reason));
            return;
        }
        let first_for = match change {
            // WHY: an Engram with buttons may have a switch off that the user wants off.
            Change::Engram(engram) if !many_buttons::has_buttons(before, engram) => {
                let called = multiplier::box_names(&engrams);
                let at = called.iter().position(|name| name == engram);
                at.map(|at| engrams[at].id())
            }
            _ => None,
        };
        let is_turned = each_button::needs_rotation(&synapse);
        self.edit_synapse(model, |now| *now = synapse);
        if let Some(engram) = first_for {
            let shown = when_pressed::show_on(self.graph, self.library, model, engram);
            self.edits.keep_newest(shown);
        }
        if is_turned {
            let switched = self.switch_rotation_on(model);
            self.edits.merge_newest(switched);
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput};
    use starvizion_model::{GraphPosition, Look, NodeKind, Preset, Rgba};

    use super::super::add_pin;
    use super::super::synapse_editor::{SynapseEditor, editor_id};
    use super::super::when_pressed_box::tests::Pressing;
    use super::*;
    use crate::devices::Devices;
    use crate::fonts::SystemFonts;
    use crate::plugins::Plugins;

    /// The editor of a Synapse with a Capsule, a Triangle under it, and the twelve buttons of the stick.
    pub(in crate::graph_editor) struct Tab {
        pub(in crate::graph_editor) pressing: Pressing,
        editor: SynapseEditor,
        triangle: NodeId,
        time: f64,
        pub(in crate::graph_editor) texts: Vec<(String, Pos2)>,
        refused: Option<String>,
    }

    impl Tab {
        /// With BUTTONS open.
        pub(in crate::graph_editor) fn new() -> Tab {
            let mut pressing = Pressing::with_a_capsule();
            let title = pressing.title();
            assert_eq!(pressing.drop_buttons(None, title).refused, None);
            let look = Look::solid(Rgba::WHITE);
            let triangle = Engram::new("Spike", Preset::named("Triangle").unwrap(), look);
            let kind = NodeKind::Engram(triangle.id());
            let (bench, synapse) = (&mut pressing.bench, pressing.synapse);
            bench.library.insert_engram(triangle);
            let graph = &mut bench.document.vizlet.graph;
            let at = GraphPosition {
                x: 2000.0,
                y: 2600.0,
            };
            let triangle = graph.add_node(kind, at, &bench.library).unwrap();
            let from = Endpoint {
                node: triangle,
                port: Port::Fixed,
            };
            let plugged = add_pin(graph, &mut bench.library, from, synapse);
            assert_eq!(plugged.refused, None);
            pressing.settle();
            let mut tab = Tab {
                pressing,
                editor: SynapseEditor::default(),
                triangle,
                // WHY: after the frames of the graph, which has the same context.
                time: 100.0,
                texts: Vec::new(),
                refused: None,
            };
            for _ in 0..3 {
                tab.frame(Vec::new(), Modifiers::NONE);
            }
            tab.click_text("BUTTONS");
            tab
        }

        pub(in crate::graph_editor) fn frame(
            &mut self,
            mut events: Vec<Event>,
            modifiers: Modifiers,
        ) {
            self.time += 0.05;
            events.insert(0, Event::ModifiersChanged(modifiers));
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 1000.0))),
                time: Some(self.time),
                events,
                ..RawInput::default()
            };
            let (bench, node) = (&mut self.pressing.bench, self.pressing.synapse);
            let devices = Devices {
                names: &bench.names,
                table: &bench.table,
                on_graph: &[],
            };
            let fonts = SystemFonts::none();
            let mut edits = Edits::default();
            let mut output = bench.context.run_ui(input, |ui| {
                let on = (&mut bench.document, node);
                let parts = (devices, &*fonts, Plugins::new(&[]), &bench.runtime);
                edits = self.editor.show(ui, on, &mut bench.library, parts).0;
            });
            output.textures_delta.clear();
            let texts = output.shapes.iter().filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => {
                    let middle = text.pos + text.galley.size() / 2.0;
                    Some((text.galley.text().to_owned(), middle))
                }
                _ => None,
            });
            self.texts = texts.collect();
            self.refused = edits.refused.or(self.refused.take());
            if edits.graph_changed || !edits.items.is_empty() {
                bench.runtime.library_changed();
            }
        }

        pub(in crate::graph_editor) fn click(&mut self, at: Pos2, modifiers: Modifiers) {
            self.frame(vec![Event::PointerMoved(at)], modifiers);
            for pressed in [true, false] {
                let click = Event::PointerButton {
                    pos: at,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers,
                };
                self.frame(vec![click], modifiers);
            }
            self.frame(Vec::new(), Modifiers::NONE);
        }

        /// Clicks the lowest `text`.
        pub(in crate::graph_editor) fn click_text(&mut self, text: &str) {
            let places = self.texts.iter().filter(|(words, _)| words == text);
            let lowest = places.max_by(|a, b| a.1.y.total_cmp(&b.1.y));
            let at = lowest.unwrap_or_else(|| panic!("no {text}: {:?}", self.texts));
            self.click(at.1, Modifiers::NONE);
        }

        /// Clicks the lowest `text` of the list opened on `line`. The node at the left may have it too, lower down.
        fn click_listed(&mut self, text: &str, line: Rect) {
            let listed = self.texts.iter();
            let listed = listed.filter(|(words, at)| words == text && at.x > line.left());
            let lowest = listed.max_by(|a, b| a.1.y.total_cmp(&b.1.y));
            self.click(lowest.expect("it is listed").1, Modifiers::NONE);
        }

        pub(in crate::graph_editor) fn id(&self) -> Id {
            editor_id(
                self.pressing.bench.document.vizlet.id(),
                self.pressing.synapse,
            )
        }

        pub(in crate::graph_editor) fn rect(&self, id: Id) -> Rect {
            let drawn = self.pressing.bench.context.read_response(id);
            drawn.expect("it was drawn").rect
        }

        pub(in crate::graph_editor) fn pick(&mut self, name: &str, modifiers: Modifiers) {
            let line = self.rect(line_id(self.id(), name));
            self.click(line.left_center() + vec2(4.0, 0.0), modifiers);
        }

        /// Types `text` in the box of `name` that is called `of`.
        fn type_in(&mut self, id: Id, text: &str) {
            let at = self.rect(id).left_center() + vec2(8.0, 0.0);
            self.click(at, Modifiers::NONE);
            self.frame(vec![Event::Text(text.to_owned())], Modifiers::NONE);
            let enter = Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![enter], Modifiers::NONE);
            self.frame(Vec::new(), Modifiers::NONE);
        }

        fn arrange(&mut self, kind: Kind) {
            let id = kind_id(self.id(), kind);
            let rect: Rect = (self.pressing.bench.context)
                .data(|data| data.get_temp(id))
                .expect("it was drawn");
            self.click(rect.center(), Modifiers::NONE);
        }

        pub(in crate::graph_editor) fn buttons(&self) -> Buttons {
            let names = self.pressing.names();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let size = self.pressing.bench.document.vizlet.window.size;
            each_button::read(&self.pressing.synapse(), &names, size).unwrap()
        }

        pub(in crate::graph_editor) fn places(&self) -> Vec<[f64; 2]> {
            let copies = self.buttons().copies.into_iter();
            copies.map(|copy| copy.place.unwrap()).collect()
        }

        fn triangle(&self) -> &Engram {
            let bench = &self.pressing.bench;
            let node = bench.document.vizlet.graph.node(self.triangle).unwrap();
            let NodeKind::Engram(id) = node.kind else {
                panic!("not an Engram");
            };
            bench.library.engram(id).unwrap()
        }
    }

    #[test]
    fn a_number_typed_on_a_picked_line_is_that_of_every_picked_one() {
        let mut tab = Tab::new();
        let ring = tab.places();
        tab.pick("Button2", Modifiers::NONE);
        tab.pick("Button4", Modifiers::SHIFT);
        tab.pick("Button3", Modifiers::COMMAND);
        let y = line_id(tab.id(), "Button4").with("y");
        tab.type_in(y, "12");
        let mut expected = ring.clone();
        expected[1][1] = 12.0;
        expected[3][1] = 12.0;
        assert_eq!(tab.places(), expected);

        let x = line_id(tab.id(), "Button7").with("x");
        tab.type_in(x, "-30");
        expected[6][0] = -30.0;
        assert_eq!(tab.places(), expected, "7 is not picked, so only its own");
    }

    #[test]
    fn the_picked_ones_get_another_engram_which_the_effects_show_on() {
        let mut tab = Tab::new();
        let before = tab.places();
        assert!(!tab.triangle().in_synapse("Fill"));
        tab.pick("Button2", Modifiers::NONE);
        tab.pick("Button5", Modifiers::SHIFT);
        let line = tab.rect(line_id(tab.id(), "Button2"));
        let list = LAMP_WIDTH + NAME_WIDTH + ENGRAM_WIDTH / 2.0;
        tab.click(line.left_center() + vec2(list, 0.0), Modifiers::NONE);
        tab.click_listed("Spike", line);
        assert_eq!(tab.refused, None);
        let shapes: Vec<String> = (tab.buttons().copies.into_iter())
            .map(|copy| copy.engram)
            .collect();
        assert_eq!(shapes.iter().filter(|shape| *shape == "Spike").count(), 4);
        assert_eq!(shapes[1..5], ["Spike"; 4]);
        assert_eq!(tab.places(), before);
        assert!(tab.triangle().in_synapse("Fill"));
        assert!(tab.triangle().in_synapse("OutlineOn"), "it has none");
        assert_eq!(
            tab.pressing.formula("OutlineOn").as_deref(),
            Some("Pressed ? true : true")
        );
        for button in [0, 1] {
            let pictures = tab.pressing.seen_of(button).pictures;
            let layers = pictures.each_ref().map(|picture| &picture.layers);
            assert_eq!(layers.map(Vec::len), [1, 1], "only its own Engram");
            assert_eq!(layers.map(|layers| layers[0].filled), [false, true]);
        }
        let [capsule, triangle] =
            [0, 1].map(|button| tab.pressing.seen_of(button).pictures[0].layers[0].clone());
        assert_ne!(capsule.primitive, triangle.primitive);
    }

    #[test]
    fn some_are_arranged_around_where_they_are_and_all_of_them_by_formula_again() {
        let mut tab = Tab::new();
        let ring = tab.pressing.synapse().copies.text;
        let before = tab.places();
        tab.arrange(Kind::Row);
        assert_eq!(tab.places(), before, "none is picked");
        tab.pick("Button1", Modifiers::NONE);
        tab.pick("Button3", Modifiers::SHIFT);
        tab.arrange(Kind::Row);
        let now = tab.places();
        assert_eq!(now[3..], before[3..]);
        assert!(now[0][1] == now[1][1] && now[1][1] == now[2][1]);
        let spacing = kind_id(tab.id(), Kind::Row).with("Spacing");
        tab.type_in(spacing, "20");
        let row = tab.places();
        assert_eq!(row[1], now[1], "around the same middle");
        assert!((row[2][0] - row[1][0] - 20.0).abs() < 0.02, "{row:?}");

        tab.click_text("All");
        tab.arrange(Kind::Ring);
        assert_eq!(tab.pressing.synapse().copies.text, ring);
    }

    #[test]
    fn an_angle_brings_a_kinesis_and_the_units_go_for_all() {
        let mut tab = Tab::new();
        tab.click_text("All");
        tab.arrange(Kind::Grid);
        let node = tab.pressing.synapse;
        let graph = &mut tab.pressing.bench.document.vizlet.graph;
        let kinesis = graph.kinesis_on(node).expect("the ring brought one");
        graph.remove_node(kinesis).unwrap();
        tab.pressing.bench.runtime.library_changed();
        tab.frame(Vec::new(), Modifiers::NONE);
        let angle = line_id(tab.id(), "Button5").with("angle");
        tab.type_in(angle, "45");
        let graph = &tab.pressing.bench.document.vizlet.graph;
        assert!(graph.kinesis_on(node).is_some());
        assert_eq!(tab.buttons().copies[4].angle, Ok(45.0));

        let units = tab.rect(tab.id().with("button_units")).center();
        tab.click(units, Modifiers::NONE);
        assert_eq!(tab.buttons().units, Units::Fit);
        let text = tab.pressing.synapse().copies.text;
        assert!(
            text.contains("OffsetX = SynapseWidth / 2 * pick(copy, "),
            "{text}"
        );
    }

    #[test]
    fn the_buttons_of_an_engram_taken_out_keep_their_places_and_can_get_another() {
        let mut tab = Tab::new();
        let before = tab.places();
        let graph = &mut tab.pressing.bench.document.vizlet.graph;
        graph.remove_node(tab.pressing.engram).unwrap();
        tab.pressing.bench.runtime.library_changed();
        for _ in 0..2 {
            tab.frame(Vec::new(), Modifiers::NONE);
        }
        assert_eq!(tab.places(), before);
        let taken_out = |tab: &Tab| {
            let texts = tab.texts.iter();
            texts.filter(|(text, _)| text.contains("(taken")).count()
        };
        assert!(taken_out(&tab) > 0, "{:?}", tab.texts);

        tab.click_text("All");
        let line = tab.rect(line_id(tab.id(), "Button2"));
        let list = LAMP_WIDTH + NAME_WIDTH + ENGRAM_WIDTH / 2.0;
        tab.click(line.left_center() + vec2(list, 0.0), Modifiers::NONE);
        tab.click_listed("Spike", line);
        assert_eq!(tab.refused, None);
        assert_eq!(taken_out(&tab), 0);
        assert_eq!(tab.places(), before);
        let copies = tab.buttons().copies;
        assert!(copies.iter().all(|copy| copy.engram == "Spike"));
    }

    #[test]
    fn the_lamp_of_a_pressed_button_is_lit() {
        let mut tab = Tab::new();
        let document = &tab.pressing.bench.document;
        let pressed = |graph: &Graph, from: Endpoint| {
            let signal = graph.signal_at(from);
            signal.is_some_and(|signal| signal.number.get() == 3)
        };
        let on = (document, tab.pressing.synapse);
        let view = View::of(on, &tab.pressing.bench.library, None, &pressed).unwrap();
        let lit: Vec<usize> = (0..12).filter(|&at| view.pressed[at]).collect();
        assert_eq!(lit, [2]);

        let mut synapse = tab.pressing.synapse();
        synapse.copies = starvizion_model::Copies::default();
        tab.pressing.bench.library.insert_synapse(synapse);
        tab.pressing.bench.runtime.library_changed();
        tab.frame(Vec::new(), Modifiers::NONE);
        tab.frame(Vec::new(), Modifiers::NONE);
        assert!(tab.texts.iter().all(|(text, _)| text != "BUTTONS"));
    }

    #[test]
    fn a_sound_on_the_synapse_is_no_engram_to_pick_for_a_button() {
        let mut tab = Tab::new();
        let look = Look::solid(Rgba::WHITE);
        let horn = Engram::new("Horn", Preset::named("Audio").unwrap(), look);
        let kind = NodeKind::Engram(horn.id());
        let (bench, synapse) = (&mut tab.pressing.bench, tab.pressing.synapse);
        bench.library.insert_engram(horn);
        let graph = &mut bench.document.vizlet.graph;
        let at = GraphPosition::default();
        let node = graph.add_node(kind, at, &bench.library).unwrap();
        let port = Port::Fixed;
        let plugged = add_pin(graph, &mut bench.library, Endpoint { node, port }, synapse);
        assert_eq!(plugged.refused, None);
        let on = (&bench.document, synapse);
        let view = View::of(on, &bench.library, None, &|_, _| false).unwrap();
        assert_eq!(view.called.len(), 2);
        assert!(!view.called.contains(&"Horn".to_owned()));
        assert_eq!(view.engrams.len(), 2);
    }
}
