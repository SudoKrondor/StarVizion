//! The User Library in memory, by id: the Vizlets, and the Synapses, Engrams and NeuroNodes their
//! graphs refer to.

use std::collections::{HashMap, HashSet};

use crate::{
    Engram, EngramId, Item, NeuroNode, NeuroNodeId, NodeKind, Synapse, SynapseId, Vizlet, VizletId,
};

/// Every Vizlet, and everything a graph can refer to, by id. Files are read into it once at start, so nothing on the
/// render thread touches a file.
#[derive(Debug, Clone, Default)]
pub struct Library {
    synapses: HashMap<SynapseId, Synapse>,
    engrams: HashMap<EngramId, Engram>,
    neuronodes: HashMap<NeuroNodeId, NeuroNode>,
    vizlets: HashMap<VizletId, Vizlet>,
}

impl Library {
    /// Adds a Synapse, replacing one with the same id.
    pub fn insert_synapse(&mut self, synapse: Synapse) {
        self.synapses.insert(synapse.id(), synapse);
    }

    /// Adds an Engram, replacing one with the same id.
    pub fn insert_engram(&mut self, engram: Engram) {
        self.engrams.insert(engram.id(), engram);
    }

    /// Adds a NeuroNode, replacing one with the same id.
    pub fn insert_neuronode(&mut self, neuronode: NeuroNode) {
        self.neuronodes.insert(neuronode.id(), neuronode);
    }

    /// Adds a Vizlet, replacing one with the same id.
    pub fn insert_vizlet(&mut self, vizlet: Vizlet) {
        self.vizlets.insert(vizlet.id(), vizlet);
    }

    pub fn synapse(&self, id: SynapseId) -> Option<&Synapse> {
        self.synapses.get(&id)
    }

    pub fn engram(&self, id: EngramId) -> Option<&Engram> {
        self.engrams.get(&id)
    }

    pub fn neuronode(&self, id: NeuroNodeId) -> Option<&NeuroNode> {
        self.neuronodes.get(&id)
    }

    pub fn vizlet(&self, id: VizletId) -> Option<&Vizlet> {
        self.vizlets.get(&id)
    }

    /// Every Vizlet, in no particular order.
    pub fn vizlets(&self) -> impl Iterator<Item = &Vizlet> {
        self.vizlets.values()
    }

    /// Gives every Vizlet its own Synapses, Engrams and NeuroNodes: where files make two Vizlets
    /// use one, the oldest Vizlet keeps it and the others get copies (D44). Returns what is new
    /// or changed, to be saved; nothing when nothing was shared.
    pub fn separate_vizlets(&mut self) -> Vec<Item> {
        let mut vizlets: Vec<Vizlet> = self.vizlets.values().cloned().collect();
        // WHY: the map has no order; the id settles two Vizlets made in the same second.
        vizlets.sort_by_cached_key(|vizlet| (vizlet.created(), vizlet.id().to_string()));
        let mut used: HashSet<NodeKind> = HashSet::new();
        let mut changed = Vec::new();
        for mut vizlet in vizlets {
            let before = changed.len();
            for kind in vizlet.graph.kinds_mut() {
                if used.insert(kind.clone()) {
                    continue;
                }
                if let Some((copy, item)) = self.copy_item(kind) {
                    *kind = copy;
                    changed.push(item);
                }
            }
            if changed.len() > before {
                self.insert_vizlet(vizlet.clone());
                changed.push(Item::Vizlet(vizlet));
            }
        }
        changed
    }

    /// Adds a copy of the item `kind` refers to. `None` for a Signal, which is the graph's own,
    /// and for an item that is not in the library.
    fn copy_item(&mut self, kind: &NodeKind) -> Option<(NodeKind, Item)> {
        match kind {
            NodeKind::Signal(_) => None,
            NodeKind::Synapse(id) => {
                let copy = self.synapse(*id)?.duplicate();
                self.insert_synapse(copy.clone());
                Some((NodeKind::Synapse(copy.id()), Item::Synapse(copy)))
            }
            NodeKind::Engram(id) => {
                let copy = self.engram(*id)?.duplicate();
                self.insert_engram(copy.clone());
                Some((NodeKind::Engram(copy.id()), Item::Engram(copy)))
            }
            NodeKind::NeuroNode(id) => {
                let copy = self.neuronode(*id)?.duplicate();
                self.insert_neuronode(copy.clone());
                Some((NodeKind::NeuroNode(copy.id()), Item::NeuroNode(copy)))
            }
        }
    }
}
