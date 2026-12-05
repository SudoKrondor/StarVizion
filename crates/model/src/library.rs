//! The User Library in memory, by id: the Vizlets, and the Synapses, Engrams and NeuroNodes their
//! graphs refer to.

use std::collections::HashMap;

use crate::{Engram, EngramId, NeuroNode, NeuroNodeId, Synapse, SynapseId, Vizlet, VizletId};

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
}
