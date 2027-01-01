//! The left pane of the HoloFrame Editor (`docs/ui-layout.md`, The HoloFrame Editor; D113): the plugins that have
//! lasting states, and every Vizlet the user has, each to be dragged onto the graph or put in with its +.

use eframe::egui::{
    self, Align, Color32, CornerRadius, Id, Label, Layout, Rect, RichText, Sense, Ui, UiBuilder,
    Vec2, pos2, vec2,
};
use starvizion_model::{HoloFrame, Library, PluginState, VizletId};
use starvizion_provider_api::Description;

use crate::card;
use crate::card_pictures::{PictureOf, Shown};
use crate::device_icon;
use crate::holoframe_cards::{DraggedVizlet, HoloFrameAction};
use crate::plugins::{self, Plugins};

/// A line, and the picture on it.
const ROW: f32 = 48.0;
const THUMBNAIL: f32 = 40.0;
/// The room for "+" or "✔" at the end of a line.
const ROW_END: f32 = 30.0;

/// A plugin while its line is dragged.
#[derive(Debug, Clone)]
pub(super) struct DraggedPlugin {
    pub(super) id: String,
    name: String,
    pub(super) only_state: Option<PluginState>,
}

pub(super) fn show(
    ui: &mut Ui,
    holoframe: &HoloFrame,
    (library, plugins): (&Library, Plugins<'_>),
    picture_of: &mut PictureOf<'_>,
) -> Option<HoloFrameAction> {
    ui.strong("Plugins")
        .on_hover_text("Their states can hide this HoloFrame's Vizlets, and show them again.");
    let plugin = plugin_rows(ui, holoframe, plugins);
    ui.separator();
    ui.strong("Vizlets");
    plugin.or(vizlet_rows(ui, holoframe, library, picture_of))
}

/// The state of a plugin that has only one. It is ticked as the plugin is put in, which then works at once.
fn only_state(description: &Description) -> Option<PluginState> {
    let mut states = plugins::states(description);
    let first = states.next()?;
    let is_only = states.next().is_none();
    is_only.then(|| plugins::state_of(description, first))
}

fn plugin_rows(
    ui: &mut Ui,
    holoframe: &HoloFrame,
    plugins: Plugins<'_>,
) -> Option<HoloFrameAction> {
    let mut put_in = None;
    for plugin in plugins.iter() {
        let description = plugin.description();
        if plugins::states(description).next().is_none() {
            continue;
        }
        let Description { id, name, icon, .. } = description;
        let is_in = holoframe.plugins().any(|other| other == id);
        let line = (Id::unique(("holoframe_plugin", id)), name.as_str());
        let done = row(ui, line, is_in, |ui, rect| {
            let [red, green, blue] = icon.colour;
            let colour = Color32::from_rgb(red, green, blue);
            device_icon::paint_letters(ui.painter(), rect, &icon.letters, colour);
        });
        match done {
            Some(Done::Dragged) => {
                let dragged = DraggedPlugin {
                    id: id.clone(),
                    name: name.clone(),
                    only_state: only_state(description),
                };
                egui::DragAndDrop::set_payload(ui.ctx(), dragged);
            }
            Some(Done::PutIn) => {
                let state = only_state(description);
                let action = HoloFrameAction::PutPluginIn(holoframe.id(), id.clone(), state, None);
                put_in = Some(action);
            }
            None => {}
        }
    }
    if let Some(dragged) = egui::DragAndDrop::payload::<DraggedPlugin>(ui.ctx()) {
        card::paint_dragged(ui.ctx(), &dragged.name);
    }
    put_in
}

fn vizlet_rows(
    ui: &mut Ui,
    holoframe: &HoloFrame,
    library: &Library,
    picture_of: &mut PictureOf<'_>,
) -> Option<HoloFrameAction> {
    let vizlets = library.vizlet_names();
    let mut vizlets: Vec<(&str, VizletId)> = vizlets.map(|(id, name)| (name, id)).collect();
    if vizlets.is_empty() {
        ui.weak("No Vizlets yet.");
        return None;
    }
    vizlets.sort_unstable_by_key(|&(name, _)| name);
    let mut put_in = None;
    egui::ScrollArea::vertical()
        .id_salt("holoframe_vizlets")
        .auto_shrink(false)
        .show_rows(ui, ROW, vizlets.len(), |ui, rows| {
            for &(name, id) in &vizlets[rows] {
                let picture = picture_of(Shown::Item(id.into()));
                let line = (Id::unique(("holoframe_vizlet", id)), name);
                let done = row(ui, line, holoframe.has(id), |ui, rect| {
                    card::paint_poster(ui, rect, picture.as_ref(), CornerRadius::same(4));
                });
                match done {
                    Some(Done::Dragged) => {
                        let name = name.to_owned();
                        egui::DragAndDrop::set_payload(ui.ctx(), DraggedVizlet { id, name });
                    }
                    Some(Done::PutIn) => {
                        put_in = Some(HoloFrameAction::PutIn(holoframe.id(), id, None));
                    }
                    None => {}
                }
            }
        });
    if let Some(dragged) = egui::DragAndDrop::payload::<DraggedVizlet>(ui.ctx()) {
        card::paint_dragged(ui.ctx(), &dragged.name);
    }
    put_in
}

/// What the user did with a line.
enum Done {
    /// Started to drag it.
    Dragged,
    /// Clicked its +.
    PutIn,
}

/// One line, with the small picture `paint` draws. One that `is_in` the HoloFrame already is neither dragged nor put
/// in.
fn row(
    ui: &mut Ui,
    (id, name): (Id, &str),
    is_in: bool,
    paint: impl FnOnce(&Ui, Rect),
) -> Option<Done> {
    let size = vec2(ui.available_width(), ROW);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    // WHY: an id of its own, so a line scrolled out of view while it is dragged stays dragged.
    let line = ui.interact(rect, id, Sense::drag());
    let at = pos2(rect.left(), rect.center().y - THUMBNAIL / 2.0);
    let thumbnail = Rect::from_min_size(at, Vec2::splat(THUMBNAIL));
    paint(ui, thumbnail);
    let (words, end) = rect.split_left_right_at_x(rect.right() - ROW_END);
    let words = words.with_min_x(thumbnail.right() + ui.spacing().item_spacing.x);
    let layout = Layout::left_to_right(Align::Center);
    let mut words = ui.new_child(UiBuilder::new().max_rect(words).layout(layout));
    words.add(Label::new(name).selectable(false).truncate());
    // WHY: a child of its own, as what is put on `ui` itself moves the next line of the list.
    let place = Rect::from_center_size(end.center(), Vec2::splat(ROW_END - 6.0));
    let mut end = ui.new_child(UiBuilder::new().max_rect(place));
    if is_in {
        let mark = Label::new(RichText::new("✔").weak()).selectable(false);
        end.add_sized(place.size(), mark)
            .on_hover_text("It is in this HoloFrame");
        return None;
    }
    let is_dragged = line.drag_started();
    line.on_hover_text("Drag it onto the graph to put it in this HoloFrame");
    let put_in = end
        .add_sized(place.size(), egui::Button::new("+"))
        .on_hover_text("Put it in this HoloFrame")
        .clicked();
    if put_in {
        Some(Done::PutIn)
    } else {
        is_dragged.then_some(Done::Dragged)
    }
}
