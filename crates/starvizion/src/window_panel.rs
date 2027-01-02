//! The right pane's Vizlet Window tab (`docs/ui-layout.md`, Vizlet Window Panel): what the
//! Vizlet is called, which HoloFrames it is in, where its window is and how it behaves, what hides it and how, and what
//! it draws.

use std::time::Duration;

use eframe::egui::{self, Id, PopupCloseBehavior, Ui};
use starvizion_model::{
    CaptureBackground, HoloFrame, Library, Rgba, ShowKind, ShowWhen, Transition, TransitionKind,
    Vizlet, VizletId, WindowPosition, WindowSettings, WindowSize,
};

use crate::colour_picker::{self, Alpha};
use crate::follow::Follow;
use crate::graph_editor::committed_text;
use crate::holoframe_cards::HoloFrameAction;
use crate::number_box::{self, Numbers};
use crate::own_window;
use crate::plugins::{self, Plugins};
use crate::show_when_rows;
use crate::vizlet_windows::Readout;

/// The farthest place a window can be given, in points. Far more than any desk of monitors.
const FARTHEST: f64 = 100_000.0;
/// How wide the name's and a new tag's field are.
const NAME_WIDTH: f32 = 200.0;
const TAG_WIDTH: f32 = 100.0;

/// What the outline is for, on its checkbox and on the Vizlet node's button.
pub const OUTLINE_HELP: &str = "A thin line around the window's edge, so an empty Vizlet is easy to find. OBS and the \
     headset show it too.";

/// What the user changed.
#[derive(Debug, Default)]
pub struct WindowEdits {
    /// The name typed, which can still be refused.
    pub name: Option<String>,
    pub tags: Option<Vec<String>>,
    pub window: Option<WindowSettings>,
    pub show_when: Option<ShowWhen>,
    /// It was put into a HoloFrame, or taken out of one, or is to follow those it is in or not.
    pub holoframe: Option<HoloFrameAction>,
    /// Hide the Vizlet and show it again.
    pub try_transition: bool,
}

/// `vizlet`'s settings, and what its window drew lately (`readout`, `None` while it has no
/// window). The HoloFrames are those in `library`, and `plugins` have the states for its show/hide trigger.
pub fn show(
    ui: &mut Ui,
    vizlet: &Vizlet,
    library: &Library,
    plugins: Plugins<'_>,
    readout: Option<Readout>,
) -> WindowEdits {
    egui::ScrollArea::vertical()
        .show(ui, |ui| {
            let mut edits = identity(ui, vizlet, library);
            let mut window = vizlet.window.clone();
            ui.separator();
            size_and_position(ui, vizlet.id(), &mut window);
            ui.separator();
            let follow = Follow::of(library, vizlet.id());
            if let Some(follows) = behaviour(ui, &mut window, &follow) {
                edits.holoframe = Some(HoloFrameAction::Follow(vizlet.id(), follows));
            }
            ui.separator();
            let mut when = vizlet.show_when.clone();
            when_to_show(ui, &mut when, plugins);
            edits.show_when = (when != vizlet.show_when).then_some(when);
            ui.separator();
            let id = field(vizlet.id(), "transition");
            let is_on = readout.is_some();
            edits.try_transition = show_and_hide(ui, id, &mut window.transition, is_on);
            ui.separator();
            capture(ui, &mut window);
            ui.separator();
            show_readout(ui, readout);
            edits.window = (window != vizlet.window).then_some(window);
            edits
        })
        .inner
}

/// The id of one of the panel's fields for the Vizlet `id`.
fn field(id: VizletId, name: &str) -> Id {
    Id::unique(("vizlet_window", id, name))
}

/// The name, the tags, the HoloFrames, and the id, which cannot be changed.
fn identity(ui: &mut Ui, vizlet: &Vizlet, library: &Library) -> WindowEdits {
    let id = vizlet.id();
    let mut edits = WindowEdits::default();
    egui::Grid::new(field(id, "identity"))
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Name");
            let name = field(id, "name");
            edits.name = committed_text(ui, name, &vizlet.name, NAME_WIDTH, false);
            ui.end_row();
            ui.label("Tags");
            edits.tags = tags(ui, id, &vizlet.tags);
            ui.end_row();
            ui.label("Member of");
            edits.holoframe = member_of(ui, id, library);
            ui.end_row();
            ui.label("ID");
            ui.add(egui::Label::new(egui::RichText::new(id.to_string()).small()).selectable(true));
            ui.end_row();
        });
    edits
}

/// The tags, each with an ×, and a field for a new one. Returns the tags if they changed.
fn tags(ui: &mut Ui, id: VizletId, tags: &[String]) -> Option<Vec<String>> {
    let mut removed = None;
    let mut typed = None;
    ui.horizontal_wrapped(|ui| {
        for (index, tag) in tags.iter().enumerate() {
            ui.label(tag);
            let remove = ui.push_id(index, |ui| ui.small_button("×")).inner;
            if remove.on_hover_text("Remove this tag").clicked() {
                removed = Some(index);
            }
        }
        typed = committed_text(ui, field(id, "tag"), "", TAG_WIDTH, false);
    });
    let mut changed = tags.to_vec();
    if let Some(index) = removed {
        changed.remove(index);
    }
    if let Some(tag) = typed {
        add_tag(&mut changed, &tag);
    }
    (changed != tags).then_some(changed)
}

/// The list of HoloFrames, those the Vizlet is in ticked, with a new one at its end. It stays open while they are
/// ticked.
fn member_of(ui: &mut Ui, id: VizletId, library: &Library) -> Option<HoloFrameAction> {
    let mut holoframes: Vec<&HoloFrame> = library.holoframes().collect();
    holoframes.sort_unstable_by_key(|holoframe| &holoframe.name);
    let with_it = holoframes.iter().filter(|holoframe| holoframe.has(id));
    let names: Vec<&str> = with_it.map(|holoframe| holoframe.name.as_str()).collect();
    let shown = if names.is_empty() {
        "No HoloFrame".to_owned()
    } else {
        names.join(", ")
    };
    let mut action = None;
    let list = egui::ComboBox::from_id_salt(field(id, "member_of"))
        .width(NAME_WIDTH)
        .truncate()
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .selected_text(shown.as_str())
        .show_ui(ui, |ui| {
            for holoframe in holoframes {
                let mut is_in = holoframe.has(id);
                if ui.checkbox(&mut is_in, &holoframe.name).clicked() {
                    action = Some(if is_in {
                        HoloFrameAction::PutIn(holoframe.id(), id, None)
                    } else {
                        HoloFrameAction::TakeOut(holoframe.id(), id)
                    });
                }
            }
            if ui.button("+ New HoloFrame…").clicked() {
                action = Some(HoloFrameAction::New(Some(id)));
            }
        });
    list.response.on_hover_text(shown);
    action
}

/// Adds a tag as typed, unless it is blank or there already, whatever its capitals.
fn add_tag(tags: &mut Vec<String>, typed: &str) {
    let tag = typed.trim();
    let known = |known: &String| known.to_lowercase() == tag.to_lowercase();
    if !tag.is_empty() && !tags.iter().any(known) {
        tags.push(tag.to_owned());
    }
}

fn size_and_position(ui: &mut Ui, id: VizletId, window: &mut WindowSettings) {
    let sizes = Numbers::within(1.0..=f64::from(WindowSize::LARGEST));
    let places = Numbers::within(-FARTHEST..=FARTHEST);
    let number = |ui: &mut Ui, name: &str, value: f32, numbers: &Numbers| {
        ui.label(name);
        let mut value = f64::from(value);
        let (_, changed) = number_box::show(ui, field(id, name), &mut value, numbers, None);
        changed.then_some(value as f32)
    };
    egui::Grid::new(field(id, "size"))
        .num_columns(4)
        .show(ui, |ui| {
            let (width, height) = (window.size.width(), window.size.height());
            let new_width = number(ui, "Width", width, &sizes);
            let new_height = number(ui, "Height", height, &sizes);
            ui.end_row();
            if new_width.is_some() || new_height.is_some() {
                let size =
                    WindowSize::new(new_width.unwrap_or(width), new_height.unwrap_or(height));
                window.size = size.unwrap_or(window.size);
            }
            let WindowPosition { x, y } = window.position;
            window.position = WindowPosition {
                x: number(ui, "X", x, &places).unwrap_or(x),
                y: number(ui, "Y", y, &places).unwrap_or(y),
            };
            ui.end_row();
        });
}

/// Whether the window follows the Vizlet's HoloFrames and opens by itself, and under a line how it behaves. Returns
/// whether it is to follow them, if that was clicked.
fn behaviour(ui: &mut Ui, window: &mut WindowSettings, follow: &Follow) -> Option<bool> {
    let mut follows = follow.is_on();
    let checkbox = egui::Checkbox::new(&mut follows, "Follow HoloFrame");
    let is_clicked = ui
        .add_enabled(follow.can_change(), checkbox)
        .on_hover_text(follow.meaning())
        .on_disabled_hover_text(follow.meaning())
        .clicked();
    let open_at_start = "Open when StarVizion starts";
    if follow.is_on() {
        let mut opens = follow.opens_at_start();
        ui.add_enabled(false, egui::Checkbox::new(&mut opens, open_at_start))
            .on_disabled_hover_text(follow.start_hint());
    } else {
        ui.checkbox(&mut window.open_at_start, open_at_start);
    }
    ui.separator();
    ui.checkbox(&mut window.always_on_top, "Always on top");
    ui.checkbox(&mut window.click_through, "Click-through")
        .on_hover_text(
            "The mouse passes through the window to the game. Turn it off here to drag or \
             right-click the window.",
        );
    ui.checkbox(&mut window.locked, "Locked")
        .on_hover_text("The window cannot be dragged.");
    ui.checkbox(&mut window.outline, "Show outline")
        .on_hover_text(OUTLINE_HELP);
    is_clicked.then_some(follows)
}

/// The Vizlet's own show/hide trigger.
fn when_to_show(ui: &mut Ui, when: &mut ShowWhen, plugins: Plugins<'_>) {
    ui.label("When to show").on_hover_text(
        "A state from a plugin can hide this Vizlet while it is on, and show it again. Hidden, its window stays, so \
         OBS and Desktop+ keep it. If it follows HoloFrames that are on, one of them has to show it too.",
    );
    let kinds = [ShowKind::Always, ShowKind::ShowWhile, ShowKind::HideWhile];
    show_when_rows::kinds(ui, &mut when.kind, &kinds);
    if when.kind == ShowKind::Always {
        return;
    }
    for plugin in plugins.iter() {
        let description = plugin.description();
        if plugins::states(description).next().is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.label(&description.name);
                show_when_rows::states(ui, description, when);
            });
        }
    }
    show_when_rows::unknown(ui, plugins, when, |_| true);
    if when.states().is_empty() {
        ui.weak("Tick a state. Until then it is always shown.");
    }
}

/// How the Vizlet goes when it is hidden and comes back. Returns whether that is to be tried, which only one that
/// `is_on` can.
fn show_and_hide(ui: &mut Ui, id: Id, transition: &mut Transition, is_on: bool) -> bool {
    ui.label("Showing and hiding").on_hover_text(
        "How this Vizlet goes when its HoloFrame or a state hides it, and comes back when it is shown again. \
         Its sounds fade over the same time.",
    );
    let Transition { kind, seconds } = transition;
    transition_kind(ui, kind);
    ui.horizontal(|ui| {
        if *kind != TransitionKind::None {
            let numbers = Numbers {
                step: 0.1,
                ..Numbers::within(Transition::SECONDS)
            };
            ui.label("Seconds");
            number_box::show(ui, id.with("seconds"), seconds, &numbers, None);
        }
        ui.add_enabled(is_on, egui::Button::new("Try"))
            .on_hover_text("Hides the Vizlet and shows it again.")
            .on_disabled_hover_text("Turn the Vizlet on to try it.")
            .clicked()
    })
    .inner
}

/// None, Fade or Slide, and the side it slides to.
fn transition_kind(ui: &mut Ui, kind: &mut TransitionKind) {
    let is_slide = |kind| !matches!(kind, TransitionKind::None | TransitionKind::Fade);
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(kind, TransitionKind::None, "None")
            .on_hover_text("It is gone at once.");
        ui.selectable_value(kind, TransitionKind::Fade, "Fade");
        let slides = is_slide(*kind);
        if ui.selectable_label(slides, "Slide").clicked() && !slides {
            *kind = TransitionKind::Left;
        }
    });
    if !is_slide(*kind) {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Side")
            .on_hover_text("Where it slides out of its window, and in again.");
        for (side, name) in [
            (TransitionKind::Left, "Left"),
            (TransitionKind::Right, "Right"),
            (TransitionKind::Top, "Top"),
            (TransitionKind::Bottom, "Bottom"),
        ] {
            ui.selectable_value(kind, side, name);
        }
    });
}

/// Whether other programs are to capture the window, and what is behind the drawing then. There is
/// no switch for the overlay: a Vizlet has one window, which always is one (D81).
fn capture(ui: &mut Ui, window: &mut WindowSettings) {
    ui.checkbox(&mut window.capture_window, "Capture window")
        .on_hover_text("For OBS and Desktop+, which show this window in their own picture.");
    if window.always_on_top && own_window::game_covers(window) {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "⚠ A game that fills the screen, borderless too, covers this window while Capture \
             window is on. Turn it off to keep the window above the game.",
        );
    }
    ui.add_enabled_ui(window.capture_window, |ui| {
        ui.horizontal(|ui| {
            ui.label("Background");
            let background = &mut window.capture_background;
            let transparent = *background == CaptureBackground::Transparent;
            if ui.selectable_label(transparent, "Transparent").clicked() {
                *background = CaptureBackground::Transparent;
            }
            if ui.selectable_label(!transparent, "Colour").clicked() && transparent {
                *background = CaptureBackground::Solid(Rgba::opaque(0, 0, 0));
            }
            if let CaptureBackground::Solid(color) = background {
                colour_picker::button(ui, color, Alpha::OwnBox);
            }
        });
    });
}

/// Frames the window drew in the last second and their average time, so a pilot can see a
/// Vizlet costs little beside the game.
fn show_readout(ui: &mut Ui, readout: Option<Readout>) {
    let Some(readout) = readout else {
        ui.weak("The window is off.");
        return;
    };
    ui.label(format!(
        "Window: {} frames/s, {:.2} ms per frame",
        readout.frames, readout.milliseconds
    ))
    .on_hover_text(
        "Frames this Vizlet's window drew in the last second, and the average time of each, from \
         reading input to showing the frame. A Vizlet with nothing moving draws nothing.",
    );
    // WHY: the readout changes while nothing else in the main window does.
    ui.ctx().request_repaint_after(Duration::from_secs(1));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_is_added_once_and_a_blank_one_never() {
        let mut tags = vec!["Racing".to_owned()];
        for typed in ["  Elite ", "racing", "", "   "] {
            add_tag(&mut tags, typed);
        }
        assert_eq!(tags, ["Racing", "Elite"]);
    }
}
