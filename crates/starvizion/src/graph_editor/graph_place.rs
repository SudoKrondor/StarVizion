//! Where a graph's view is, and how it is moved: the zoom, Fit all, the scroll bars, and the
//! first fit (D61; `docs/ui-layout.md`, The 0.5 Layout). egui-snarl moves the view with the
//! mouse; everything else is here. Nothing moves it but the user, a fit, and going to a node with "Show in
//! graph" or Ctrl+F.

use eframe::egui::{self, Id, Rect, Response, Sense, Ui, Vec2, emath::TSTransform, pos2, vec2};
use serde::{Deserialize, Serialize};

/// How far a graph zooms out and in (D35).
pub const MIN_ZOOM: f32 = 0.2;
pub const MAX_ZOOM: f32 = 1.5;
/// Fitting a graph into view never makes it larger than it is.
const MAX_FITTED: f32 = 1.0;
/// How far − and + go: to the next whole step.
const ZOOM_STEP: f32 = 0.1;
/// What the picker offers, in percent, as in the mockup.
const PICKS: [u8; 7] = [20, 35, 50, 75, 100, 125, 150];
/// The space left around the nodes, on screen.
const MARGIN: f32 = 12.0;
/// How thick a scroll bar is, and the space kept for it.
const BAR: f32 = 10.0;
/// The shortest a scroll bar's handle gets.
const SMALLEST_HANDLE: f32 = 24.0;
/// How far, on screen, a node may reach out of view before a scroll bar shows.
const SLACK: f32 = 2.0;
/// How the mouse moves the graph (Alan, 2026-12-24).
const WHEEL: &str = "The mouse wheel moves the graph. Ctrl + wheel zooms.";

/// Which part of a graph is in view.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Place {
    zoom: f32,
    /// Where the graph's 0, 0 is, on screen from the graph area's top left corner.
    x: f32,
    y: f32,
    /// The size of the graph area it was fitted into. `None` once the user zoomed or moved it.
    fitted_in: Option<(f32, f32)>,
}

impl Default for Place {
    fn default() -> Place {
        Place {
            zoom: MAX_FITTED,
            x: 0.0,
            y: 0.0,
            fitted_in: None,
        }
    }
}

impl Place {
    /// At 100%, the graph's 0, 0 at `at` from the area's top left corner.
    #[cfg(test)]
    pub fn full_size(at: Vec2) -> Place {
        Place {
            x: at.x,
            y: at.y,
            ..Place::default()
        }
    }

    /// The same at `zoom`.
    #[cfg(test)]
    pub fn at_zoom(at: Vec2, zoom: f32) -> Place {
        Place {
            zoom,
            ..Place::full_size(at)
        }
    }

    /// Graph space to screen, for a graph drawn in `area`.
    fn to_screen(self, area: Rect) -> TSTransform {
        TSTransform::new(area.min.to_vec2() + vec2(self.x, self.y), self.zoom)
    }

    /// The place the user moved the graph to.
    fn moved(to_screen: TSTransform, area: Rect) -> Place {
        let at = to_screen.translation - area.min.to_vec2();
        Place {
            zoom: to_screen.scaling,
            x: at.x,
            y: at.y,
            fitted_in: None,
        }
    }

    /// `nodes`, a rectangle in graph space, in the middle of a graph area of `size`.
    fn fitted(nodes: Rect, size: Vec2) -> Place {
        let room = (size - Vec2::splat(2.0 * MARGIN)).max(Vec2::splat(1.0));
        let zoom = (room / nodes.size().max(Vec2::splat(1.0)))
            .min_elem()
            .clamp(MIN_ZOOM, MAX_FITTED);
        let at = size / 2.0 - nodes.center().to_vec2() * zoom;
        Place {
            zoom,
            x: at.x,
            y: at.y,
            fitted_in: Some((size.x, size.y)),
        }
    }

    /// At the same zoom, with `node`, a rectangle in graph space, in the middle of a graph area of
    /// `size`. Along a side where it does not fit, its top or left end is in view.
    fn around(self, node: Rect, size: Vec2) -> Place {
        let at = |axis: usize| {
            if node.size()[axis] * self.zoom + 2.0 * MARGIN > size[axis] {
                MARGIN - node.min[axis] * self.zoom
            } else {
                size[axis] / 2.0 - node.center()[axis] * self.zoom
            }
        };
        Place {
            x: at(0),
            y: at(1),
            fitted_in: None,
            ..self
        }
    }

    /// Zoomed to `zoom` around the middle of a graph area of `size`.
    fn zoomed(self, zoom: f32, size: Vec2) -> Place {
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let middle = size / 2.0;
        let at = middle - (middle - vec2(self.x, self.y)) * (zoom / self.zoom);
        Place {
            zoom,
            x: at.x,
            y: at.y,
            fitted_in: None,
        }
    }

    /// Moved by `by`, on screen.
    fn panned(self, by: Vec2) -> Place {
        Place {
            x: self.x + by.x,
            y: self.y + by.y,
            fitted_in: None,
            ..self
        }
    }

    /// Whether every number in it can be used: a file can hold anything.
    fn is_usable(self) -> bool {
        // WHY: egui-snarl's own rounding can leave a zoom a hair past an end.
        let zooms = MIN_ZOOM - 0.001..=MAX_ZOOM + 0.001;
        self.x.is_finite() && self.y.is_finite() && zooms.contains(&self.zoom)
    }

    /// Whether it was fitted into an area of another size than `size`.
    fn fits_another_size(self, size: Vec2) -> bool {
        self.fitted_in
            .is_some_and(|(x, y)| (x - size.x).abs() > 1.0 || (y - size.y).abs() > 1.0)
    }
}

/// The view of one open graph.
#[derive(Debug)]
pub struct GraphView {
    place: Place,
    /// It is to be fitted once the nodes' sizes are known.
    to_fit: bool,
    /// The nodes and the area as last drawn, and where egui-snarl was told to draw.
    nodes: Rect,
    area: Rect,
    drawn: Option<TSTransform>,
}

impl GraphView {
    /// The view of a graph just opened: at the place it was left, or fitted if it was never open.
    pub fn new(left_at: Option<Place>) -> GraphView {
        let left_at = left_at.filter(|place| place.is_usable());
        GraphView {
            place: left_at.unwrap_or_default(),
            to_fit: left_at.is_none(),
            nodes: Rect::NOTHING,
            area: Rect::NOTHING,
            drawn: None,
        }
    }

    /// The place to come back to. `None` while it is still to be fitted.
    pub fn place(&self) -> Option<Place> {
        (!self.to_fit).then_some(self.place)
    }

    /// Where the graph was last drawn, on screen.
    pub fn area(&self) -> Rect {
        self.area
    }

    /// Graph space to screen, as last drawn.
    pub fn to_screen(&self) -> TSTransform {
        self.drawn.unwrap_or_default()
    }

    /// Where the graph is drawn in `area` now. `at` is where egui-snarl has it: where it was told
    /// to last, but for what the mouse did since.
    pub fn draw_at(&mut self, at: TSTransform, area: Rect) -> TSTransform {
        if self.drawn.is_some_and(|drawn| drawn != at) {
            self.place = Place::moved(at, self.area);
            self.to_fit = false;
        }
        self.area = area;
        let to_screen = self.place.to_screen(area);
        self.drawn = Some(to_screen);
        to_screen
    }

    /// Takes in where the nodes were drawn, in graph space, and fits them into view if that is
    /// due: on the first showing, and while the user has not moved a fitted view, whenever the
    /// graph area has another size. Returns whether the graph must be drawn again.
    pub fn nodes_drawn(&mut self, nodes: Rect) -> bool {
        // WHY: egui-snarl learns how big a node is by drawing it, so the first sizes are wrong.
        let settled = self.nodes == nodes;
        self.nodes = nodes;
        self.to_fit |= self.place.fits_another_size(self.area.size());
        if !self.to_fit || !nodes.is_finite() || !self.area.is_positive() {
            return false;
        }
        self.place = Place::fitted(nodes, self.area.size());
        self.to_fit = !settled;
        true
    }

    fn go_to(&mut self, place: Place) {
        self.place = place;
        self.to_fit = false;
    }

    /// Brings every node into view, or as many as the smallest zoom can.
    pub fn fit_all(&mut self) {
        if self.nodes.is_finite() {
            self.go_to(Place::fitted(self.nodes, self.area.size()));
        }
    }

    /// Moves `node`, a rectangle in graph space, into view if a part of it is not. The zoom stays.
    pub fn bring_into_view(&mut self, node: Rect) {
        let on_screen = self.place.to_screen(self.area) * node;
        if !self.area.contains_rect(on_screen) {
            self.go_to(self.place.around(node, self.area.size()));
        }
    }

    /// The scroll bars and the zoom, around the graph area `frame` left for them.
    pub fn controls(&mut self, ui: &mut Ui, id: Id, frame: &Frame) {
        let before = self.place;
        let builder = egui::UiBuilder::new()
            .id_salt("zoom")
            .max_rect(frame.bottom)
            .layout(egui::Layout::right_to_left(egui::Align::Center));
        let mut row = ui.new_child(builder);
        self.zoom_controls(&mut row, id);
        let across = Rect::from_min_max(
            pos2(frame.bottom.left(), frame.bottom.center().y - BAR / 2.0),
            pos2(
                (row.min_rect().left() - MARGIN).max(frame.bottom.left()),
                frame.bottom.center().y + BAR / 2.0,
            ),
        );
        for (axis, track) in [(0, across), (1, frame.right)] {
            let bar = ScrollBar::new(self.nodes, self.drawn.unwrap_or_default(), self.area, axis);
            let Some(bar) = bar else {
                continue;
            };
            let moved = bar.show(ui, id.with(("scroll", axis)), track, axis);
            if moved != 0.0 {
                let mut by = Vec2::ZERO;
                by[axis] = -moved;
                self.go_to(self.place.panned(by));
            }
        }
        if self.place != before {
            // WHY: the graph is drawn by now; it shows where it was moved to on the next pass.
            ui.ctx().request_repaint();
        }
    }

    /// Fit all, +, the picker and −, from the right.
    fn zoom_controls(&mut self, ui: &mut Ui, id: Id) {
        let size = self.area.size();
        let fit = ui.button("Fit all");
        if fit
            .on_hover_text("Brings the whole graph into view")
            .clicked()
        {
            self.fit_all();
        }
        let hint =
            |response: Response, does: &str| response.on_hover_text(format!("{does}{WHEEL}"));
        let zoom = self.place.zoom;
        let nearly_a_step = 0.01;
        if hint(ui.button("+"), "Zooms in. ").clicked() {
            let steps = (zoom / ZOOM_STEP + nearly_a_step).floor() + 1.0;
            self.go_to(self.place.zoomed(steps * ZOOM_STEP, size));
        }
        let mut picked = None;
        let picker = egui::ComboBox::from_id_salt(id.with("zoom"))
            .width(64.0)
            .selected_text(format!("{:.0}%", zoom * 100.0))
            .show_ui(ui, |ui| {
                for percent in PICKS {
                    let level = f32::from(percent) / 100.0;
                    let here = (zoom - level).abs() < 0.005;
                    if ui.selectable_label(here, format!("{percent}%")).clicked() {
                        picked = Some(level);
                    }
                }
            });
        hint(picker.response, "");
        if let Some(level) = picked {
            self.go_to(self.place.zoomed(level, size));
        }
        if hint(ui.button("−"), "Zooms out. ").clicked() {
            let steps = (zoom / ZOOM_STEP - nearly_a_step).ceil() - 1.0;
            self.go_to(self.place.zoomed(steps * ZOOM_STEP, size));
        }
    }
}

/// How the space for a graph is shared out.
///
/// WHY: the bars and the zoom are beside the graph and not over it, so no node is ever under them
/// and no click on them is one on the graph. Their space is always kept, or a bar that appears
/// would change the size the graph is fitted into.
pub struct Frame {
    pub graph: Rect,
    /// The row under the graph: a scroll bar, then the zoom.
    bottom: Rect,
    /// The scroll bar at its right.
    right: Rect,
}

impl Frame {
    pub fn of(ui: &Ui) -> Frame {
        let all = ui.available_rect_before_wrap();
        let row = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
        let corner = pos2(
            (all.right() - BAR).max(all.left()),
            (all.bottom() - row).max(all.top()),
        );
        Frame {
            graph: Rect::from_min_max(all.min, corner),
            bottom: Rect::from_min_max(pos2(all.left(), corner.y), all.max),
            right: Rect::from_min_max(pos2(corner.x, all.top()), pos2(all.right(), corner.y)),
        }
    }
}

/// A scroll bar along one axis: how much there is to see, and which part of it is in view, all on
/// screen.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ScrollBar {
    whole: f32,
    view: f32,
    before: f32,
}

impl ScrollBar {
    /// `None` while every node is in view along `axis` (0 across, 1 down).
    fn new(nodes: Rect, to_screen: TSTransform, area: Rect, axis: usize) -> Option<ScrollBar> {
        if !nodes.is_finite() || !area.is_positive() {
            return None;
        }
        let nodes = to_screen * nodes;
        let (first, last) = (
            nodes.min[axis] - area.min[axis],
            nodes.max[axis] - area.min[axis],
        );
        let view = area.size()[axis];
        if first >= -SLACK && last <= view + SLACK {
            return None;
        }
        let start = (first - MARGIN).min(0.0);
        let end = (last + MARGIN).max(view);
        Some(ScrollBar {
            whole: end - start,
            view,
            before: -start,
        })
    }

    /// The handle's length and how far along a track of `length` it is.
    fn handle(self, length: f32) -> (f32, f32) {
        let handle = (self.view / self.whole * length).clamp(SMALLEST_HANDLE.min(length), length);
        let hidden = self.whole - self.view;
        (handle, self.before / hidden * (length - handle))
    }

    /// Draws it in `track`. Returns how far it was dragged, on screen in the graph.
    fn show(self, ui: &mut Ui, id: Id, track: Rect, axis: usize) -> f32 {
        let length = track.size()[axis];
        let (handle, at) = self.handle(length);
        let mut rect = track.shrink2(if axis == 0 {
            vec2(0.0, 2.0)
        } else {
            vec2(2.0, 0.0)
        });
        rect.min[axis] = track.min[axis] + at;
        rect.max[axis] = rect.min[axis] + handle;
        let response = ui.interact(rect, id, Sense::drag());
        let visuals = ui.style().interact(&response);
        ui.painter()
            .rect_filled(rect, BAR / 2.0, visuals.fg_stroke.color.gamma_multiply(0.5));
        let free = length - handle;
        if free <= 0.0 {
            return 0.0;
        }
        response.drag_delta()[axis] * (self.whole - self.view) / free
    }
}

/// A graph with nothing in it, shown while no tab is open.
pub fn blank(ui: &mut Ui) {
    let area = ui.available_rect_before_wrap();
    ui.allocate_rect(area, Sense::hover());
    ui.painter()
        .add(egui::Frame::canvas(ui.style()).paint(area));
}

#[cfg(test)]
mod tests {
    use eframe::egui::Pos2;

    use super::*;

    const AREA: Rect = Rect {
        min: Pos2::new(100.0, 50.0),
        max: Pos2::new(900.0, 650.0),
    };

    fn nodes(width: f32, height: f32) -> Rect {
        Rect::from_min_size(pos2(-300.0, 40.0), vec2(width, height))
    }

    #[test]
    fn a_fitted_graph_is_all_in_view_and_never_larger_than_it_is() {
        for (nodes, zoom) in [
            (nodes(100.0, 100.0), Some(1.0)),
            (nodes(3000.0, 400.0), None),
        ] {
            let place = Place::fitted(nodes, AREA.size());
            let on_screen = place.to_screen(AREA) * nodes;
            assert!(AREA.contains_rect(on_screen), "{on_screen:?}");
            assert!((on_screen.center() - AREA.center()).length() < 0.1);
            if let Some(zoom) = zoom {
                assert_eq!(place.zoom, zoom);
            }
        }
    }

    #[test]
    fn a_node_out_of_view_goes_to_the_middle_and_one_too_large_shows_its_top_left() {
        let mut view = GraphView::new(Some(Place::default().zoomed(0.5, AREA.size())));
        view.draw_at(TSTransform::IDENTITY, AREA);
        let on_screen = |view: &GraphView, node| view.place.to_screen(AREA) * node;
        let far = Rect::from_min_size(pos2(5000.0, -3000.0), vec2(200.0, 100.0));

        view.bring_into_view(far);
        assert!((on_screen(&view, far).center() - AREA.center()).length() < 0.1);
        assert_eq!(view.place.zoom, 0.5);

        let before = view.place;
        view.bring_into_view(far.translate(vec2(50.0, 50.0)));
        assert_eq!(view.place, before, "it was in view");

        let tall = Rect::from_min_size(pos2(0.0, 900.0), vec2(200.0, 4000.0));
        view.bring_into_view(tall);
        let shown = on_screen(&view, tall);
        assert!((shown.top() - AREA.top() - MARGIN).abs() < 0.1);
        assert!((shown.center().x - AREA.center().x).abs() < 0.1);
    }

    #[test]
    fn zooming_keeps_the_middle_of_the_view_and_stops_at_the_ends() {
        let place = Place {
            x: 30.0,
            y: -70.0,
            ..Place::default()
        };
        let middle = place.to_screen(AREA).inverse() * AREA.center();
        let zoomed = place.zoomed(0.5, AREA.size());
        let now = zoomed.to_screen(AREA) * middle;
        assert!((now - AREA.center()).length() < 0.01, "{now:?}");
        assert_eq!(place.zoomed(9.0, AREA.size()).zoom, MAX_ZOOM);
        assert_eq!(place.zoomed(0.0, AREA.size()).zoom, MIN_ZOOM);
    }

    #[test]
    fn a_scroll_bar_shows_only_while_a_node_is_out_of_view() {
        let nodes = nodes(100.0, 100.0);
        let fitted = Place::fitted(nodes, AREA.size());
        let bar = |place: Place, axis| ScrollBar::new(nodes, place.to_screen(AREA), AREA, axis);
        assert_eq!((bar(fitted, 0), bar(fitted, 1)), (None, None));

        let out_at_the_left = fitted.panned(vec2(-600.0, 0.0));
        let across = bar(out_at_the_left, 0).expect("nodes are out of view");
        assert_eq!(bar(out_at_the_left, 1), None);
        let (handle, at) = across.handle(400.0);
        assert!((handle + at - 400.0).abs() < 0.01, "at its right end");
    }

    #[test]
    fn a_fitted_view_is_fitted_again_in_another_size_until_the_user_moves_it() {
        let mut view = GraphView::new(None);
        let nodes = nodes(3000.0, 400.0);
        view.draw_at(TSTransform::IDENTITY, AREA);
        assert!(view.nodes_drawn(nodes));
        assert_eq!(view.place(), None, "the nodes may not have their size yet");
        assert!(view.nodes_drawn(nodes));
        let first = view.place().expect("fitted");

        let wider = Rect::from_min_size(AREA.min, vec2(1500.0, 600.0));
        let at = view.draw_at(view.to_screen(), wider);
        assert!(view.nodes_drawn(nodes));
        assert!(view.place().expect("fitted").zoom > first.zoom);

        view.draw_at(view.to_screen(), wider);
        let by_hand = TSTransform::from_translation(vec2(5.0, 0.0)) * at;
        view.draw_at(by_hand, wider);
        let moved = view.place();
        view.draw_at(view.to_screen(), AREA);
        assert!(!view.nodes_drawn(nodes));
        assert_eq!(view.place(), moved);
    }

    #[test]
    fn a_saved_place_that_cannot_be_used_is_fitted_instead() {
        for place in [
            Place {
                zoom: 0.0,
                ..Place::default()
            },
            Place {
                x: f32::NAN,
                ..Place::default()
            },
        ] {
            assert_eq!(GraphView::new(Some(place)).place(), None);
        }
        let usable = Place::default();
        assert_eq!(GraphView::new(Some(usable)).place(), Some(usable));
    }
}
