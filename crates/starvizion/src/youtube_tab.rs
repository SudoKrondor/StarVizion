//! The Signals panel's YouTube tab: the connection's settings, Connect, its status, and every
//! YouTube field live (`docs/ui-layout.md`, Signals Panel; D31).

use eframe::egui::{self, Color32, RichText, Ui};
use starvizion_youtube::{ChatStatus, EndReason, FieldValue, video_id};

use crate::signals_panel::{CONNECTED, MISSING};
use crate::youtube_chat::YouTubeChat;

/// The tab's label colour: green while connected, as a connected device's is.
pub fn tab_colour(chat: &YouTubeChat) -> Color32 {
    if chat.feed().is_connected() {
        CONNECTED
    } else {
        MISSING
    }
}

/// `search` is already lower case; it filters the field rows by name.
pub fn show(ui: &mut Ui, chat: &mut YouTubeChat, search: &str) {
    ui.strong("YouTube live chat");
    status_line(ui, chat.feed().status());
    ui.add_enabled_ui(!chat.is_running(), |ui| settings(ui, chat));
    buttons(ui, chat);
    ui.separator();
    ui.label(RichText::new("FIELDS").small().weak());
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .show(ui, |ui| field_rows(ui, chat, search));
}

fn status_line(ui: &mut Ui, status: &ChatStatus) {
    let colour = match status {
        ChatStatus::Connected => CONNECTED,
        ChatStatus::Reconnecting { .. } => ui.visuals().warn_fg_color,
        ChatStatus::Ended(EndReason::Failed(_)) => ui.visuals().error_fg_color,
        ChatStatus::Off | ChatStatus::LookingUp | ChatStatus::Ended(_) => MISSING,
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
                ui.add(
                    egui::TextEdit::singleline(&mut chat.settings.api_key)
                        .password(!chat.show_key)
                        .desired_width(150.0),
                );
                ui.toggle_value(&mut chat.show_key, "👁")
                    .on_hover_text("Show the key");
            });
            ui.end_row();
            ui.label("Stream")
                .on_hover_text("Your live stream's address, from YouTube or YouTube Studio");
            ui.add(
                egui::TextEdit::singleline(&mut chat.settings.stream)
                    .hint_text("Stream address or video id")
                    .desired_width(180.0),
            );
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
        if ui
            .button("Try Super Chat")
            .on_hover_text("Feeds a made-up Super Chat into the fields, to try a Vizlet with")
            .clicked()
        {
            chat.try_super_chat();
        }
        if ui
            .button("Try membership")
            .on_hover_text("Feeds a made-up new member into the fields, to try a Vizlet with")
            .clicked()
        {
            chat.try_membership();
        }
    });
}

fn field_rows(ui: &mut Ui, chat: &YouTubeChat, search: &str) {
    for field in chat.feed().fields() {
        if !field.name.contains(search) {
            continue;
        }
        ui.horizontal(|ui| {
            ui.add_sized(
                [130.0, 16.0],
                egui::Label::new(RichText::new(field.name).monospace()).truncate(),
            );
            field_value(ui, field.value);
        });
    }
}

fn field_value(ui: &mut Ui, value: FieldValue<'_>) {
    match value {
        FieldValue::Boolean(true) => {
            ui.colored_label(CONNECTED, RichText::new("true").strong());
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
            ui.add(egui::Label::new(text).truncate())
                .on_hover_text(text);
        }
    }
}
