//! Dragging the drawings on the Vizlet node's list into order (D74, D109), the top one in front. The list, and with it
//! the picture, follows the pointer. A line dragged off the node is pulled off, to be dropped somewhere else, as any plugged piece.

use eframe::egui::{self, CursorIcon, Rect, Response, Stroke, StrokeKind, Ui};
use egui_snarl::{InPin, Snarl};
use starvizion_model::Endpoint;

use super::{DraggedPiece, Viewer};
use crate::graph_view::{self, GraphNode, Piece, Source};
use crate::theme;

/// How far off its node, in graph points, a line is still being put in order, so one dragged a
/// little past the top or the bottom is not pulled off.
const SLACK: f32 = 12.0;

/// A line being dragged.
pub(super) struct ListDrag {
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
                line: DraggedPiece {
                    piece,
                    label: output.label.clone(),
                    nib: output.nib,
                },
            });
        }
        let Some(drag) = self.list_drag.as_ref() else {
            return;
        };
        self.lines.push((piece, body.rect));
        if drag.line.piece == piece {
            let stroke = Stroke::new(2.0, theme::palette(ui.ctx()).selected);
            ui.painter()
                .rect_stroke(body.rect, 4.0, stroke, StrokeKind::Outside);
        }
    }

    /// Moves the line being dragged to where the pointer is, once every line has been drawn: when `source` is the
    /// Vizlet node, whose frame is `rect`, in graph space.
    pub(super) fn drag_line(&mut self, ui: &Ui, source: Source, rect: Rect) {
        let Some(drag) = self.list_drag.take_if(|_| source == Source::Vizlet) else {
            return;
        };
        let lines = std::mem::take(&mut self.lines);
        let (held, pointer) =
            ui.input(|input| (input.pointer.primary_down(), input.pointer.interact_pos()));
        let Some(pointer) = pointer.map(|pos| self.to_screen.inverse() * pos) else {
            return;
        };
        let piece = drag.line.piece;
        let Piece::Output(Endpoint { node, .. }) = piece else {
            return;
        };
        if !rect.expand(SLACK).contains(pointer) {
            if held {
                self.edits.graph_changed |= self.graph.remove_layer(node);
                egui::DragAndDrop::set_payload(ui.ctx(), drag.line);
                ui.ctx().request_repaint();
            }
            return;
        }
        let above = lines
            .iter()
            .filter(|(line, rect)| *line != piece && rect.center().y <= pointer.y)
            .count();
        if self.graph.move_layer(node, above) {
            self.edits.graph_changed = true;
            ui.ctx().request_repaint();
        }
        if held {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            *self.list_drag = Some(drag);
        }
    }
}
