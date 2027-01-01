//! The receptor of an axis let go on "drop here to attach" of a Synapse, and the list on it of what the axis does
//! (D112).

use eframe::egui::{self, Button, ComboBox, Response, RichText, Ui};
use starvizion_model::{Endpoint, NodeId, Section};

use super::{Edits, Viewer, synapse_at};
use crate::axis_receptor::{self, Movement};
use crate::synapse_rows::{self, NodeOf, PropertyRow};

/// How wide the list is on the row.
pub(super) const LIST_WIDTH: f32 = 84.0;

impl Viewer<'_> {
    /// Gives the axis at `from`, called `label`, a receptor on the Synapse at `model`: the row of the first movement
    /// that is free, with a Kinesis if there is none, in an open group.
    pub(super) fn attach_axis(&mut self, model: NodeId, from: Endpoint, label: &str) -> Edits {
        let movement = match axis_receptor::first_free(self.graph, self.library, model) {
            Ok(movement) => movement,
            Err(reason) => return Edits::refused(reason),
        };
        let mut edits = self.add_missing(model, Some(NodeOf::Kinesis));
        let on = (model, movement);
        match axis_receptor::plug(self.graph, self.library, on, from, label) {
            Ok(items) => {
                edits.graph_changed = true;
                edits.keep_newest(items);
            }
            Err(reason) => edits.merge(Edits::refused(reason)),
        }
        let node = self.graph.node(model);
        if node.is_some_and(|node| node.folded.contains(&Section::KinesisRows)) {
            let opened = self.graph.toggle_section(model, Section::KinesisRows);
            edits.merge(Edits::from_result(opened));
        }
        edits
    }

    /// What the axis on `row` of the Synapse at `model` does, if that can be picked there.
    pub(super) fn movement_of(&self, model: NodeId, row: &PropertyRow) -> Option<Movement> {
        let synapse = synapse_at(self.graph, self.library, model)?;
        axis_receptor::movement_of(synapse, row)
    }

    /// The list of what an axis can do, on the row where it does `now`. Another one picked moves it there.
    pub(super) fn movement_list(&mut self, ui: &mut Ui, model: NodeId, now: Movement) -> Response {
        let mut wanted = now;
        let shown = ComboBox::from_id_salt(self.row_id("row_movement", model, now.field()))
            .selected_text(RichText::new(now.label()).small())
            .width(LIST_WIDTH)
            .show_ui(ui, |ui| {
                for movement in Movement::ALL {
                    let reason = (movement != now)
                        .then(|| axis_receptor::refusal(self.graph, self.library, model, movement))
                        .flatten();
                    let words = match movement {
                        Movement::Turn => movement.label().to_owned(),
                        _ => {
                            let property = synapse_rows::label(movement.field());
                            format!("{} ({property})", movement.label())
                        }
                    };
                    let button = Button::selectable(movement == now, words);
                    let picked = ui.add_enabled(reason.is_none(), button);
                    if picked.clicked() {
                        wanted = movement;
                    }
                    if let Some(reason) = reason {
                        picked.on_disabled_hover_text(reason);
                    }
                }
            });
        if wanted != now {
            let edits = self.change_movement(model, (now, wanted));
            self.edits.merge(edits);
            // WHY: this frame still shows the axis on the row it was on.
            ui.ctx().request_repaint();
        }
        shown
            .response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    fn change_movement(&mut self, model: NodeId, change: (Movement, Movement)) -> Edits {
        match axis_receptor::change(self.graph, self.library, model, change) {
            Ok(items) => Edits {
                graph_changed: true,
                items,
                ..Edits::default()
            },
            Err(reason) => Edits::refused(reason),
        }
    }
}

#[cfg(test)]
mod tests {
    use starvizion_model::RowsView;

    use super::super::tests::{
        Bench, a_synapse_and, piece_of, row, signal_wires_into, synapse, words_at, zone_in_view,
    };
    use super::super::{DraggedPiece, NewNode};
    use super::*;

    /// A Synapse with an Engram and no Kinesis, as a user has who made only those two.
    fn with_an_engram() -> (Bench, NodeId) {
        let (mut bench, node, added) = a_synapse_and(&[NewNode::Engram]);
        let engram = piece_of(&bench, added[0]);
        assert_eq!(attach(&mut bench, node, engram).refused, None);
        assert_eq!(bench.document.vizlet.graph.kinesis_on(node), None);
        (bench, node)
    }

    fn attach(bench: &mut Bench, node: NodeId, piece: DraggedPiece) -> Edits {
        let zone = zone_in_view(bench, node).center();
        bench.drop_at(piece, zone)
    }

    fn attach_axis(bench: &mut Bench, node: NodeId, number: u16) -> Edits {
        let mut axis = bench.axis(number);
        // WHY: the bench calls every axis the same.
        axis.label = format!("Axis{number}");
        attach(bench, node, axis)
    }

    fn formula(bench: &Bench, node: NodeId, movement: Movement) -> Option<&str> {
        synapse(bench, node).slots.formula(movement.field())
    }

    /// Opens the list of the axis that does `now`, and clicks the line that says `words`.
    fn pick(bench: &mut Bench, node: NodeId, now: Movement, words: &str) {
        zone_in_view(bench, node);
        let list = words_at(bench, now.label()).expect("the list is on the row");
        bench.click_screen(list);
        let line = words_at(bench, words).expect("the list is open");
        bench.click_screen(line);
        for _ in 0..3 {
            bench.frame(Vec::new());
        }
    }

    #[test]
    fn an_axis_on_the_drop_zone_gets_a_receptor_that_moves_the_drawing_without_a_kinesis() {
        let (mut bench, node) = with_an_engram();
        assert_eq!(attach_axis(&mut bench, node, 1).refused, None);

        assert_eq!(formula(&bench, node, Movement::LeftRight), Some("Axis1"));
        assert_eq!(signal_wires_into(&bench, node), 1);
        assert!(bench.document.vizlet.graph.kinesis_on(node).is_some());
        zone_in_view(&mut bench, node);
        assert!(words_at(&mut bench, "Left/right").is_some());
    }

    #[test]
    fn each_further_axis_gets_the_next_movement_and_a_fourth_is_refused() {
        let (mut bench, node) = with_an_engram();
        for number in [1, 2, 3] {
            assert_eq!(attach_axis(&mut bench, node, number).refused, None);
        }
        for movement in Movement::ALL {
            assert!(formula(&bench, node, movement).is_some(), "{movement:?}");
        }
        let refused = attach_axis(&mut bench, node, 4).refused;
        assert!(refused.unwrap().contains("all in use"));
        assert_eq!(signal_wires_into(&bench, node), 3);
    }

    #[test]
    fn without_an_engram_an_axis_is_refused_and_adds_no_kinesis() {
        let (mut bench, node, _) = a_synapse_and(&[]);
        let refused = attach_axis(&mut bench, node, 1).refused;
        assert!(refused.unwrap().contains("drop an Engram on it first"));
        assert_eq!(bench.document.vizlet.graph.kinesis_on(node), None);
    }

    #[test]
    fn a_folded_group_opens_and_a_row_in_use_is_passed_over() {
        let (mut bench, node) = with_an_engram();
        attach_axis(&mut bench, node, 1);
        let mut typed = synapse(&bench, node).clone();
        typed.slots.set_formula("PositionY", Some("sin(time)"));
        bench.library.insert_synapse(typed);
        let graph = &mut bench.document.vizlet.graph;
        graph.toggle_section(node, Section::KinesisRows).unwrap();
        graph.set_rows_view(node, RowsView::Filled).unwrap();

        assert_eq!(attach_axis(&mut bench, node, 2).refused, None);
        let shown = bench.document.vizlet.graph.node(node).unwrap();
        assert!(!shown.folded.contains(&Section::KinesisRows));
        assert_eq!(formula(&bench, node, Movement::UpDown), Some("sin(time)"));
        assert!(formula(&bench, node, Movement::Turn).is_some());
    }

    #[test]
    fn the_list_moves_an_axis_to_what_was_picked() {
        let (mut bench, node) = with_an_engram();
        attach_axis(&mut bench, node, 1);

        pick(&mut bench, node, Movement::LeftRight, "Rotation");
        assert_eq!(formula(&bench, node, Movement::LeftRight), None);
        let turns = "kinesis.Rotation + Axis1 * 90";
        assert_eq!(formula(&bench, node, Movement::Turn), Some(turns));

        pick(&mut bench, node, Movement::Turn, "Up/down (Position Y)");
        assert_eq!(formula(&bench, node, Movement::Turn), None);
        assert_eq!(formula(&bench, node, Movement::UpDown), Some("Axis1"));
        assert_eq!(signal_wires_into(&bench, node), 1);
    }

    #[test]
    fn two_axes_change_places_and_a_formula_of_the_users_stays() {
        let (mut bench, node) = with_an_engram();
        attach_axis(&mut bench, node, 1);
        attach_axis(&mut bench, node, 2);
        let names = |bench: &Bench| {
            [Movement::LeftRight, Movement::UpDown]
                .map(|movement| formula(bench, node, movement).unwrap().to_owned())
        };
        let [first, second] = names(&bench);
        assert_ne!(first, second);
        pick(
            &mut bench,
            node,
            Movement::LeftRight,
            "Up/down (Position Y)",
        );
        assert_eq!(names(&bench), [second.clone(), first.clone()]);

        let mut typed = synapse(&bench, node).clone();
        let own = format!("{first} / 2");
        typed.slots.set_formula("PositionY", Some(&own));
        bench.library.insert_synapse(typed);
        pick(
            &mut bench,
            node,
            Movement::LeftRight,
            "Up/down (Position Y)",
        );
        assert_eq!(names(&bench), [second, own]);
    }

    #[test]
    fn the_list_and_the_name_of_the_axis_are_on_the_row_in_full() {
        let (mut bench, node) = with_an_engram();
        for number in [1, 2, 3] {
            attach_axis(&mut bench, node, number);
        }
        zone_in_view(&mut bench, node);
        for movement in Movement::ALL {
            let line = bench.row_rect(row(&bench, node, movement.field()));
            let name = synapse(&bench, node).slots.row(movement.field()).next();
            let input = name.expect("an axis is on it").input;
            let inputs = synapse(&bench, node).inputs();
            let axis = inputs.iter().find(|of| of.id() == input).unwrap();
            let axis = axis.name.clone();
            let (_, output) = bench.frame_as(Vec::new(), |_| {});
            let is_in_full = |words: &str| {
                output.shapes.iter().any(|shape| match &shape.shape {
                    egui::Shape::Text(text) => {
                        text.galley.text() == words
                            && !text.galley.elided
                            && line.contains_rect(text.visual_bounding_rect())
                    }
                    _ => false,
                })
            };
            assert!(is_in_full(movement.label()), "{movement:?}");
            assert!(is_in_full(&axis), "{axis} on {movement:?}");
        }
    }
}
