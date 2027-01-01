//! The icons of StarVizion's windows, for the title bar, the taskbar and Alt+Tab. Their sources are in `assets/icon`.

use eframe::egui::IconData;

/// The icon of the main window.
pub fn application() -> IconData {
    read(include_bytes!("../../../assets/icon/starvizion-128.png"))
}

/// The icon of a Vizlet's window.
pub fn vizlet() -> IconData {
    read(include_bytes!("../../../assets/icon/vizlet-128.png"))
}

fn read(png: &[u8]) -> IconData {
    eframe::icon_data::from_png_bytes(png).unwrap_or_else(|error| {
        tracing::warn!(%error, "a window's icon could not be read");
        IconData::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_icons_can_be_read_and_differ() {
        for icon in [application(), vizlet()] {
            assert_eq!((icon.width, icon.height), (128, 128));
        }
        assert_ne!(application(), vizlet());
    }
}
