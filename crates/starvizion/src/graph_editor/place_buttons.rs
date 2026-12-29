//! Place buttons in the preview of a Synapse's editor (D101): a box around each button of the Synapse where the
//! preview draws it, which is dragged to its place, alone or with the other picked ones. The buttons pressed on the
//! device are marked, so the user sees which one to drag, and the one picked has a handle that turns it. What that
//! does to the Multiplier box is in `each_button.rs`, and the picture is `synapse_preview.rs`'s.

use eframe::egui::{
    self, Align2, CursorIcon, Id, Modifiers, Painter, PointerButton, Pos2, Rect, Response, Sense,
    Shape, Stroke, Ui, Vec2, vec2,
};

use super::buttons_tab::{Asked, ButtonsTab, View};
use super::engram_editor::Fitted;
use crate::button_blocks::in_pixels;
use crate::each_button::Change;
use crate::theme;
use crate::vizlet_picture::{self, DrawnEngram};

/// The least a button's box is, across and down on screen, so a small one can still be taken.
const LEAST: f32 = 14.0;
/// How far around the box of a button pressed on the device its mark is.
const AROUND: f32 = 5.0;
/// From a button's box to the handle that turns it.
const TO_THE_HANDLE: f32 = 20.0;
const HANDLE_RADIUS: f32 = 5.0;
/// How far from the handle, on screen, a press still takes it.
const HANDLE_REACH: f32 = 8.0;
/// The steps a button is turned in with Shift, in degrees.
const SHIFT_STEP: f64 = 15.0;

/// One button of the Synapse, where the preview draws it.
pub struct Marker {
    name: String,
    /// In the points of the window.
    at: Pos2,
    corners: [Pos2; 4],
    /// Across and down from where the Kinesis puts them all, in pixels, or why it is not dragged.
    place: Result<[f64; 2], &'static str>,
    /// How far it is turned from the Kinesis's Rotation, or why it is not turned here.
    angle: Result<f64, &'static str>,
    is_pressed: bool,
}

/// What Place buttons keeps between frames.
#[derive(Default)]
pub struct Placing {
    /// What is dragged, and where the preview was then: it holds still meanwhile.
    dragging: Option<(Dragged, Fitted)>,
}

#[derive(Debug, Clone, PartialEq)]
enum Dragged {
    /// These buttons, from these places, in pixels, and how far they may go up and left, and down and right.
    Buttons {
        from: Pos2,
        places: Vec<(String, [f64; 2])>,
        least: Vec2,
        most: Vec2,
    },
    /// The handle of the button called `name`, which was turned by `angle`, around a point on screen.
    Handle {
        from: Pos2,
        name: String,
        angle: f64,
        around: Pos2,
    },
}

/// The buttons of `view` as `copies` has them drawn: what the Engram of a copy goes by, which of its copies it is, and
/// the copy. One whose Engram was taken out is not drawn, and has none.
pub fn markers<'a>(
    view: &View,
    copies: impl Iterator<Item = (&'a str, usize, &'a DrawnEngram)>,
) -> Vec<Marker> {
    let copies: Vec<_> = copies.collect();
    let buttons = view.buttons.copies.iter().zip(&view.pressed);
    let markers = buttons.filter_map(|(button, &is_pressed)| {
        let of_button =
            |copy: &&(&str, usize, &DrawnEngram)| copy.0 == button.engram && copy.1 == button.copy;
        let (_, _, drawn) = copies.iter().find(of_button)?;
        let (at, corners) = vizlet_picture::boxed(drawn, view.size);
        let units = view.buttons.units;
        Some(Marker {
            name: button.button.clone(),
            at,
            corners,
            place: button.place.map(|place| in_pixels(place, units, view.size)),
            angle: button.angle,
            is_pressed,
        })
    });
    markers.collect()
}

/// The id of the box of the button called `name` in the editor `editor`.
pub fn marker_id(editor: Id, name: &str) -> Id {
    editor.with(("place", name))
}

/// The id of the handle that turns the picked button in the editor `editor`.
pub fn handle_id(editor: Id) -> Id {
    editor.with("turn")
}

impl Marker {
    /// Its corners on screen, at least [`LEAST`] apart.
    fn on_screen(&self, fitted: Fitted) -> [Pos2; 4] {
        let corners = self.corners.map(|corner| to_screen(fitted, corner));
        let middle = to_screen(fitted, self.at);
        let [across, down] = [corners[1] - corners[0], corners[3] - corners[0]];
        if across.length() >= LEAST && down.length() >= LEAST {
            return corners;
        }
        // WHY: one resized to nothing has no direction left.
        let along = |side: Vec2, or: Vec2| match side.length() > f32::EPSILON {
            true => side.normalized() * side.length().max(LEAST) / 2.0,
            false => or * LEAST / 2.0,
        };
        let (across, down) = (along(across, Vec2::X), along(down, Vec2::Y));
        [
            middle - across - down,
            middle + across - down,
            middle + across + down,
            middle - across + down,
        ]
    }

    /// Whether `at` on screen is in its box.
    fn contains(&self, fitted: Fitted, at: Pos2) -> bool {
        let corners = self.on_screen(fitted);
        let from = at - corners[0];
        [corners[1], corners[3]].into_iter().all(|to| {
            let side = to - corners[0];
            (0.0..=side.length_sq()).contains(&from.dot(side))
        })
    }

    /// Where the handle that turns it is on screen: over its top, wherever that has been turned to.
    fn handle(&self, fitted: Fitted) -> Pos2 {
        let corners = self.on_screen(fitted);
        let up = corners[0] - corners[3];
        let top = corners[0].lerp(corners[1], 0.5);
        top + up.normalized() * TO_THE_HANDLE
    }
}

impl Placing {
    /// Where the preview was as the drag going on started.
    pub(super) fn held(&self) -> Option<Fitted> {
        self.dragging.as_ref().map(|(_, fitted)| *fitted)
    }

    /// Paints `markers` with `painter` on a preview that is `fitted`, in the editor `editor`, and does what the pointer
    /// does there, in `response`: a click picks as it does in `tab`, whose picked buttons these are. Returns what was
    /// asked for.
    pub(super) fn show(
        &mut self,
        ui: &Ui,
        (editor, painter): (Id, &Painter),
        (response, fitted): (&Response, Fitted),
        markers: &[Marker],
        (tab, view): (&mut ButtonsTab, &View),
    ) -> Option<Asked> {
        tab.follow(view);
        if response.drag_started_by(PointerButton::Primary) {
            let origin = ui.input(|input| input.pointer.press_origin());
            let taken = origin.and_then(|at| take(at, fitted, markers, (tab, view)));
            self.dragging = taken.map(|dragged| (dragged, fitted));
        }
        if response.clicked()
            && let Some(at) = response.interact_pointer_pos()
            && let Some(marker) = marker_at(markers, fitted, at)
        {
            tab.pick(view, &marker.name, ui.input(|input| input.modifiers));
        }
        let turned = turnable(markers, tab);
        for marker in markers {
            marker.paint(ui, painter, fitted, tab.is_picked(&marker.name));
            let around = Rect::from_points(&marker.on_screen(fitted));
            // WHY: where it is, for a test to drag it; nothing else reads it.
            ui.interact(around, marker_id(editor, &marker.name), Sense::hover());
        }
        if let Some(marker) = turned {
            paint_handle(ui, (editor, painter), marker, fitted);
        }
        let asked = self.drag(ui, response, markers);
        if self.dragging.is_none() {
            hover(ui, response, fitted, (markers, turned));
        }
        asked
    }

    /// Moves or turns what is dragged to where the pointer is.
    fn drag(&mut self, ui: &Ui, response: &Response, markers: &[Marker]) -> Option<Asked> {
        let (dragged, fitted) = self.dragging.as_ref()?;
        let shift = ui.input(|input| input.modifiers.shift);
        let asked = response.interact_pointer_pos().and_then(|at| {
            let change = dragged.to(at, fitted.scale, shift);
            // WHY: a pointer that stays where it is changes nothing.
            change.filter(|(names, change)| !is_so(markers, names, change))
        });
        if response.drag_stopped() || !ui.input(|input| input.pointer.primary_down()) {
            self.dragging = None;
        }
        if asked.is_some() {
            // WHY: this frame still shows it as it was.
            ui.ctx().request_repaint();
        }
        asked.map(|(names, change)| Asked::Change(names, change))
    }
}

impl Dragged {
    /// What a pointer at `at` makes of it, in a preview enlarged `scale` times; `None` where it says no direction.
    fn to(&self, at: Pos2, scale: f32, shift: bool) -> Option<(Vec<String>, Change)> {
        match self {
            Dragged::Buttons {
                from,
                places,
                least,
                most,
            } => {
                let by = ((at - *from) / scale).round().clamp(*least, *most);
                let by = [by.x, by.y].map(f64::from);
                let moved = |place: &[f64; 2]| [place[0] + by[0], place[1] + by[1]];
                let (names, places) = (places.iter())
                    .map(|(name, place)| (name.clone(), moved(place)))
                    .unzip();
                Some((names, Change::Places(places)))
            }
            Dragged::Handle {
                from,
                name,
                angle,
                around,
            } => {
                let [from, to] = [*from - *around, at - *around];
                if to.length() < 1.0 {
                    return None;
                }
                let turned = f64::from((to.angle() - from.angle()).to_degrees());
                let step = if shift { SHIFT_STEP } else { 1.0 };
                let angle = half_turn(((angle + turned) / step).round() * step);
                Some((vec![name.clone()], Change::Angle(angle)))
            }
        }
    }
}

/// `degrees` from -180, which is left out, to 180.
fn half_turn(degrees: f64) -> f64 {
    let turned = degrees.rem_euclid(360.0);
    if turned > 180.0 {
        turned - 360.0
    } else {
        turned
    }
}

/// What a drag from `at` takes: the handle of the button picked, or the button there with all the picked ones. One that
/// is not picked is picked alone first.
fn take(
    at: Pos2,
    fitted: Fitted,
    markers: &[Marker],
    (tab, view): (&mut ButtonsTab, &View),
) -> Option<Dragged> {
    if let Some(marker) = turnable(markers, tab)
        && let Ok(angle) = marker.angle
        && marker.handle(fitted).distance(at) <= HANDLE_REACH
    {
        return Some(Dragged::Handle {
            from: at,
            name: marker.name.clone(),
            angle,
            around: to_screen(fitted, marker.at),
        });
    }
    let taken = marker_at(markers, fitted, at)?;
    if !tab.is_picked(&taken.name) {
        tab.pick(view, &taken.name, Modifiers::NONE);
    }
    taken.place.ok()?;
    let picked = markers.iter().filter(|marker| tab.is_picked(&marker.name));
    let moving = picked.filter_map(|marker| Some((marker, marker.place.ok()?)));
    let moving: Vec<_> = moving.collect();
    let (least, most) = room(moving.iter().map(|(marker, _)| marker.at), view);
    let places = moving.iter();
    Some(Dragged::Buttons {
        from: at,
        places: places
            .map(|(marker, place)| (marker.name.clone(), *place))
            .collect(),
        least,
        most,
    })
}

/// How far all of `places` can go together, up and left, and down and right, by whole pixels, until one of them is at
/// the window's edge. One over it already can only come back.
fn room(places: impl Iterator<Item = Pos2>, view: &View) -> (Vec2, Vec2) {
    let window = vec2(view.size.width(), view.size.height());
    let endless = Vec2::splat(f32::INFINITY);
    let (least, most) = places.fold((-endless, endless), |(least, most), at| {
        let at = at.to_vec2();
        (least.max(-at), most.min(window - at))
    });
    (least.ceil().min(Vec2::ZERO), most.floor().max(Vec2::ZERO))
}

/// Whether the buttons called `names` are already as `change` makes them.
fn is_so(markers: &[Marker], names: &[String], change: &Change) -> bool {
    let find = |name: &String| markers.iter().find(|marker| marker.name == *name);
    match change {
        Change::Places(places) => names.iter().zip(places).all(|(name, place)| {
            let now = find(name).and_then(|marker| marker.place.ok());
            // WHY: places are rounded, in Fit to parts of the window.
            now.is_some_and(|now| [0, 1].iter().all(|&at| (now[at] - place[at]).abs() < 0.5))
        }),
        Change::Angle(angle) => {
            (names.iter()).all(|name| find(name).is_some_and(|marker| marker.angle == Ok(*angle)))
        }
        _ => false,
    }
}

/// The button whose box is at `at` on screen, the one whose middle is nearest if several are.
fn marker_at(markers: &[Marker], fitted: Fitted, at: Pos2) -> Option<&Marker> {
    let there = markers.iter().filter(|marker| marker.contains(fitted, at));
    let distance = |marker: &Marker| to_screen(fitted, marker.at).distance(at);
    there.min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

/// The button with a handle: the one picked, if it is the only one and can be turned here.
fn turnable<'a>(markers: &'a [Marker], tab: &ButtonsTab) -> Option<&'a Marker> {
    let mut picked = markers.iter().filter(|marker| tab.is_picked(&marker.name));
    let only = picked.next().filter(|_| picked.next().is_none())?;
    only.angle.is_ok().then_some(only)
}

fn to_screen(fitted: Fitted, at: Pos2) -> Pos2 {
    fitted.on_screen.min + at.to_vec2() * fitted.scale
}

/// The name of the button under the pointer, and why it is not moved or turned here if it is not.
fn hover(
    ui: &Ui,
    response: &Response,
    fitted: Fitted,
    (markers, turned): (&[Marker], Option<&Marker>),
) {
    let Some(at) = response.hover_pos() else {
        return;
    };
    if turned.is_some_and(|marker| marker.handle(fitted).distance(at) <= HANDLE_REACH) {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
        (response.clone()).on_hover_text_at_pointer("Turns it, with Shift in steps of 15°");
        return;
    }
    let Some(marker) = marker_at(markers, fitted, at) else {
        return;
    };
    if marker.place.is_ok() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    let reasons = [marker.place.err(), marker.angle.err()];
    let mut words = marker.name.clone();
    for reason in reasons.into_iter().flatten() {
        words = format!("{words}\n{reason}");
    }
    response.clone().on_hover_text_at_pointer(words);
}

impl Marker {
    /// A thin box; a thick one if it is picked; and if it is pressed on the device a second one around it, with its name.
    fn paint(&self, ui: &Ui, painter: &Painter, fitted: Fitted, is_picked: bool) {
        let palette = theme::palette(ui.ctx());
        // WHY: the preview is dark in every theme.
        let faint = theme::POSTER.off.gamma_multiply(0.6);
        let stroke = match is_picked {
            true => Stroke::new(2.0, palette.selected),
            false => Stroke::new(1.0, faint),
        };
        let corners = self.on_screen(fitted);
        painter.add(Shape::closed_line(corners.to_vec(), stroke));
        if !self.is_pressed {
            return;
        }
        let on = theme::POSTER.on;
        let along = |from: Pos2, to: Pos2| (to - from).normalized() * AROUND;
        let (across, down) = (along(corners[0], corners[1]), along(corners[0], corners[3]));
        let wider = [
            corners[0] - across - down,
            corners[1] + across - down,
            corners[2] + across + down,
            corners[3] - across + down,
        ];
        painter.add(Shape::closed_line(wider.to_vec(), Stroke::new(2.5, on)));
        let around = Rect::from_points(&wider);
        let font = egui::TextStyle::Small.resolve(ui.style());
        let under = around.center_bottom() + vec2(0.0, 3.0);
        let words = painter.layout_no_wrap(self.name.clone(), font, on);
        let place = Align2::CENTER_TOP.anchor_size(under, words.size());
        let back = theme::POSTER.back.gamma_multiply(0.8);
        painter.rect_filled(place.expand(2.0), 2.0, back);
        painter.galley(place.min, words, on);
    }
}

fn paint_handle(ui: &Ui, (editor, painter): (Id, &Painter), marker: &Marker, fitted: Fitted) {
    let colour = theme::palette(ui.ctx()).selected;
    let at = marker.handle(fitted);
    let corners = marker.on_screen(fitted);
    let stroke = Stroke::new(1.5, colour);
    painter.line_segment([corners[0].lerp(corners[1], 0.5), at], stroke);
    painter.circle(at, HANDLE_RADIUS, theme::POSTER.back, stroke);
    // WHY: where it is, for a test to drag it; nothing else reads it.
    let reach = Rect::from_center_size(at, Vec2::splat(2.0 * HANDLE_REACH));
    ui.interact(reach, handle_id(editor), Sense::hover());
}

#[cfg(test)]
mod tests {
    use eframe::egui::Event;
    use starvizion_model::{Endpoint, Engram, GraphPosition, NodeKind, Port, Synapse};

    use super::super::add_pin;
    use super::super::buttons_tab::tests::Tab;
    use super::*;

    /// The editor with "Place buttons" open.
    fn placing() -> Tab {
        let mut tab = Tab::new();
        tab.click_text("Place buttons");
        tab.frame(Vec::new(), Modifiers::NONE);
        tab
    }

    fn marker(tab: &Tab, name: &str) -> Pos2 {
        tab.rect(marker_id(tab.id(), name)).center()
    }

    /// How many points on screen one pixel of the Vizlet is, from where two buttons of the ring are.
    fn scale(tab: &Tab) -> f32 {
        let (on_screen, places) = (
            marker(tab, "Button1") - marker(tab, "Button7"),
            tab.places(),
        );
        on_screen.y / (places[0][1] - places[6][1]) as f32
    }

    /// Drags from `from` over the points in `along`, with `modifiers` held once it goes on.
    fn drag(tab: &mut Tab, from: Pos2, along: &[Pos2], modifiers: Modifiers) {
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        tab.frame(vec![Event::PointerMoved(from)], Modifiers::NONE);
        tab.frame(vec![press(from, true)], Modifiers::NONE);
        for &at in along {
            tab.frame(vec![Event::PointerMoved(at)], modifiers);
            tab.frame(Vec::new(), modifiers);
        }
        let last = *along.last().unwrap();
        tab.frame(vec![press(last, false)], modifiers);
        tab.frame(Vec::new(), Modifiers::NONE);
    }

    fn near(now: &[[f64; 2]], expected: &[[f64; 2]]) {
        let pairs = now.iter().flatten().zip(expected.iter().flatten());
        for (now_at, expected_at) in pairs {
            assert!(
                (now_at - expected_at).abs() < 0.03,
                "{now:?}, not {expected:?}"
            );
        }
    }

    #[test]
    fn a_button_is_dragged_to_its_place_and_the_others_stay() {
        let mut tab = placing();
        let mut expected = tab.places();
        let (from, scale) = (marker(&tab, "Button3"), scale(&tab));
        let to = from + vec2(-30.0, 17.0) * scale;
        drag(
            &mut tab,
            from,
            &[from + vec2(20.0, 20.0), to],
            Modifiers::NONE,
        );
        expected[2][0] -= 30.0;
        expected[2][1] += 17.0;
        near(&tab.places(), &expected);
        assert!(
            marker(&tab, "Button3").distance(to) < 1.0,
            "it is drawn there"
        );

        let from = marker(&tab, "Button3");
        drag(
            &mut tab,
            from,
            &[from + vec2(0.0, 40.0), from],
            Modifiers::NONE,
        );
        near(&tab.places(), &expected);
    }

    #[test]
    fn the_picked_ones_go_together_whether_picked_in_the_list_or_in_the_picture() {
        let mut tab = placing();
        let mut expected = tab.places();
        let scale = scale(&tab);
        tab.pick("Button2", Modifiers::NONE);
        let fifth = marker(&tab, "Button5");
        tab.click(fifth, Modifiers::COMMAND);
        drag(
            &mut tab,
            fifth,
            &[fifth + vec2(-12.0, -8.0) * scale],
            Modifiers::NONE,
        );
        for at in [1, 4] {
            expected[at][0] -= 12.0;
            expected[at][1] -= 8.0;
        }
        near(&tab.places(), &expected);

        // One that is not picked goes alone, and is the picked one then.
        let ninth = marker(&tab, "Button9");
        drag(
            &mut tab,
            ninth,
            &[ninth + vec2(15.0, 0.0) * scale],
            Modifiers::NONE,
        );
        expected[8][0] += 15.0;
        near(&tab.places(), &expected);
        assert!(tab.texts.iter().any(|(text, _)| text == "1 of 12 picked"));
    }

    #[test]
    fn a_drag_stops_as_the_first_button_is_at_the_edge() {
        let mut tab = placing();
        let before = tab.places();
        let size = tab.pressing.bench.document.vizlet.window.size;
        tab.pick("Button1", Modifiers::NONE);
        tab.pick("Button7", Modifiers::COMMAND);
        let from = marker(&tab, "Button7");
        drag(&mut tab, from, &[from + vec2(0.0, 3000.0)], Modifiers::NONE);
        let now = tab.places();
        let left = f64::from(size.height()) / 2.0 - now[6][1];
        assert!((0.0..1.0).contains(&left), "{now:?}");
        let gone = [0, 6].map(|at| now[at][1] - before[at][1]);
        assert!((gone[0] - gone[1]).abs() < 0.03, "they keep their distance");
    }

    #[test]
    fn the_handle_turns_the_one_picked_by_whole_degrees_and_with_shift_in_steps() {
        let mut tab = placing();
        tab.pick("Button4", Modifiers::NONE);
        let middle = marker(&tab, "Button4");
        let handle = tab.rect(handle_id(tab.id())).center();
        let before = tab.buttons().copies[3].angle.unwrap();
        let places = tab.places();
        let turned_by = |degrees: f32| {
            middle + egui::emath::Rot2::from_angle(degrees.to_radians()) * (handle - middle)
        };
        drag(
            &mut tab,
            handle,
            &[turned_by(20.0), turned_by(50.3)],
            Modifiers::NONE,
        );
        let angle = tab.buttons().copies[3].angle.unwrap();
        assert_eq!(angle, half_turn((before + 50.3).round()));
        near(&tab.places(), &places);

        let handle = tab.rect(handle_id(tab.id())).center();
        let further = middle + (handle - middle).rot90();
        drag(&mut tab, handle, &[further], Modifiers::SHIFT);
        let angle = tab.buttons().copies[3].angle.unwrap();
        assert_eq!(angle % SHIFT_STEP, 0.0, "{angle}");
        let others = tab.buttons().copies;
        assert_eq!(
            others[4].angle,
            Ok(half_turn(before + 30.0)),
            "as the ring has it"
        );

        tab.pick("Button5", Modifiers::COMMAND);
        tab.frame(Vec::new(), Modifiers::NONE);
        let context = &tab.pressing.bench.context;
        assert!(
            context.read_response(handle_id(tab.id())).is_none(),
            "two are picked"
        );
    }

    #[test]
    fn places_typed_by_the_user_are_not_dragged_over() {
        let mut tab = placing();
        let mut synapse = tab.pressing.synapse();
        synapse.copies.text = synapse.copies.text.replace("OffsetX = ", "OffsetX = 5 + ");
        let own = synapse.copies.text.clone();
        tab.pressing.bench.library.insert_synapse(synapse);
        tab.pressing.bench.runtime.library_changed();
        for _ in 0..2 {
            tab.frame(Vec::new(), Modifiers::NONE);
        }
        let from = marker(&tab, "Button3");
        drag(&mut tab, from, &[from + vec2(30.0, 30.0)], Modifiers::NONE);
        assert_eq!(tab.pressing.synapse().copies.text, own);
    }

    #[test]
    fn a_button_that_appears_when_pressed_is_dragged_while_it_is_hidden() {
        let mut tab = placing();
        let node = tab.pressing.engram;
        let bench = &mut tab.pressing.bench;
        let node = bench.document.vizlet.graph.node(node).unwrap();
        let NodeKind::Engram(id) = node.kind else {
            panic!("not an Engram");
        };
        let mut engram: Engram = bench.library.engram(id).unwrap().clone();
        engram.look.shown = false;
        bench.library.insert_engram(engram);
        bench.runtime.library_changed();
        for _ in 0..2 {
            tab.frame(Vec::new(), Modifiers::NONE);
        }
        let (mut expected, scale) = (tab.places(), scale(&tab));
        let from = marker(&tab, "Button6");
        drag(
            &mut tab,
            from,
            &[from + vec2(0.0, -25.0) * scale],
            Modifiers::NONE,
        );
        expected[5][1] -= 25.0;
        near(&tab.places(), &expected);
    }

    #[test]
    fn the_button_pressed_on_the_device_is_named_in_the_picture() {
        let mut tab = placing();
        let named = |tab: &Tab| {
            let texts = tab.texts.iter();
            texts.filter(|(text, _)| text == "Button8").count()
        };
        let before = named(&tab);
        let hold = tab.texts.iter().find(|(text, _)| text == "hold Button8");
        let hold = hold.expect("TRY IT has it").1;
        let press = |pressed| Event::PointerButton {
            pos: hold,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        tab.frame(vec![Event::PointerMoved(hold)], Modifiers::NONE);
        tab.frame(vec![press(true)], Modifiers::NONE);
        tab.frame(Vec::new(), Modifiers::NONE);
        assert_eq!(named(&tab), before + 1);
        tab.frame(vec![press(false)], Modifiers::NONE);
        tab.frame(Vec::new(), Modifiers::NONE);
        assert_eq!(named(&tab), before);
    }

    #[test]
    fn without_a_copy_for_each_button_there_is_no_such_view() {
        let mut tab = placing();
        let mut synapse = tab.pressing.synapse();
        synapse.copies = starvizion_model::Copies::default();
        tab.pressing.bench.library.insert_synapse(synapse);
        tab.pressing.bench.runtime.library_changed();
        for _ in 0..3 {
            tab.frame(Vec::new(), Modifiers::NONE);
        }
        assert!(tab.texts.iter().all(|(text, _)| text != "Place buttons"));
        let context = &tab.pressing.bench.context;
        let marker = context.read_response(marker_id(tab.id(), "Button1"));
        assert!(marker.is_none());
    }

    #[test]
    fn an_angle_is_from_minus_180_to_180() {
        let angles = [0.0, 180.0, 190.0, -180.0, -190.0, 725.0].map(half_turn);
        assert_eq!(angles, [0.0, 180.0, -170.0, 180.0, 170.0, 5.0]);
    }

    #[test]
    fn it_says_so_while_another_synapse_takes_the_drawing_on() {
        let mut tab = placing();
        let says = |tab: &Tab| {
            let mut texts = tab.texts.iter();
            texts.any(|(text, _)| text.starts_with("A Synapse after this one"))
        };
        assert!(!says(&tab));
        let from = Endpoint {
            node: tab.pressing.synapse,
            port: Port::Fixed,
        };
        let bench = &mut tab.pressing.bench;
        let after = Synapse::new("After");
        let kind = NodeKind::Synapse(after.id());
        bench.library.insert_synapse(after);
        let graph = &mut bench.document.vizlet.graph;
        let at = GraphPosition { x: 4000.0, y: 0.0 };
        let after = graph.add_node(kind, at, &bench.library).unwrap();
        let plugged = add_pin(graph, &mut bench.library, from, after);
        assert_eq!(plugged.refused, None);
        bench.runtime.library_changed();
        for _ in 0..2 {
            tab.frame(Vec::new(), Modifiers::NONE);
        }
        assert!(says(&tab));
    }
}
