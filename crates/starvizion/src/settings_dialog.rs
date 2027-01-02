//! The Settings dialog, opened with the gear (D62), and what it sets: the theme, the text size (D115) and the moving
//! dashes, and how loud sounds are, with the mute of the top bar (D105). Kept in `settings.json`, outside the database (D77), with the colour picker's palette
//! (Refactor 7c).
//! Whether StarVizion looks for new versions (D114) and whether it is counted (D119) are set here too.
//! It also shows the backups there are, makes one, and shows what is in one to put it back (D78, `backup_page.rs`).

use eframe::egui::{self, Align, Color32, Id, Layout, Ui, vec2};
use serde::{Deserialize, Serialize};
use starvizion_model::{Backup, BackupKind, Rgba};

use crate::backup_page::{self, Now, PageAction};
use crate::backups::{BackupMaker, State};
use crate::folders::Folders;
use crate::settings_file::{self, LatestSave};
use crate::text_size::TextSize;
use crate::theme::Theme;
use crate::updates::Look;

const FILE: &str = "settings.json";
const WIDTH: f32 = 300.0;
/// What is left free above and below the dialog in a low window, with its frame and the Close button, but without the
/// line at the top.
const AROUND: f32 = 64.0;
const SIZE_KEYS: &str = "How large everything in StarVizion is. Ctrl and + or - changes it too, and Ctrl and 0 puts it back";
/// How tall the list of backups is before it scrolls.
const BACKUPS_HEIGHT: f32 = 110.0;
/// How many backups of StarVizion's own the user can have it keep.
const MOST_BACKUPS: usize = 99;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: Theme,
    pub text_size: TextSize,
    /// The dashes on Signal wires run.
    pub moving_dashes: bool,
    /// How loud every sound is, from 0 to 1.
    pub volume: f64,
    pub is_muted: bool,
    /// How many backups made by StarVizion itself are kept; the user's own are not counted.
    pub backups_kept: usize,
    /// The colours saved in the colour picker, in the order they were added.
    pub palette: Vec<Rgba>,
    /// It looks for a new version at the start.
    pub look_for_updates: bool,
    /// Whether betas are offered too; `None` until the user has said so.
    ///
    /// WHY: not simply on or off. All the settings are saved together, so what 0.5 starts with would still hold in 1.0,
    /// which is to start with the other (D114).
    pub beta_versions: Option<bool>,
    /// This installation is counted (D119).
    pub count_installation: bool,
}

impl AppSettings {
    /// Whether betas are offered, in the StarVizion that runs.
    fn offers_betas(&self) -> bool {
        self.offers_betas_in(starvizion_updates::this_version().major)
    }

    /// On at first before 1.0, as everything is a beta until then, and off from 1.0.
    fn offers_betas_in(&self, major: u64) -> bool {
        self.beta_versions.unwrap_or(major == 0)
    }

    /// Which new versions the user wants to hear of.
    pub fn look(&self) -> Look {
        match (self.look_for_updates, self.offers_betas()) {
            (false, _) => Look::No,
            (true, false) => Look::Latest,
            (true, true) => Look::Betas,
        }
    }
}

impl Default for AppSettings {
    fn default() -> AppSettings {
        AppSettings {
            theme: Theme::default(),
            text_size: TextSize::default(),
            moving_dashes: true,
            volume: 1.0,
            is_muted: false,
            backups_kept: 7,
            palette: Vec::new(),
            look_for_updates: true,
            beta_versions: None,
            count_installation: true,
        }
    }
}

pub struct SettingsDialog {
    settings: AppSettings,
    save: LatestSave<AppSettings>,
    is_open: bool,
    /// The user is asked whether to put everything back from the backup opened.
    asks_about_everything: bool,
}

/// Which settings there are only in some StarVizions: one built for oneself has neither.
#[derive(Debug, Clone, Copy)]
pub struct Offered {
    /// It can look for new versions.
    pub updates: bool,
    /// It can be counted.
    pub count: bool,
}

/// What was clicked that the app has to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    BackUp,
    /// Put back everything in the backup opened; the user has confirmed.
    PutEverythingBack,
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
            asks_about_everything: false,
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

    /// Changes the text size if the keys pressed ask for it.
    pub fn text_size_keys(&mut self, context: &egui::Context) {
        let asked = self.settings.text_size.asked_by_keys(context);
        let Some(size) = asked.filter(|&size| size != self.settings.text_size) else {
            return;
        };
        self.settings.text_size = size;
        size.apply(context);
        self.save.save(self.settings.clone());
    }

    pub fn open(&mut self) {
        self.is_open = true;
    }

    /// Shows the dialog while it is open: the settings, or the backup the user looks into. A change applies at once
    /// and is saved. Returns what the app has to do. Settings that are not `offered` are left out.
    pub fn show(
        &mut self,
        context: &egui::Context,
        backups: &BackupMaker,
        now: Now<'_>,
        offered: Offered,
    ) -> Option<SettingsAction> {
        if !self.is_open {
            return None;
        }
        let before = self.settings.clone();
        let state = backups.state();
        let is_busy = state.opened.as_ref().is_some_and(|opened| opened.is_busy);
        let dialog = egui::Modal::new(Id::unique("settings"))
            // WHY: lighter than egui's own, so the theme picked is seen behind the dialog.
            .backdrop_color(Color32::from_black_alpha(50))
            .show(context, |ui| {
                // WHY: beside the scroll bar, so it covers nothing.
                let bar = ui.spacing().scroll.floating_allocated_width;
                ui.set_width(WIDTH + bar);
                let crossed = title_line(ui, !is_busy);
                let title = ui.min_rect().height();
                let room = context.content_rect().height() - AROUND - title;
                let action = egui::ScrollArea::vertical()
                    .max_height(room)
                    // WHY: the dialog would otherwise grow to this height over several frames.
                    .min_scrolled_height(room)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.set_width(WIDTH);
                        if state.opened.is_some() {
                            return self.page(ui, &state, (backups, now));
                        }
                        contents(ui, &mut self.settings);
                        if offered.updates {
                            updates_section(ui, &mut self.settings);
                        }
                        if offered.count {
                            count_section(ui, &mut self.settings);
                        }
                        backups_section(ui, &mut self.settings, &state, (backups, now))
                    })
                    .inner;
                ui.add_space(8.0);
                let close = ui.add_enabled(!is_busy, egui::Button::new("Close"));
                (crossed || close.clicked(), action)
            });
        let (is_closed, action) = dialog.inner;
        // WHY: while everything is put back a change made meanwhile would be lost, so the window waits.
        if is_closed || (dialog.should_close() && !is_busy) {
            self.is_open = false;
            self.asks_about_everything = false;
            backups.close();
        }
        if self.settings == before {
            return action;
        }
        if self.settings.theme != before.theme {
            self.settings.theme.apply(context);
        }
        if self.settings.text_size != before.text_size {
            self.settings.text_size.apply(context);
        }
        self.save.save(self.settings.clone());
        action
    }

    /// The backup the user looks into, in place of the settings.
    fn page(
        &mut self,
        ui: &mut Ui,
        state: &State,
        with: (&BackupMaker, Now<'_>),
    ) -> Option<SettingsAction> {
        let opened = state.opened.as_ref()?;
        let title = line_of(&opened.backup);
        let asks = &mut self.asks_about_everything;
        match backup_page::show(ui, (&title, opened), state.said.as_ref(), asks, with)? {
            PageAction::PutEverythingBack => Some(SettingsAction::PutEverythingBack),
            PageAction::Back => {
                *asks = false;
                with.0.close();
                None
            }
        }
    }

    /// Everything was put back, or could not be: the question is answered.
    pub fn everything_answered(&mut self) {
        self.asks_about_everything = false;
    }
}

/// "Settings" and the × at the end of its line, which does what Close does. Returns whether it was clicked.
fn title_line(ui: &mut Ui, can_close: bool) -> bool {
    let line = ui.horizontal(|ui| {
        ui.heading("Settings");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let close = ui.add_enabled(can_close, egui::Button::new("×").small());
            close.on_hover_text("Close").clicked()
        })
        .inner
    });
    ui.add_space(6.0);
    line.inner
}

fn contents(ui: &mut Ui, settings: &mut AppSettings) {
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
    ui.strong("Text size");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.spacing_mut().button_padding.x = 2.0;
        let room = WIDTH - 4.0 * (TextSize::ALL.len() - 1) as f32;
        for size in TextSize::ALL {
            let button = egui::Button::new(size.label())
                .selected(settings.text_size == size)
                .min_size(vec2(room / TextSize::ALL.len() as f32, 28.0));
            if ui.add(button).on_hover_text(SIZE_KEYS).clicked() {
                settings.text_size = size;
            }
        }
    });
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
}

/// The version that runs, and which new ones the user hears of.
fn updates_section(ui: &mut Ui, settings: &mut AppSettings) {
    ui.add_space(8.0);
    ui.strong("Updates");
    ui.label(format!(
        "You have StarVizion {}",
        starvizion_updates::this_version()
    ));
    let look = &mut settings.look_for_updates;
    ui.checkbox(look, "Look for a new version at start")
        .on_hover_text("Asks GitHub for the newest version. Nothing is installed by itself");
    let mut betas = settings.offers_betas();
    let switch = egui::Checkbox::new(&mut betas, "Also offer beta versions");
    let switch = ui.add_enabled(settings.look_for_updates, switch);
    if switch
        .on_hover_text("Versions that are still being tried out")
        .changed()
    {
        settings.beta_versions = Some(betas);
    }
}

/// Whether this installation is counted.
fn count_section(ui: &mut Ui, settings: &mut AppSettings) {
    ui.add_space(8.0);
    ui.strong("Statistics");
    ui.checkbox(&mut settings.count_installation, "Count this installation")
        .on_hover_text(
            "Once a day StarVizion sends its version and whether it runs on Windows or Linux, under a \
             random ID, so that we see how many use it. Nothing else is sent",
        );
}

/// The backups, how many are kept, and the button for one of the user's own.
fn backups_section(
    ui: &mut Ui,
    settings: &mut AppSettings,
    state: &State,
    (backups, now): (&BackupMaker, Now<'_>),
) -> Option<SettingsAction> {
    let State {
        list,
        is_making,
        failed,
        opened: _,
        said,
    } = state;
    let can_back_up = now.can_save && now.has_something;
    ui.add_space(8.0);
    ui.strong("Backups")
        .on_hover_text(format!("They are in {}", backups.folder()));
    let kept = egui::Slider::new(&mut settings.backups_kept, 1..=MOST_BACKUPS).text("Automatic");
    ui.add(kept).on_hover_text(
        "StarVizion makes a backup on the first start of a day. This is how many of those it keeps: \
         when a new one is made, the oldest goes. Your own are never removed",
    );
    let label = if *is_making {
        "Backing up…"
    } else {
        "Back up now"
    };
    let clicked = ui
        .add_enabled(can_back_up && !is_making, egui::Button::new(label))
        .on_hover_text(
            "Puts everything you made in one file, with its sounds. It is kept until you remove it",
        )
        .clicked();
    if let Some(why) = failed {
        let why = format!("⚠ The last backup was not made: {why}");
        ui.colored_label(ui.visuals().error_fg_color, why);
    }
    backup_page::said(ui, said.as_ref());
    egui::ScrollArea::vertical()
        .id_salt("backups")
        .max_height(BACKUPS_HEIGHT)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if list.is_empty() {
                ui.weak("No backups yet.");
            }
            for backup in list {
                let line = ui.add(egui::Button::new(line_of(backup)).frame(false).truncate());
                let line = line.on_hover_ui(|ui| {
                    ui.label("Click to see what is in it and to put it back");
                    ui.weak(backup.path.display().to_string());
                });
                if line.clicked() {
                    backups.open(backup.clone());
                }
            }
        });
    clicked.then_some(SettingsAction::BackUp)
}

/// `2026-12-29 16:18 · automatic · 58 KB`, or the name the user gave the file in place of the time.
fn line_of(backup: &Backup) -> String {
    let when = match (backup.made, backup.path.file_stem()) {
        (Some(made), _) => made.strftime("%Y-%m-%d %H:%M").to_string(),
        (None, name) => name.unwrap_or_default().display().to_string(),
    };
    let whose = match backup.kind {
        BackupKind::Automatic => "automatic",
        BackupKind::Own => "yours",
    };
    format!("{when} · {whose} · {}", size_of(backup.size))
}

fn size_of(bytes: u64) -> String {
    match bytes.div_ceil(1024) {
        kilobytes @ ..1024 => format!("{kilobytes} KB"),
        kilobytes => format!("{:.1} MB", kilobytes as f64 / 1024.0),
    }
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
            text_size: TextSize::ALL[0],
            moving_dashes: false,
            volume: 0.4,
            is_muted: true,
            backups_kept: 30,
            palette: vec![Rgba::opaque(0x33, 0x66, 0x99)],
            look_for_updates: false,
            beta_versions: Some(false),
            count_installation: false,
        };
        dialog.save.save(chosen.clone());
        drop(dialog);

        assert_eq!(SettingsDialog::load(&folders).settings(), &chosen);
    }

    #[test]
    fn betas_are_offered_before_1_0_and_not_after_unless_the_user_said_so() {
        let mut settings = AppSettings::default();
        assert!(settings.offers_betas_in(0));
        // WHY: as 0.5 saves it with any other setting.
        let saved = serde_json::to_string(&settings).unwrap();
        let in_1_0: AppSettings = serde_json::from_str(&saved).unwrap();
        assert!(!in_1_0.offers_betas_in(1));
        settings.beta_versions = Some(true);
        assert!(settings.offers_betas_in(1));
        assert_eq!(settings.look(), Look::Betas);
        settings.beta_versions = Some(false);
        assert_eq!(settings.look(), Look::Latest);
        settings.look_for_updates = false;
        assert_eq!(settings.look(), Look::No);
    }

    #[test]
    fn a_backup_is_listed_by_its_time_or_the_users_name_for_it_with_its_size() {
        let mut backup = Backup {
            path: "Before the race.svb".into(),
            kind: BackupKind::Automatic,
            made: Some(jiff::civil::date(2026, 12, 29).at(6, 8, 59, 0)),
            size: 58_301,
        };
        assert_eq!(line_of(&backup), "2026-12-29 06:08 · automatic · 57 KB");
        backup.kind = BackupKind::Own;
        backup.made = None;
        backup.size = 12 * 1024 * 1024 + 512 * 1024;
        assert_eq!(line_of(&backup), "Before the race · yours · 12.5 MB");
    }

    #[test]
    fn the_cross_is_grey_while_the_dialog_cannot_be_closed() {
        for can_close in [true, false] {
            let context = egui::Context::default();
            let frame = |events| {
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(300.0, 200.0));
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..egui::RawInput::default()
                };
                let (mut crossed, mut at) = (false, None);
                let mut output = context.run_ui(input, |ui| crossed = title_line(ui, can_close));
                for clipped in &output.shapes {
                    if let egui::Shape::Text(text) = &clipped.shape
                        && text.galley.text() == "×"
                    {
                        at = Some(text.visual_bounding_rect().center());
                    }
                }
                output.textures_delta.clear();
                (crossed, at.expect("it is drawn"))
            };
            frame(Vec::new());
            let (_, at) = frame(Vec::new());
            frame(vec![egui::Event::PointerMoved(at)]);
            let clicked = [true, false].map(|pressed| {
                let button = egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                frame(vec![button]).0
            });
            assert_eq!(clicked, [false, can_close]);
        }
    }
}
