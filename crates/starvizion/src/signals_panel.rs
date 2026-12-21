//! The Editor's Signals panel: one tab per device, its source and every Signal live, then the
//! YouTube chat tab (`docs/ui-layout.md`, Signals Panel). Each device Signal row, and each YouTube
//! field (D53), can be dragged onto the graph; a device Signal is renamed with a double-click, and
//! the device's name is a field above them.

use std::num::NonZeroU16;

use eframe::egui::{self, Color32, CursorIcon, Id, Key, Response, RichText, Sense, Ui, Vec2};
use starvizion_input::SignalKind;
use starvizion_model::{DeviceIdentity, NodeKind, Signal, SourceSignal};

use crate::device_names::{DeviceNames, numbered};
use crate::signal_table::{DeviceEntry, SignalTable};
use crate::youtube_chat::YouTubeChat;
use crate::youtube_tab;

/// What a dragged Signal row carries.
#[derive(Debug, Clone, PartialEq)]
pub enum DraggedSignal {
    /// A device's Signal: which device by identity, not by its key for this run, so a graph built
    /// from it still finds the device after a replug or a restart.
    Device(Signal),
    /// A data source's field, such as YouTube's `superchat.author` (D53).
    Source(SourceSignal),
}

impl DraggedSignal {
    /// The node it makes, as a graph stores it.
    pub fn node_kind(&self) -> NodeKind {
        match self {
            DraggedSignal::Device(signal) => NodeKind::Signal(signal.clone()),
            DraggedSignal::Source(signal) => NodeKind::Source(signal.clone()),
        }
    }
}

/// What the panel remembers between frames.
#[derive(Debug, Default)]
pub struct SignalsPanelState {
    selected: Tab,
    search: String,
    renaming: Option<Renaming>,
}

/// A Signal being renamed in its row. The name changes as it is typed.
#[derive(Debug)]
struct Renaming {
    device: DeviceIdentity,
    kind: SignalKind,
    number: NonZeroU16,
    /// What Escape puts back.
    before: String,
    /// The text field has been given the keyboard focus.
    focused: bool,
}

/// The tab shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    /// Index into the table's devices; tabs never move, so it stays valid.
    Device(usize),
    YouTube,
}

impl Default for Tab {
    fn default() -> Tab {
        Tab::Device(0)
    }
}

pub const CONNECTED: Color32 = Color32::from_rgb(0x4c, 0xc3, 0x6e);
pub const MISSING: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x8a);
const BAR_SIZE: Vec2 = Vec2::new(90.0, 8.0);

/// `input_error` is why input did not start, if it did not.
pub fn show(
    ui: &mut Ui,
    state: &mut SignalsPanelState,
    (table, names): (&SignalTable, &mut DeviceNames),
    input_error: Option<&str>,
    youtube: &mut YouTubeChat,
) {
    let devices = table.devices();
    ui.horizontal(|ui| {
        ui.heading("Signals");
        ui.weak(device_count(devices.len()));
    });
    ui.add(egui::TextEdit::singleline(&mut state.search).hint_text("Search signals"));
    if let Some(error) = input_error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    if let Some(error) = names.error() {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    ui.label(RichText::new("DEVICES").small().weak());
    if devices.is_empty() {
        ui.weak("No devices yet.");
    }
    tabs(ui, &mut state.selected, (table, names), youtube);
    ui.separator();
    let search = state.search.to_lowercase();
    match state.selected {
        Tab::YouTube => youtube_tab::show(ui, youtube, &search),
        Tab::Device(index) => {
            let Some(device) = devices.get(index) else {
                return;
            };
            device_header(ui, device, table, names);
            ui.separator();
            // WHY: full width, so the scroll bar sits at the panel edge, clear of the values.
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let mut rows = Rows {
                        device,
                        table,
                        names,
                        renaming: &mut state.renaming,
                        search: &search,
                    };
                    rows.show(ui);
                });
        }
    }
}

fn device_count(count: usize) -> String {
    match count {
        1 => "1 device".to_owned(),
        count => format!("{count} devices"),
    }
}

/// The device tabs, then the YouTube tab.
fn tabs(
    ui: &mut Ui,
    selected: &mut Tab,
    (table, names): (&SignalTable, &DeviceNames),
    youtube: &YouTubeChat,
) {
    ui.horizontal_wrapped(|ui| {
        for (index, device) in table.devices().iter().enumerate() {
            let name = names
                .device_name(&device.identity, table)
                .map_or_else(|| format!("Device {}", index + 1), str::to_owned);
            let label = RichText::new(format!("⏺ {name}")).color(status_colour(device));
            ui.selectable_value(selected, Tab::Device(index), label)
                .on_hover_text(&device.name);
        }
        let mut label = RichText::new("⏺ YouTube");
        if let Some(colour) = youtube_tab::tab_colour(youtube) {
            label = label.color(colour);
        }
        ui.selectable_value(selected, Tab::YouTube, label)
            .on_hover_text(
                "YouTube live chat: chat lines, Super Chats and memberships. Its fields work \
                 offline, to build and try a Vizlet before going live.",
            );
    });
}

fn device_header(ui: &mut Ui, device: &DeviceEntry, table: &SignalTable, names: &mut DeviceNames) {
    let identity = &device.identity;
    ui.strong(&device.name);
    let name = names.device_name(identity, table).unwrap_or_default();
    let mut name = name.to_owned();
    let field = egui::TextEdit::singleline(&mut name)
        .id_salt(("device_name", identity))
        .hint_text("Your name for this device");
    if ui.add(field).changed() {
        names.set_device_name(identity, table, name);
    }
    ui.weak(format!(
        "VID {:04x} · PID {:04x} · {}",
        identity.vendor_id(),
        identity.product_id(),
        identity
            .serial()
            .map_or("no serial".to_owned(), |serial| format!("serial {serial}")),
    ));
    let status = if device.is_connected() {
        "⏺ connected"
    } else {
        "⏺ missing"
    };
    ui.colored_label(status_colour(device), status);
}

fn status_colour(device: &DeviceEntry) -> Color32 {
    if device.is_connected() {
        CONNECTED
    } else {
        MISSING
    }
}

/// One device's Signal rows, and what drawing them needs.
struct Rows<'a> {
    device: &'a DeviceEntry,
    table: &'a SignalTable,
    names: &'a mut DeviceNames,
    renaming: &'a mut Option<Renaming>,
    /// Lower case.
    search: &'a str,
}

impl Rows<'_> {
    fn show(&mut self, ui: &mut Ui) {
        let device = self.device;
        if !device.is_connected() {
            // WHY: a missing device's last values are shown greyed, and its Signals can still be
            // dragged, so a graph can be built while it is unplugged.
            ui.multiply_opacity(0.5);
        }
        for (index, &value) in device.axes.iter().enumerate() {
            self.row(ui, SignalKind::Axis, index, Value::Axis(value));
        }
        for (index, &on) in device.buttons.iter().enumerate() {
            self.row(ui, SignalKind::Button, index, Value::Button(on));
        }
    }

    /// One Signal row, skipped when neither its name nor its number contains the search.
    fn row(&mut self, ui: &mut Ui, kind: SignalKind, index: usize, value: Value) {
        let device = &self.device.identity;
        let number = signal_number(index);
        let numbered = numbered(kind, number);
        let name = self.names.signal_name(device, kind, number, self.table);
        let name = name.unwrap_or_default().to_owned();
        let being_renamed = self.renaming.as_ref().is_some_and(|renaming| {
            renaming.device == *device && (renaming.kind, renaming.number) == (kind, number)
        });
        if being_renamed {
            self.rename_row(ui, &numbered, name);
            return;
        }
        let found = |text: &str| text.to_lowercase().contains(self.search);
        if !found(&name) && !found(&numbered) {
            return;
        }
        let label = if name.is_empty() { &numbered } else { &name };
        let dragged = DraggedSignal::Device(Signal {
            device: device.clone(),
            kind,
            number,
        });
        let id = ui.make_persistent_id(("signal", device, kind, number));
        let row = draggable(ui, id, dragged, |ui| signal_row(ui, label, value));
        let hover = format!("{numbered}. Drag it onto the graph, or double-click to rename it.");
        if row.on_hover_text(hover).double_clicked() {
            *self.renaming = Some(Renaming {
                device: device.clone(),
                kind,
                number,
                before: name,
                focused: false,
            });
        }
    }

    /// The text field in place of the row being renamed. Enter or a click elsewhere ends it;
    /// Escape also puts the old name back.
    fn rename_row(&mut self, ui: &mut Ui, numbered: &str, mut name: String) {
        let renaming = self.renaming.as_mut().expect("this row is being renamed");
        let field = ui.add(egui::TextEdit::singleline(&mut name).hint_text(numbered));
        if !renaming.focused {
            field.request_focus();
            renaming.focused = true;
            return;
        }
        let ended = !field.has_focus();
        let dropped = ended && ui.input(|input| input.key_pressed(Key::Escape));
        if dropped {
            name.clone_from(&renaming.before);
        }
        if field.changed() || dropped {
            let (kind, number) = (renaming.kind, renaming.number);
            self.names
                .set_signal_name(&self.device.identity, kind, number, self.table, name);
        }
        if ended {
            *self.renaming = None;
        }
    }
}

#[derive(Clone, Copy)]
enum Value {
    Axis(f64),
    Button(bool),
}

/// `contents`, which can be dragged with `payload` and clicked.
pub fn draggable(
    ui: &mut Ui,
    id: Id,
    payload: DraggedSignal,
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

fn signal_row(ui: &mut Ui, label: &str, value: Value) {
    ui.horizontal(|ui| {
        ui.add_sized([80.0, 16.0], egui::Label::new(label).truncate());
        match value {
            Value::Axis(value) => {
                axis_bar(ui, value);
                ui.monospace(format!("{value:+.2}"));
            }
            Value::Button(true) => {
                ui.colored_label(CONNECTED, RichText::new("ON").strong());
            }
            Value::Button(false) => {
                ui.weak("off");
            }
        }
    });
}

/// Filled from the left: −1.0 is empty, 0.0 half, 1.0 full.
fn axis_bar(ui: &mut Ui, value: f64) {
    let (rect, _) = ui.allocate_exact_size(BAR_SIZE, Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
    let fraction = ((value + 1.0) / 2.0).clamp(0.0, 1.0) as f32;
    let mut filled = rect;
    filled.set_width(rect.width() * fraction);
    painter.rect_filled(filled, 2.0, ui.visuals().selection.bg_fill);
}

fn signal_number(index: usize) -> NonZeroU16 {
    u16::try_from(index + 1)
        .ok()
        .and_then(NonZeroU16::new)
        .expect("the input layer numbers at most u8::MAX axes and buttons plus four per hat")
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
    use starvizion_input::{DeviceInfo, DeviceKey, InputEvent};

    use super::*;

    /// One stick with one axis, its row drawn alone in a window.
    struct Bench {
        context: egui::Context,
        table: SignalTable,
        names: DeviceNames,
        renaming: Option<Renaming>,
        time: f64,
    }

    impl Bench {
        fn new() -> Bench {
            let mut table = SignalTable::default();
            table.apply(InputEvent::DeviceAdded(DeviceInfo {
                key: DeviceKey::new(1),
                name: "Stick".to_owned(),
                identity: DeviceIdentity::new(0x3344, 0x83f4, Some("A1"), "a"),
                axes: vec![0.0],
                buttons: Vec::new(),
            }));
            let mut bench = Bench {
                context: egui::Context::default(),
                table,
                names: DeviceNames::unsaved(),
                renaming: None,
                time: 0.0,
            };
            bench.frame(Vec::new());
            bench
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 0.05;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
                time: Some(self.time),
                events,
                ..RawInput::default()
            };
            let mut output = self.context.run_ui(input, |ui| {
                let mut rows = Rows {
                    device: &self.table.devices()[0],
                    table: &self.table,
                    names: &mut self.names,
                    renaming: &mut self.renaming,
                    search: "",
                };
                rows.show(ui);
            });
            output.textures_delta.clear();
        }

        fn pointer(&mut self, pos: Pos2, pressed: bool) {
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }

        fn double_click_the_row(&mut self) {
            let pos = Pos2::new(20.0, 10.0);
            self.frame(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false, true, false] {
                self.pointer(pos, pressed);
            }
            self.frame(Vec::new());
        }

        fn press(&mut self, key: Key) {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }

        fn name(&self) -> Option<&str> {
            let device = &self.table.devices()[0].identity;
            self.names
                .signal_name(device, SignalKind::Axis, NonZeroU16::MIN, &self.table)
        }
    }

    #[test]
    fn a_double_click_renames_and_escape_puts_the_old_name_back() {
        let mut bench = Bench::new();
        bench.double_click_the_row();
        bench.frame(vec![Event::Text("Roll".to_owned())]);
        assert_eq!(bench.name(), Some("Roll"));
        bench.press(Key::Enter);
        assert!(bench.renaming.is_none());

        bench.double_click_the_row();
        bench.frame(vec![Event::Text("x".to_owned())]);
        assert_ne!(bench.name(), Some("Roll"));
        bench.press(Key::Escape);

        assert!(bench.renaming.is_none());
        assert_eq!(bench.name(), Some("Roll"));
    }

    #[test]
    fn a_row_dragged_away_carries_its_signal() {
        let mut bench = Bench::new();
        let from = Pos2::new(20.0, 10.0);
        bench.frame(vec![Event::PointerMoved(from)]);
        bench.pointer(from, true);
        for x in [60.0, 120.0, 200.0] {
            bench.frame(vec![Event::PointerMoved(Pos2::new(x, 150.0))]);
        }

        let dragged = egui::DragAndDrop::payload::<DraggedSignal>(&bench.context).unwrap();

        let DraggedSignal::Device(signal) = &*dragged else {
            panic!("a device row carries a device Signal");
        };
        assert_eq!(signal.device, bench.table.devices()[0].identity);
        assert!(bench.renaming.is_none());
    }
}
