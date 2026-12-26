//! The Problems drawer: what needs fixing in the Vizlets switched on, and quietly which of their
//! devices are unplugged. "Show in graph" goes to the node a line is about
//! (`docs/ui-layout.md`, Bottom Bar).

use eframe::egui::{self, Ui};
use starvizion_model::{NodeId, VizletId};

use crate::runtime::Problem;
use crate::unplugged::UnpluggedDevice;

/// Where "Show in graph" goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InGraph {
    pub vizlet: VizletId,
    /// `None` if it is about the whole graph, or a node that is not on it.
    pub node: Option<NodeId>,
}

/// The lines of the drawer. Returns where to go if "Show in graph" was clicked on one.
pub fn show(ui: &mut Ui, problems: &[Problem], unplugged: &[UnpluggedDevice]) -> Option<InGraph> {
    if problems.is_empty() && unplugged.is_empty() {
        ui.weak("Nothing needs fixing in the Vizlets that are on.");
        return None;
    }
    let mut go_to = None;
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            for problem in problems {
                ui.horizontal_wrapped(|ui| {
                    go_to = go_to.or(problem_line(ui, problem));
                });
            }
            for device in unplugged {
                ui.horizontal_wrapped(|ui| {
                    go_to = go_to.or(unplugged_line(ui, device));
                });
            }
        });
    go_to
}

fn problem_line(ui: &mut Ui, problem: &Problem) -> Option<InGraph> {
    ui.strong(match &problem.synapse {
        Some(synapse) => format!("{} ▶ {synapse}", problem.vizlet),
        None => problem.vizlet.clone(),
    });
    ui.colored_label(ui.visuals().error_fg_color, &problem.message);
    problem.place.filter(|_| show_in_graph(ui))
}

fn unplugged_line(ui: &mut Ui, unplugged: &UnpluggedDevice) -> Option<InGraph> {
    ui.strong(&unplugged.device);
    ui.weak("unplugged, used by");
    let mut go_to = None;
    for (vizlet, place) in &unplugged.vizlets {
        ui.weak(vizlet);
        if show_in_graph(ui) {
            go_to = Some(*place);
        }
    }
    go_to
}

fn show_in_graph(ui: &mut Ui) -> bool {
    ui.small_button("Show in graph").clicked()
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, vec2};

    use super::*;

    fn frame(
        context: &egui::Context,
        events: Vec<Event>,
        lines: (&[Problem], &[UnpluggedDevice]),
    ) -> (Option<InGraph>, Vec<Rect>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 400.0))),
            events,
            ..RawInput::default()
        };
        let mut go_to = None;
        let mut output = context.run_ui(input, |ui| go_to = show(ui, lines.0, lines.1));
        output.textures_delta.clear();
        let buttons = output.shapes.iter().filter_map(|shape| match &shape.shape {
            Shape::Text(text) if text.galley.text() == "Show in graph" => {
                Some(text.visual_bounding_rect())
            }
            _ => None,
        });
        (go_to, buttons.collect())
    }

    #[test]
    fn each_button_goes_to_its_own_place_and_a_line_without_one_has_none() {
        let place = || InGraph {
            vizlet: VizletId::generate(),
            node: None,
        };
        let problem = |place| Problem {
            vizlet: "Panel".to_owned(),
            synapse: None,
            message: "broken".to_owned(),
            place,
        };
        let places = [place(), place(), place()];
        let problems = [problem(None), problem(Some(places[0]))];
        let unplugged = [UnpluggedDevice {
            device: "Stick".to_owned(),
            vizlets: vec![("A".to_owned(), places[1]), ("B".to_owned(), places[2])],
        }];
        let context = egui::Context::default();
        let lines = (problems.as_slice(), unplugged.as_slice());
        frame(&context, Vec::new(), lines);
        let (_, buttons) = frame(&context, Vec::new(), lines);
        assert_eq!(buttons.len(), places.len());

        for (button, place) in buttons.iter().zip(places) {
            let pos = button.center();
            frame(&context, vec![Event::PointerMoved(pos)], lines);
            let [_, clicked] = [true, false].map(|pressed| {
                let event = Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                frame(&context, vec![event], lines).0
            });
            assert_eq!(clicked, Some(place));
        }
    }
}
