//! The right panel for the proof-of-concept Vizlet: the layer in Selected Node (primitive, inputs
//! bound to Signals, properties as live StarCalc fields with their errors inline) and its window
//! in Vizlet Window (`docs/ui-layout.md`, Right Panel and Expression Editing Design).

use eframe::egui::{self, Color32, RichText, TextEdit, Ui};
use starvizion_input::SignalKind;
use starvizion_render::BarOrigin;

use crate::bitmap::BitmapImage;
use crate::poc_vizlet::{PocLayer, PrimitiveKind, PropertyValue};
use crate::signal_table::SignalTable;
use crate::signals_panel::DraggedSignal;
use crate::vizlet_window::VizletWindow;

/// The Selected Node tab. Returns whether the layer was edited, so the caller evaluates it again.
pub fn selected_node(
    ui: &mut Ui,
    layer: &mut PocLayer,
    bitmap: &mut BitmapImage,
    signals: &SignalTable,
) -> bool {
    let mut edited = false;
    egui::ScrollArea::vertical().show(ui, |ui| {
        edited |= primitive(ui, layer, bitmap);
        ui.separator();
        edited |= inputs(ui, layer, signals);
        ui.separator();
        edited |= properties(ui, layer);
    });
    edited
}

/// The Vizlet Window tab: shown or not, and its size.
pub fn vizlet_window(ui: &mut Ui, window: &mut VizletWindow) {
    ui.checkbox(&mut window.open, "Show window");
    ui.horizontal(|ui| {
        ui.label("Size");
        ui.add(
            egui::DragValue::new(&mut window.size.x)
                .range(20.0..=4000.0)
                .suffix(" w"),
        );
        ui.add(
            egui::DragValue::new(&mut window.size.y)
                .range(20.0..=4000.0)
                .suffix(" h"),
        );
    });
    ui.weak("Frameless, transparent and always on top. Drag it with the left button. Nothing is saved yet.");
}

fn primitive(ui: &mut Ui, layer: &mut PocLayer, bitmap: &mut BitmapImage) -> bool {
    let before = (layer.kind, layer.bar_origin);
    ui.horizontal(|ui| {
        ui.strong("Layer");
        egui::ComboBox::from_id_salt("primitive")
            .selected_text(layer.kind.label())
            .show_ui(ui, |ui| {
                for kind in PrimitiveKind::ALL {
                    ui.selectable_value(&mut layer.kind, kind, kind.label());
                }
            });
    });
    match layer.kind {
        PrimitiveKind::Bar => {
            ui.horizontal(|ui| {
                ui.label("Fill from");
                for (origin, label) in [
                    (BarOrigin::Low, "low end"),
                    (BarOrigin::Midpoint, "middle"),
                    (BarOrigin::High, "high end"),
                ] {
                    ui.radio_value(&mut layer.bar_origin, origin, label);
                }
            });
        }
        PrimitiveKind::Bitmap => bitmap_file(ui, bitmap),
        PrimitiveKind::Dot => {}
    }
    before != (layer.kind, layer.bar_origin)
}

fn bitmap_file(ui: &mut Ui, bitmap: &mut BitmapImage) {
    ui.horizontal(|ui| {
        let field = ui.add(
            TextEdit::singleline(&mut bitmap.path)
                .hint_text("Path to a PNG file")
                .desired_width(ui.available_width() - 50.0),
        );
        let enter = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        if ui.button("Load").clicked() || enter {
            let path = bitmap.path.trim().into();
            bitmap.load(path, ui.ctx());
        }
    });
    if bitmap.is_loading() {
        ui.weak("Loading…");
    } else if let Some(error) = bitmap.error() {
        ui.colored_label(ui.visuals().error_fg_color, error.to_string());
    } else if let Some((_, size)) = bitmap.texture() {
        ui.weak(format!("{} × {} pixels", size.x, size.y));
    } else {
        ui.weak("Or drop a PNG file on this window.");
    }
}

fn inputs(ui: &mut Ui, layer: &mut PocLayer, signals: &SignalTable) -> bool {
    ui.strong("Inputs");
    let mut edited = false;
    let mut removed = None;
    for index in 0..layer.inputs().len() {
        let input = &layer.inputs()[index];
        let mut name = input.name().to_owned();
        let label = signal_label(signals, &input.signal);
        let name_error = input.name_error().map(ToString::to_string);
        ui.horizontal(|ui| {
            let field = ui.add(
                TextEdit::singleline(&mut name)
                    .desired_width(90.0)
                    .code_editor(),
            );
            if field.changed() {
                layer.rename_input(index, name);
                edited = true;
            }
            ui.weak(label);
            if ui
                .small_button("×")
                .on_hover_text("Remove this input")
                .clicked()
            {
                removed = Some(index);
            }
        });
        if let Some(error) = name_error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
    }
    if let Some(index) = removed {
        layer.remove_input(index);
        edited = true;
    }
    if let Some(signal) = add_input(ui, signals) {
        layer.add_input(signal);
        edited = true;
    }
    edited
}

/// A drop zone for a Signal dragged from the Signals panel, and a list to pick one from.
fn add_input(ui: &mut Ui, signals: &SignalTable) -> Option<DraggedSignal> {
    let (_, dropped) = ui.dnd_drop_zone::<DraggedSignal, _>(egui::Frame::group(ui.style()), |ui| {
        ui.set_min_width(ui.available_width());
        ui.weak("Drop a Signal here to add an input");
    });
    let mut picked = dropped.map(|signal| signal.as_ref().clone());
    ui.menu_button("Add a Signal…", |ui| {
        egui::ScrollArea::vertical()
            .max_height(300.0)
            .show(ui, |ui| {
                for signal in every_signal(signals) {
                    if ui.button(signal_label(signals, &signal)).clicked() {
                        picked = Some(signal);
                        ui.close();
                    }
                }
            });
    });
    picked
}

fn every_signal(signals: &SignalTable) -> impl Iterator<Item = DraggedSignal> + '_ {
    signals.devices().iter().flat_map(|device| {
        let numbered = |kind, count| {
            (1..=count).filter_map(move |number| {
                Some(DraggedSignal {
                    device: device.identity.clone(),
                    kind,
                    number: u16::try_from(number)
                        .ok()
                        .and_then(std::num::NonZeroU16::new)?,
                })
            })
        };
        numbered(SignalKind::Axis, device.axes.len())
            .chain(numbered(SignalKind::Button, device.buttons.len()))
    })
}

/// "Device 2 · Axis 3", numbered like the Signals panel's tabs.
fn signal_label(signals: &SignalTable, signal: &DraggedSignal) -> String {
    let kind = match signal.kind {
        SignalKind::Axis => "Axis",
        SignalKind::Button => "Button",
    };
    match signals.tab_of(&signal.device) {
        Some(tab) => format!("Device {} · {kind} {}", tab + 1, signal.number),
        None => format!("Unknown device · {kind} {}", signal.number),
    }
}

fn properties(ui: &mut Ui, layer: &mut PocLayer) -> bool {
    ui.strong("Properties");
    let mut edited = false;
    for &property in layer.kind.properties() {
        let field = layer.field(property);
        let mut source = field.source().to_owned();
        let compile_error = field.compile_error().map(ToString::to_string);
        let runtime_error = field.runtime_error();
        let value = layer.value(property);
        ui.horizontal(|ui| {
            ui.add_sized([70.0, 18.0], egui::Label::new(property.label()));
            let response = ui.add(
                TextEdit::singleline(&mut source)
                    .code_editor()
                    .desired_width(f32::INFINITY),
            );
            if response.changed() {
                layer.set_source(property, source);
                edited = true;
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(74.0);
            if let Some(error) = compile_error {
                ui.colored_label(ui.visuals().error_fg_color, format!("✖ {error}"));
            } else if let Some(error) = runtime_error {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!("⚠ {error}; keeps its last value"),
                );
            } else {
                ui.label(value_text(value));
            }
        });
    }
    edited
}

/// The live value readout under a field; a colour also shows as a swatch.
fn value_text(value: PropertyValue) -> RichText {
    match value {
        PropertyValue::Number(number) => RichText::new(format!("= {number:.3}")).weak(),
        PropertyValue::Boolean(value) => RichText::new(format!("= {value}")).weak(),
        PropertyValue::Color(color) => {
            let swatch = Color32::from_rgba_unmultiplied(color.r, color.g, color.b, color.a);
            let hex = format!(
                "{:02X}{:02X}{:02X}{:02X}",
                color.r, color.g, color.b, color.a
            );
            RichText::new(format!("■ #{hex}")).color(swatch)
        }
    }
}
