//! A NeuroNode: one of a Vizlet's layers, a blank pane the size of its window with a single Draw
//! pin (`docs/vizlet-and-node-system.md`, Node System; D26). What feeds it, and whether it is Live
//! or Static, is read from the Vizlet's graph (D29).

use serde::{Deserialize, Serialize};

use crate::NeuroNodeId;

/// One NeuroNode, as stored in its own file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NeuroNode {
    id: NeuroNodeId,
    pub name: String,
    pub shown: bool,
}

impl NeuroNode {
    /// A new, shown NeuroNode.
    pub fn new(name: &str) -> NeuroNode {
        NeuroNode {
            id: NeuroNodeId::generate(),
            name: name.to_owned(),
            shown: true,
        }
    }

    /// An independent copy, with an id of its own.
    pub fn duplicate(&self) -> NeuroNode {
        NeuroNode {
            id: NeuroNodeId::generate(),
            ..self.clone()
        }
    }

    pub fn id(&self) -> NeuroNodeId {
        self.id
    }
}
