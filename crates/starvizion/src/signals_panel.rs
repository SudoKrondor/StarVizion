//! The Editor's Signals panel: one tab per device, its source and every Signal live, then the
//! YouTube chat tab (`docs/ui-layout.md`, Signals Panel). Each device Signal row can be dragged
//! onto the graph.

use std::num::NonZeroU16;

use eframe::egui::{self, Color32, RichText, Sense, Ui, Vec2};
use starvizion_input::SignalKind;
use starvizion_model::DeviceIdentity;

use crate::signal_table::{DeviceEntry, SignalTable};
use crate::youtube_chat::YouTubeChat;
use crate::youtube_tab;

/// What a dragged Signal row carries: which device by identity, not by its key for this run, so
/// a graph built from it still finds the device after a replug or a restart.
#[derive(Debug, Clone, PartialEq)]
pub struct DraggedSignal {
    pub device: DeviceIdentity,
    pub kind: SignalKind,
    pub number: NonZeroU16,
}

/// What the panel remembers between frames.
#[derive(Debug, Default)]
pub struct SignalsPanelState {
    selected: Tab,
    search: String,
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
    table: &SignalTable,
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
    ui.label(RichText::new("DEVICES").small().weak());
    if devices.is_empty() {
        ui.weak("No devices yet.");
    }
    tabs(ui, &mut state.selected, devices, youtube);
    ui.separator();
    let search = state.search.to_lowercase();
    match state.selected {
        Tab::YouTube => youtube_tab::show(ui, youtube, &search),
        Tab::Device(index) => {
            let Some(device) = devices.get(index) else {
                return;
            };
            device_header(ui, device);
            ui.separator();
            // WHY: full width, so the scroll bar sits at the panel edge, clear of the values.
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .show(ui, |ui| signal_rows(ui, device, &search));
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
fn tabs(ui: &mut Ui, selected: &mut Tab, devices: &[DeviceEntry], youtube: &YouTubeChat) {
    ui.horizontal_wrapped(|ui| {
        for (index, device) in devices.iter().enumerate() {
            let label =
                RichText::new(format!("⏺ Device {}", index + 1)).color(status_colour(device));
            ui.selectable_value(selected, Tab::Device(index), label)
                .on_hover_text(&device.name);
        }
        let label = RichText::new("⏺ YouTube").color(youtube_tab::tab_colour(youtube));
        ui.selectable_value(selected, Tab::YouTube, label)
            .on_hover_text("YouTube live chat: chat lines, Super Chats and memberships");
    });
}

fn device_header(ui: &mut Ui, device: &DeviceEntry) {
    let identity = &device.identity;
    ui.strong(&device.name);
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

fn signal_rows(ui: &mut Ui, device: &DeviceEntry, search: &str) {
    if !device.is_connected() {
        // WHY: a missing device's last values are shown greyed, and its Signals can still be
        // dragged, so a graph can be built while it is unplugged.
        ui.multiply_opacity(0.5);
    }
    for (index, &value) in device.axes.iter().enumerate() {
        draggable_row(
            ui,
            device,
            SignalKind::Axis,
            index,
            Value::Axis(value),
            search,
        );
    }
    for (index, &on) in device.buttons.iter().enumerate() {
        draggable_row(
            ui,
            device,
            SignalKind::Button,
            index,
            Value::Button(on),
            search,
        );
    }
}

/// One Signal row, skipped when its label does not contain `search` (already lower case).
fn draggable_row(
    ui: &mut Ui,
    device: &DeviceEntry,
    kind: SignalKind,
    index: usize,
    value: Value,
    search: &str,
) {
    let number = signal_number(index);
    let label = signal_label(kind, number);
    if !label.to_lowercase().contains(search) {
        return;
    }
    let dragged = DraggedSignal {
        device: device.identity.clone(),
        kind,
        number,
    };
    let id = ui.make_persistent_id(("signal", &device.identity, label.as_str()));
    ui.dnd_drag_source(id, dragged, |ui| signal_row(ui, &label, value));
}

#[derive(Clone, Copy)]
enum Value {
    Axis(f64),
    Button(bool),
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

fn signal_label(kind: SignalKind, number: NonZeroU16) -> String {
    match kind {
        SignalKind::Axis => format!("Axis {number}"),
        SignalKind::Button => format!("Button {number}"),
    }
}

fn signal_number(index: usize) -> NonZeroU16 {
    u16::try_from(index + 1)
        .ok()
        .and_then(NonZeroU16::new)
        .expect("the input layer numbers at most u8::MAX axes and buttons plus four per hat")
}
