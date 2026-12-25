//! What a tab of the Editor can hold, and what belongs beside it: a Vizlet's graph now, an
//! Engram's or a Synapse's editor later (D59, D61; `docs/ui-layout.md`, The 0.5 Layout).

use serde::{Deserialize, Serialize};
use starvizion_model::VizletId;

/// One tab.
///
/// WHY: untagged, so a Vizlet's tab is saved as its id alone, as it was when there were no other
/// tabs, and a window layout saved then still opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum EditorTab {
    /// A Vizlet's graph.
    Vizlet(VizletId),
    /// A tab that is not a graph, to test what such a tab needs until the first one is built.
    #[cfg(test)]
    Test { part_of: VizletId },
}

/// What the left pane shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftPane {
    /// The devices and plugins that Signals are dragged from.
    InputSources,
    /// The test tab's own.
    #[cfg(test)]
    Test,
}

impl EditorTab {
    /// The Vizlet it is of, or that what it edits belongs to: it closes with that Vizlet's tab.
    pub fn vizlet(self) -> VizletId {
        match self {
            EditorTab::Vizlet(id) => id,
            #[cfg(test)]
            EditorTab::Test { part_of } => part_of,
        }
    }

    /// The Vizlet whose graph it shows, if it shows one: only then can nodes be added, and only
    /// then is there a right pane.
    pub fn graph(self) -> Option<VizletId> {
        match self {
            EditorTab::Vizlet(id) => Some(id),
            #[cfg(test)]
            EditorTab::Test { .. } => None,
        }
    }

    pub fn left_pane(self) -> LeftPane {
        match self {
            EditorTab::Vizlet(_) => LeftPane::InputSources,
            #[cfg(test)]
            EditorTab::Test { .. } => LeftPane::Test,
        }
    }
}
