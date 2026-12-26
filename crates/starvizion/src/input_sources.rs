//! The Editor's Input sources pane (`docs/ui-layout.md`, Input Sources; D61, D64): a search box,
//! the devices as icons to drag onto the graph, and the plugins. What a device's Signals do now is
//! on its node.

use std::num::NonZeroU16;

use eframe::egui::{
    self, Color32, CursorIcon, Id, Pos2, Rect, Response, RichText, Sense, Stroke, Ui, Vec2, pos2,
    text::LayoutJob, vec2,
};
use starvizion_input::SignalKind;
use starvizion_model::{DeviceIdentity, DeviceNode, NodeKind, PluginNode};
use starvizion_provider_api::Description;

use crate::device_names::numbered;
use crate::devices::{self, Devices};
use crate::youtube_chat::YouTubeChat;
use crate::{device_icon, plugins, theme, youtube_tab};

/// What is dragged out of the pane.
#[derive(Debug, Clone, PartialEq)]
pub enum DraggedInput {
    /// A device, as the node it makes. It is found again by its identity, so the graph still
    /// works after a replug or a restart.
    Device(DeviceNode),
    /// A plugin, as the node it makes, with its description's switches and folds (D83).
    Plugin(PluginNode),
}

impl DraggedInput {
    /// The node it makes, as a graph stores it.
    pub fn node_kind(&self) -> NodeKind {
        match self {
            DraggedInput::Device(device) => NodeKind::Device(device.clone()),
            DraggedInput::Plugin(plugin) => NodeKind::Plugin(plugin.clone()),
        }
    }
}

/// What the pane remembers between frames.
#[derive(Debug, Default)]
pub struct InputSourcesState {
    search: String,
    /// The YouTube plugin's connection is shown.
    youtube_open: bool,
}

const TILE: Vec2 = vec2(80.0, 78.0);
const ICON: f32 = 40.0;
/// How many of the Signals found are listed.
const MOST_FOUND: usize = 8;

/// `input_error` is why input did not start, if it did not. Returns the device clicked.
pub fn show(
    ui: &mut Ui,
    state: &mut InputSourcesState,
    devices: Devices,
    input_error: Option<&str>,
    youtube: &mut YouTubeChat,
) -> Option<DeviceIdentity> {
    ui.add(
        egui::TextEdit::singleline(&mut state.search)
            .hint_text("Search devices, plugins, Signals")
            .desired_width(f32::INFINITY),
    );
    if let Some(error) = input_error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    let search = state.search.trim().to_lowercase();
    heading(ui, "DEVICES");
    let clicked = device_tiles(ui, devices, &search);
    let description = starvizion_youtube::description();
    let items = items_found(description, &search);
    if !search.is_empty() {
        let mut found = signals_found(devices, &search);
        found.extend(items.iter().cloned());
        found_list(ui, &found);
    }
    heading(ui, "PLUGINS");
    let by_name = description.name.to_lowercase().contains(&search);
    if !by_name && items.is_empty() {
        ui.weak("None found.");
        return clicked;
    }
    if plugin_tile(ui, description, youtube, state.youtube_open).clicked() {
        state.youtube_open = !state.youtube_open;
    }
    if state.youtube_open {
        ui.separator();
        youtube_tab::show(ui, youtube);
    }
    clicked
}

fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).small().weak());
}

/// An icon for each device seen this session that `search` finds. Returns the one clicked.
fn device_tiles(ui: &mut Ui, devices: Devices, search: &str) -> Option<DeviceIdentity> {
    let mut clicked = None;
    let mut shown = 0;
    ui.horizontal_wrapped(|ui| {
        for entry in devices.table.devices() {
            let node = devices.new_node(entry);
            if !is_found(&node, devices, search) {
                continue;
            }
            shown += 1;
            if device_tile(ui, &node, devices).clicked() {
                clicked = Some(node.device);
            }
        }
    });
    if shown == 0 {
        ui.weak(if search.is_empty() {
            "No devices yet."
        } else {
            "None found."
        });
    }
    clicked
}

fn device_tile(ui: &mut Ui, node: &DeviceNode, devices: Devices) -> Response {
    let id = ui.make_persistent_id(("device", &node.device));
    let title = devices.title(node);
    let icon = devices.icon(node);
    let connected = devices.is_connected(node);
    let payload = DraggedInput::Device(node.clone());
    let response = draggable(ui, id, payload, |ui| {
        tile(ui, &title, Some(connected), |ui, rect| {
            device_icon::paint(ui.painter(), rect, icon, ui.visuals().text_color());
        });
    });
    response.on_hover_text(&node.model)
}

/// A plugin's icon, from its description. Dragged onto the graph, it makes the plugin's node;
/// clicked, its connection shows under it.
fn plugin_tile(
    ui: &mut Ui,
    description: &Description,
    youtube: &YouTubeChat,
    is_open: bool,
) -> Response {
    let connected = youtube_tab::shown_connected(youtube);
    let id = ui.make_persistent_id(("plugin", &description.id));
    let payload = DraggedInput::Plugin(plugins::new_node(description));
    let [red, green, blue] = description.icon.colour;
    let colour = Color32::from_rgb(red, green, blue);
    let response = draggable(ui, id, payload, |ui| {
        tile(ui, &description.name, connected, |ui, rect| {
            device_icon::paint_letters(ui.painter(), rect, &description.icon.letters, colour);
        });
    });
    if is_open {
        let stroke = ui.visuals().selection.stroke;
        let inside = egui::StrokeKind::Inside;
        ui.painter().rect_stroke(response.rect, 4.0, stroke, inside);
    }
    let hint = format!(
        "{}. Drag it onto the graph for its node; click it for its connection.",
        description.name
    );
    response.on_hover_text(hint)
}

/// An icon with its name under it, and a dot if it says whether it is `connected`.
fn tile(ui: &mut Ui, name: &str, connected: Option<bool>, paint: impl FnOnce(&Ui, Rect)) {
    let (rect, _) = ui.allocate_exact_size(TILE, Sense::hover());
    let top = pos2(rect.center().x, rect.top() + 4.0);
    let icon = Rect::from_min_size(top - vec2(ICON / 2.0, 0.0), Vec2::splat(ICON));
    paint(ui, icon);
    if let Some(connected) = connected {
        let at = icon.right_top() + vec2(5.0, 4.0);
        paint_status(ui, at, 4.0, connected);
    }
    let name = ui.painter().layout_job(name_job(ui, name));
    let at = pos2(rect.center().x, icon.bottom() + 6.0);
    let colour = ui.visuals().text_color();
    ui.painter().galley(at, name, colour);
}

/// The dot that says whether something is connected. Where colour is not enough, the one of what is
/// not is a ring.
pub fn paint_status(ui: &Ui, at: Pos2, radius: f32, connected: bool) {
    let palette = theme::palette(ui.ctx());
    let painter = ui.painter();
    if !connected && palette.patterns {
        let ring = Stroke::new(1.5, palette.off);
        painter.circle_stroke(at, radius - 0.75, ring);
        return;
    }
    let colour = if connected { palette.on } else { palette.off };
    painter.circle_filled(at, radius, colour);
}

/// A device's name on at most two lines.
fn name_job(ui: &Ui, name: &str) -> LayoutJob {
    let font = egui::TextStyle::Small.resolve(ui.style());
    let mut job = LayoutJob::simple(name.to_owned(), font, Color32::PLACEHOLDER, TILE.x - 4.0);
    job.wrap.max_rows = 2;
    job.halign = egui::Align::Center;
    job
}

/// Whether `search`, in lower case, is in the device's names or in one of its Signals'.
fn is_found(node: &DeviceNode, devices: Devices, search: &str) -> bool {
    device_is_called(node, devices, search)
        || signals_of(node)
            .any(|(kind, number)| signal_label(node, devices, kind, number, search).is_some())
}

fn device_is_called(node: &DeviceNode, devices: Devices, search: &str) -> bool {
    [devices.title(node), node.model.clone()]
        .iter()
        .any(|name| name.to_lowercase().contains(search))
}

fn signals_of(node: &DeviceNode) -> impl Iterator<Item = (SignalKind, NonZeroU16)> {
    [SignalKind::Axis, SignalKind::Button]
        .into_iter()
        .flat_map(|kind| {
            let numbers = devices::numbers(node, kind, &[]).into_iter();
            numbers.map(move |number| (kind, number))
        })
}

/// What a Signal is listed as, if `search` finds it by its name or its number.
fn signal_label(
    node: &DeviceNode,
    devices: Devices,
    kind: SignalKind,
    number: NonZeroU16,
    search: &str,
) -> Option<String> {
    let own = numbered(kind, number);
    let name = devices.signal_name(node, kind, number);
    let mut texts = name.into_iter().chain([own.as_str()]);
    texts
        .any(|text| text.to_lowercase().contains(search))
        .then(|| match name {
            Some(name) => format!("{name} ({own})"),
            None => own.clone(),
        })
}

/// The devices' Signals `search` finds, each with its device.
fn signals_found(devices: Devices, search: &str) -> Vec<String> {
    let mut found = Vec::new();
    for entry in devices.table.devices() {
        let node = devices.new_node(entry);
        let title = devices.title(&node);
        found.extend(signals_of(&node).filter_map(|(kind, number)| {
            let label = signal_label(&node, devices, kind, number, search)?;
            Some(format!("{label} · {title}"))
        }));
    }
    found
}

/// The plugin's items whose word, id or name in formulas has `search` in it, each as it is
/// listed: `Author (YouTubeChatAuthor) · YouTube`. None for an empty search.
fn items_found(description: &Description, search: &str) -> Vec<String> {
    if search.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for item in description.items() {
        let name = plugins::formula_name(description, item);
        let texts = [&item.label, &item.id, &name];
        if texts
            .iter()
            .any(|text| text.to_lowercase().contains(search))
        {
            found.push(format!("{} ({name}) · {}", item.label, description.name));
        }
    }
    found
}

fn found_list(ui: &mut Ui, found: &[String]) {
    if found.is_empty() {
        return;
    }
    heading(ui, "SIGNALS FOUND");
    for label in found.iter().take(MOST_FOUND) {
        ui.add(egui::Label::new(label).truncate());
    }
    if found.len() > MOST_FOUND {
        ui.weak(format!("and {} more", found.len() - MOST_FOUND));
    }
}

/// `contents`, which can be dragged with `payload` and clicked.
pub fn draggable(
    ui: &mut Ui,
    id: Id,
    payload: DraggedInput,
    contents: impl FnOnce(&mut Ui),
) -> Response {
    if ui.ctx().is_being_dragged(id) {
        return ui.dnd_drag_source(id, payload, contents).response;
    }
    // WHY: `dnd_drag_source` senses drags only, which makes every press a drag at once and a
    // click impossible. Sensing both, egui waits for the pointer to move.
    let rect = ui.scope(contents).response.rect;
    ui.interact(rect, id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::Grab)
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton, Pos2, RawInput};
    use starvizion_input::{DeviceInfo, DeviceKey, InputEvent};

    use super::*;
    use crate::device_names::DeviceNames;
    use crate::signal_table::SignalTable;

    /// One stick with an axis and twelve buttons, and the whole pane in a window.
    struct Bench {
        context: egui::Context,
        table: SignalTable,
        names: DeviceNames,
        state: InputSourcesState,
        youtube: YouTubeChat,
        time: f64,
    }

    impl Bench {
        fn new() -> Bench {
            let mut table = SignalTable::default();
            table.apply(InputEvent::DeviceAdded(DeviceInfo {
                key: DeviceKey::new(1),
                name: "Gladiator".to_owned(),
                identity: DeviceIdentity::new(0x3344, 0x83f4, Some("A1"), "a"),
                axes: vec![0.0],
                buttons: vec![false; 12],
            }));
            let mut bench = Bench {
                context: egui::Context::default(),
                table,
                names: DeviceNames::default(),
                state: InputSourcesState::default(),
                youtube: YouTubeChat::for_tests(),
                time: 0.0,
            };
            bench.names.devices_seen(&bench.table);
            bench.frame(Vec::new());
            bench
        }

        fn devices(&self) -> Devices<'_> {
            Devices {
                names: &self.names,
                table: &self.table,
                on_graph: &[],
            }
        }

        fn frame(&mut self, events: Vec<Event>) -> Option<DeviceIdentity> {
            self.time += 0.05;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 900.0))),
                time: Some(self.time),
                events,
                ..RawInput::default()
            };
            let devices = Devices {
                names: &self.names,
                table: &self.table,
                on_graph: &[],
            };
            let (state, youtube) = (&mut self.state, &mut self.youtube);
            let mut clicked = None;
            let mut output = self.context.run_ui(input, |ui| {
                clicked = show(ui, state, devices, None, youtube).or(clicked.take());
            });
            output.textures_delta.clear();
            clicked
        }

        fn button(&mut self, pos: Pos2, pressed: bool) -> Option<DeviceIdentity> {
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }])
        }

        fn stick(&self) -> DeviceIdentity {
            self.table.devices()[0].identity.clone()
        }
    }

    /// On the first device's icon: under the search box and the heading.
    const ON_THE_DEVICE: Pos2 = Pos2::new(40.0, 70.0);

    #[test]
    fn a_device_dragged_away_carries_the_node_it_makes() {
        let mut bench = Bench::new();
        let from = ON_THE_DEVICE;
        bench.frame(vec![Event::PointerMoved(from)]);
        bench.button(from, true);
        for x in [60.0, 120.0, 200.0] {
            bench.frame(vec![Event::PointerMoved(Pos2::new(x, 300.0))]);
        }

        let dragged = egui::DragAndDrop::payload::<DraggedInput>(&bench.context).unwrap();

        let DraggedInput::Device(node) = &*dragged else {
            panic!("an icon under DEVICES carries a device");
        };
        assert_eq!(node.device, bench.stick());
        assert_eq!((node.axes, node.buttons), (1, 12));
    }

    #[test]
    fn a_click_on_a_device_tells_which() {
        let mut bench = Bench::new();
        bench.frame(vec![Event::PointerMoved(ON_THE_DEVICE)]);
        bench.button(ON_THE_DEVICE, true);
        let clicked = bench.button(ON_THE_DEVICE, false);
        assert_eq!(clicked, Some(bench.stick()));
    }

    #[test]
    fn the_search_finds_devices_and_signals_by_name_and_number() {
        let mut bench = Bench::new();
        let stick = bench.stick();
        let number = NonZeroU16::new(12).unwrap();
        let (names, table) = (&mut bench.names, &bench.table);
        names.set_signal_name(&stick, SignalKind::Button, number, table, "Gear".to_owned());
        let devices = bench.devices();
        let node = devices.new_node(&bench.table.devices()[0]);

        for search in ["", "gladi", "gear", "button 3", "axis"] {
            assert!(is_found(&node, devices, search), "{search}");
        }
        assert!(!is_found(&node, devices, "rudder"));
        assert_eq!(
            signals_found(devices, "gear"),
            ["Gear (Button 12) · Gladiator"]
        );
        assert_eq!(signals_found(devices, "button 1").len(), 4);
        let youtube = starvizion_youtube::description();
        assert_eq!(
            items_found(youtube, "superchatauthor"),
            ["Author (YouTubeSuperchatAuthor) · YouTube"]
        );
        assert_eq!(items_found(youtube, "showing").len(), 3);
        assert!(items_found(youtube, "").is_empty());
    }
}
