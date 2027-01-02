//! The HoloFrames in the middle of the LIBRARY (`docs/ui-layout.md`, HoloFrames; D113): a button that makes one,
//! and a wide card for each, with the Vizlets in it as chips. A Vizlet card (`library_view.rs`) dropped on a
//! card goes into that HoloFrame, and one dropped on the button into a new one.

use std::sync::Arc;

use eframe::egui::{
    self, Align, FontId, Id, Rect, Sense, StrokeKind, TextStyle, Ui, UiBuilder, Vec2,
    text::{LayoutJob, TextWrapping},
    vec2,
};
use starvizion_model::{
    GraphPosition, HoloFrame, HoloFrameId, HoloFrameNode, Library, PluginState, ShowWhen, VizletId,
};

use crate::card::{self, GAP, INSET, Renaming};
use crate::graph_editor::window_controls::{self, ROUND};
use crate::theme::{self, POSTER};
use crate::vizlet_windows::{HoloFrameState, VizletWindows};

/// What the user asked for about HoloFrames: in this column, in the HoloFrame Editor, or in the Vizlet Window tab.
#[derive(Debug, Clone, PartialEq)]
pub enum HoloFrameAction {
    /// Make a new one, with this Vizlet in it if there is one.
    New(Option<VizletId>),
    /// Turn it on (`true`) or off.
    Switch(HoloFrameId, bool),
    /// Turn it on whenever StarVizion starts (`true`) or not. Nothing opens or closes now.
    SetOpenAtStart(HoloFrameId, bool),
    /// Let a Vizlet follow every HoloFrame it is in, or none of them.
    Follow(VizletId, bool),
    /// Hide it (`true`) or show it, while it is on.
    Hide(HoloFrameId, bool),
    /// Give it this name, already checked and not its name now.
    Rename(HoloFrameId, String),
    /// Delete it; the user has confirmed.
    Delete(HoloFrameId),
    /// Put this Vizlet in, with its node at this place in the HoloFrame Editor, or under the others.
    PutIn(HoloFrameId, VizletId, Option<GraphPosition>),
    TakeOut(HoloFrameId, VizletId),
    /// Put the plugin with this id in, with its node at this place or under the others, and tick this state of it.
    PutPluginIn(
        HoloFrameId,
        String,
        Option<PluginState>,
        Option<GraphPosition>,
    ),
    TakePluginOut(HoloFrameId, String),
    /// Change its show/hide trigger to this.
    SetShowWhen(HoloFrameId, ShowWhen),
    /// Move this node in the HoloFrame Editor.
    Move(HoloFrameId, HoloFrameNode, GraphPosition),
    /// Open it in the HoloFrame Editor.
    Open(HoloFrameId),
    /// Open a Vizlet in it in the Vizlet Editor.
    OpenVizlet(VizletId),
    /// Save a copy of it to the Library, with all its Vizlets.
    Save(HoloFrameId),
    /// Export it to a file, with all its Vizlets.
    Export(HoloFrameId),
    /// Ask for files to import.
    Import,
}

/// One of the user's Vizlets while its card is dragged.
#[derive(Debug, Clone)]
pub struct DraggedVizlet {
    pub id: VizletId,
    pub name: String,
}

/// The row with the buttons, the name and the menu.
const HEADER: f32 = 36.0;
/// How high the button is that hides it and shows it again, and what it says.
const HIDE: f32 = 24.0;
const HIDE_WORD: &str = "Hide";
const SHOW_WORD: &str = "Show";
const MENU: f32 = 40.0;
const NEW_BUTTON: f32 = 40.0;
const CHIP: f32 = 22.0;
/// The longest name on a chip; what is longer is cut.
const CHIP_NAME: f32 = 160.0;
const CHIP_PADDING: f32 = 8.0;

/// What the column remembers while StarVizion runs.
#[derive(Default)]
pub struct HoloFrameCards {
    renaming: Option<Renaming<HoloFrameId>>,
    /// Why a name or a file was refused, until dismissed or the next "Rename…".
    refused: Option<String>,
    /// What was exported, imported or put back last, until dismissed.
    done: Option<String>,
    /// The HoloFrame the user is asked about deleting.
    deleting: Option<HoloFrameId>,
    /// One just made, to be scrolled into view.
    just_made: Option<HoloFrameId>,
}

impl HoloFrameCards {
    /// Brings the card of a new HoloFrame into view.
    pub fn made(&mut self, id: HoloFrameId) {
        self.just_made = Some(id);
    }

    /// Says above the HoloFrames that something was done, in place of what was said there.
    pub fn say_done(&mut self, message: String) {
        self.refused = None;
        self.done = Some(message);
    }

    /// Takes that away: something was undone.
    pub fn forget_done(&mut self) {
        self.done = None;
    }

    /// Says above the HoloFrames why something was not done.
    pub fn refuse(&mut self, message: String) {
        tracing::warn!("{message}");
        self.done = None;
        self.refused = Some(message);
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        library: &Library,
        windows: &VizletWindows,
    ) -> Option<HoloFrameAction> {
        let mut action = self.ask_about_deleting(ui, library, windows);
        // WHY: from the right, so the button to drop on has all the width that is left.
        let row = vec2(ui.available_width(), NEW_BUTTON);
        let layout = egui::Layout::right_to_left(Align::Center);
        let buttons = ui.allocate_ui_with_layout(row, layout, |ui| {
            let import = card::import_button(ui);
            let new = egui::Button::new("+ New HoloFrame (or drop a Vizlet here)").wrap();
            let new = ui.add_sized(vec2(ui.available_width(), NEW_BUTTON), new);
            (import, new)
        });
        let (import, button) = buttons.inner;
        if import {
            action = Some(HoloFrameAction::Import);
        }
        if button.clicked() {
            action = Some(HoloFrameAction::New(None));
        }
        if let Some(vizlet) = dropped_on(ui, button.rect, |_| true) {
            action = Some(HoloFrameAction::New(Some(vizlet)));
        }
        card::refusal(ui, &mut self.refused);
        card::done(ui, &mut self.done);
        ui.add_space(4.0);
        let mut holoframes: Vec<&HoloFrame> = library.holoframes().collect();
        if holoframes.is_empty() {
            ui.weak("No HoloFrames yet. A HoloFrame turns a group of Vizlets on and off together.");
            return action;
        }
        holoframes.sort_unstable_by_key(|holoframe| &holoframe.name);
        ui.spacing_mut().item_spacing.y = GAP;
        egui::ScrollArea::vertical()
            .id_salt("holoframe_cards")
            .auto_shrink(false)
            .show(ui, |ui| {
                for holoframe in holoframes {
                    let state = windows.holoframe(holoframe.id());
                    let done = self.card(ui, library, holoframe, state);
                    action = done.or(action.take());
                }
            });
        action
    }

    fn card(
        &mut self,
        ui: &mut Ui,
        library: &Library,
        holoframe: &HoloFrame,
        state: HoloFrameState,
    ) -> Option<HoloFrameAction> {
        let id = holoframe.id();
        // WHY: a scope that takes clicks lies behind what is on it, so the buttons on the card keep theirs.
        let scope = UiBuilder::new()
            .scope_id(Id::unique(("holoframe_card", id)))
            .sense(Sense::click());
        let look = egui::Frame::new()
            .fill(ui.visuals().widgets.inactive.weak_bg_fill)
            .corner_radius(6)
            .inner_margin(INSET);
        let shown = ui.scope_builder(scope, |ui| {
            let card = look.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = Vec2::splat(INSET);
                let asked = self.header(ui, library, holoframe, state);
                let taken_out = chips(ui, library, holoframe);
                asked.or(taken_out.map(|vizlet| HoloFrameAction::TakeOut(id, vizlet)))
            });
            card.inner
        });
        let opened = shown.response.double_clicked();
        if self.just_made.take_if(|made| *made == id).is_some() {
            shown.response.scroll_to_me(None);
        }
        let rect = shown.response.rect;
        let dropped = dropped_on(ui, rect, |vizlet| !holoframe.has(vizlet));
        dropped
            .map(|vizlet| HoloFrameAction::PutIn(id, vizlet, None))
            .or(shown.inner)
            .or(opened.then_some(HoloFrameAction::Open(id)))
    }

    /// The buttons, the name and the "···" menu.
    fn header(
        &mut self,
        ui: &mut Ui,
        library: &Library,
        holoframe: &HoloFrame,
        state: HoloFrameState,
    ) -> Option<HoloFrameAction> {
        let id = holoframe.id();
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEADER), Sense::hover());
        let (switches, rest) = rect.split_left_right_at_x(rect.left() + switches_width(ui, true));
        let (strip, menu) = rest.split_left_right_at_x(rest.right() - MENU);
        let mut action = switches_in(ui, switches, holoframe, state, true);
        let typed = card::name(ui, strip, (id, &holoframe.name), &mut self.renaming);
        match typed.map(|typed| library.new_name_of_holoframe(holoframe, &typed)) {
            Some(Ok(new)) => action = new.map(|new| HoloFrameAction::Rename(id, new)).or(action),
            Some(Err(error)) => self.refuse(error.to_string()),
            None => {}
        }
        let layout = egui::Layout::right_to_left(Align::Center);
        let place = UiBuilder::new().max_rect(menu).layout(layout);
        let mut ui = ui.new_child(place.id_salt(("holoframe_menu", id)));
        ui.menu_button("···", |ui| {
            if ui.button("Edit").clicked() {
                action = Some(HoloFrameAction::Open(id));
            }
            if ui.button("Rename…").clicked() {
                self.refused = None;
                self.renaming = Some(Renaming::new(id, &holoframe.name));
            }
            if ui.button("Save to Library").clicked() {
                action = Some(HoloFrameAction::Save(id));
            }
            if ui.button("Export…").clicked() {
                action = Some(HoloFrameAction::Export(id));
            }
            if ui.button("Delete…").clicked() {
                self.deleting = Some(id);
            }
        });
        action
    }

    /// The question before a HoloFrame is deleted, while it is open.
    fn ask_about_deleting(
        &mut self,
        ui: &mut Ui,
        library: &Library,
        windows: &VizletWindows,
    ) -> Option<HoloFrameAction> {
        let id = self.deleting?;
        let Some(holoframe) = library.holoframe(id) else {
            self.deleting = None;
            return None;
        };
        let go_off = if windows.holoframe(id) != HoloFrameState::Off {
            "It is on: the windows of the Vizlets that follow it close, unless another HoloFrame keeps them on. "
        } else {
            ""
        };
        let text = format!(
            "Are you sure? Only the HoloFrame \"{}\" is deleted, and not the Vizlets in it. \
             {go_off}Undo brings it back until StarVizion closes.",
            holoframe.name
        );
        let title = "Delete this HoloFrame?";
        let confirmed = card::confirm_delete(ui, "library_delete_holoframe_modal", title, &text)?;
        self.deleting = None;
        confirmed.then_some(HoloFrameAction::Delete(id))
    }
}

/// How wide the dark part with the two round buttons is. With a label, it has room for the longest one, so that what
/// is beside it stays where it is whatever the HoloFrame is.
fn round_width(ui: &Ui, with_label: bool) -> f32 {
    let buttons = 2.0 * (INSET + ROUND) + INSET;
    if !with_label {
        return buttons;
    }
    let states = [(false, false), (true, false), (true, true)];
    let words = states.map(|(is_on, is_hidden)| card::state_words(is_on, is_hidden).0);
    let widths = words.map(|word| card::badge_size(ui, word).x);
    INSET + widths.into_iter().fold(0.0, f32::max) + buttons
}

/// How large the button that hides and shows is, with either word on it.
fn hide_size(ui: &Ui) -> Vec2 {
    let words = [HIDE_WORD, SHOW_WORD].map(|word| card::text_size(ui, word, TextStyle::Button));
    let text = words.into_iter().fold(Vec2::ZERO, Vec2::max);
    let with_padding = text + 2.0 * ui.spacing().button_padding;
    vec2(with_padding.x, with_padding.y.max(HIDE))
}

/// How wide [`switches_in`] is: the same whether the HoloFrame is off, on or hidden.
fn switches_width(ui: &Ui, with_label: bool) -> f32 {
    round_width(ui, with_label) + INSET + hide_size(ui).x
}

/// The round buttons that turn the HoloFrame on or off and start it with StarVizion, and while it is on the one that
/// hides it or shows it again.
pub fn switches(
    ui: &mut Ui,
    holoframe: &HoloFrame,
    state: HoloFrameState,
) -> Option<HoloFrameAction> {
    let size = vec2(switches_width(ui, false), HEADER);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut buttons = rect;
    if state == HoloFrameState::Off {
        buttons.max.x = rect.left() + round_width(ui, false);
    }
    // WHY: behind the buttons, which take only clicks, or a drag that starts on one would move the node under it.
    let id = Id::unique(("holoframe_buttons", holoframe.id()));
    ui.interact(buttons, id, Sense::drag());
    switches_in(ui, rect, holoframe, state, false)
}

/// The same, after a label with what the HoloFrame is if it is to be `with_label`.
fn switches_in(
    ui: &mut Ui,
    rect: Rect,
    holoframe: &HoloFrame,
    state: HoloFrameState,
    with_label: bool,
) -> Option<HoloFrameAction> {
    let id = holoframe.id();
    let is_on = state != HoloFrameState::Off;
    let is_hidden = state.is_hidden();
    let width = round_width(ui, with_label);
    let (round, rest) = rect.split_left_right_at_x(rect.left() + width);
    let asked = round_buttons(ui, round, holoframe, state, with_label);
    if asked.is_some() {
        return asked;
    }
    if !is_on {
        return None;
    }
    let (word, hint) = if is_hidden {
        (SHOW_WORD, "Show its Vizlets again")
    } else {
        (
            HIDE_WORD,
            "Make its Vizlets invisible. They stay on, so OBS and Desktop+ keep their windows.",
        )
    };
    let size = hide_size(ui);
    let place = Rect::from_min_size(rest.min + vec2(INSET, (HEADER - size.y) / 2.0), size);
    let place = UiBuilder::new().max_rect(place);
    // WHY: an id of its own, so a click does not go to whatever is drawn there next.
    let mut ui = ui.new_child(place.id_salt(("holoframe_hide", id)));
    // WHY: a card has the colour of a button, which could not be told from its name.
    let visuals = ui.visuals_mut();
    visuals.widgets.inactive.weak_bg_fill = visuals.extreme_bg_color;
    // WHY: the user cannot show what the trigger hides.
    let can_click = state != HoloFrameState::HiddenByTrigger;
    let button = ui.add_enabled_ui(can_click, |ui| ui.add_sized(size, egui::Button::new(word)));
    let why = "Its trigger hides it now. It is set in the HoloFrame Editor.";
    let button = button.inner.on_hover_text(hint).on_disabled_hover_text(why);
    let clicked = button.clicked();
    clicked.then_some(HoloFrameAction::Hide(id, !is_hidden))
}

/// On/Off and "Start with StarVizion", after ON or OFF if they are `with_label`.
fn round_buttons(
    ui: &Ui,
    rect: Rect,
    holoframe: &HoloFrame,
    state: HoloFrameState,
    with_label: bool,
) -> Option<HoloFrameAction> {
    // WHY: dark in every theme, as the pictures on the Vizlets' cards are, for the same colours on it.
    ui.painter().rect_filled(rect, 4.0, POSTER.back);
    let (id, is_on) = (holoframe.id(), state != HoloFrameState::Off);
    if with_label {
        let (word, colour) = card::state_words(is_on, state.is_hidden());
        let height = card::badge_size(ui, word).y;
        let at = rect.left_center() + vec2(INSET, -height / 2.0);
        card::paint_badge_at(ui, at, word, colour, POSTER.badge);
    }
    let start = rect.right_center() - vec2(INSET + ROUND / 2.0, 0.0);
    let start = Rect::from_center_size(start, Vec2::splat(ROUND));
    let power = start.translate(vec2(-ROUND - INSET, 0.0));

    let hint = if is_on {
        "Turn off (closes the windows of the Vizlets that follow it)"
    } else {
        "Turn on (opens the windows of the Vizlets that follow it)"
    };
    let of_power = Id::unique(("holoframe_on_off", id));
    if window_controls::power_button(ui, power, of_power, is_on, hint).clicked() {
        return Some(HoloFrameAction::Switch(id, !is_on));
    }
    let starts = holoframe.open_at_start;
    let hint = if starts {
        "Start this HoloFrame with StarVizion: on"
    } else {
        "Start this HoloFrame with StarVizion: off"
    };
    let of_start = Id::unique(("holoframe_start", id));
    let start = window_controls::start_button(ui, start, of_start, starts, hint);
    (start.clicked()).then_some(HoloFrameAction::SetOpenAtStart(id, !starts))
}

/// The Vizlets in it, each with a × that takes it out. Returns the one to take out.
fn chips(ui: &mut Ui, library: &Library, holoframe: &HoloFrame) -> Option<VizletId> {
    if holoframe.vizlets().len() == 0 {
        ui.weak("Drag Vizlets here");
        return None;
    }
    let mut taken_out = None;
    ui.horizontal_wrapped(|ui| {
        for vizlet in holoframe.vizlets() {
            let Some(name) = library.vizlet_name(vizlet) else {
                continue;
            };
            if chip(ui, name, Id::unique(("chip", holoframe.id(), vizlet))) {
                taken_out = Some(vizlet);
            }
        }
    });
    taken_out
}

/// One Vizlet's name and its ×. Returns whether the × was clicked.
fn chip(ui: &mut Ui, name: &str, id: Id) -> bool {
    let visuals = ui.visuals().clone();
    let font = TextStyle::Body.resolve(ui.style());
    let mut job = LayoutJob::simple_singleline(name.to_owned(), font, visuals.text_color());
    job.wrap = TextWrapping::truncate_at_width(CHIP_NAME);
    let words = ui.painter().layout_job(job);
    let size = vec2(CHIP_PADDING + words.size().x + CHIP, CHIP);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, CHIP / 2.0, visuals.extreme_bg_color);
    let at = rect.left_center() + vec2(CHIP_PADDING, -words.size().y / 2.0);
    ui.painter().galley(at, words, visuals.text_color());
    response.on_hover_text(name);
    let cross = rect.with_min_x(rect.right() - CHIP);
    let button = card::button_over(ui, cross, id, &format!("Take {name} out"));
    let colour = if button.hovered() || button.has_focus() {
        visuals.strong_text_color()
    } else {
        visuals.weak_text_color()
    };
    let (at, middle) = (cross.center(), egui::Align2::CENTER_CENTER);
    ui.painter()
        .text(at, middle, "×", FontId::proportional(14.0), colour);
    button.clicked()
}

/// As [`dropped`], for one of the user's Vizlets.
pub fn dropped_on(ui: &Ui, rect: Rect, takes: impl Fn(VizletId) -> bool) -> Option<VizletId> {
    let vizlet = dropped(ui, rect, |vizlet: &DraggedVizlet| takes(vizlet.id))?;
    Some(vizlet.id)
}

/// Outlines `rect` while something it `takes` is dragged, thicker under the pointer. Returns that once it is dropped
/// there.
pub fn dropped<T: Send + Sync + 'static>(
    ui: &Ui,
    rect: Rect,
    takes: impl Fn(&T) -> bool,
) -> Option<Arc<T>> {
    let dragged = egui::DragAndDrop::payload::<T>(ui.ctx())?;
    if !takes(&dragged) {
        return None;
    }
    let (pointer, released) =
        ui.input(|input| (input.pointer.interact_pos(), input.pointer.any_released()));
    // WHY: a card can be partly scrolled out of view.
    let in_view = rect.intersect(ui.clip_rect());
    let over = pointer.is_some_and(|pos| in_view.contains(pos));
    let line = (if over { 3.0 } else { 1.0 }, theme::palette(ui.ctx()).hot);
    ui.painter()
        .rect_stroke(rect, 6.0, line, StrokeKind::Inside);
    (over && released).then_some(dragged)
}
