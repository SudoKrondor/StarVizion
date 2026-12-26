//! What Input sources shows for the YouTube plugin: the connection's settings, Connect, its status, made-up
//! events to try a Vizlet without a stream, and every YouTube field live, each one dragged onto
//! the graph like a device (`docs/ui-layout.md`, Input Sources; D31, D53).

use std::time::Duration;

use eframe::egui::{self, RichText, Ui};
use starvizion_model::{SourceSignal, YOUTUBE};
use starvizion_youtube::{
    ChatStatus, EndReason, EventKind, FieldValue, HISTORY_LINES, MembershipKind, SHOWING_SECONDS,
    video_id,
};

use crate::input_sources::{self, DraggedInput};
use crate::theme;
use crate::youtube_chat::{TestKind, YouTubeChat};

/// Whether its icon has the dot of what is connected. None while it is not: offline is how a Vizlet is built and tried, not a missing device.
pub fn shown_connected(chat: &YouTubeChat) -> Option<bool> {
    chat.feed().is_connected().then_some(true)
}

/// `search` is already lower case; it filters the field rows by name.
///
/// Offline first: a Vizlet is built and tried here without a stream, and without spending the
/// API key's quota, which only Connect uses. So the fields and the made-up events come first,
/// and the connection last.
pub fn show(ui: &mut Ui, chat: &mut YouTubeChat, search: &str) {
    ui.strong("YouTube live chat");
    status_line(ui, chat.feed().status());
    if !chat.is_running() {
        ui.label(
            "Build a Vizlet offline: drag a field onto the graph, then try it with the buttons. \
             Nothing reaches YouTube or uses your API quota until you Connect.",
        );
    }
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.separator();
            ui.label(RichText::new("TRY WITHOUT A STREAM").small().weak());
            try_buttons(ui, chat);
            test_form(ui, chat);
            ui.separator();
            ui.label(RichText::new("FIELDS: DRAG ONTO THE GRAPH").small().weak());
            field_rows(ui, chat, search);
            ui.separator();
            go_live(ui, chat);
        });
    let now = chat.now();
    let kinds = [EventKind::Chat, EventKind::SuperChat, EventKind::Membership];
    if kinds.iter().any(|&kind| chat.feed().is_counting(kind, now)) {
        // WHY: an `age` counts with nothing else happening; a tenth of a second is enough to read.
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
}

fn status_line(ui: &mut Ui, status: &ChatStatus) {
    let colour = match status {
        ChatStatus::Connected => theme::palette(ui.ctx()).on,
        ChatStatus::Reconnecting { .. } => ui.visuals().warn_fg_color,
        ChatStatus::Ended(EndReason::Failed(_)) => ui.visuals().error_fg_color,
        ChatStatus::Off | ChatStatus::LookingUp | ChatStatus::Ended(_) => {
            theme::palette(ui.ctx()).off
        }
    };
    ui.colored_label(colour, format!("⏺ {status}"));
}

/// The key and the stream address. Locked while connected: they are what it connected with.
fn settings(ui: &mut Ui, chat: &mut YouTubeChat) {
    egui::Grid::new("youtube_settings")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("API key").on_hover_text(
                "A YouTube Data API v3 key from the Google Cloud console. It is saved on this \
                 computer only, in a file only you can read, and never shown in the log.",
            );
            ui.horizontal(|ui| {
                let key = ui.add(
                    egui::TextEdit::singleline(&mut chat.settings.api_key)
                        .password(!chat.show_key)
                        .desired_width(150.0),
                );
                paste_menu(&key);
                ui.toggle_value(&mut chat.show_key, "👁")
                    .on_hover_text("Show the key");
            });
            ui.end_row();
            ui.label("Stream")
                .on_hover_text("Your live stream's address, from YouTube or YouTube Studio");
            let stream = ui.add(
                egui::TextEdit::singleline(&mut chat.settings.stream)
                    .hint_text("Stream address or video id")
                    .desired_width(180.0),
            );
            paste_menu(&stream);
            ui.end_row();
        });
    let stream = chat.settings.stream.trim();
    if !stream.is_empty() && video_id(stream).is_none() {
        ui.colored_label(
            ui.visuals().error_fg_color,
            "Not a YouTube video address or id.",
        );
    }
}

/// A right-click menu on a text field with Paste in it, which pastes as Ctrl+V does. The field
/// takes the focus first, because egui pastes into the focused field.
fn paste_menu(field: &egui::Response) {
    field.context_menu(|ui| {
        if ui.button("Paste").clicked() {
            field.request_focus();
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            ui.close();
        }
    });
}

/// The key, the stream and Connect: only for going live. Open while connected or connecting.
fn go_live(ui: &mut Ui, chat: &mut YouTubeChat) {
    let running = chat.is_running();
    egui::CollapsingHeader::new("Go live")
        .id_salt("youtube_go_live")
        .open(running.then_some(true))
        .show(ui, |ui| {
            ui.add_enabled_ui(!running, |ui| settings(ui, chat));
            buttons(ui, chat);
        });
}

fn buttons(ui: &mut Ui, chat: &mut YouTubeChat) {
    ui.horizontal_wrapped(|ui| {
        if chat.is_running() {
            if ui.button("Disconnect").clicked() {
                chat.disconnect();
            }
        } else {
            let ready = !chat.settings.api_key.trim().is_empty()
                && video_id(&chat.settings.stream).is_some();
            let connect = ui
                .add_enabled(ready, egui::Button::new("Connect"))
                .on_disabled_hover_text("Enter an API key and your stream's address first");
            if connect.clicked() {
                chat.connect(ui.ctx());
            }
        }
    });
}

/// Made-up events, each the next of a few examples. Never sent to YouTube.
fn try_buttons(ui: &mut Ui, chat: &mut YouTubeChat) {
    ui.horizontal_wrapped(|ui| {
        let hover = "Feeds the next made-up example into the fields, to try a Vizlet with. \
                     Nothing is sent to YouTube.";
        if ui.button("Try chat line").on_hover_text(hover).clicked() {
            chat.try_chat_line();
        }
        if ui.button("Try Super Chat").on_hover_text(hover).clicked() {
            chat.try_super_chat();
        }
        if ui.button("Try membership").on_hover_text(hover).clicked() {
            chat.try_membership();
        }
    });
}

/// A made-up event with exactly the text typed, for a Vizlet that must cope with it.
fn test_form(ui: &mut Ui, chat: &mut YouTubeChat) {
    egui::CollapsingHeader::new("Type your own")
        .id_salt("youtube_test_form")
        .show(ui, |ui| {
            let test = &mut chat.test;
            ui.horizontal(|ui| {
                ui.selectable_value(&mut test.kind, TestKind::Chat, "Chat line");
                ui.selectable_value(&mut test.kind, TestKind::SuperChat, "Super Chat");
                ui.selectable_value(&mut test.kind, TestKind::Membership, "Membership");
            });
            egui::Grid::new("youtube_test_fields")
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label("Author");
                    ui.add(egui::TextEdit::singleline(&mut test.author).desired_width(180.0));
                    ui.end_row();
                    ui.label("Message");
                    ui.add(
                        egui::TextEdit::multiline(&mut test.message)
                            .desired_rows(2)
                            .desired_width(180.0),
                    );
                    ui.end_row();
                    match test.kind {
                        TestKind::Chat => {}
                        TestKind::SuperChat => {
                            ui.label("Amount");
                            ui.add(
                                egui::TextEdit::singleline(&mut test.amount)
                                    .hint_text("$5.00")
                                    .desired_width(80.0),
                            );
                            ui.end_row();
                            ui.label("Tier").on_hover_text(
                                "YouTube's colour tier: 1 is the cheapest, rising with the amount",
                            );
                            ui.add(egui::DragValue::new(&mut test.tier).range(1..=7));
                            ui.end_row();
                        }
                        TestKind::Membership => {
                            ui.label("Kind");
                            egui::ComboBox::from_id_salt("youtube_test_membership")
                                .selected_text(test.membership.label())
                                .show_ui(ui, |ui| {
                                    for kind in [
                                        MembershipKind::NewMember,
                                        MembershipKind::Milestone,
                                        MembershipKind::Gifting,
                                    ] {
                                        ui.selectable_value(
                                            &mut test.membership,
                                            kind,
                                            kind.label(),
                                        );
                                    }
                                });
                            ui.end_row();
                        }
                    }
                });
            if ui
                .button("Send")
                .on_hover_text("Feeds it into the fields. Nothing is sent to YouTube.")
                .clicked()
            {
                chat.send_test();
            }
        });
}

/// Every field, live. Each row is dragged onto the graph, or onto a Synapse's row, and makes a
/// node of its own.
fn field_rows(ui: &mut Ui, chat: &YouTubeChat, search: &str) {
    for field in chat.feed().fields(chat.now()) {
        if !field.name.contains(search) {
            continue;
        }
        let dragged = DraggedInput::Source(SourceSignal::new(YOUTUBE.id, field.name));
        let id = ui.make_persistent_id(("youtube_field", field.name));
        let row = input_sources::draggable(ui, id, dragged, |ui| {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [130.0, 16.0],
                    egui::Label::new(RichText::new(field.name).monospace()).truncate(),
                );
                field_value(ui, field.name, field.value);
            });
        });
        row.on_hover_text(hover_text(field.name, field.value));
    }
}

/// What a field's row says when hovered: what it is, and that it can be dragged.
fn hover_text(name: &str, value: FieldValue<'_>) -> String {
    let what = if name.ends_with(".showing") {
        format!(
            "True for {SHOWING_SECONDS} s after each event, like a held button; its node on the \
             graph sets its own seconds."
        )
    } else if name.ends_with(".age") {
        "Seconds since the latest event, up to 10 minutes (600).".to_owned()
    } else if name.ends_with(".history") {
        format!(
            "The latest {HISTORY_LINES} chat lines, oldest first; its node on the graph sets its \
             own number of lines, up to 50."
        )
    } else if let FieldValue::Text(text) = value {
        text.to_owned()
    } else {
        String::new()
    };
    let drag = "Drag it onto the graph.";
    if what.is_empty() {
        drag.to_owned()
    } else {
        format!("{what}\n\n{drag}")
    }
}

fn field_value(ui: &mut Ui, name: &str, value: FieldValue<'_>) {
    if let (true, FieldValue::Number(seconds)) = (name.ends_with(".age"), value) {
        ui.monospace(format!("{seconds:.1} s"));
        return;
    }
    match value {
        FieldValue::Boolean(true) => {
            ui.colored_label(theme::palette(ui.ctx()).on, RichText::new("true").strong());
        }
        FieldValue::Boolean(false) => {
            ui.weak("false");
        }
        FieldValue::Number(number) => {
            ui.monospace(number.to_string());
        }
        FieldValue::Text("") => {
            ui.weak("(empty)");
        }
        FieldValue::Text(text) => {
            // WHY: a row has room for one line; for a history, the newest is the one to see.
            let lines = text.lines().count();
            let shown = match text.lines().last() {
                Some(last) if lines > 1 => format!("({lines} lines) {last}"),
                _ => text.to_owned(),
            };
            ui.add(egui::Label::new(shown).truncate());
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};

    use super::*;

    /// The whole tab in a 400 × 900 window, its rows filtered by `search`.
    struct Bench {
        context: egui::Context,
        chat: YouTubeChat,
        time: f64,
    }

    impl Bench {
        fn frame(&mut self, events: Vec<Event>, search: &str) {
            self.time += 0.05;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 900.0))),
                time: Some(self.time),
                events,
                ..RawInput::default()
            };
            let chat = &mut self.chat;
            let mut output = self.context.run_ui(input, |ui| show(ui, chat, search));
            output.textures_delta.clear();
        }

        fn button(&mut self, pos: Pos2, pressed: bool, search: &str) {
            let event = Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![event], search);
        }
    }

    #[test]
    fn a_field_row_is_dragged_away_offline_carrying_its_field() {
        let mut bench = Bench {
            context: egui::Context::default(),
            chat: YouTubeChat::for_tests(),
            time: 0.0,
        };
        let search = "superchat.author";
        bench.frame(Vec::new(), search);
        // WHY: where the one row shown lands depends on everything above it; this finds it as a
        // pointer would, from the top.
        let dragged = (0..900).step_by(6).find_map(|y| {
            let from = Pos2::new(40.0, y as f32);
            bench.frame(vec![Event::PointerMoved(from)], search);
            bench.button(from, true, search);
            for x in [60.0, 120.0, 200.0] {
                let to = Pos2::new(x, from.y + 40.0);
                bench.frame(vec![Event::PointerMoved(to)], search);
            }
            let payload = egui::DragAndDrop::payload::<DraggedInput>(&bench.context);
            bench.button(Pos2::new(200.0, from.y + 40.0), false, search);
            egui::DragAndDrop::clear_payload(&bench.context);
            payload
        });

        assert!(!bench.chat.is_running());
        assert_eq!(
            dragged.as_deref(),
            Some(&DraggedInput::Source(SourceSignal::new(
                "youtube",
                "superchat.author"
            )))
        );
    }
}
