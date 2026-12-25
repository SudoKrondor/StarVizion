//! What the main window shows: which view, which right-panel tab, which drawer. Plain data, so
//! the rules are tested without a window. Saved with the window layout (D46).

use serde::{Deserialize, Serialize};

/// The two views of the main window (D24).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum View {
    /// The landing page.
    #[default]
    Library,
    Editor,
}

/// The Editor's right panel tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RightTab {
    #[default]
    SelectedNode,
    VizletWindow,
}

/// What the drawer above the bottom bar shows. One drawer, three buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Drawer {
    Library,
    OutputLog,
    Problems,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shell {
    pub view: View,
    pub right_tab: RightTab,
    /// The Editor's left pane is folded to its strip.
    pub left_folded: bool,
    /// The Editor's right pane is. It starts folded: most editing is on the nodes (D61).
    pub right_folded: bool,
    drawer: Option<Drawer>,
}

impl Default for Shell {
    fn default() -> Shell {
        Shell {
            view: View::default(),
            right_tab: RightTab::default(),
            left_folded: false,
            right_folded: true,
            drawer: None,
        }
    }
}

impl Shell {
    pub fn drawer(&self) -> Option<Drawer> {
        self.drawer
    }

    /// A bottom-bar button: opens its drawer, or closes it if it is the one already open.
    pub fn toggle_drawer(&mut self, drawer: Drawer) {
        self.drawer = if self.drawer == Some(drawer) {
            None
        } else {
            Some(drawer)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_on_the_library_with_no_drawer() {
        let shell = Shell::default();
        assert_eq!(shell.view, View::Library);
        assert_eq!(shell.right_tab, RightTab::SelectedNode);
        assert_eq!(shell.drawer(), None);
    }

    #[test]
    fn a_drawer_button_opens_its_drawer_and_closes_it_again() {
        let mut shell = Shell::default();
        shell.toggle_drawer(Drawer::OutputLog);
        assert_eq!(shell.drawer(), Some(Drawer::OutputLog));
        shell.toggle_drawer(Drawer::OutputLog);
        assert_eq!(shell.drawer(), None);
    }

    #[test]
    fn another_drawer_button_switches_the_one_drawer() {
        let mut shell = Shell::default();
        shell.toggle_drawer(Drawer::Library);
        shell.toggle_drawer(Drawer::Problems);
        assert_eq!(shell.drawer(), Some(Drawer::Problems));
    }
}
