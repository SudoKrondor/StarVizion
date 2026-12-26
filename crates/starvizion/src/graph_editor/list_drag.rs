//! Dragging the lines of a list into order (D74): the drawings on a NeuroNode and the NeuroNodes on
//! the Vizlet node, the top one in front. The list, and with it the picture, follows the pointer.
//! A line dragged off its node is pulled off, to be dropped somewhere else, as any plugged piece.

use eframe::egui::{self, CursorIcon, Rect, Response, Stroke, StrokeKind, Ui};
use egui_snarl::{InPin, Snarl};
use starvizion_model::{Endpoint, NodeId, Port, Wire};

use super::{DraggedPiece, Viewer};
use crate::graph_view::{self, GraphNode, Piece, Source};
use crate::theme;

/// How far off its node, in graph points, a line is still being put in order, so one dragged a
/// little past the top or the bottom is not pulled off.
const SLACK: f32 = 12.0;

/// A line being dragged, and the node whose list it is on.
pub(super) struct ListDrag {
    list: Source,
    line: DraggedPiece,
}

impl Viewer<'_> {
    /// Takes note of the line `pin`, drawn as `body`: where it is, and whether a drag of it
    /// starts.
    pub(super) fn list_line(
        &mut self,
        ui: &Ui,
        snarl: &Snarl<GraphNode>,
        pin: &InPin,
        body: &Response,
    ) {
        let list = snarl[pin.id.node].source;
        let Some((&from, piece)) = pin
            .remotes
            .first()
            .and_then(|from| Some((from, graph_view::piece(snarl, *from)?)))
        else {
            return;
        };
        if body.drag_started() {
            let output = &snarl[from.node].outputs[from.output];
            *self.list_drag = Some(ListDrag {
                list,
                line: DraggedPiece {
                    piece,
                    label: output.label.clone(),
                    nib: output.nib,
                },
            });
        }
        let Some(drag) = self.list_drag.as_ref().filter(|drag| drag.list == list) else {
            return;
        };
        self.lines.push((piece, body.rect));
        if drag.line.piece == piece {
            let stroke = Stroke::new(2.0, theme::palette(ui.ctx()).selected);
            ui.painter()
                .rect_stroke(body.rect, 4.0, stroke, StrokeKind::Outside);
        }
    }

    /// Moves the line being dragged to where the pointer is, once every line of its list has been
    /// drawn; `rect` is the frame of the node `source`, in graph space.
    pub(super) fn drag_line(&mut self, ui: &Ui, source: Source, rect: Rect) {
        let Some(drag) = self.list_drag.take_if(|drag| drag.list == source) else {
            return;
        };
        let lines = std::mem::take(&mut self.lines);
        let (held, pointer) =
            ui.input(|input| (input.pointer.primary_down(), input.pointer.interact_pos()));
        let Some(pointer) = pointer.map(|pos| self.to_screen.inverse() * pos) else {
            return;
        };
        let piece = drag.line.piece;
        if !rect.expand(SLACK).contains(pointer) {
            if held {
                self.pull_line_off(source, piece);
                egui::DragAndDrop::set_payload(ui.ctx(), drag.line);
                ui.ctx().request_repaint();
            }
            return;
        }
        let above = lines
            .iter()
            .filter(|(line, rect)| *line != piece && rect.center().y <= pointer.y)
            .count();
        if self.move_line(source, piece, above) {
            self.edits.graph_changed = true;
            ui.ctx().request_repaint();
        }
        if held {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            *self.list_drag = Some(drag);
        }
    }

    /// Puts the line `piece` of the list on `source` at place `to`. Returns whether it moved.
    fn move_line(&mut self, source: Source, piece: Piece, to: usize) -> bool {
        match (source, piece) {
            (Source::Node(node), Piece::Output(from)) => self.graph.move_drawing(node, from, to),
            (Source::Vizlet, Piece::Layer(layer)) => self.move_layer(layer, to),
            _ => false,
        }
    }

    fn move_layer(&mut self, layer: NodeId, to: usize) -> bool {
        let layers = self.graph.layers();
        let Some(old) = layers.iter().position(|&other| other == layer) else {
            return false;
        };
        if old == to {
            return false;
        }
        // WHY: `place_layer` counts places with the layer still in its old one.
        let at = if old < to { to + 1 } else { to };
        graph_view::place_layer(self.graph, layer, at, self.library)
            .expect("a line of the Vizlet's list is one of its layers");
        true
    }

    fn pull_line_off(&mut self, source: Source, piece: Piece) {
        match (source, piece) {
            (Source::Node(node), Piece::Output(from)) => {
                let to = Endpoint {
                    node,
                    port: Port::Fixed,
                };
                self.graph.unplug(Wire { from, to });
            }
            (Source::Vizlet, Piece::Layer(layer)) => {
                let layers = self.graph.layers().iter().copied();
                let rest = layers.filter(|&other| other != layer).collect();
                self.graph
                    .set_layers(rest, self.library)
                    .expect("the layers left were layers before");
            }
            _ => return,
        }
        self.edits.graph_changed = true;
    }
}
