//! The Settings dialog, opened with the gear (D62), and what it sets: the theme and the moving
//! dashes, and how loud sounds are, with the mute of the top bar (D105). Kept in `settings.json`, outside the database (D77), with the colour picker's palette
//! (Refactor 7c).

use eframe::egui::{self, Color32, Id, Ui, vec2};
use serde::{Deserialize, Serialize};
use starvizion_model::Rgba;

use crate::folders::Folders;
use crate::settings_file::{self, LatestSave};
use crate::theme::Theme;

const FILE: &str = "settings.json";
const WIDTH: f32 = 280.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: Theme,
    /// The dashes on Signal wires run.
    pub moving_dashes: bool,
    /// How loud every sound is, from 0 to 1.
    pub volume: f64,
    pub is_muted: bool,
    /// The colours saved in the colour picker, in the order they were added.
    pub palette: Vec<Rgba>,
}

impl Default for AppSettings {
    fn default() -> AppSettings {
        AppSettings {
            theme: Theme::default(),
            moving_dashes: true,
            volume: 1.0,
            is_muted: false,
            palette: Vec::new(),
        }
    }
}

pub struct SettingsDialog {
    settings: AppSettings,
    save: LatestSave<AppSettings>,
    is_open: bool,
}

impl SettingsDialog {
    /// The settings as saved. A file that cannot be read is logged and the built-in ones used.
    pub fn load(folders: &Folders) -> SettingsDialog {
        let path = folders.settings_file(FILE);
        let settings = match settings_file::load(&path) {
            Ok(settings) => settings.unwrap_or_default(),
            Err(error) => {
                // WHY: two choices to make again, not a reason to stop.
                tracing::error!("the settings were not read: {error}");
                AppSettings::default()
            }
        };
        SettingsDialog {
            settings,
            save: LatestSave::new(Ok(path), "settings"),
            is_open: false,
        }
    }

    pub fn settings(&self) -> &AppSettings {
        &self.settings
    }

    /// Saves the colour picker's palette.
    pub fn set_palette(&mut self, palette: Vec<Rgba>) {
        self.settings.palette = palette;
        self.save.save(self.settings.clone());
    }

    #[cfg(test)]
    pub fn set_volume(&mut self, volume: f64) {
        self.settings.volume = volume;
    }

    /// Mutes every sound, or lets them be heard again.
    pub fn toggle_mute(&mut self) {
        self.settings.is_muted = !self.settings.is_muted;
        self.save.save(self.settings.clone());
    }

    pub fn open(&mut self) {
        self.is_open = true;
    }

    /// Shows the dialog while it is open. A change applies at once and is saved.
    pub fn show(&mut self, context: &egui::Context) {
        if !self.is_open {
            return;
        }
        let before = self.settings.clone();
        let dialog = egui::Modal::new(Id::unique("settings"))
            // WHY: lighter than egui's own, so the theme picked is seen behind the dialog.
            .backdrop_color(Color32::from_black_alpha(50))
            .show(context, |ui| contents(ui, &mut self.settings));
        if dialog.inner || dialog.should_close() {
            self.is_open = false;
        }
        if self.settings == before {
            return;
        }
        if self.settings.theme != before.theme {
            self.settings.theme.apply(context);
        }
        self.save.save(self.settings.clone());
    }
}

/// Returns whether Close was clicked.
fn contents(ui: &mut Ui, settings: &mut AppSettings) -> bool {
    ui.set_width(WIDTH);
    ui.heading("Settings");
    ui.add_space(6.0);
    ui.strong("Theme");
    for theme in Theme::ALL {
        let button = egui::Button::new(theme.label())
            .selected(settings.theme == theme)
            .min_size(vec2(WIDTH, 28.0));
        if ui.add(button).clicked() {
            settings.theme = theme;
        }
    }
    ui.add_space(8.0);
    ui.strong("Graph");
    ui.checkbox(&mut settings.moving_dashes, "Moving dashes on Signal wires");
    ui.add_space(8.0);
    ui.strong("Sound");
    let mut percent = (settings.volume * 100.0).round();
    let slider = egui::Slider::new(&mut percent, 0.0..=100.0)
        .step_by(1.0)
        .suffix("%")
        .text("Volume");
    let slider = ui.add(slider).on_hover_text(
        "How loud every sound is, from the next one on. Each Audio also has a Volume of its own",
    );
    if slider.changed() {
        settings.volume = percent / 100.0;
    }
    ui.add_space(8.0);
    ui.button("Close").clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_the_switch_and_the_palette_are_there_after_a_restart() {
        let folder = settings_file::tests::Folder::new("settings-dialog");
        let argument = folder.file().with_file_name("data");
        let arguments = ["--data-folder".into(), argument.into_os_string()];
        let folders = Folders::from_arguments(arguments.into_iter()).unwrap();
        let mut dialog = SettingsDialog::load(&folders);
        assert_eq!(dialog.settings(), &AppSettings::default());

        let chosen = AppSettings {
            theme: Theme::HighContrast,
            moving_dashes: false,
            volume: 0.4,
            is_muted: true,
            palette: vec![Rgba::opaque(0x33, 0x66, 0x99)],
        };
        dialog.save.save(chosen.clone());
        drop(dialog);

        assert_eq!(SettingsDialog::load(&folders).settings(), &chosen);
    }
}
