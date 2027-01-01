//! What the user sees of a new version (D114): a notice in the top bar, and what is new, which folds out under it. It
//! moves the rest down and covers nothing, as only a few things may open over the window (D80).

use eframe::egui::{self, Color32, RichText, Ui};

use crate::browser;
use crate::updates::{Look, Offer, Step, Updates};

/// How tall what is new gets before it scrolls.
const HEIGHT: f32 = 220.0;
const DOWNLOAD_PAGE: &str = "Open the download page";

pub struct UpdateNotice {
    updates: Updates,
    /// What is new is folded out.
    is_open: bool,
    /// The last frame showed that an update failed.
    had_failed: bool,
}

/// One line of what is new, as it is shown.
#[derive(Debug, PartialEq, Eq)]
enum Line {
    Heading(String),
    Point(String),
    Text(String),
}

impl UpdateNotice {
    pub fn new(updates: Updates) -> UpdateNotice {
        UpdateNotice {
            updates,
            is_open: false,
            had_failed: false,
        }
    }

    /// Whether this StarVizion looks for new versions if the user wants it.
    pub fn can_look(&self) -> bool {
        self.updates.can_look()
    }

    /// Looks as the user wants it, and says whether StarVizion has to end now for the new version. Never blocks.
    pub fn follow(&mut self, look: Look, is_saved: bool) -> bool {
        self.updates.follow(look);
        self.updates.ends_now(is_saved)
    }

    /// The notice, or nothing without a new version. `unsaved` is why something is not saved.
    pub fn in_top_bar(&mut self, ui: &mut Ui, unsaved: Option<&str>) {
        let offer = self.updates.offer();
        let has_failed = matches!(&offer, Some(offer) if matches!(offer.step, Step::Failed(_)));
        // WHY: why it failed is said under the top bar, so that opens by itself, once.
        self.is_open |= has_failed && !self.had_failed;
        self.had_failed = has_failed;
        let Some(Offer { release, step }) = offer else {
            return;
        };
        ui.separator();
        let version = &release.version;
        match &step {
            Step::Offered | Step::CannotReplace(_) => {
                ui.strong(format!("StarVizion {version} is here"))
            }
            Step::Downloading(None) => ui.label(format!("Downloading StarVizion {version}…")),
            Step::Downloading(Some(percent)) => {
                ui.label(format!("Downloading StarVizion {version}… {percent}%"))
            }
            Step::Downloaded => ui.label("Restarting once everything is saved…"),
            Step::PuttingInPlace | Step::InPlace => ui.label("Restarting…"),
            Step::Failed(_) => {
                let failed = format!("⚠ StarVizion {version} was not installed");
                ui.colored_label(ui.visuals().error_fg_color, failed)
            }
        };
        ui.toggle_value(&mut self.is_open, "What is new");
        let label = match &step {
            Step::Offered => "Update and restart",
            Step::Failed(_) => "Try again",
            Step::CannotReplace(why) => {
                if ui.button(DOWNLOAD_PAGE).on_hover_text(why).clicked() {
                    browser::open(&release.page);
                }
                return;
            }
            _ => return,
        };
        let button = ui.add_enabled(unsaved.is_none(), egui::Button::new(label));
        let why = format!(
            "Something is not saved yet: {}",
            unsaved.unwrap_or_default()
        );
        if button
            .on_hover_text("Closes every Vizlet's window and opens it again in the new version")
            .on_disabled_hover_text(why)
            .clicked()
        {
            self.updates.update();
        }
    }

    /// What is new in the version offered, under the top bar, while it is folded out.
    pub fn what_is_new(&self, ui: &mut Ui) {
        let Some(Offer { release, step }) = self.updates.offer().filter(|_| self.is_open) else {
            return;
        };
        egui::Panel::top("what_is_new").show(ui, |ui| {
            ui.add_space(4.0);
            if let Some((why, colour)) = why_not(ui, &step) {
                ui.colored_label(colour, why);
                ui.add_space(4.0);
            }
            egui::ScrollArea::vertical()
                .max_height(HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.strong(format!("New in StarVizion {}", release.version));
                    for line in lines(&release.notes) {
                        match line {
                            Line::Heading(text) => ui.label(RichText::new(text).strong()),
                            Line::Point(text) => ui.label(format!("•  {text}")),
                            Line::Text(text) => ui.label(text),
                        };
                    }
                });
            ui.add_space(4.0);
            // WHY: where StarVizion cannot replace itself, the top bar has this button already.
            if !matches!(step, Step::CannotReplace(_)) {
                if ui.button(DOWNLOAD_PAGE).clicked() {
                    browser::open(&release.page);
                }
                ui.add_space(4.0);
            }
        });
    }
}

/// Why StarVizion does not update itself, and the colour to say it in.
fn why_not(ui: &Ui, step: &Step) -> Option<(String, Color32)> {
    match step {
        Step::CannotReplace(why) => {
            let why = format!("StarVizion cannot replace itself here. {why}");
            Some((why, ui.visuals().text_color()))
        }
        Step::Failed(why) => {
            let why = format!("{why}. Nothing was changed.");
            Some((why, ui.visuals().error_fg_color))
        }
        _ => None,
    }
}

/// `notes` without their Markdown, which is the little that `packaging/release-notes.md` uses.
fn lines(notes: &str) -> Vec<Line> {
    let lines = notes.lines().map(str::trim).filter(|line| !line.is_empty());
    let lines = lines.map(|line| {
        if line.starts_with('#') {
            return Line::Heading(plain(line.trim_start_matches('#').trim()));
        }
        match line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            Some(point) => Line::Point(plain(point)),
            None => Line::Text(plain(line)),
        }
    });
    lines.collect()
}

/// `text` without the marks for bold and code, and with only the words of a link.
fn plain(text: &str) -> String {
    let mut text = text.replace("**", "").replace('`', "");
    while let Some(middle) = text.find("](")
        && let Some(start) = text[..middle].rfind('[')
        && let Some(length) = text[middle..].find(')')
    {
        let words = text[start + 1..middle].to_owned();
        text.replace_range(start..=middle + length, &words);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_new_is_shown_without_its_marks() {
        let notes = "# Chat\n\nSay it in our [chat](https://example.org/a), or [here](b).\n\n- **Glow** with `spin()`\n* An [x] stays";
        let text = |text: &str| text.to_owned();
        assert_eq!(
            lines(notes),
            [
                Line::Heading(text("Chat")),
                Line::Text(text("Say it in our chat, or here.")),
                Line::Point(text("Glow with spin()")),
                Line::Point(text("An [x] stays")),
            ]
        );
        assert_eq!(plain("a ](b) c"), "a ](b) c");
    }
}
