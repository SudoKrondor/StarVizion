//! A small window that says why StarVizion does not start.

use eframe::egui::{self, Ui, ViewportCommand};

struct Notice {
    message: String,
}

/// Shows `message` until the user closes it.
pub fn show(message: String) -> eframe::Result {
    tracing::error!("{message}");
    let viewport = egui::ViewportBuilder::default()
        .with_title("StarVizion")
        .with_icon(crate::window_icon::application())
        .with_app_id(crate::APP_ID)
        .with_inner_size([420.0, 130.0])
        .with_resizable(false);
    let options = eframe::NativeOptions {
        renderer: crate::RENDERER,
        viewport,
        ..Default::default()
    };
    let notice = Notice { message };
    eframe::run_native("StarVizion", options, Box::new(|_| Ok(Box::new(notice))))
}

impl eframe::App for Notice {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(8.0);
            ui.label(&self.message);
            ui.add_space(12.0);
            if ui.button("Close").clicked() {
                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            }
        });
    }
}
