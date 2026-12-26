//! What Input sources shows for the YouTube plugin when its icon is clicked: the connection's
//! settings, Connect, its status, and made-up events to try a Vizlet without a stream
//! (`docs/ui-layout.md`, Input Sources; D31). Its items are on its node in the graph (D83); the
//! connection moves there in Refactor 13b.

use std::time::Duration;

use eframe::egui::{self, RichText, Ui};
use starvizion_youtube::{ChatStatus, EndReason, EventKind, MembershipKind, video_id};

use crate::theme;
use crate::youtube_chat::{TestKind, YouTubeChat};

/// Whether its icon has the dot of what is connected. None while it is not: offline is how a Vizlet is built and tried, not a missing device.
pub fn shown_connected(chat: &YouTubeChat) -> Option<bool> {
    chat.feed().is_connected().then_some(true)
}

/// Offline first: a Vizlet is built and tried here without a stream, and without spending the
/// API key's quota, which only Connect uses. So the made-up events come first, and the connection
/// last.
pub fn show(ui: &mut Ui, chat: &mut YouTubeChat) {
    ui.strong("YouTube live chat");
    status_line(ui, chat.feed().status());
    if !chat.is_running() {
        ui.label(
            "Build a Vizlet offline: drag the YouTube icon onto the graph, then try it with the \
             buttons. Nothing reaches YouTube or uses your API quota until you Connect.",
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
