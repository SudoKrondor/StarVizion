//! The main window as the user left it (D46): its place and size, the panel sizes, the view, tab
//! and drawer shown, and where each open Vizlet's tab sits (side by side, floating). Kept in
//! `ui-layout.json` in the per-user config folder, so StarVizion opens as it was closed.

use eframe::egui::Rect;
use egui_dock::{DockState, Node};
use serde::{Deserialize, Serialize};
use starvizion_model::VizletId;

use crate::settings_file::{self, LatestSave};
use crate::shell::Shell;

const FILE: &str = "ui-layout.json";

/// Everything the main window is laid out by. A field never saved is `None`: the built-in size.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Layout {
    pub window: Option<MainWindow>,
    pub signals_width: Option<f32>,
    pub right_width: Option<f32>,
    pub drawer_height: Option<f32>,
    #[serde(default)]
    pub shell: Shell,
    /// The Editor's open Vizlet tabs and where each sits.
    pub tabs: Option<DockState<VizletId>>,
}

/// The main window's place and size on the desktop, in points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MainWindow {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

/// Where the layout is saved, and what was saved last, so an unchanged layout is not written.
pub struct LayoutFile {
    save: LatestSave<Layout>,
    saved: Option<serde_json::Value>,
}

impl LayoutFile {
    /// The saved layout, and where to save it again. A file that cannot be read is logged and
    /// the built-in layout used; it is written over with the next change.
    pub fn load() -> (LayoutFile, Layout) {
        let path = settings_file::path(FILE);
        let loaded = path
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|path| settings_file::load::<Layout>(path));
        let layout = match loaded {
            Ok(layout) => layout.unwrap_or_default(),
            Err(error) => {
                // WHY: a lost layout costs a few drags, not a reason to stop.
                tracing::error!("the window layout was not read: {error}");
                Layout::default()
            }
        };
        let file = LayoutFile {
            save: LatestSave::new(path, "window layout"),
            saved: serde_json::to_value(&layout).ok(),
        };
        (file, layout)
    }

    /// Saves `layout` if it differs from what was saved last. Called every frame: comparing is
    /// cheap, and a write happens off the render thread only when something moved.
    pub fn save_if_changed(&mut self, mut layout: Layout) {
        if let Some(tabs) = layout.tabs.as_mut() {
            finite_rects(tabs);
        }
        let Ok(value) = serde_json::to_value(&layout) else {
            return;
        };
        if self.saved.as_ref() == Some(&value) {
            return;
        }
        self.saved = Some(value);
        self.save.save(layout);
    }
}

/// Replaces the rectangles of panes not yet drawn, which are infinite, with empty ones.
///
/// WHY: JSON has no infinity, so serde writes it as `null` and then cannot read the file back.
/// egui_dock works the rectangles out again every frame, so what is saved in them does not
/// matter.
fn finite_rects(tabs: &mut DockState<VizletId>) {
    for (_, node) in tabs.iter_all_nodes_mut() {
        if node.rect().is_some_and(|rect| !rect.is_finite()) {
            node.set_rect(Rect::ZERO);
        }
        if let Node::Leaf(leaf) = node
            && !leaf.viewport.is_finite()
        {
            leaf.viewport = Rect::ZERO;
        }
    }
}

#[cfg(test)]
mod tests {
    use egui_dock::NodeIndex;
    use starvizion_model::VizletId;

    use super::*;

    #[test]
    fn a_layout_with_panes_never_drawn_loads_again() {
        let (left, right) = (VizletId::generate(), VizletId::generate());
        let mut tabs = DockState::new(vec![left]);
        tabs.main_surface_mut()
            .split_right(NodeIndex::root(), 0.5, vec![right]);
        finite_rects(&mut tabs);

        let saved = serde_json::to_string(&tabs).expect("the layout saves");
        let loaded: DockState<VizletId> = serde_json::from_str(&saved).expect("and loads");

        let open: Vec<VizletId> = loaded.iter_all_tabs().map(|(_, id)| *id).collect();
        assert_eq!(open, [left, right]);
    }
}
