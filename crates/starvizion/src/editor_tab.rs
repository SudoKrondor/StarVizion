//! What a tab of the Editor can hold, and what belongs beside it: a Vizlet's graph, or an Engram's
//! editor (D59, D61; `docs/ui-layout.md`, The 0.5 Layout). The Synapse's editor comes later.

use serde::{Deserialize, Serialize};
use starvizion_model::{EngramId, Graph, NodeKind, VizletId};

/// One tab.
///
/// WHY: untagged, so a Vizlet's tab is saved as its id alone, as it was when there were no other
/// tabs, and a window layout saved then still opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum EditorTab {
    /// A Vizlet's graph.
    Vizlet(VizletId),
    /// The editor of an Engram on that Vizlet's graph (Refactor 23a).
    Engram { vizlet: VizletId, engram: EngramId },
}

/// What the left pane shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftPane {
    /// The devices and plugins that Signals are dragged from.
    InputSources,
    /// The shapes an Engram can draw, with Input sources folded above them.
    Shapes,
}

impl EditorTab {
    /// The Vizlet it is of, or that what it edits belongs to: it closes with that Vizlet's tab.
    pub fn vizlet(self) -> VizletId {
        match self {
            EditorTab::Vizlet(id) | EditorTab::Engram { vizlet: id, .. } => id,
        }
    }

    /// The Vizlet whose graph it shows, if it shows one: only then can nodes be added, and only
    /// then is there a right pane.
    pub fn graph(self) -> Option<VizletId> {
        match self {
            EditorTab::Vizlet(id) => Some(id),
            EditorTab::Engram { .. } => None,
        }
    }

    /// The Engram it edits, if it is an Engram's editor.
    pub fn engram(self) -> Option<EngramId> {
        match self {
            EditorTab::Vizlet(_) => None,
            EditorTab::Engram { engram, .. } => Some(engram),
        }
    }

    pub fn left_pane(self) -> LeftPane {
        match self {
            EditorTab::Vizlet(_) => LeftPane::InputSources,
            EditorTab::Engram { .. } => LeftPane::Shapes,
        }
    }

    /// Whether what it edits is still on `graph`, its Vizlet's: an Engram taken off the graph, or
    /// undone away, takes its tab with it.
    pub fn is_on(self, graph: &Graph) -> bool {
        let Some(engram) = self.engram() else {
            return true;
        };
        graph
            .nodes()
            .iter()
            .any(|node| node.kind == NodeKind::Engram(engram))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vizlets_tab_is_saved_as_its_id_alone_and_an_engrams_as_both_ids() {
        let vizlet = VizletId::generate();
        let engram = EngramId::generate();
        let saved = serde_json::to_string(&EditorTab::Vizlet(vizlet)).unwrap();
        assert_eq!(saved, format!("\"{vizlet}\""));

        let tab = EditorTab::Engram { vizlet, engram };
        let saved = serde_json::to_string(&tab).unwrap();
        assert_eq!(serde_json::from_str::<EditorTab>(&saved).unwrap(), tab);
        let older = format!("\"{vizlet}\"");
        let read: EditorTab = serde_json::from_str(&older).unwrap();
        assert_eq!(read, EditorTab::Vizlet(vizlet));
    }
}
