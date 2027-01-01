//! How large StarVizion's own screens are, picked in Settings or with Ctrl and +, - and 0 (D115). It enlarges all of
//! the main window, so that rows and icons keep their proportions to the text. What a Vizlet draws is not changed:
//! its window has an egui of its own.

use eframe::egui::{self, gui_zoom::kb_shortcuts};
use serde::{Deserialize, Serialize};

/// A size in percent, one of [`TextSize::ALL`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u16")]
pub struct TextSize(u16);

impl TextSize {
    /// From small to large, as the Settings dialog shows them.
    pub const ALL: [TextSize; 7] = [
        TextSize(90),
        TextSize(100),
        TextSize(110),
        TextSize(120),
        TextSize(130),
        TextSize(140),
        TextSize(150),
    ];

    pub fn label(self) -> String {
        format!("{}%", self.0)
    }

    pub fn factor(self) -> f32 {
        f32::from(self.0) / 100.0
    }

    /// Gives the main window this size, from the next frame on.
    pub fn apply(self, context: &egui::Context) {
        context.set_zoom_factor(self.factor());
    }

    /// The size the keys pressed ask for, this being the one there is now.
    pub fn asked_by_keys(self, context: &egui::Context) -> Option<TextSize> {
        // WHY: everything moves under the pointer with a new size, so what is being dragged would jump.
        if context.input(|input| input.pointer.any_down()) {
            return None;
        }
        context.input_mut(|input| {
            if input.consume_shortcut(&kb_shortcuts::ZOOM_RESET) {
                Some(TextSize::default())
            } else if input.consume_shortcut(&kb_shortcuts::ZOOM_IN)
                || input.consume_shortcut(&kb_shortcuts::ZOOM_IN_SECONDARY)
            {
                Some(self.larger())
            } else if input.consume_shortcut(&kb_shortcuts::ZOOM_OUT) {
                Some(self.smaller())
            } else {
                None
            }
        })
    }

    fn larger(self) -> TextSize {
        let larger = TextSize::ALL.into_iter().find(|size| size.0 > self.0);
        larger.unwrap_or(self)
    }

    fn smaller(self) -> TextSize {
        let smaller = TextSize::ALL.into_iter().rfind(|size| size.0 < self.0);
        smaller.unwrap_or(self)
    }
}

impl Default for TextSize {
    fn default() -> TextSize {
        TextSize(120)
    }
}

impl From<u16> for TextSize {
    /// The nearest size there is.
    ///
    /// WHY: a settings file can hold any number, and with a far too large one Settings could not be reached to change
    /// it.
    fn from(percent: u16) -> TextSize {
        let nearest = TextSize::ALL
            .into_iter()
            .min_by_key(|size| size.0.abs_diff(percent));
        nearest.unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_goes_to_the_next_size_and_stops_at_the_ends() {
        let [smallest, next, .., largest] = TextSize::ALL;
        assert_eq!(smallest.larger(), next);
        assert_eq!(next.smaller(), smallest);
        assert_eq!(smallest.smaller(), smallest);
        assert_eq!(largest.larger(), largest);
    }

    #[test]
    fn a_number_in_the_file_that_is_no_size_becomes_the_nearest_one() {
        for (saved, size) in [("0", 90), ("104", 100), ("120", 120), ("60000", 150)] {
            let read: TextSize = serde_json::from_str(saved).unwrap();
            assert_eq!(read, TextSize(size));
        }
    }
}
