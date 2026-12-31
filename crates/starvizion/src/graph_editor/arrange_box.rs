//! Arrange in the WHEN PRESSED of a Synapse with a copy for each of many buttons (D100): a button for each
//! [`Kind`], the numbers of the one that is lit, and whether the copies turn with their ring. All of it is read from
//! the Multiplier box and written there, by `many_buttons.rs`.

use eframe::egui::{Align, Button, Id, Layout, RichText, Ui, vec2};
use starvizion_model::NodeId;

use super::when_pressed_box::{BUTTON_HEIGHT, GAP};
use super::{DrawnIn, Viewer, synapse_at};
use crate::arrangement::{Arrangement, Kind};
use crate::many_buttons::{self, Arranged, Turns};
use crate::{number_box, when_pressed};

/// How wide the names before the number boxes are, so that the boxes are under each other.
const NAME_WIDTH: f32 = 96.0;

/// The id of the button of `kind` on the Synapse at `model`, drawn in `drawn_in`.
fn kind_id(drawn_in: DrawnIn, model: NodeId, kind: Kind) -> Id {
    Id::unique(("arrange", drawn_in, model, kind))
}

/// The id of the switch that turns the copies.
fn turn_id(drawn_in: DrawnIn, model: NodeId) -> Id {
    Id::unique(("arrange_turn", drawn_in, model))
}

impl Viewer<'_> {
    /// Arrange, grey where the user placed the copies in the Multiplier box.
    pub(super) fn arrange_box(&mut self, ui: &mut Ui, model: NodeId, arranged: &Arranged) {
        ui.add_space(GAP);
        ui.label(RichText::new("Arrange").small().weak());
        self.kind_buttons(ui, model, arranged);
        let Some(now) = arranged.now.filter(|_| arranged.refused.is_none()) else {
            return;
        };
        self.arrangement_numbers(ui, model, now);
        if now.kind() == Kind::Ring {
            self.turn_switch(ui, model, arranged.turns);
        }
    }

    fn kind_buttons(&mut self, ui: &mut Ui, model: NodeId, arranged: &Arranged) {
        let count = Kind::ALL.len() as f32;
        let size = vec2((self.body_width + GAP) / count - GAP, BUTTON_HEIGHT);
        let now = arranged.now.map(Arrangement::kind);
        let mut clicked = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for kind in Kind::ALL {
                let look = Button::new(RichText::new(kind.name()).small());
                let look = look.selected(now == Some(kind));
                let shown = ui
                    .add_enabled_ui(arranged.refused.is_none(), |ui| ui.add_sized(size, look))
                    .inner;
                // WHY: where the button is, for a test to click it; nothing else reads it.
                let place = kind_id(self.drawn_in, model, kind);
                ui.data_mut(|data| data.insert_temp(place, shown.rect));
                let shown = shown.on_disabled_hover_text(arranged.refused.unwrap_or_default());
                if shown.clicked() && now != Some(kind) {
                    clicked = Some(kind);
                }
            }
        });
        if let Some(kind) = clicked {
            self.arrange(model, kind);
        }
    }

    /// Arranges the copies of the Synapse at `model` in `kind`, so that they fit it. In a ring they turn as in
    /// the first one.
    fn arrange(&mut self, model: NodeId, kind: Kind) {
        let engram = self.copied_engram(model);
        let synapse = synapse_at(self.graph, self.library, model);
        let (Some(engram), Some(synapse)) = (engram, synapse) else {
            return;
        };
        let count = when_pressed::buttons_on(synapse).count();
        let arrangement = many_buttons::fitting(kind, count, &engram, self.sizes_of(model).synapse);
        self.arrange_as(model, arrangement);
    }

    /// Puts all the copies of the Synapse at `model`, which are of one Engram, in `arrangement`.
    pub(super) fn arrange_as(&mut self, model: NodeId, arrangement: Arrangement) {
        let now = synapse_at(self.graph, self.library, model).and_then(many_buttons::arranged);
        let was_ring = now
            .and_then(|arranged| arranged.now)
            .is_some_and(|now| now.kind() == Kind::Ring);
        self.edit_synapse(model, |synapse| {
            many_buttons::arrange(synapse, arrangement);
        });
        // WHY: with only another radius the switch stays as the user has it.
        if arrangement.kind() == Kind::Ring && !was_ring {
            let turned = self.turn_if_it_shows(model);
            self.edits.merge_newest(turned);
        }
    }

    /// The numbers of `now`, a line for each.
    fn arrangement_numbers(&mut self, ui: &mut Ui, model: NodeId, mut now: Arrangement) {
        let mut any_changed = false;
        for mut setting in now.numbers() {
            ui.horizontal(|ui| {
                let size = vec2(NAME_WIDTH, ui.spacing().interact_size.y);
                let layout = Layout::left_to_right(Align::Center);
                ui.allocate_ui_with_layout(size, layout, |ui| {
                    ui.set_min_width(NAME_WIDTH);
                    ui.label(setting.name);
                });
                let id = self.row_id("arrange_number", model, setting.name);
                let mut value = setting.get();
                let (_, changed) = number_box::show(ui, id, &mut value, &setting.takes(), None);
                if setting.is_in_pixels() {
                    ui.weak("px");
                }
                if changed {
                    setting.set(value);
                    any_changed = true;
                }
            });
        }
        if any_changed {
            self.edit_synapse(model, |synapse| many_buttons::arrange(synapse, now));
        }
    }

    fn turn_switch(&mut self, ui: &mut Ui, model: NodeId, turns: Turns) {
        let mut is_on = turns == Turns::Yes;
        let (is_free, tip) = match turns {
            Turns::Refused(reason) => (false, reason),
            Turns::Yes | Turns::No => (true, "Each copy points away from the middle of the ring"),
        };
        let switch = ui
            .add_enabled_ui(is_free, |ui| ui.checkbox(&mut is_on, "Turn with the ring"))
            .inner;
        // WHY: where the switch is, for a test to click it; nothing else reads it.
        let place = turn_id(self.drawn_in, model);
        ui.data_mut(|data| data.insert_temp(place, switch.rect));
        let switch = switch.on_hover_text(tip).on_disabled_hover_text(tip);
        if !switch.changed() {
            return;
        }
        if is_on {
            let turned = self.turn_with_the_ring(model);
            self.edits.merge_newest(turned);
        } else {
            self.edit_synapse(model, many_buttons::stop_turning);
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Pos2, Rect};
    use starvizion_model::{FIELD_ROTATION, Synapse};

    use super::super::when_pressed_box::tests::Pressing;
    use super::*;

    /// A Synapse with a Capsule and the twelve buttons of the stick.
    fn twelve() -> Pressing {
        let mut pressing = Pressing::with_a_capsule();
        let title = pressing.title();
        assert_eq!(pressing.drop_buttons(None, title).refused, None);
        pressing
    }

    fn drawn_in(pressing: &Pressing) -> DrawnIn {
        DrawnIn::Graph(pressing.bench.document.vizlet.id())
    }

    fn click(pressing: &mut Pressing, id: Id) {
        let rect: Rect = (pressing.bench.context)
            .data(|data| data.get_temp(id))
            .expect("it was drawn");
        let at: Pos2 = pressing.bench.document.view.to_screen() * rect.center();
        pressing.bench.click_screen(at);
        pressing.settle();
    }

    fn click_kind(pressing: &mut Pressing, kind: Kind) {
        let id = kind_id(drawn_in(pressing), pressing.synapse, kind);
        click(pressing, id);
    }

    fn arranged(pressing: &Pressing) -> Arranged {
        many_buttons::arranged(&pressing.synapse()).expect("a copy for each button")
    }

    fn edit(pressing: &mut Pressing, change: impl FnOnce(&mut Synapse)) {
        let mut synapse = pressing.synapse();
        change(&mut synapse);
        pressing.bench.library.insert_synapse(synapse);
        pressing.settle();
    }

    #[test]
    fn a_click_arranges_the_copies_and_the_ring_comes_back_turning() {
        let mut pressing = twelve();
        let ring = arranged(&pressing);
        assert_eq!(
            (ring.now.unwrap().kind(), ring.turns),
            (Kind::Ring, Turns::Yes)
        );
        for kind in [Kind::Row, Kind::Column, Kind::Grid] {
            click_kind(&mut pressing, kind);
            assert_eq!(arranged(&pressing).now.unwrap().kind(), kind);
            assert!(!pressing.synapse().copies.text.contains(FIELD_ROTATION));
        }
        click_kind(&mut pressing, Kind::Ring);
        assert_eq!(arranged(&pressing), ring);
        assert_eq!(pressing.names().len(), 12);
        assert_eq!(pressing.formula("Fill").as_deref(), Some("Pressed"));
    }

    #[test]
    fn a_number_typed_in_its_box_goes_into_the_formulas() {
        let mut pressing = twelve();
        click_kind(&mut pressing, Kind::Grid);
        let name = (
            "arrange_number",
            drawn_in(&pressing),
            pressing.synapse,
            "Columns",
        );
        let rect = pressing.bench.context.read_response(Id::unique(name));
        let rect = pressing.bench.document.view.to_screen() * rect.unwrap().rect;
        pressing
            .bench
            .click_screen(rect.left_center() + vec2(8.0, 0.0));
        pressing.bench.frame(Vec::new());
        pressing.bench.type_text("5");
        pressing.bench.press(eframe::egui::Key::Enter);
        pressing.settle();
        let now = arranged(&pressing).now;
        assert!(
            matches!(now, Some(Arrangement::Grid { columns: 5, .. })),
            "{now:?}"
        );
    }

    #[test]
    fn the_switch_sets_the_copies_upright_and_turns_them_again() {
        let mut pressing = twelve();
        let before = pressing.synapse();
        let switch = turn_id(drawn_in(&pressing), pressing.synapse);
        click(&mut pressing, switch);
        assert_eq!(arranged(&pressing).turns, Turns::No);
        click(&mut pressing, switch);
        assert_eq!(pressing.synapse(), before);
    }

    #[test]
    fn where_the_user_placed_the_copies_a_click_does_nothing() {
        let mut pressing = twelve();
        edit(&mut pressing, |synapse| {
            synapse.copies.text = synapse.copies.text.replace("OffsetX = ", "OffsetX = 5 + ");
        });
        let before = pressing.synapse();
        assert!(arranged(&pressing).refused.is_some());
        for kind in Kind::ALL {
            click_kind(&mut pressing, kind);
        }
        assert_eq!(pressing.synapse(), before);
    }

    #[test]
    fn with_a_formula_on_rotation_the_switch_does_nothing() {
        let mut pressing = twelve();
        let switch = turn_id(drawn_in(&pressing), pressing.synapse);
        click(&mut pressing, switch);
        edit(&mut pressing, |synapse| {
            synapse.slots.set_formula(FIELD_ROTATION, Some("45"));
        });
        let before = pressing.synapse();
        click(&mut pressing, switch);
        assert_eq!(pressing.synapse(), before);
    }
}
