//! The main window as the user left it (D46): its place and size, the panel sizes, the view, tab
//! and drawer shown, and where each open tab sits (side by side, floating), and each
//! graph's zoom and place. Kept in `ui-layout.json` in the per-user config folder, so StarVizion opens as it was closed.

use std::collections::HashMap;

use eframe::egui::{Pos2, Rect, vec2};
use egui_dock::{DockState, Node};
use serde::{Deserialize, Serialize};
use starvizion_model::ItemId;

use crate::editor_tab::EditorTab;
use crate::folders::Folders;
use crate::graph_editor::graph_place::Place;
use crate::settings_file::{self, LatestSave};
use crate::shell::Shell;

const FILE: &str = "ui-layout.json";

/// How much of the main window, in physical pixels each way, must be on a monitor for it to
/// count as on screen: enough to see it and drag it by its title bar.
const MIN_VISIBLE: f32 = 100.0;

/// How far from a monitor's corner a window moved onto it is put, in physical pixels.
const MOVED_INSET: f32 = 50.0;

/// Everything the main window is laid out by.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Layout {
    #[serde(flatten)]
    pub placement: Placement,
    /// The Editor's open tabs and where each sits.
    pub tabs: Option<DockState<EditorTab>>,
}

/// The layout but for the tabs: cheap to compare, so it is compared every frame. A field never
/// saved is `None`: the built-in size.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Placement {
    pub window: Option<MainWindow>,
    pub signals_width: Option<f32>,
    pub right_width: Option<f32>,
    pub drawer_height: Option<f32>,
    pub shell: Shell,
    /// Where the graph of each Vizlet and HoloFrame was left (D61). In here and not in the database: it is how
    /// the window looks, not part of the Vizlet or the HoloFrame.
    pub graph_places: HashMap<ItemId, Place>,
}

/// The main window's place and size on the desktop, in points at a text size of 100%, whatever the text size is.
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
    /// The layout saved last, or loaded.
    saved: Layout,
    /// `saved.tabs` as JSON. The dock has no `PartialEq`, so this is how a change in it is seen.
    saved_tabs: Option<serde_json::Value>,
}

impl LayoutFile {
    /// The saved layout, and where to save it again. A file that cannot be read is logged and
    /// the built-in layout used; it is written over with the next change.
    pub fn load(folders: &Folders) -> (LayoutFile, Layout) {
        let path = folders.settings_file(FILE);
        let loaded = settings_file::load::<Layout>(&path);
        let layout = match loaded {
            Ok(layout) => layout.unwrap_or_default(),
            Err(error) => {
                // WHY: a lost layout costs a few drags, not a reason to stop.
                tracing::error!("the window layout was not read: {error}");
                Layout::default()
            }
        };
        // WHY: tabs that cannot be turned into JSON count as unsaved, so their first change is
        // written.
        let saved_tabs = layout
            .tabs
            .as_ref()
            .and_then(|tabs| serde_json::to_value(tabs).ok());
        let file = LayoutFile {
            save: LatestSave::new(Ok(path), "window layout"),
            saved: layout.clone(),
            saved_tabs,
        };
        (file, layout)
    }

    /// Saves the layout if it changed, off the render thread. `placement` is compared every
    /// frame. `tabs` is given only on a frame the dock may have changed in, and is compared then.
    pub fn save_if_changed(&mut self, placement: Placement, tabs: Option<&DockState<EditorTab>>) {
        let tabs = tabs.and_then(|tabs| self.changed_tabs(tabs));
        if placement == self.saved.placement && tabs.is_none() {
            return;
        }
        self.saved.placement = placement;
        if let Some(tabs) = tabs {
            self.saved.tabs = Some(tabs);
        }
        self.save.save(self.saved.clone());
    }

    /// `tabs`, made ready to save, if they differ from the tabs saved last.
    fn changed_tabs(&mut self, tabs: &DockState<EditorTab>) -> Option<DockState<EditorTab>> {
        let mut tabs = tabs.clone();
        finite_rects(&mut tabs);
        let value = match serde_json::to_value(&tabs) {
            Ok(value) => value,
            Err(error) => {
                tracing::error!("the Vizlet tab layout was not saved: {error}");
                return None;
            }
        };
        if self.saved_tabs.as_ref() == Some(&value) {
            return None;
        }
        self.saved_tabs = Some(value);
        Some(tabs)
    }
}

/// Where to move a window at `window` so it shows on one of `monitors`, all in physical pixels:
/// near the corner of the first monitor (the primary one), if less than [`MIN_VISIBLE`] of it is
/// on any. `None` when it is on screen, or no monitor is known.
pub fn onto_a_screen(window: Rect, monitors: &[Rect]) -> Option<Pos2> {
    let first = monitors.first()?;
    let shows = monitors.iter().any(|monitor| {
        let shared = monitor.intersect(window);
        shared.width() >= MIN_VISIBLE && shared.height() >= MIN_VISIBLE
    });
    (!shows).then(|| first.min + vec2(MOVED_INSET, MOVED_INSET))
}

/// Replaces the rectangles of panes not yet drawn, which are infinite, with empty ones.
///
/// WHY: JSON has no infinity, so serde writes it as `null` and then cannot read the file back.
/// egui_dock works the rectangles out again every frame, so what is saved in them does not
/// matter.
fn finite_rects(tabs: &mut DockState<EditorTab>) {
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
    use eframe::egui::pos2;
    use egui_dock::NodeIndex;
    use starvizion_model::VizletId;

    use super::*;
    use crate::shell::{Drawer, View};

    #[test]
    fn a_layout_with_panes_never_drawn_loads_again() {
        let left = EditorTab::Vizlet(VizletId::generate());
        let right = EditorTab::Vizlet(VizletId::generate());
        let mut tabs = DockState::new(vec![left]);
        tabs.main_surface_mut()
            .split_right(NodeIndex::root(), 0.5, vec![right]);
        finite_rects(&mut tabs);

        let saved = serde_json::to_string(&tabs).expect("the layout saves");
        let loaded: DockState<EditorTab> = serde_json::from_str(&saved).expect("and loads");

        let open: Vec<EditorTab> = loaded.iter_all_tabs().map(|(_, tab)| *tab).collect();
        assert_eq!(open, [left, right]);
    }

    #[test]
    fn a_layout_saved_when_there_were_only_vizlet_tabs_opens_with_its_tabs() {
        let id = VizletId::generate();
        let mut tabs = DockState::new(vec![id]);
        for (_, node) in tabs.iter_all_nodes_mut() {
            node.set_rect(Rect::ZERO);
            if let Node::Leaf(leaf) = node {
                leaf.viewport = Rect::ZERO;
            }
        }
        let saved = serde_json::json!({
            "signals_width": 300.0,
            "shell": { "view": "Editor", "right_tab": "VizletWindow", "drawer": null },
            "tabs": serde_json::to_value(&tabs).unwrap(),
        });

        let loaded: Layout = serde_json::from_value(saved).expect("it loads");

        let tabs = loaded.tabs.expect("with its tabs");
        let open: Vec<EditorTab> = tabs.iter_all_tabs().map(|(_, tab)| *tab).collect();
        assert_eq!(open, [EditorTab::Vizlet(id)]);
        assert!(loaded.placement.shell.right_folded);
        assert!(loaded.placement.graph_places.is_empty());
    }

    /// Earlier versions had a Library drawer.
    #[test]
    fn a_layout_with_a_drawer_that_is_gone_keeps_everything_else() {
        for (saved, expected) in [
            ("\"Library\"", None),
            ("null", None),
            ("\"Problems\"", Some(Drawer::Problems)),
        ] {
            let file = format!(
                r#"{{"right_width": 300.0, "shell": {{"view": "Editor", "drawer": {saved}}}}}"#
            );
            let loaded: Layout = serde_json::from_str(&file).unwrap();
            assert_eq!(loaded.placement.shell.drawer(), expected);
            assert_eq!(loaded.placement.shell.view, View::Editor);
            assert_eq!(loaded.placement.right_width, Some(300.0));
        }
    }

    #[test]
    fn the_placement_is_saved_at_the_top_of_the_file() {
        let layout = Layout {
            placement: Placement {
                drawer_height: Some(200.0),
                ..Placement::default()
            },
            tabs: None,
        };
        let saved = serde_json::to_value(&layout).unwrap();
        assert_eq!(saved["drawer_height"], 200.0);

        let loaded: Layout = serde_json::from_str(r#"{"right_width": 300.0}"#).unwrap();
        assert_eq!(loaded.placement.right_width, Some(300.0));
        assert_eq!(loaded.placement.drawer_height, None);
    }

    fn monitors() -> [Rect; 2] {
        [
            Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1080.0)),
            Rect::from_min_size(pos2(1920.0, 0.0), vec2(2560.0, 1440.0)),
        ]
    }

    #[test]
    fn a_window_on_any_monitor_stays_where_it_is() {
        let on_second = Rect::from_min_size(pos2(2000.0, 100.0), vec2(1400.0, 860.0));
        assert_eq!(onto_a_screen(on_second, &monitors()), None);
        let mostly_off = Rect::from_min_size(pos2(1700.0, 900.0), vec2(1400.0, 860.0));
        assert_eq!(onto_a_screen(mostly_off, &monitors()), None);
    }

    #[test]
    fn a_window_on_an_unplugged_monitor_moves_onto_the_primary_one() {
        let on_unplugged = Rect::from_min_size(pos2(-2000.0, 100.0), vec2(1400.0, 860.0));
        assert_eq!(
            onto_a_screen(on_unplugged, &monitors()),
            Some(pos2(MOVED_INSET, MOVED_INSET))
        );
        let a_sliver_showing = Rect::from_min_size(pos2(-1350.0, 100.0), vec2(1400.0, 860.0));
        assert!(onto_a_screen(a_sliver_showing, &monitors()).is_some());
    }

    #[test]
    fn with_no_monitor_known_the_window_stays() {
        let anywhere = Rect::from_min_size(pos2(-5000.0, 0.0), vec2(100.0, 100.0));
        assert_eq!(onto_a_screen(anywhere, &[]), None);
    }
}
