//! WHEN PRESSED at the top of a Synapse's properties (D99): the row of its button, two small pictures of the
//! drawing, with the button up and with it pressed, and a button for each [`Effect`]. What the effects do to the
//! Synapse is in `when_pressed.rs`. Several buttons are a line that unfolds to a row for each (D100), and the
//! pictures show the copy of one of them. How their copies are arranged is in `arrange_box.rs`.

use std::collections::HashMap;
use std::num::NonZeroU16;

use eframe::egui::{
    self, Align2, Button, Id, Rect, RichText, Sense, StrokeKind, Ui, Vec2, pos2, vec2,
};
use egui_snarl::{InPinId, NodeId as SnarlId, Snarl};
use starvizion_input::SignalValue;
use starvizion_model::{
    Endpoint, Engram, FIELD_OUTLINE_ON, FIELD_ROTATION, FIELD_VISIBLE, Graph, GraphPosition, Item,
    Library, NodeId, NodeKind, Port, Section, SignalKind, Vizlet, button_group,
};

use super::engram_editor::{Fitted, MOST_ENLARGED};
use super::engram_node::{fold_line, section_id};
use super::second_one::{OneEach, plug_one};
use super::synapse_node::{ROW_HEIGHT, SIGNAL_HEIGHT, SIGNAL_INDENT, Side};
use super::synapse_preview::Softened;
use super::{Edits, NewNode, Viewer, add_node, synapse_at};
use crate::fonts::SystemFonts;
use crate::graph_view::{GraphNode, PinRole, Plugged, SynapseView, WhenPressedView};
use crate::many_buttons::{self, Turns};
use crate::off_screen::{self, OffScreen};
use crate::runtime::Runtime;
use crate::signal_table::TriedSignals;
use crate::synapse_rows::{self, NodeOf, PropertyRow};
use crate::synapse_step::Readings;
use crate::vizlet_picture::{self, Picture};
use crate::when_pressed::{self, Effect, State};
use crate::{multiplier, still, theme};

/// How tall the two pictures are, with the word over each.
const PICTURE_HEIGHT: f32 = 60.0;
const WORD_HEIGHT: f32 = 16.0;
/// Between the pictures, and between the buttons.
pub(super) const GAP: f32 = 4.0;
/// How tall the button of an effect is, and the narrowest it gets.
pub(super) const BUTTON_HEIGHT: f32 = 24.0;
const BUTTON_WIDTH: f32 = 84.0;
/// How many pixels of an image go to a point of the graph, so it is still sharp a little enlarged.
const PIXELS: f32 = 2.0;
/// The room around the drawing in a picture: so much of its size, and so many points.
const AROUND: f32 = 0.1;
const AROUND_MORE: f32 = 3.0;
/// When a picture is taken, in seconds after its drawing came: whatever moves it has arrived by then.
const SETTLED: f64 = 3600.0;
/// Between a node added by an effect and the Synapse, and between it and one over it.
const BESIDE: f32 = 40.0;
const UNDER: f32 = 20.0;
/// How tall a node is taken to be before it was drawn.
const UNSEEN_NODE: Vec2 = vec2(288.0, 200.0);

/// The pictures in the WHEN PRESSED of each Synapse of a graph.
#[derive(Default)]
pub struct Pictures {
    off_screen: Option<OffScreen>,
    of: HashMap<NodeId, Pair>,
    /// How often a pair was worked out, for a test.
    #[cfg(test)]
    pub(super) worked_out: u32,
}

/// Released and Pressed of one Synapse.
struct Pair {
    /// Of the library ([`Runtime::revision`]).
    revision: u64,
    seen: Option<Seen>,
    images: [Softened; 2],
}

/// What a Synapse gives with its button up, and with it pressed.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Seen {
    pub(super) pictures: [Picture; 2],
    /// Around the drawing in both, in the Vizlet's window.
    around: Rect,
}

impl Pictures {
    pub fn new(off_screen: Option<OffScreen>) -> Pictures {
        Pictures {
            off_screen,
            ..Pictures::default()
        }
    }

    /// The pair of the Synapse at `node` of `graph`, worked out again by `see` if the library is at another
    /// `revision`.
    fn pair(
        &mut self,
        (graph, node): (&Graph, NodeId),
        revision: u64,
        see: impl FnOnce() -> Option<Seen>,
    ) -> &mut Pair {
        if !self.of.contains_key(&node) {
            // WHY: a Synapse taken off the graph would leave its images behind.
            self.of.retain(|&node, _| graph.node(node).is_some());
        }
        let off_screen = &self.off_screen;
        let softened = || Softened::new(off_screen.clone());
        let mut is_new = false;
        let pair = self.of.entry(node).or_insert_with(|| {
            is_new = true;
            Pair {
                revision,
                seen: None,
                images: [softened(), softened()],
            }
        });
        if is_new || pair.revision != revision {
            pair.revision = revision;
            pair.seen = see();
            #[cfg(test)]
            {
                self.worked_out += 1;
            }
        }
        pair
    }
}

impl Seen {
    /// What the Synapse at `node` of `vizlet` gives for the button or the trigger from `button`, which formulas call
    /// `name`. Every other one, and every axis, is at rest, so a stick being moved changes nothing here. `None` if nothing is drawn either way.
    fn of(
        (vizlet, node): (&Vizlet, NodeId),
        (button, name): (Endpoint, &str),
        library: &Library,
        readings: Readings,
    ) -> Option<Seen> {
        // WHY: with a copy for each of many buttons, each would be too small to see what it does.
        let one = synapse_at(&vizlet.graph, library, node)
            .and_then(|synapse| many_buttons::only_one(synapse, name))
            .map(|(synapse, others)| {
                let mut with_one = without(&others, (&vizlet.graph, node), library);
                with_one.insert_synapse(synapse);
                with_one
            });
        let library = one.as_ref().unwrap_or(library);
        let mut tried = TriedSignals::default();
        for wire in vizlet.graph.wires() {
            hold(&mut tried, &vizlet.graph, wire.from, false);
        }
        let mut look = |is_pressed| {
            hold(&mut tried, &vizlet.graph, button, is_pressed);
            let readings = Readings {
                tried: Some(&tried),
                ..readings
            };
            // WHY: one of its own for each, so neither is on its way from the other.
            let mut runtime = Runtime::default();
            for now in [0.0, SETTLED] {
                runtime.preview((vizlet, node), library, readings, now, true);
            }
            let size = vizlet.window.size;
            let around = vizlet_picture::extent(runtime.drawn(vizlet.id()), size);
            let picture = still::settled(runtime.picture(vizlet.id())?);
            Some((picture, around))
        };
        let (released, pressed) = (look(false)?, look(true)?);
        let reach = light_around(&released.0).max(light_around(&pressed.0));
        let around = match (released.1, pressed.1) {
            (Some(released), Some(pressed)) => released.union(pressed),
            (released, pressed) => released.or(pressed)?,
        };
        let more = around.size().max_elem() * AROUND + AROUND_MORE + reach;
        Some(Seen {
            pictures: [released.0, pressed.0],
            around: around.expand(more),
        })
    }
}

/// Holds the button or the trigger from `from` in `tried`, pressed or up; an axis in its middle.
fn hold(tried: &mut TriedSignals, graph: &Graph, from: Endpoint, is_pressed: bool) {
    if let Some(signal) = graph.signal_at(from) {
        let value = match signal.kind {
            SignalKind::Axis => SignalValue::Axis(0.0),
            SignalKind::Button => SignalValue::Button(is_pressed),
        };
        tried.hold(signal, value);
    } else if let Some((plugin, item)) = graph.trigger_at(from) {
        tried.hold_trigger(plugin, item, is_pressed);
    }
}

/// `library` with the Engrams on the Synapse at `node` hidden that go by the names `others` in its box.
fn without(others: &[String], (graph, node): (&Graph, NodeId), library: &Library) -> Library {
    let mut without = library.clone();
    let straight = multiplier::straight_engrams(graph, node, library);
    let called = multiplier::box_names(&straight);
    for (engram, called) in straight.into_iter().zip(called) {
        if others.contains(&called) {
            let mut hidden = engram.clone();
            hidden.set_in_synapse(FIELD_VISIBLE, false);
            hidden.look.shown = false;
            without.insert_engram(hidden);
        }
    }
    without
}

/// How far the light and the blur of `picture` go beyond its drawings, in its points.
fn light_around(picture: &Picture) -> f32 {
    let of_run = |soft: &vizlet_picture::SoftEffects| {
        let glow = soft.glow.map_or(0.0, |glow| glow.size);
        let blur = soft.blur.map_or(0.0, |blur| blur.size);
        glow.max(blur)
    };
    let runs = picture.soft.iter().map(|(_, soft)| of_run(soft));
    runs.fold(0.0, f32::max)
}

/// The pin of the button of WHEN PRESSED on `shown`, the node `node`, if it is a Synapse with something to draw.
pub(super) fn pin(shown: &GraphNode, node: SnarlId) -> Option<InPinId> {
    let mut inputs = shown.inputs.iter();
    let input = inputs.position(|pin| matches!(pin.role, PinRole::WhenPressed(_)))?;
    Some(InPinId { node, input })
}

/// On a row an effect fills, in place of a Signal.
pub(super) fn follows(ui: &mut Ui, row: &PropertyRow) {
    // WHY: Fill in keeps the outline on whether the button is pressed or not.
    let (words, tip) = if row.field == FIELD_OUTLINE_ON {
        (
            "on, for Fill in",
            "Kept on by Fill in, so that there is an outline while the button is up",
        )
    } else {
        (
            "when pressed",
            "Follows the button on WHEN PRESSED, at the top. Take it off there",
        )
    };
    let words = RichText::new(words).small().italics();
    ui.add(egui::Label::new(words).truncate())
        .on_hover_text(tip);
}

/// Says that the Audios called `names` are not played by a controller's button (D105).
fn silent_line(ui: &mut Ui, names: &str) {
    let words = RichText::new(format!("⚠ {names}: stays silent")).small();
    let words = words.color(ui.visuals().warn_fg_color);
    ui.add(egui::Label::new(words).truncate()).on_hover_text(
        "Only a plugin's event, such as a Super Chat, plays a sound. A controller's button does not",
    );
}

/// The id of the button of `effect` on the Synapse at `model`, drawn in `drawn_in`.
fn effect_id(drawn_in: super::DrawnIn, model: NodeId, effect: Effect) -> Id {
    Id::unique(("when_pressed", drawn_in, model, effect))
}

impl Viewer<'_> {
    /// WHEN PRESSED, which folds. "Filled only" hides it while it has no button.
    pub(super) fn when_pressed(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        (node, model): (SnarlId, NodeId),
        view: &SynapseView,
    ) {
        let (Some(group), Some(pin)) = (&view.when_pressed, pin(&snarl[node], node)) else {
            return;
        };
        let is_hidden = view.rows_view == starvizion_model::RowsView::Filled;
        if is_hidden && group.plugged.is_empty() {
            return;
        }
        let note = match &group.plugged[..] {
            [] => String::new(),
            _ if !self.is_folded(model, Section::WhenPressed) => String::new(),
            [button] => format!(" ({})", button.label),
            buttons => format!(" ({} buttons)", buttons.len()),
        };
        let title = self.section(ui, model, Section::WhenPressed, &note);
        if !title.open {
            let end = pos2(title.line.left(), title.line.center().y);
            self.end_wires_at(&snarl[node], node, end);
            return;
        }
        match &group.plugged[..] {
            [] => {
                let mut line = self.row_line(ui, snarl, pin, None, ROW_HEIGHT);
                let words = RichText::new("drop a button here").small().italics().weak();
                line.add(egui::Label::new(words).truncate()).on_hover_text(
                    "A button of a stick or a pad, or all of its BUTTONS, or the piece on a plugin's Showing: \
                     then pick what they do",
                );
                return;
            }
            [button] => {
                let mut line = self.row_line(ui, snarl, pin, Some(button), ROW_HEIGHT);
                self.signal_chip(&mut line, pin, model, button);
            }
            buttons => self.button_list(ui, snarl, (pin, model), buttons),
        }
        let wired = group.plugged.iter().find(|button| button.from.is_some());
        if let Some(button) = wired {
            self.two_pictures(ui, model, button);
        }
        self.effect_buttons(ui, model, group);
        if let Some(names) = &group.silent {
            silent_line(ui, names);
        }
        if let Some(arranged) = &group.arranged {
            self.arrange_box(ui, model, arranged);
        }
        ui.add_space(GAP);
    }

    /// "24 buttons", the line that takes more of them, and a row for each under it while it is open.
    fn button_list(
        &mut self,
        ui: &mut Ui,
        snarl: &Snarl<GraphNode>,
        (pin, model): (InPinId, NodeId),
        buttons: &[Plugged],
    ) {
        let mut line = self.row_line(ui, snarl, pin, None, ROW_HEIGHT);
        let is_open = !self.is_folded(model, Section::Buttons);
        let id = section_id(self.drawn_in, model, Section::Buttons);
        let words = RichText::new(format!("{} buttons", buttons.len()));
        let title = fold_line(&mut line, id, is_open, words)
            .on_hover_text("One copy of the drawing for each. Drop more buttons here to add them");
        if title.clicked() {
            let result = self.graph.toggle_section(model, Section::Buttons);
            self.edits.merge(Edits::from_result(result));
            // WHY: this frame still shows it as it was.
            ui.ctx().request_repaint();
        }
        if let Some(&end) = self.anchors.get(&(pin.node, Side::In, pin.input)) {
            self.end_wires_at(&snarl[pin.node], pin.node, end);
        }
        if !is_open {
            return;
        }
        let shown = snarl[pin.node].inputs.iter().enumerate();
        let own = shown.filter(|(_, pin)| matches!(pin.role, PinRole::WhenPressed(Some(_))));
        let own = own.map(|(input, _)| InPinId {
            node: pin.node,
            input,
        });
        for (pin, button) in own.zip(buttons) {
            let mut line = self.row_line(ui, snarl, pin, Some(button), SIGNAL_HEIGHT);
            line.add_space(SIGNAL_INDENT);
            self.signal_chip(&mut line, pin, model, button);
        }
    }

    /// Ends the wires of the buttons on `shown`, the node `node`, at `end`, where their rows are folded away.
    fn end_wires_at(&mut self, shown: &GraphNode, node: SnarlId, end: egui::Pos2) {
        for (input, pin) in shown.inputs.iter().enumerate() {
            if matches!(pin.role, PinRole::WhenPressed(_)) {
                self.anchors.insert((node, Side::In, input), end);
            }
        }
    }

    pub(super) fn is_folded(&self, model: NodeId, section: Section) -> bool {
        let node = self.graph.node(model);
        node.is_some_and(|node| node.folded.contains(&section))
    }

    /// Released and Pressed, side by side in one scale. They are worked out only while they are in view, and
    /// again only when something in the library changed.
    fn two_pictures(&mut self, ui: &mut Ui, model: NodeId, button: &Plugged) {
        let is_there = |from: &Endpoint| {
            self.graph.signal_at(*from).is_some() || self.graph.trigger_at(*from).is_some()
        };
        let Some(from) = button.from.filter(is_there) else {
            return;
        };
        let (rect, _) =
            ui.allocate_exact_size(vec2(self.body_width, PICTURE_HEIGHT), Sense::hover());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let (graph, library, window) = (&*self.graph, &*self.library, &*self.window);
        let readings = Readings {
            signals: self.devices.table,
            plugins: self.plugins,
            tried: None,
        };
        let vizlet = self.vizlet;
        let see = || {
            let mut vizlet = library.vizlet(vizlet)?.clone();
            vizlet.graph = graph.clone();
            vizlet.window = window.clone();
            // WHY: a capture window's solid colour is for OBS to take out.
            vizlet.window.capture_window = false;
            Seen::of((&vizlet, model), (from, &button.label), library, readings)
        };
        let revision = self.runtime.revision();
        let pair = self.synapse_ui.pictures.pair((graph, model), revision, see);
        let width = (rect.width() - GAP) / 2.0;
        for (at, word) in ["Released", "Pressed"].into_iter().enumerate() {
            let left = rect.left() + at as f32 * (width + GAP);
            let part = Rect::from_min_size(pos2(left, rect.top()), vec2(width, rect.height()));
            pair.paint(ui, part, (at, word), self.fonts);
        }
    }

    /// The six effects, lit while on. One that cannot be turned on is grey, and says why.
    fn effect_buttons(&mut self, ui: &mut Ui, model: NodeId, group: &WhenPressedView) {
        let fit = ((self.body_width + GAP) / (BUTTON_WIDTH + GAP)) as usize;
        // WHY: six in rows of five would leave one alone.
        let on_a_line = fit.clamp(1, 3);
        let width = (self.body_width + GAP) / on_a_line as f32 - GAP;
        let mut clicked = None;
        for line in group.effects.chunks(on_a_line) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for (effect, state) in line {
                    let is_on = *state == State::On;
                    let look = Button::new(RichText::new(effect.name()).small()).selected(is_on);
                    let tip = match state {
                        State::Refused(reason) => reason,
                        State::On | State::Off => effect.tip(),
                    };
                    let is_free = !matches!(state, State::Refused(_));
                    let size = vec2(width, BUTTON_HEIGHT);
                    let shown = ui
                        .add_enabled_ui(is_free, |ui| ui.add_sized(size, look))
                        .inner;
                    // WHY: where the button is, for a test to click it; nothing else reads it.
                    let place = effect_id(self.drawn_in, model, *effect);
                    ui.data_mut(|data| data.insert_temp(place, shown.rect));
                    let shown = shown.on_hover_text(tip).on_disabled_hover_text(tip);
                    if shown.clicked() {
                        clicked = Some((*effect, is_on));
                    }
                }
            });
        }
        match clicked {
            Some((effect, true)) => {
                self.edit_synapse(model, |synapse| when_pressed::turn_off(synapse, effect));
            }
            Some((effect, false)) => {
                let edits = self.turn_effect_on(model, effect);
                self.edits.merge(edits);
            }
            None => {}
        }
    }

    /// Turns `effect` on for the Synapse at `model`, with a Glia or a Kinesis added if it needs one.
    fn turn_effect_on(&mut self, model: NodeId, effect: Effect) -> Edits {
        let mut edits = Edits::default();
        match when_pressed::copy_for_buttons(self.graph, self.library, model, self.window.size) {
            Ok(copied) => edits.keep_newest(copied.into_iter().map(Item::Synapse).collect()),
            Err(reason) => return Edits::refused(reason),
        }
        edits.merge(self.add_missing(model, effect.node()));
        match when_pressed::turn_on(self.graph, self.library, model, effect) {
            Ok(items) => edits.keep_newest(items),
            Err(reason) => edits.merge(Edits::refused(reason)),
        }
        edits
    }

    /// Adds the Glia or the Kinesis that is `needed`, left of the Synapse at `model`, and plugs it in, if that
    /// has none.
    pub(super) fn add_missing(&mut self, model: NodeId, needed: Option<NodeOf>) -> Edits {
        let (new, of) = match needed {
            Some(NodeOf::Glia) if self.graph.glia_on(model).is_none() => {
                (NewNode::Glia, OneEach::Glia)
            }
            Some(NodeOf::Kinesis) if self.graph.kinesis_on(model).is_none() => {
                (NewNode::Kinesis, OneEach::Kinesis)
            }
            _ => return Edits::default(),
        };
        let at = self.free_place_left_of(model);
        let (mut edits, node) = add_node(self.graph, new, at, self.library);
        if let Some(node) = node {
            let port = Port::Fixed;
            let from = Endpoint { node, port };
            edits.merge(plug_one(self.graph, self.library, (from, of), model));
        }
        edits
    }

    /// Where a node goes left of the one at `model`, under any that is there.
    fn free_place_left_of(&self, model: NodeId) -> GraphPosition {
        let beside = self.graph.node(model).map(|node| node.position);
        let beside = beside.unwrap_or(GraphPosition { x: 0.0, y: 0.0 });
        let size = UNSEEN_NODE;
        let mut at = pos2(beside.x - size.x - BESIDE, beside.y);
        let others: Vec<Rect> = (self.graph.nodes().iter())
            .map(|node| {
                let corner = pos2(node.position.x, node.position.y);
                let source = crate::graph_view::Source::Node(node.id);
                let frame = self.frames.get(&source).copied();
                let frame = frame.unwrap_or(Rect::from_min_size(egui::Pos2::ZERO, size));
                frame.translate(corner.to_vec2())
            })
            .collect();
        // WHY: each step goes under one of them, so it ends.
        while let Some(under) = (others.iter())
            .filter(|other| other.intersects(Rect::from_min_size(at, size)))
            .map(|other| other.bottom() + UNDER)
            .reduce(f32::max)
        {
            at.y = under;
        }
        GraphPosition { x: at.x, y: at.y }
    }

    /// Plugs `buttons`, each with its name, onto WHEN PRESSED of the Synapse at `model`, and opens that. With
    /// no effect on yet, the first one goes on, so it is seen to work (Krondor, 2026-12-28). The first time there are
    /// several, their copies go in a ring, and turn with it where that shows (D100).
    pub(super) fn plug_when_pressed(
        &mut self,
        model: NodeId,
        buttons: &[(Endpoint, String)],
    ) -> Edits {
        let had_copies = self.has_a_copy_for_each(model);
        let copies_were_on = self.are_copies_on(model);
        let size = self.window.size;
        let plugged = when_pressed::plug(self.graph, self.library, model, buttons, size);
        let synapse = match plugged {
            Ok(synapse) => synapse,
            Err(reason) => return Edits::refused(reason),
        };
        let mut edits = Edits {
            graph_changed: true,
            items: vec![Item::Synapse(synapse)],
            ..Edits::default()
        };
        if self.is_folded(model, Section::WhenPressed) {
            let opened = self.graph.toggle_section(model, Section::WhenPressed);
            edits.merge(Edits::from_result(opened));
        }
        if !had_copies && self.has_a_copy_for_each(model) {
            if !self.is_folded(model, Section::Buttons) {
                let folded = self.graph.toggle_section(model, Section::Buttons);
                edits.merge(Edits::from_result(folded));
            }
            let turned = self.turn_if_it_shows(model);
            edits.graph_changed |= turned.graph_changed;
            edits.keep_newest(turned.items);
        }
        if !copies_were_on && self.are_copies_on(model) && !self.is_folded(model, Section::Copies) {
            // WHY: the user asked for buttons, not for the box (D102).
            let folded = self.graph.toggle_section(model, Section::Copies);
            edits.merge(Edits::from_result(folded));
        }
        if let Some(effect) = when_pressed::first_effect(self.graph, self.library, model) {
            let first = self.turn_effect_on(model, effect);
            edits.keep_newest(first.items);
        }
        edits
    }

    fn are_copies_on(&self, model: NodeId) -> bool {
        let synapse = synapse_at(self.graph, self.library, model);
        synapse.is_some_and(|synapse| synapse.copies.on)
    }

    fn has_a_copy_for_each(&self, model: NodeId) -> bool {
        let synapse = synapse_at(self.graph, self.library, model);
        synapse.is_some_and(many_buttons::is_picking)
    }

    /// Turns the copies of the Synapse at `model` with their ring, but for an Engram as wide as it is tall, which
    /// stays upright.
    pub(super) fn turn_if_it_shows(&mut self, model: NodeId) -> Edits {
        let engram = self.copied_engram(model);
        if engram
            .is_some_and(|engram| many_buttons::looks_turned(&engram, self.sizes_of(model).synapse))
        {
            self.turn_with_the_ring(model)
        } else {
            Edits::default()
        }
    }

    /// The Engram that the Synapse at `model` draws for its buttons, the first one if there are several.
    pub(super) fn copied_engram(&self, model: NodeId) -> Option<Engram> {
        let engrams = multiplier::straight_engrams(self.graph, model, self.library);
        let synapse = synapse_at(self.graph, self.library, model)?;
        many_buttons::copied(synapse, &engrams).cloned()
    }

    /// Turns the copies of the Synapse at `model` with their ring, with a Kinesis added if it has none. Where the
    /// user has something on Rotation they stay upright.
    pub(super) fn turn_with_the_ring(&mut self, model: NodeId) -> Edits {
        let is_free = synapse_at(self.graph, self.library, model)
            .and_then(many_buttons::arranged)
            .is_some_and(|arranged| arranged.turns == Turns::No);
        let Some(engram) = self.copied_engram(model).filter(|_| is_free) else {
            return Edits::default();
        };
        let mut edits = self.switch_rotation_on(model);
        if let Some(synapse) = synapse_at(self.graph, self.library, model) {
            let mut synapse = synapse.clone();
            many_buttons::turn(&mut synapse, &engram, self.sizes_of(model).synapse);
            self.library.insert_synapse(synapse.clone());
            edits.keep_newest(vec![Item::Synapse(synapse)]);
        }
        edits
    }

    /// Switches Rotation on In Synapse for the Synapse at `model`, on its Kinesis, which is added if it has none.
    pub(super) fn switch_rotation_on(&mut self, model: NodeId) -> Edits {
        let mut edits = self.add_missing(model, Some(NodeOf::Kinesis));
        if let Some(kinesis) = synapse_rows::kinesis_on(self.graph, model, self.library)
            && !kinesis.in_synapse(FIELD_ROTATION)
        {
            let mut kinesis = kinesis.clone();
            kinesis.set_in_synapse(FIELD_ROTATION, true);
            self.library.insert_kinesis(kinesis.clone());
            edits.keep_newest(vec![Item::Kinesis(kinesis)]);
        }
        edits
    }

    /// The buttons of the device at `device`, or of one `group` of eight on its node, each with its name.
    pub(super) fn buttons_of(&self, device: NodeId, group: Option<u16>) -> Vec<(Endpoint, String)> {
        let Some(NodeKind::Device(shown)) = self.graph.node(device).map(|node| &node.kind) else {
            return Vec::new();
        };
        let numbers = (1..=shown.buttons).filter_map(NonZeroU16::new);
        let numbers = numbers.filter(|&number| group.is_none_or(|of| button_group(number) == of));
        let kind = SignalKind::Button;
        numbers
            .map(|number| {
                let from = Endpoint {
                    node: device,
                    port: Port::Signal(kind, number),
                };
                (from, self.devices.piece_name(shown, kind, number))
            })
            .collect()
    }
}

impl Pair {
    /// Paints the picture at place `at` in `part`, with `word` over it.
    fn paint(&mut self, ui: &Ui, part: Rect, (at, word): (usize, &str), fonts: &SystemFonts) {
        let small = egui::TextStyle::Small.resolve(ui.style());
        let weak = ui.visuals().weak_text_color();
        let painter = ui.painter();
        painter.text(part.left_top(), Align2::LEFT_TOP, word, small.clone(), weak);
        let into = Rect::from_min_max(part.min + vec2(0.0, WORD_HEIGHT), part.max);
        let edge = ui.visuals().widgets.noninteractive.bg_stroke;
        painter.rect(into, 3.0, theme::POSTER.back, edge, StrokeKind::Inside);
        let say = |words: &str| {
            let at = into.center();
            painter.text(at, Align2::CENTER_CENTER, words, small.clone(), weak);
        };
        let Some(seen) = &self.seen else {
            say("nothing to see");
            return;
        };
        let images = &mut self.images[at];
        if !images.can_draw() {
            say("no picture here");
            return;
        }
        let view = view_of(seen.around, into);
        let fonts_found = fonts.families().is_some();
        let image = images.image(ui.ctx(), &seen.pictures[at], view, fonts_found);
        if let Some(image) = image {
            let whole = Rect::from_min_max(egui::Pos2::ZERO, pos2(1.0, 1.0));
            painter.image(image.id(), into, whole, egui::Color32::WHITE);
        }
    }
}

/// `around` in the middle of `into`, as large as fits.
fn view_of(around: Rect, into: Rect) -> off_screen::View {
    let fitted = Fitted::of(around.size(), into, MOST_ENLARGED);
    let scale = fitted.scale.max(f32::EPSILON);
    let size = into.size() * PIXELS;
    // WHY: casting a float to u32 cuts it to 0 or more; an image has a pixel at least.
    let size = [size.x, size.y].map(|side| (side.round() as u32).max(1));
    off_screen::View {
        size,
        pixels_per_point: PIXELS,
        shown: Rect::from_center_size(around.center(), into.size() / scale),
        enlarged: scale,
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::time::Instant;

    use eframe::egui::{Color32, Event, Pos2};
    use starvizion_model::{NodeKind, RowsView, Synapse, ValueType};

    use super::super::synapse_node::SynapseUi;
    use super::super::tests::{Bench, node_rect, out_pin};
    use super::super::{DraggedPiece, NameField, add_pin};
    use super::*;
    use crate::graph_view::{Kind, Nib, Piece, Source};
    use crate::off_screen::tests::{Asked, stand_in};
    use crate::synapse_rows::synapse_at;

    /// One Synapse with a circle, whose pictures a test draws itself.
    pub(in crate::graph_editor) struct Pressing {
        pub(in crate::graph_editor) bench: Bench,
        pub(in crate::graph_editor) synapse: NodeId,
        pub(in crate::graph_editor) engram: NodeId,
        to_draw: Asked,
    }

    fn fixed(node: NodeId) -> Endpoint {
        Endpoint {
            node,
            port: Port::Fixed,
        }
    }

    impl Pressing {
        fn new() -> Pressing {
            let mut bench = Bench::new();
            let nodes = bench.document.vizlet.graph.nodes().to_vec();
            let graph = &mut bench.document.vizlet.graph;
            for node in &nodes[2..] {
                graph.remove_node(node.id).unwrap();
            }
            let (synapse, engram) = (nodes[0].id, nodes[1].id);
            for (node, x, y) in [(synapse, -100.0, -400.0), (engram, 2000.0, 2000.0)] {
                graph.move_node(node, GraphPosition { x, y }).unwrap();
            }
            let circle = add_pin(graph, &mut bench.library, fixed(engram), synapse);
            assert_eq!(circle.refused, None);
            let (off_screen, to_draw) = stand_in();
            bench.document.synapse_ui = SynapseUi::new(Some(off_screen));
            let mut pressing = Pressing {
                bench,
                synapse,
                engram,
                to_draw,
            };
            pressing.settle();
            pressing
        }

        fn with_button() -> Pressing {
            let mut pressing = Pressing::new();
            let title = pressing.title();
            let edits = pressing.drop_signal(SignalKind::Button, title);
            assert_eq!(edits.refused, None);
            pressing
        }

        pub(in crate::graph_editor) fn settle(&mut self) {
            // WHY: the app does it after every edit.
            self.bench.runtime.library_changed();
            for _ in 0..4 {
                self.bench.frame(Vec::new());
            }
        }

        pub(in crate::graph_editor) fn synapse(&self) -> Synapse {
            let graph = &self.bench.document.vizlet.graph;
            synapse_at(graph, &self.bench.library, self.synapse).unwrap()
        }

        pub(in crate::graph_editor) fn title(&self) -> Pos2 {
            let graph = &self.bench.document.vizlet.graph;
            let at = graph.node(self.synapse).unwrap().position;
            self.bench.document.view.to_screen() * pos2(at.x + 100.0, at.y + 8.0)
        }

        /// Drops the stick's first axis or button at `at`, on screen.
        fn drop_signal(&mut self, kind: SignalKind, at: Pos2) -> Edits {
            let port = Port::Signal(kind, std::num::NonZeroU16::MIN);
            let node = self.bench.stick_node();
            let (label, value) = match kind {
                SignalKind::Axis => ("Axis1", ValueType::Number),
                SignalKind::Button => ("Button1", ValueType::Boolean),
            };
            let dragged = DraggedPiece {
                piece: Piece::Output(Endpoint { node, port }),
                label: label.to_owned(),
                nib: Nib::Value(value),
            };
            let edits = self.bench.drop_at(dragged, at);
            self.settle();
            edits
        }

        fn button(&self, effect: Effect) -> Rect {
            let drawn_in = super::super::DrawnIn::Graph(self.bench.document.vizlet.id());
            let place = effect_id(drawn_in, self.synapse, effect);
            let rect: Rect = (self.bench.context)
                .data(|data| data.get_temp(place))
                .expect("the button was drawn");
            self.bench.document.view.to_screen() * rect
        }

        fn click(&mut self, effect: Effect) {
            self.bench.click_screen(self.button(effect).center());
            self.settle();
        }

        fn worked_out(&self) -> u32 {
            self.bench.document.synapse_ui.pictures.worked_out
        }

        /// Draws every picture asked for, and what those bring. Returns how many there were.
        fn draw_all(&mut self) -> usize {
            let mut count = 0;
            loop {
                let mut any = false;
                while let Some((_, view, then)) = self.to_draw.next() {
                    let size = view.size.map(|side| side as usize);
                    then(Some(egui::ColorImage::filled(size, Color32::RED)));
                    (any, count) = (true, count + 1);
                }
                if !any {
                    return count;
                }
                for _ in 0..3 {
                    self.bench.frame(Vec::new());
                }
            }
        }

        fn toggle(&mut self, section: Section) {
            let graph = &mut self.bench.document.vizlet.graph;
            graph.toggle_section(self.synapse, section).unwrap();
        }

        pub(in crate::graph_editor) fn formula(&self, field: &str) -> Option<String> {
            self.synapse().slots.formula(field).map(str::to_owned)
        }

        fn seen(&self) -> Seen {
            self.seen_of(0)
        }

        /// What the pictures show of the button at `at` on WHEN PRESSED.
        pub(in crate::graph_editor) fn seen_of(&self, at: usize) -> Seen {
            let mut vizlet = self.bench.document.vizlet.clone();
            vizlet.window.capture_window = false;
            let synapse = self.synapse();
            let button = when_pressed::buttons_on(&synapse).nth(at).unwrap();
            let to = Port::Pin(button.id());
            let mut wires = vizlet.graph.wires().iter();
            let wire = wires.find(|wire| wire.to.port == to).unwrap();
            let readings = Readings {
                signals: &self.bench.table,
                plugins: crate::plugins::Plugins::none(),
                tried: None,
            };
            let on = (&vizlet, self.synapse);
            let button = (wire.from, button.name.as_str());
            Seen::of(on, button, &self.bench.library, readings).unwrap()
        }
    }

    #[test]
    fn a_button_let_go_on_a_synapse_opens_the_group_and_fills_the_outline_in() {
        let mut pressing = Pressing::new();
        pressing.toggle(Section::WhenPressed);
        pressing.settle();
        let title = pressing.title();
        let edits = pressing.drop_signal(SignalKind::Button, title);
        assert_eq!(edits.refused, None);
        let synapses = edits.items.iter();
        let synapses = synapses.filter(|item| matches!(item, Item::Synapse(_)));
        assert_eq!(synapses.count(), 1, "only the newest is saved");
        let node = pressing.bench.document.vizlet.graph.node(pressing.synapse);
        assert!(!node.unwrap().folded.contains(&Section::WhenPressed));
        assert_eq!(pressing.formula("Fill").as_deref(), Some("Button1"));

        let seen = pressing.seen();
        let [released, pressed] = seen.pictures.map(|picture| picture.layers[0].clone());
        assert!(!released.filled && released.outline.is_some());
        assert!(pressed.filled && pressed.outline.is_some());
    }

    /// The stick's BUTTONS, or a group of eight, as dragged from its node.
    fn buttons(pressing: &mut Pressing, group: Option<u16>) -> DraggedPiece {
        DraggedPiece {
            piece: Piece::Buttons {
                device: pressing.bench.stick_node(),
                group,
            },
            label: "buttons".to_owned(),
            nib: Nib::Value(ValueType::Boolean),
        }
    }

    impl Pressing {
        /// With a Capsule in the place of the circle.
        pub(in crate::graph_editor) fn with_a_capsule() -> Pressing {
            let mut pressing = Pressing::new();
            let node = pressing.bench.document.vizlet.graph.node(pressing.engram);
            let NodeKind::Engram(id) = node.unwrap().kind else {
                panic!("not an Engram");
            };
            let mut engram = pressing.bench.library.engram(id).unwrap().clone();
            engram.apply_preset(starvizion_model::Preset::named("Capsule").unwrap());
            pressing.bench.library.insert_engram(engram);
            pressing.settle();
            pressing
        }

        pub(in crate::graph_editor) fn drop_buttons(
            &mut self,
            group: Option<u16>,
            at: Pos2,
        ) -> Edits {
            let dragged = buttons(self, group);
            let edits = self.bench.drop_at(dragged, at);
            self.settle();
            edits
        }

        pub(in crate::graph_editor) fn names(&self) -> Vec<String> {
            let synapse = self.synapse();
            let names = when_pressed::buttons_on(&synapse).map(|button| button.name.clone());
            names.collect()
        }

        /// The pins of WHEN PRESSED, the first being the line that takes a drop.
        fn pins(&self) -> Vec<InPinId> {
            let mut nodes = self.bench.document.snarl.node_ids();
            let of = Source::Node(self.synapse);
            let (node, shown) = nodes.find(|(_, node)| node.source == of).unwrap();
            let inputs = shown.inputs.iter().enumerate();
            inputs
                .filter(|(_, pin)| matches!(pin.role, PinRole::WhenPressed(_)))
                .map(|(input, _)| InPinId { node, input })
                .collect()
        }
    }

    #[test]
    fn all_buttons_let_go_anywhere_on_a_synapse_make_a_ring_that_lights_up() {
        let mut pressing = Pressing::with_a_capsule();
        let title = pressing.title();
        let edits = pressing.drop_buttons(None, title);
        assert_eq!(edits.refused, None);
        assert_eq!(pressing.names().len(), 12);
        assert_eq!(pressing.formula("Fill").as_deref(), Some("Pressed"));
        let text = pressing.synapse().copies.text;
        assert!(text.contains("Rotation = kinesis.Rotation + Around * 360 - 90"));
        let graph = &pressing.bench.document.vizlet.graph;
        assert!(
            graph.kinesis_on(pressing.synapse).is_some(),
            "one was added"
        );
        let id = pressing.bench.document.vizlet.id();
        let synapses = edits.items.iter();
        let synapses = synapses.filter(|item| matches!(item, Item::Synapse(_)));
        assert_eq!(synapses.count(), 1, "only the newest is saved");
        assert!(pressing.bench.library.vizlet(id).is_some());
    }

    #[test]
    fn buttons_that_switch_copies_on_leave_it_folded_and_one_that_is_open_stays_open() {
        for was_on in [false, true] {
            let mut pressing = Pressing::new();
            let mut synapse = pressing.synapse();
            synapse.copies.on = was_on;
            pressing.bench.library.insert_synapse(synapse);
            pressing.settle();
            let title = pressing.title();
            assert_eq!(pressing.drop_buttons(None, title).refused, None);
            assert!(pressing.synapse().copies.on);
            let node = pressing.bench.document.vizlet.graph.node(pressing.synapse);
            let is_folded = node.unwrap().folded.contains(&Section::Copies);
            assert_eq!(is_folded, !was_on);
        }
    }

    #[test]
    fn a_group_of_eight_goes_on_a_row_too_and_the_rest_joins_it() {
        let mut pressing = Pressing::new();
        let row = pressing.bench.row_rect(pressing.pins()[0]).center();
        assert_eq!(pressing.drop_buttons(Some(1), row).refused, None);
        assert_eq!(
            pressing.names(),
            ["Button9", "Button10", "Button11", "Button12"]
        );
        let row = pressing.bench.row_rect(pressing.pins()[0]).center();
        assert_eq!(pressing.drop_buttons(None, row).refused, None);
        assert_eq!(pressing.names().len(), 12);
        let graph = &pressing.bench.document.vizlet.graph;
        assert_eq!(
            graph.kinesis_on(pressing.synapse),
            None,
            "a circle does not turn"
        );
    }

    #[test]
    fn many_buttons_are_one_line_which_unfolds_to_a_row_and_a_cross_for_each() {
        let mut pressing = Pressing::new();
        let title = pressing.title();
        pressing.drop_buttons(Some(1), title);
        let pins = pressing.pins();
        assert_eq!(pins.len(), 1 + 4);
        let id = |pin| {
            let vizlet = pressing.bench.document.vizlet.id();
            Id::unique(("row", vizlet, NameField::Slot(pin)))
        };
        let (line, own) = (id(pins[0]), id(pins[1]));
        assert!(pressing.bench.context.read_response(line).is_some());
        assert!(pressing.bench.context.read_response(own).is_none());

        let line = pressing.bench.row_rect(pins[0]);
        pressing.bench.click_screen(line.center());
        pressing.settle();
        let chip = pressing.bench.piece_rect(NameField::Slot(pins[2]));
        let close = pos2(chip.right() - 10.0, chip.center().y);
        pressing.bench.click_screen(close);
        pressing.settle();
        assert_eq!(pressing.names(), ["Button9", "Button11", "Button12"]);
        assert!(pressing.synapse().copies.text.contains("* 3\n"));
    }

    #[test]
    fn another_button_beside_the_first_makes_a_second_copy_and_on_its_name_takes_its_place() {
        let mut pressing = Pressing::with_button();
        let button = |pressing: &mut Pressing, number| DraggedPiece {
            piece: Piece::Output(Endpoint {
                node: pressing.bench.stick_node(),
                port: Port::Signal(SignalKind::Button, NonZeroU16::new(number).unwrap()),
            }),
            label: format!("Button{number}"),
            nib: Nib::Value(ValueType::Boolean),
        };
        let second = button(&mut pressing, 2);
        let chip = NameField::Slot(pressing.pins()[0]);
        let at = pressing.bench.piece_rect(chip).center();
        pressing.bench.drop_at(second, at);
        pressing.settle();
        assert_eq!(pressing.names().len(), 1);
        assert_eq!(pressing.synapse().copies.text, "");

        let third = button(&mut pressing, 3);
        let title = pressing.title();
        pressing.bench.drop_at(third, title);
        pressing.settle();
        assert_eq!(pressing.names().len(), 2);
        assert_eq!(pressing.formula("Fill").as_deref(), Some("Pressed"));
    }

    #[test]
    fn with_many_buttons_the_pictures_show_one_copy_with_its_button_up_and_pressed() {
        let mut pressing = Pressing::with_a_capsule();
        let title = pressing.title();
        pressing.drop_buttons(None, title);
        let seen = pressing.seen();
        for (picture, is_filled) in seen.pictures.iter().zip([false, true]) {
            assert_eq!(picture.layers.len(), 1);
            assert_eq!(picture.layers[0].filled, is_filled);
        }
    }

    /// `pressing` with a YouTube node beside the Synapse, which has a Glia and a Kinesis to light up and grow with.
    fn with_youtube(pressing: &mut Pressing) -> NodeId {
        let youtube = crate::plugins::new_node(starvizion_youtube::description());
        let at = GraphPosition {
            x: -500.0,
            y: -300.0,
        };
        let graph = &mut pressing.bench.document.vizlet.graph;
        let kind = NodeKind::Plugin(youtube);
        let node = graph.add_node(kind, at, &pressing.bench.library).unwrap();
        pressing.settle();
        node
    }

    /// The output that is the trigger `item` of the plugin's node at `node`.
    fn trigger_pin(pressing: &Pressing, node: NodeId, item: &str) -> egui_snarl::OutPinId {
        let bench = &pressing.bench;
        let graph = &bench.document.vizlet.graph;
        let NodeKind::Plugin(plugin) = &graph.node(node).unwrap().kind else {
            panic!("not a Plugin node");
        };
        let (id, _) = plugin.triggers().find(|(_, of)| *of == item).unwrap();
        let own = out_pin(bench, Source::Node(node), 0);
        let outputs = &bench.document.snarl[own.node].outputs;
        let role = PinRole::Port(Port::Trigger(id));
        let output = outputs.iter().position(|pin| pin.role == role).unwrap();
        egui_snarl::OutPinId { output, ..own }
    }

    #[test]
    fn a_super_chat_dragged_onto_when_pressed_appears_and_needs_no_plugin_there() {
        let mut pressing = Pressing::new();
        let youtube = with_youtube(&mut pressing);
        let pin = trigger_pin(&pressing, youtube, "superchat.showing");
        let from = pressing
            .bench
            .piece_rect(NameField::Piece(pin))
            .left_center()
            + vec2(6.0, 0.0);
        let to = pressing.title();
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        pressing.bench.frame(vec![Event::PointerMoved(from)]);
        pressing.bench.frame(vec![button(from, true)]);
        for step in 1..=4 {
            let at = from + (to - from) * step as f32 / 4.0;
            pressing.bench.frame(vec![Event::PointerMoved(at)]);
        }
        let edits = pressing.bench.frame(vec![button(to, false)]);
        assert_eq!(edits.refused, None);
        pressing.settle();

        assert_eq!(pressing.names(), ["YouTubeSuperchatShowing"]);
        let visible = pressing.formula(FIELD_VISIBLE);
        assert_eq!(visible.as_deref(), Some("YouTubeSuperchatShowing"));
        assert_eq!(pressing.formula("Fill"), None);
        let graph = &pressing.bench.document.vizlet.graph;
        assert_eq!(graph.plugins_on(pressing.synapse).count(), 0);
        let seen = pressing.seen();
        assert!(seen.pictures[0].layers.is_empty(), "nothing before it");
        assert_eq!(seen.pictures[1].layers.len(), 1);
        assert_eq!(pressing.bench.document.snarl.wires().count(), 2);
    }

    #[test]
    fn a_folded_groups_trigger_keeps_its_wire_at_the_groups_line() {
        let mut pressing = Pressing::new();
        let youtube = with_youtube(&mut pressing);
        let pin = trigger_pin(&pressing, youtube, "superchat.showing");
        let dragged = DraggedPiece {
            piece: crate::graph_view::piece(&pressing.bench.document.snarl, pin).unwrap(),
            label: "YouTubeSuperchatShowing".to_owned(),
            nib: Nib::Value(ValueType::Boolean),
        };
        let title = pressing.title();
        assert_eq!(pressing.bench.drop_at(dragged, title).refused, None);
        pressing.settle();
        let field = NameField::Piece(pin);
        let piece = Id::unique(("piece", pressing.bench.document.vizlet.id(), field));
        assert!(pressing.bench.context.read_response(piece).is_some());

        let graph = &mut pressing.bench.document.vizlet.graph;
        graph.plugin_mut(youtube).unwrap().toggle_group("superchat");
        pressing.settle();
        assert!(pressing.bench.context.read_response(piece).is_none());
        let snarl = &pressing.bench.document.snarl;
        assert!(snarl.wires().any(|(from, _)| from == pin), "still drawn");
        assert_eq!(pressing.names(), ["YouTubeSuperchatShowing"]);
    }

    #[test]
    fn a_triggers_piece_fits_beside_the_rows_of_the_narrowest_plugin_node() {
        let mut pressing = Pressing::new();
        let youtube = with_youtube(&mut pressing);
        let graph = &mut pressing.bench.document.vizlet.graph;
        let plugin = graph.plugin_mut(youtube).unwrap();
        for item in ["chat.showing", "superchat.showing", "membership.showing"] {
            // WHY: the widest there is.
            plugin.set_number(item, NonZeroU16::new(600).unwrap());
        }
        for group in ["chat", "superchat", "membership"] {
            if plugin.is_folded(group) {
                plugin.toggle_group(group);
            }
        }
        let narrowest = super::super::node_resize::smallest_width(Kind::Plugin, false);
        for width in [None, Some(narrowest)] {
            pressing.bench.set_width(youtube, width);
            pressing.settle();
            let frame = node_rect(
                &pressing.bench.context,
                &pressing.bench.document,
                Source::Node(youtube),
            );
            for group in ["chat", "superchat", "membership"] {
                let item = format!("{group}.showing");
                let pin = trigger_pin(&pressing, youtube, &item);
                let piece = pressing.bench.piece_rect(NameField::Piece(pin));
                let vizlet = pressing.bench.document.vizlet.id();
                let switch = super::super::plugin_node::switch_id(vizlet, youtube, group, &item);
                let switch = pressing.bench.context.read_response(switch).unwrap().rect;
                let switch = pressing.bench.document.view.to_screen() * switch;
                assert!(
                    switch.right() <= piece.left(),
                    "{item} at {width:?}: {switch:?} and {piece:?}"
                );
                assert!(piece.right() <= frame.right(), "{item} at {width:?}");
            }
            let place =
                super::super::plugin_node::rows_place(pressing.bench.document.vizlet.id(), youtube);
            for tier in ["1", "7"] {
                let square = super::super::plugin_node::pick_square(
                    place,
                    "superchat",
                    "superchat.showing",
                    tier,
                );
                let square = pressing.bench.context.read_response(square).unwrap().rect;
                let square = pressing.bench.document.view.to_screen() * square;
                assert!(frame.contains_rect(square), "tier {tier} at {width:?}");
            }
        }
    }

    #[test]
    fn buttons_let_go_on_an_engram_or_a_synapse_without_one_say_what_to_do() {
        let mut pressing = Pressing::new();
        let snarl = &pressing.bench.document.snarl;
        let mut nodes = snarl.node_ids();
        let (vizlet, _) = nodes
            .find(|(_, node)| node.source == Source::Vizlet)
            .unwrap();
        let to = InPinId {
            node: vizlet,
            input: 0,
        };
        let device = pressing.synapse;
        let piece = Piece::Buttons {
            device,
            group: None,
        };
        let edit = crate::graph_view::drop_edit(snarl, piece, to);
        assert!(matches!(edit, crate::graph_view::DropEdit::Refuse(_)));

        let object = pressing.synapse().objects()[0];
        let graph = &mut pressing.bench.document.vizlet.graph;
        graph.disconnect(Endpoint {
            node: pressing.synapse,
            port: Port::Pin(object),
        });
        pressing.settle();
        let title = pressing.title();
        let refused = pressing.drop_buttons(None, title).refused.unwrap();
        assert!(refused.contains("drop an Engram on it first"), "{refused}");
        assert!(pressing.names().is_empty());
    }

    #[test]
    fn it_also_goes_on_its_row_while_filled_only_hides_the_rest() {
        let mut pressing = Pressing::new();
        let graph = &mut pressing.bench.document.vizlet.graph;
        graph
            .set_rows_view(pressing.synapse, RowsView::Filled)
            .unwrap();
        pressing.settle();
        let title = pressing.title();
        let edits = pressing.drop_signal(SignalKind::Button, title);
        assert_eq!(edits.refused, None);
        assert_eq!(when_pressed::buttons_on(&pressing.synapse()).count(), 1);
    }

    #[test]
    fn an_axis_let_go_beside_the_rows_or_on_the_group_is_refused_and_told_where_to_go() {
        let mut pressing = Pressing::new();
        let title = pressing.title();
        let refused = pressing.drop_signal(SignalKind::Axis, title).refused;
        assert!(refused.unwrap().contains("rows"));

        let snarl = &pressing.bench.document.snarl;
        let of = Source::Node(pressing.synapse);
        let (node, shown) = snarl
            .node_ids()
            .find(|(_, node)| node.source == of)
            .unwrap();
        let row = pressing.bench.row_rect(pin(shown, node).unwrap()).center();
        let refused = pressing.drop_signal(SignalKind::Axis, row).refused;
        assert!(refused.unwrap().contains("Position X"));
        assert!(pressing.synapse().inputs().is_empty());
        let edits = pressing.drop_signal(SignalKind::Button, row);
        assert_eq!(edits.refused, None);
        assert_eq!(pressing.synapse().inputs().len(), 1);
    }

    #[test]
    fn an_outline_that_fills_and_glows_takes_a_drop_and_a_click() {
        let mut pressing = Pressing::with_button();
        pressing.click(Effect::LightUp);
        let graph = &pressing.bench.document.vizlet.graph;
        let glia = graph.glia_on(pressing.synapse).expect("one was added");
        let (glia, synapse) = (graph.node(glia).unwrap(), pressing.synapse);
        let synapse = graph.node(synapse).unwrap();
        assert!(glia.position.x + UNSEEN_NODE.x < synapse.position.x);
        let seen = pressing.seen();
        assert!(seen.pictures[0].soft.is_empty());
        assert!(seen.pictures[1].soft[0].1.glow.is_some());

        pressing.click(Effect::LightUp);
        assert_eq!(pressing.formula("OuterGlow"), None);
        assert!(pressing.formula("Fill").is_some(), "the other one stays");
        let graph = &pressing.bench.document.vizlet.graph;
        assert!(graph.glia_on(pressing.synapse).is_some());
    }

    #[test]
    fn every_button_turns_its_effect_on_and_the_glia_and_the_kinesis_do_not_overlap() {
        let mut pressing = Pressing::with_button();
        for effect in Effect::ALL.into_iter().skip(1) {
            pressing.click(effect);
        }
        for field in [
            "Fill",
            "Colour",
            "OuterGlow",
            "Opacity",
            "ScaleX",
            "Visible",
        ] {
            assert!(pressing.formula(field).is_some(), "{field}");
        }
        assert_eq!(pressing.synapse().inputs().len(), 1);
        let graph = &pressing.bench.document.vizlet.graph;
        let glia = graph.glia_on(pressing.synapse).unwrap();
        let kinesis = graph.kinesis_on(pressing.synapse).unwrap();
        let y = |node| graph.node(node).unwrap().position.y;
        assert!(y(kinesis) > y(glia) + 50.0);
    }

    #[test]
    fn what_grows_is_in_one_scale_in_both_pictures() {
        let mut pressing = Pressing::with_button();
        let small = pressing.seen().around;
        pressing.click(Effect::Grow);
        assert!(pressing.seen().around.width() > small.width() * 1.2);
        while pressing.to_draw.next().is_some() {}
        pressing.bench.document.synapse_ui.pictures.of.clear();
        pressing.bench.frame(Vec::new());
        let [one, other] = [(); 2].map(|()| pressing.to_draw.next().unwrap());
        assert_eq!(one.1, other.1);
        assert_ne!(one.0, other.0);
    }

    #[test]
    fn a_drawing_that_is_only_there_while_pressed_has_an_empty_picture_first() {
        let mut pressing = Pressing::with_button();
        pressing.click(Effect::Appear);
        let [released, pressed] = pressing.seen().pictures;
        let is_seen = |picture: &Picture| picture.layers.iter().any(|layer| layer.opacity > 0.0);
        assert!(!is_seen(&released) && is_seen(&pressed));
    }

    #[test]
    fn an_idle_graph_draws_no_picture_and_a_change_draws_only_what_looks_different() {
        let mut pressing = Pressing::with_button();
        assert!(pressing.draw_all() >= 2);
        let worked_out = pressing.worked_out();
        for _ in 0..10 {
            pressing.bench.frame(Vec::new());
        }
        assert_eq!(pressing.worked_out(), worked_out);
        assert_eq!(pressing.draw_all(), 0);

        pressing.settle();
        assert_eq!(pressing.worked_out(), worked_out + 1);
        assert_eq!(pressing.draw_all(), 0, "it looks the same");
    }

    #[test]
    fn out_of_view_folded_or_collapsed_nothing_is_worked_out() {
        let hide: [fn(&mut Pressing); 3] = [
            |pressing| pressing.toggle(Section::WhenPressed),
            |pressing| pressing.toggle(Section::Node),
            |pressing| {
                let far = GraphPosition { x: 5000.0, y: 0.0 };
                let graph = &mut pressing.bench.document.vizlet.graph;
                graph.move_node(pressing.synapse, far).unwrap();
            },
        ];
        for (at, hide) in hide.into_iter().enumerate() {
            let mut pressing = Pressing::with_button();
            hide(&mut pressing);
            pressing.bench.frame(Vec::new());
            let worked_out = pressing.worked_out();
            pressing.settle();
            assert_eq!(pressing.worked_out(), worked_out, "way {at}");
        }
    }

    #[test]
    fn a_copy_of_the_synapse_has_the_button_and_its_effects_too() {
        let mut pressing = Pressing::with_button();
        let library = &mut pressing.bench.library;
        let (_, copies) = (pressing.bench.document).duplicate(&[pressing.synapse], library);
        let graph = &pressing.bench.document.vizlet.graph;
        let copy = synapse_at(graph, &pressing.bench.library, copies[0].1).unwrap();
        assert!(when_pressed::is_filled(&copy, "Fill"));
        let button = Port::Pin(when_pressed::buttons_on(&copy).next().unwrap().id());
        let mut wires = graph.wires().iter();
        assert!(wires.any(|wire| wire.to.node == copies[0].1 && wire.to.port == button));
    }

    #[test]
    fn the_pictures_of_a_removed_synapse_go_when_another_gets_some() {
        let mut pressing = Pressing::with_button();
        let library = &mut pressing.bench.library;
        let (_, copies) = (pressing.bench.document).duplicate(&[pressing.synapse], library);
        let graph = &mut pressing.bench.document.vizlet.graph;
        graph.remove_node(pressing.synapse).unwrap();
        let at = GraphPosition {
            x: -100.0,
            y: -400.0,
        };
        graph.move_node(copies[0].1, at).unwrap();
        pressing.settle();
        let of = &pressing.bench.document.synapse_ui.pictures.of;
        assert_eq!(of.keys().collect::<Vec<_>>(), [&copies[0].1]);
    }

    /// How long the pictures of 24 Synapses take to work out after a change, which is what every frame of a
    /// number being dragged costs: `cargo test --release -- --ignored --nocapture pictures_of_24`.
    #[test]
    #[ignore = "measures, and prints"]
    fn pictures_of_24_synapses() {
        let mut pressing = Pressing::with_button();
        for effect in [Effect::LightUp, Effect::Grow] {
            pressing.click(effect);
        }
        let library = &mut pressing.bench.library;
        for _ in 0..23 {
            (pressing.bench.document).duplicate(&[pressing.synapse, pressing.engram], library);
        }
        let kinds = pressing.bench.document.vizlet.graph.nodes().iter();
        let synapses = kinds.filter(|node| matches!(node.kind, NodeKind::Synapse(_)));
        assert_eq!(synapses.count(), 24);
        let mut times: Vec<f64> = (0..50)
            .map(|_| {
                let start = Instant::now();
                for _ in 0..24 {
                    pressing.seen();
                }
                start.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!(
            "24 pairs: {:.2} ms in the middle, {:.2} ms at worst",
            times[25], times[49]
        );
    }
}
