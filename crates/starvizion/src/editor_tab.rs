//! What a tab of the Editor can hold, and what belongs beside it: a Vizlet's graph, an Engram's
//! editor or a Synapse's, or a HoloFrame's (D59, D61, D113; `docs/ui-layout.md`, The 0.5 Layout).

use serde::{Deserialize, Serialize};
use starvizion_model::{EngramId, Graph, HoloFrameId, NodeId, NodeKind, SynapseId, VizletId};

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
    /// The editor of a Synapse on that Vizlet's graph (Refactor 25a).
    Synapse {
        vizlet: VizletId,
        synapse: SynapseId,
    },
    /// The editor of a HoloFrame, which belongs to no Vizlet (Refactor 31b).
    HoloFrame { holoframe: HoloFrameId },
}

/// What the left pane shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftPane {
    /// The devices and plugins that Signals are dragged from.
    InputSources,
    /// The shapes an Engram can draw, with Input sources folded above them.
    Shapes,
    /// What is plugged into a Synapse, with Input sources folded above it.
    Attached,
    /// The plugins and the Vizlets that can be put into a HoloFrame.
    HoloFrame,
}

impl EditorTab {
    /// The Vizlet it is of, or that what it edits belongs to: it closes with that Vizlet's tab. `None` for a
    /// HoloFrame's.
    pub fn vizlet(self) -> Option<VizletId> {
        match self {
            EditorTab::Vizlet(id)
            | EditorTab::Engram { vizlet: id, .. }
            | EditorTab::Synapse { vizlet: id, .. } => Some(id),
            EditorTab::HoloFrame { .. } => None,
        }
    }

    /// The HoloFrame it edits, if it is a HoloFrame's editor.
    pub fn holoframe(self) -> Option<HoloFrameId> {
        match self {
            EditorTab::HoloFrame { holoframe } => Some(holoframe),
            EditorTab::Vizlet(_) | EditorTab::Engram { .. } | EditorTab::Synapse { .. } => None,
        }
    }

    /// The Vizlet whose graph it shows, if it shows one: only then can nodes be added, and only
    /// then is there a right pane.
    pub fn graph(self) -> Option<VizletId> {
        match self {
            EditorTab::Vizlet(id) => Some(id),
            EditorTab::Engram { .. } | EditorTab::Synapse { .. } | EditorTab::HoloFrame { .. } => {
                None
            }
        }
    }

    /// The Engram it edits, if it is an Engram's editor.
    pub fn engram(self) -> Option<EngramId> {
        match self {
            EditorTab::Vizlet(_) | EditorTab::Synapse { .. } | EditorTab::HoloFrame { .. } => None,
            EditorTab::Engram { engram, .. } => Some(engram),
        }
    }

    pub fn left_pane(self) -> LeftPane {
        match self {
            EditorTab::Vizlet(_) => LeftPane::InputSources,
            EditorTab::Engram { .. } => LeftPane::Shapes,
            EditorTab::Synapse { .. } => LeftPane::Attached,
            EditorTab::HoloFrame { .. } => LeftPane::HoloFrame,
        }
    }

    /// Whether what it edits is still on `graph`, its Vizlet's: an Engram or a Synapse taken off the
    /// graph, or undone away, takes its tab with it.
    pub fn is_on(self, graph: &Graph) -> bool {
        self.graph().is_some() || self.node_on(graph).is_some()
    }

    /// The node on `graph` of what it edits; `None` for a Vizlet's own tab and for a HoloFrame's.
    pub fn node_on(self, graph: &Graph) -> Option<NodeId> {
        let kind = match self {
            EditorTab::Vizlet(_) | EditorTab::HoloFrame { .. } => return None,
            EditorTab::Engram { engram, .. } => NodeKind::Engram(engram),
            EditorTab::Synapse { synapse, .. } => NodeKind::Synapse(synapse),
        };
        let mut nodes = graph.nodes().iter();
        nodes.find(|node| node.kind == kind).map(|node| node.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vizlets_tab_is_saved_as_its_id_alone_and_an_editors_as_both_ids() {
        let vizlet = VizletId::generate();
        let engram = EngramId::generate();
        let saved = serde_json::to_string(&EditorTab::Vizlet(vizlet)).unwrap();
        assert_eq!(saved, format!("\"{vizlet}\""));

        let tab = EditorTab::Engram { vizlet, engram };
        let saved = serde_json::to_string(&tab).unwrap();
        assert_eq!(serde_json::from_str::<EditorTab>(&saved).unwrap(), tab);
        let synapse = SynapseId::generate();
        let tab = EditorTab::Synapse { vizlet, synapse };
        let saved = serde_json::to_string(&tab).unwrap();
        assert_eq!(serde_json::from_str::<EditorTab>(&saved).unwrap(), tab);
        let holoframe = HoloFrameId::generate();
        let tab = EditorTab::HoloFrame { holoframe };
        let saved = serde_json::to_string(&tab).unwrap();
        assert_eq!(serde_json::from_str::<EditorTab>(&saved).unwrap(), tab);
        let older = format!("\"{vizlet}\"");
        let read: EditorTab = serde_json::from_str(&older).unwrap();
        assert_eq!(read, EditorTab::Vizlet(vizlet));
    }
}
