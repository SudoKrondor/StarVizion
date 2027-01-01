//! The Editor's Input sources pane (`docs/ui-layout.md`, Input Sources; D61, D64): a search box,
//! the devices as icons to drag onto the graph, and the plugins. What a device's Signals do now is
//! on its node.

use std::collections::BTreeMap;
use std::num::NonZeroU16;

use eframe::egui::{
    self, Color32, CursorIcon, Id, Pos2, Rect, Response, RichText, Sense, Stroke, Ui, Vec2, pos2,
    text::LayoutJob, vec2,
};
use starvizion_input::{SignalKind, UnreadController};
use starvizion_model::{DeviceIdentity, DeviceNode, NodeKind, PluginNode};
use starvizion_provider_api::Description;

use crate::device_names::numbered;
use crate::devices::{self, Devices};
use crate::graph_view::signal_nib;
use crate::plugin_connection::{self, ConnectionState};
use crate::plugins::{self, Control};
use crate::{device_icon, pieces, theme};

/// What is dragged out of the pane.
#[derive(Debug, Clone, PartialEq)]
pub enum DraggedInput {
    /// A device, as the node it makes. It is found again by its identity, so the graph still
    /// works after a replug or a restart.
    Device(DeviceNode),
    /// A plugin, as the node it makes, with its description's switches and folds (D83).
    Plugin(PluginNode),
    /// One Signal of a device, as the node its device makes, and what the Signal is called.
    Signal {
        device: DeviceNode,
        kind: SignalKind,
        number: NonZeroU16,
        label: String,
    },
}

impl DraggedInput {
    /// The node it makes, as a graph stores it.
    pub fn node_kind(&self) -> NodeKind {
        match self {
            DraggedInput::Device(device) | DraggedInput::Signal { device, .. } => {
                NodeKind::Device(device.clone())
            }
            DraggedInput::Plugin(plugin) => NodeKind::Plugin(plugin.clone()),
        }
    }
}

/// What the pane remembers between frames.
#[derive(Debug, Default)]
pub struct InputSourcesState {
    search: String,
    /// The id of the plugin whose connection is shown.
    open: Option<String>,
    /// What each plugin's connection remembers, by the plugin's id.
    connections: BTreeMap<String, ConnectionState>,
    /// Opened from its line at the top of the left pane, on an Engram's or a Synapse's tab. Folded at the start (D61).
    open_above_shapes: bool,
    /// The device whose Signals are listed on a Synapse's tab.
    device: Option<DeviceIdentity>,
    /// The command copied last, for a controller that is not read.
    copied: Option<String>,
}

/// How tall the list of a device's Signals gets before it scrolls.
const SIGNALS_HEIGHT: f32 = 160.0;
/// How tall the command for a controller that is not read gets before it scrolls.
const COMMAND_HEIGHT: f32 = 84.0;
const TILE: Vec2 = vec2(80.0, 78.0);
const ICON: f32 = 40.0;
/// How many of the Signals found are listed.
const MOST_FOUND: usize = 8;

/// Input sources on a Synapse's tab: the graph is not in view, so a click on a device lists its Signals,
/// to drag onto a row (Refactor 25c).
pub fn show_with_signals(
    ui: &mut Ui,
    state: &mut InputSourcesState,
    devices: Devices,
    input_error: Option<&str>,
    plugins: &mut [&mut dyn Control],
) {
    let listed = state.device.clone();
    let signals = |ui: &mut Ui, search: &str| {
        let mut entries = devices.table.devices().iter();
        if let Some(entry) = entries.find(|entry| Some(&entry.identity) == listed.as_ref()) {
            signals_of_device(ui, &devices.new_node(entry), devices, search);
        }
    };
    let clicked = panes(ui, state, devices, input_error, plugins, signals);
    if clicked.is_some() {
        state.device = clicked.filter(|clicked| state.device.as_ref() != Some(clicked));
    }
}

/// `input_error` is why input did not start, if it did not. `plugins` are the plugins StarVizion
/// has, in the order they show. Returns the device clicked.
pub fn show(
    ui: &mut Ui,
    state: &mut InputSourcesState,
    devices: Devices,
    input_error: Option<&str>,
    plugins: &mut [&mut dyn Control],
) -> Option<DeviceIdentity> {
    panes(ui, state, devices, input_error, plugins, |_, _| {})
}

/// The whole pane, with `under_devices`, handed what is searched for, under the devices.
fn panes(
    ui: &mut Ui,
    state: &mut InputSourcesState,
    devices: Devices,
    input_error: Option<&str>,
    plugins: &mut [&mut dyn Control],
    under_devices: impl FnOnce(&mut Ui, &str),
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
    let scrolled = egui::ScrollArea::vertical()
        .id_salt("input_sources")
        .auto_shrink([false, true]);
    let sources = |ui: &mut Ui| sources(ui, state, (devices, &search), plugins, under_devices);
    scrolled.show(ui, sources).inner
}

/// What is under the search box, and scrolls: the devices, what `search` finds, and the plugins.
fn sources(
    ui: &mut Ui,
    state: &mut InputSourcesState,
    (devices, search): (Devices, &str),
    plugins: &mut [&mut dyn Control],
    under_devices: impl FnOnce(&mut Ui, &str),
) -> Option<DeviceIdentity> {
    heading(ui, "DEVICES");
    let clicked = device_tiles(ui, devices, search);
    for controller in devices.table.unread() {
        unread_controller(ui, controller, &mut state.copied);
    }
    under_devices(ui, search);
    let usable = plugins
        .iter_mut()
        .filter(|plugin| plugin.description().problems().is_empty());
    let plugins: Vec<&mut &mut dyn Control> = usable.collect();
    if !search.is_empty() {
        let mut found = signals_found(devices, search);
        for plugin in &plugins {
            found.extend(items_found(plugin.description(), search));
        }
        found_list(ui, &found);
    }
    heading(ui, "PLUGINS");
    plugin_tiles(ui, state, plugins, search);
    clicked
}

/// The Signals of `device` that `search` finds, each to drag onto a row; all of them if it finds the
/// device itself.
fn signals_of_device(ui: &mut Ui, device: &DeviceNode, devices: Devices, search: &str) {
    heading(ui, &format!("SIGNALS OF {}", devices.title(device)));
    let has_name = device_is_called(device, devices, search);
    let list = egui::ScrollArea::vertical().max_height(SIGNALS_HEIGHT);
    let list = list.id_salt("signals").auto_shrink([false, true]);
    list.show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (kind, number) in signals_of(device) {
                let found = signal_label(device, devices, kind, number, search);
                if !has_name && found.is_none() {
                    continue;
                }
                let label = devices.piece_name(device, kind, number);
                let nib = signal_nib(kind);
                let id = signal_id(&device.device, kind, number);
                let button = pieces::button(ui, id, (&label, nib), ui.max_rect().width());
                if button.drag_started() {
                    let dragged = DraggedInput::Signal {
                        device: device.clone(),
                        kind,
                        number,
                        label,
                    };
                    egui::DragAndDrop::set_payload(ui.ctx(), dragged);
                }
                button.on_hover_text(numbered(kind, number));
            }
        });
    });
}

/// The id of a Signal in the list of its device's.
pub fn signal_id(device: &DeviceIdentity, kind: SignalKind, number: NonZeroU16) -> Id {
    Id::unique(("signal_of_device", device, kind, number))
}

/// An icon for each plugin that `search` finds by its name or one of its items, and under them the
/// connection of the one clicked.
fn plugin_tiles(
    ui: &mut Ui,
    state: &mut InputSourcesState,
    plugins: Vec<&mut &mut dyn Control>,
    search: &str,
) {
    let found = plugins.into_iter().filter(|plugin| {
        let description = plugin.description();
        description.name.to_lowercase().contains(search)
            || !items_found(description, search).is_empty()
    });
    let found: Vec<&mut &mut dyn Control> = found.collect();
    if found.is_empty() {
        ui.weak("None found.");
        return;
    }
    let mut open = None;
    ui.horizontal_wrapped(|ui| {
        for plugin in found {
            let id = plugin.description().id.clone();
            let is_open = state.open.as_ref() == Some(&id);
            if plugin_tile(ui, &**plugin, is_open).clicked() {
                state.open = (!is_open).then(|| id.clone());
            }
            if state.open.as_ref() == Some(&id) {
                open = Some(plugin);
            }
        }
    });
    let Some(plugin) = open else {
        return;
    };
    ui.separator();
    let id = plugin.description().id.clone();
    let connection = state.connections.entry(id).or_default();
    plugin_connection::show(ui, &mut **plugin, connection);
}

/// The one line Input sources is folded to above the shapes on an Engram's tab, and above what is
/// attached on a Synapse's (D61). A click opens it there, or folds it again. Returns whether it is open.
pub fn line_above_shapes(ui: &mut Ui, state: &mut InputSourcesState) -> bool {
    let mark = if state.open_above_shapes {
        "⏷"
    } else {
        "⏵"
    };
    let line = ui.add(
        egui::Label::new(RichText::new(format!("{mark} Input sources")).strong())
            .sense(Sense::click()),
    );
    if line.clicked() {
        state.open_above_shapes = !state.open_above_shapes;
    }
    state.open_above_shapes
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
    let none_at_all = search.is_empty() && devices.table.unread().is_empty();
    if shown == 0 && (none_at_all || !search.is_empty()) {
        ui.weak(if search.is_empty() {
            "No devices yet."
        } else {
            "None found."
        });
    }
    clicked
}

/// A controller Linux does not show to StarVizion, with the command that changes that.
fn unread_controller(ui: &mut Ui, controller: &UnreadController, copied: &mut Option<String>) {
    ui.add_space(4.0);
    ui.strong(&controller.name);
    ui.label("Linux does not show this controller to StarVizion. Run this once in a terminal:");
    let mut asked = command_field(ui, &controller.command);
    let is_copied = copied.as_ref() == Some(&controller.command);
    asked |= ui
        .button(if is_copied { "Copied" } else { "Copy" })
        .clicked();
    if asked {
        ui.ctx().copy_text(controller.command.clone());
        *copied = Some(controller.command.clone());
    }
}

/// A command to read and copy, not to change. Returns whether all of it is to be copied: by its
/// right-click menu, or by Ctrl+C with nothing selected. What is selected, the field copies itself.
fn command_field(ui: &mut Ui, command: &str) -> bool {
    let mut text = command;
    // WHY: a long one would push the plugins, which are below, out of view.
    let scrolled = egui::ScrollArea::vertical().max_height(COMMAND_HEIGHT);
    let scrolled = scrolled.id_salt(command).auto_shrink([false, true]);
    let field = scrolled.show(ui, |ui| {
        let field = egui::TextEdit::multiline(&mut text).font(egui::TextStyle::Monospace);
        field.desired_rows(1).desired_width(f32::INFINITY).show(ui)
    });
    let field = field.inner;
    let nothing_selected = field.cursor_range.is_none_or(|range| range.is_empty());
    let is_copy = |event: &egui::Event| matches!(event, egui::Event::Copy);
    let pressed = ui.input(|input| input.events.iter().any(is_copy));
    let mut asked = field.response.has_focus() && nothing_selected && pressed;
    field.response.context_menu(|ui| {
        if ui.button("Copy").clicked() {
            asked = true;
            ui.close();
        }
    });
    asked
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
/// clicked, its connection, if it has one, shows under it.
fn plugin_tile(ui: &mut Ui, plugin: &dyn Control, is_open: bool) -> Response {
    let description = plugin.description();
    let connected = plugin_connection::shown_connected(plugin);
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
    let hint = match &description.connection {
        Some(connection) => format!(
            "{}\n\nDrag it onto the graph for its node; click it for its connection.",
            connection.hint
        ),
        None => format!("{}. Drag it onto the graph for its node.", description.name),
    };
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
    use starvizion_streaming::Feed as _;

    use super::*;
    use crate::device_names::DeviceNames;
    use crate::plugins::tests::Weather;
    use crate::signal_table::SignalTable;
    use crate::twitch_chat::TwitchChat;
    use crate::twitch_chat::tests::sign_in;
    use crate::youtube_chat::YouTubeChat;

    /// One stick with an axis and twelve buttons, and the whole pane in a window.
    struct Bench {
        context: egui::Context,
        table: SignalTable,
        names: DeviceNames,
        state: InputSourcesState,
        youtube: YouTubeChat,
        twitch: TwitchChat,
        weather: Weather,
        time: f64,
        /// Every text put on the clipboard.
        copied: Vec<String>,
        /// Every text drawn in the last frame, with where.
        texts: Vec<(String, Rect)>,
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
                context: crate::theme::main_window_context(),
                table,
                names: DeviceNames::default(),
                state: InputSourcesState::default(),
                youtube: YouTubeChat::for_tests(),
                twitch: TwitchChat::for_tests(),
                weather: Weather::new(),
                time: 0.0,
                copied: Vec::new(),
                texts: Vec::new(),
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
            let state = &mut self.state;
            let mut plugins: [&mut dyn Control; 3] =
                [&mut self.youtube, &mut self.twitch, &mut self.weather];
            let mut clicked = None;
            let mut output = self.context.run_ui(input, |ui| {
                clicked = show(ui, state, devices, None, &mut plugins).or(clicked.take());
            });
            output.textures_delta.clear();
            for command in &output.platform_output.commands {
                if let egui::OutputCommand::CopyText(text) = command {
                    self.copied.push(text.clone());
                }
            }
            self.texts.clear();
            for clipped in &output.shapes {
                texts_in(&clipped.shape, &mut self.texts);
            }
            clicked
        }

        /// What YouTube's text item `item` is now.
        fn text_of(&self, item: &str) -> String {
            let now = self.youtube.now();
            match self
                .youtube
                .feed()
                .field(item, now, starvizion_streaming::SHOWING_SECONDS)
            {
                Some(starvizion_streaming::FieldValue::Text(text)) => text.to_owned(),
                other => panic!("{item} is {other:?}"),
            }
        }

        fn has_text(&self, text: &str) -> bool {
            self.texts.iter().any(|(drawn, _)| drawn.contains(text))
        }

        fn place_of(&self, text: &str) -> Pos2 {
            let found = self.texts.iter().find(|(drawn, _)| drawn == text);
            let (_, rect) =
                found.unwrap_or_else(|| panic!("{text} is not on screen: {:?}", self.texts));
            rect.center()
        }

        fn click(&mut self, text: &str) {
            let pos = self.place_of(text);
            self.frame(vec![Event::PointerMoved(pos)]);
            self.button(pos, true);
            self.button(pos, false);
            self.frame(Vec::new());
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

    fn texts_in(shape: &egui::Shape, texts: &mut Vec<(String, Rect)>) {
        match shape {
            egui::Shape::Text(text) => {
                texts.push((text.galley.text().to_owned(), text.visual_bounding_rect()));
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| texts_in(shape, texts)),
            _ => {}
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
    fn a_controller_that_is_not_read_has_its_command_until_it_is() {
        let mut bench = Bench::new();
        let handbrake = UnreadController {
            name: "Handbrake".to_owned(),
            command: "echo rule".to_owned(),
        };
        let unread = InputEvent::UnreadControllers(vec![handbrake]);
        bench.table.apply(unread);
        bench.frame(Vec::new());
        assert!(bench.has_text("Handbrake") && bench.has_text("Gladiator"));
        assert!(bench.has_text("echo rule"));

        bench.click("Copy");
        assert_eq!(bench.copied, ["echo rule"]);
        assert!(bench.has_text("Copied"));

        bench.click("echo rule");
        bench.frame(vec![Event::Copy]);
        assert_eq!(bench.copied, ["echo rule"; 2], "Ctrl+C in the field");
        bench.frame(vec![Event::Text("x".to_owned())]);
        assert!(bench.has_text("echo rule"), "it cannot be changed");

        let on_it = bench.place_of("echo rule");
        for pressed in [true, false] {
            bench.frame(vec![Event::PointerButton {
                pos: on_it,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        bench.frame(Vec::new());
        bench.click("Copy");
        assert_eq!(bench.copied, ["echo rule"; 3], "the right-click menu");

        bench.table.apply(InputEvent::UnreadControllers(Vec::new()));
        bench.frame(Vec::new());
        assert!(!bench.has_text("Handbrake") && !bench.has_text("echo rule"));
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

    #[test]
    fn youtube_is_tried_from_its_icon_and_its_key_is_never_shown() {
        let mut bench = Bench::new();
        *bench.youtube.input("api_key").unwrap() = "KEY-NOT-TO-SHOW".to_owned();
        bench.click("YouTube");
        bench.click("Try chat line");
        assert_eq!(bench.text_of("chat.author"), "StarVizion test");
        bench.click("Try chat line");
        assert_eq!(bench.text_of("chat.author"), "NightOwl");

        bench.click("Type your own");
        bench.click("Super Chat");
        assert!(bench.has_text("$5.00"), "the amount starts as an example");
        bench.click("Send");
        assert_eq!(bench.text_of("superchat.amount"), "$5.00");

        bench.click("Go live");
        assert!(bench.has_text("API key"));
        assert!(!bench.has_text("KEY-NOT-TO-SHOW"), "the key shows as dots");
        bench.click("Connect");
        assert!(!bench.youtube.is_running(), "no stream, so no Connect");
    }

    #[test]
    fn twitch_has_nothing_to_fill_in_and_shows_the_code_and_then_whose_account_it_is() {
        use starvizion_twitch::{ChatError, ChatEvent, ChatStatus};
        let mut bench = Bench::new();
        bench.click("Twitch");
        bench.click("Go live");
        assert!(bench.has_text("Connect") && !bench.has_text("Signed in as"));

        let report = |bench: &mut Bench, event| {
            bench.twitch.reported(event);
            bench.frame(Vec::new());
        };
        let asked = ChatStatus::SigningIn {
            code: "ABCDEFGH".to_owned(),
            address: "https://www.twitch.tv/activate".to_owned(),
        };
        report(&mut bench, ChatEvent::Status(asked));
        assert!(bench.has_text("allow StarVizion in your browser"));
        assert!(bench.has_text("ABCDEFGH") && bench.has_text("Open the page again"));

        report(&mut bench, ChatEvent::SignedIn(sign_in()));
        report(&mut bench, ChatEvent::Status(ChatStatus::Connected));
        assert!(bench.has_text("Connected to your channel."));
        assert!(bench.has_text("Signed in as ann") && !bench.has_text("ABCDEFGH"));

        let ended = ChatStatus::Ended(ChatError::NotAllowed);
        report(&mut bench, ChatEvent::Status(ended));
        assert!(bench.has_text("Click Connect to try again."));
        bench.click("Sign out");
        assert!(bench.has_text("Not connected.") && !bench.has_text("Signed in as"));
    }

    #[test]
    fn a_made_up_plugins_connection_is_built_from_its_description() {
        let mut bench = Bench::new();
        bench.click("Weather Station");
        assert!(
            !bench.has_text("Try chat line"),
            "only the one clicked is open"
        );
        bench.click("Try a gust");
        assert_eq!(bench.weather.tried, ["gust"]);

        bench.click("Type your own");
        assert!(bench.has_text("Speed") && bench.has_text("North"));
        bench.click("South");
        bench.click("Send");
        assert_eq!(bench.weather.tried, ["gust", "wind 10 south"]);
        assert_eq!(bench.weather.wind, 10.0);

        bench.click("Go live");
        bench.click("Connect");
        assert!(!bench.weather.running, "not until a station is entered");
        bench.weather.station = "EG LL".to_owned();
        bench.frame(Vec::new());
        assert!(bench.has_text("No spaces in a station code."));
        bench.weather.station = "EGLL".to_owned();
        bench.frame(Vec::new());
        bench.click("Connect");
        assert!(bench.weather.running);
        assert!(bench.has_text("Reading the station."));
        bench.click("Disconnect");
        assert!(!bench.weather.running);
    }
}
