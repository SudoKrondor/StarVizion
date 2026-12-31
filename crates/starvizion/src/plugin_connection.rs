//! What Input sources shows under a streaming plugin's icon when it is clicked (`docs/ui-layout.md`,
//! Input Sources; D31, D83): its status, its Try buttons and forms for trying a Vizlet without a
//! stream, and the boxes and Connect for going live. All of it is built from what the plugin's
//! description says its connection needs; the plugin runs it, as a [`Control`].

use std::collections::BTreeMap;
use std::time::Duration;

use eframe::egui::{self, RichText, Ui};
use starvizion_provider_api::{BoxKind, Connection, Form, InputBox};

use crate::browser;
use crate::plugins::{Account, Answer, Answers, Control, State, Status};
use crate::theme;

/// What the panel of one plugin remembers between frames. What is typed in its forms is kept
/// here, and lost at a restart; what is typed in its connection's boxes is the plugin's.
#[derive(Debug, Default)]
pub struct ConnectionState {
    /// Whether the secret boxes show their text instead of dots.
    show_secret: bool,
    /// The id of the form picked; the first while none is.
    form: Option<String>,
    /// What is typed in each form, by its id.
    answers: BTreeMap<String, Answers>,
}

/// Whether its icon has the dot of what is connected. None while it is not: offline is how a
/// Vizlet is built and tried, not a missing device.
pub fn shown_connected(plugin: &dyn Control) -> Option<bool> {
    (plugin.status().state == State::Connected).then_some(true)
}

/// Offline first (Krondor, 2026-12-21): a Vizlet is built and tried here without a stream, and
/// without spending what connecting costs. So the Try buttons and forms come first, and the
/// connection last.
pub fn show(ui: &mut Ui, plugin: &mut dyn Control, state: &mut ConnectionState) {
    let description = plugin.description();
    let Some(connection) = description.connection.clone() else {
        return;
    };
    let id = egui::Id::unique(("plugin_connection", description.id.clone()));
    ui.strong(&description.name);
    status_line(ui, &plugin.status());
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if !connection.tries.is_empty() || !connection.forms.is_empty() {
                ui.separator();
                ui.label(RichText::new("TRY WITHOUT A STREAM").small().weak());
                try_buttons(ui, plugin, &connection);
                forms(ui, id, plugin, &connection.forms, state);
            }
            if !connection.boxes.is_empty() || connection.signs_in {
                ui.separator();
                go_live(ui, id, plugin, &connection, state);
            }
        });
    if plugin.is_counting() {
        // WHY: an `age` counts with nothing else happening; a tenth of a second is enough to read.
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
}

fn status_line(ui: &mut Ui, status: &Status) {
    let colour = match status.state {
        State::Connected => theme::palette(ui.ctx()).on,
        State::Busy => ui.visuals().warn_fg_color,
        State::Failed => ui.visuals().error_fg_color,
        State::Off => theme::palette(ui.ctx()).off,
    };
    ui.colored_label(colour, format!("⏺ {}", status.words));
}

/// Each feeds the next of a few made-up events.
fn try_buttons(ui: &mut Ui, plugin: &mut dyn Control, connection: &Connection) {
    ui.horizontal_wrapped(|ui| {
        for button in &connection.tries {
            if ui
                .button(&button.label)
                .on_hover_text(&button.hint)
                .clicked()
            {
                plugin.try_event(&button.id);
            }
        }
    });
}

/// Made-up events with exactly the text typed, for a Vizlet that must cope with it.
fn forms(
    ui: &mut Ui,
    id: egui::Id,
    plugin: &mut dyn Control,
    forms: &[Form],
    state: &mut ConnectionState,
) {
    let Some(first) = forms.first() else {
        return;
    };
    egui::CollapsingHeader::new("Type your own")
        .id_salt(id.with("forms"))
        .show(ui, |ui| {
            let picked = state.form.get_or_insert_with(|| first.id.clone());
            if forms.len() > 1 {
                ui.horizontal_wrapped(|ui| {
                    for form in forms {
                        ui.selectable_value(picked, form.id.clone(), &form.label);
                    }
                });
            }
            let form = forms
                .iter()
                .find(|form| form.id == *picked)
                .unwrap_or(first);
            let answers = state
                .answers
                .entry(form.id.clone())
                .or_insert_with(|| Answers::first(form));
            form_boxes(ui, id, form, answers, state.show_secret);
            let send = ui
                .button("Send")
                .on_hover_text("Feeds it into the items. Nothing leaves StarVizion.");
            if send.clicked() {
                plugin.send(&form.id, answers);
            }
        });
}

fn form_boxes(ui: &mut Ui, id: egui::Id, form: &Form, answers: &mut Answers, show_secret: bool) {
    egui::Grid::new(id.with(("form", &form.id)))
        .num_columns(2)
        .show(ui, |ui| {
            for input in &form.boxes {
                ui.label(&input.label).on_hover_text(&input.hint);
                if let Some(answer) = answers.get_mut(&input.id) {
                    answer_box(ui, input, answer, show_secret);
                }
                ui.end_row();
            }
        });
}

/// One of a form's boxes, as its kind is.
fn answer_box(ui: &mut Ui, input: &InputBox, answer: &mut Answer, show_secret: bool) {
    match (&input.kind, answer) {
        (BoxKind::Line { example, .. }, Answer::Text(text)) => {
            text_box(ui, text, example, false);
        }
        (BoxKind::Secret, Answer::Text(text)) => {
            text_box(ui, text, "", !show_secret);
        }
        (BoxKind::Lines { .. }, Answer::Text(text)) => {
            let field = egui::TextEdit::multiline(text)
                .desired_rows(2)
                .desired_width(180.0);
            paste_menu(&ui.add(field));
        }
        (BoxKind::WholeNumber { least, most, .. }, Answer::Number(number)) => {
            ui.add(egui::DragValue::new(number).range(*least..=*most));
        }
        (BoxKind::Choice(choices), Answer::Choice(picked)) => {
            ui.horizontal_wrapped(|ui| {
                for choice in choices {
                    ui.selectable_value(picked, choice.id.clone(), &choice.label);
                }
            });
        }
        // WHY: `Answers::first` makes each answer of its box's kind, so nothing else meets.
        _ => {}
    }
}

/// The connection's boxes and Connect: only for going live. Open while connected or connecting.
fn go_live(
    ui: &mut Ui,
    id: egui::Id,
    plugin: &mut dyn Control,
    connection: &Connection,
    state: &mut ConnectionState,
) {
    let running = plugin.is_running();
    egui::CollapsingHeader::new("Go live")
        .id_salt(id.with("go_live"))
        .open(running.then_some(true))
        .show(ui, |ui| {
            ui.add_enabled_ui(!running, |ui| {
                connection_boxes(ui, id, plugin, &connection.boxes, state);
            });
            let account = plugin.account();
            account_line(ui, plugin, &account);
            connect_button(ui, plugin, &account);
        });
}

/// Locked while connected: they are what it connected with.
fn connection_boxes(
    ui: &mut Ui,
    id: egui::Id,
    plugin: &mut dyn Control,
    boxes: &[InputBox],
    state: &mut ConnectionState,
) {
    egui::Grid::new(id.with("boxes"))
        .num_columns(2)
        .show(ui, |ui| {
            for input in boxes {
                ui.label(&input.label).on_hover_text(&input.hint);
                if let Some(text) = plugin.input(&input.id) {
                    connection_box(ui, input, text, &mut state.show_secret);
                }
                ui.end_row();
            }
        });
    for input in boxes {
        if let Some(problem) = plugin.input_problem(&input.id) {
            ui.colored_label(ui.visuals().error_fg_color, problem);
        }
    }
}

fn connection_box(ui: &mut Ui, input: &InputBox, text: &mut String, show_secret: &mut bool) {
    match &input.kind {
        BoxKind::Secret => {
            ui.horizontal(|ui| {
                text_box(ui, text, "", !*show_secret);
                ui.toggle_value(show_secret, "👁")
                    .on_hover_text("Show the key");
            });
        }
        BoxKind::Line { example, .. } => text_box(ui, text, example, false),
        // WHY: the description refuses a connection box that does not take text, so this is
        // `Lines`, shown on one line, as a connection's box is.
        _ => text_box(ui, text, "", false),
    }
}

/// Whose account it is, and what the user can do about it.
fn account_line(ui: &mut Ui, plugin: &mut dyn Control, account: &Account) {
    ui.horizontal_wrapped(|ui| match account {
        Account::None => {}
        Account::Asked { code, address } => {
            ui.label("The page in your browser shows this code:");
            ui.strong(code);
            if ui.button("Open the page again").clicked() {
                browser::open(address);
            }
        }
        Account::Of(name) => {
            ui.label(format!("Signed in as {name}"));
            let sign_out = ui.button("Sign out");
            if sign_out
                .on_hover_text("StarVizion forgets your account")
                .clicked()
            {
                plugin.sign_out();
            }
        }
    });
}

fn connect_button(ui: &mut Ui, plugin: &mut dyn Control, account: &Account) {
    ui.horizontal_wrapped(|ui| {
        if plugin.is_running() {
            let is_asked = matches!(account, Account::Asked { .. });
            let stop = if is_asked { "Cancel" } else { "Disconnect" };
            if ui.button(stop).clicked() {
                plugin.disconnect();
            }
            return;
        }
        let not_ready = plugin.not_ready();
        let connect = ui
            .add_enabled(not_ready.is_none(), egui::Button::new("Connect"))
            .on_disabled_hover_text(not_ready.unwrap_or_default());
        if connect.clicked() {
            plugin.connect(ui.ctx());
        }
    });
}

/// One line of text, `example` greyed while it is empty; dots in place of the text while
/// `hidden`.
fn text_box(ui: &mut Ui, text: &mut String, example: &str, hidden: bool) {
    let field = egui::TextEdit::singleline(text)
        .hint_text(example)
        .password(hidden)
        .desired_width(180.0);
    paste_menu(&ui.add(field));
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
