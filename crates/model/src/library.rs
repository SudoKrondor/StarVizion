//! The User Library in memory, by id: the Vizlets, and the Synapses, Engrams and NeuroNodes their
//! graphs refer to.

use std::collections::{HashMap, HashSet};

use crate::{
    Engram, EngramId, Item, ItemId, NameError, NeuroNode, NeuroNodeId, NodeKind, Synapse,
    SynapseId, Vizlet, VizletId, checked_name,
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

    /// Deletes a Vizlet, with the Synapses, Engrams and NeuroNodes of its graph that no other
    /// Vizlet uses: each Vizlet has its own (D44), so nothing else could show them. Returns the
    /// ids of everything deleted, the Vizlet last, for their files to be deleted; nothing if the
    /// Vizlet is not here.
    pub fn remove_vizlet(&mut self, id: VizletId) -> Vec<ItemId> {
        let Some(vizlet) = self.vizlets.remove(&id) else {
            return Vec::new();
        };
        let used_elsewhere: HashSet<&NodeKind> = self
            .vizlets
            .values()
            .flat_map(|other| other.graph.nodes().iter().map(|node| &node.kind))
            .collect();
        let mut removed = Vec::new();
        for node in vizlet.graph.nodes() {
            if used_elsewhere.contains(&node.kind) {
                continue;
            }
            let gone = match node.kind {
                NodeKind::Signal(_) | NodeKind::Source(_) => None,
                NodeKind::Synapse(item) => {
                    self.synapses.remove(&item).map(|_| ItemId::Synapse(item))
                }
                NodeKind::Engram(item) => self.engrams.remove(&item).map(|_| ItemId::Engram(item)),
                NodeKind::NeuroNode(item) => self
                    .neuronodes
                    .remove(&item)
                    .map(|_| ItemId::NeuroNode(item)),
            };
            removed.extend(gone);
        }
        removed.push(ItemId::Vizlet(id));
        removed
    }

    /// Every Vizlet, in no particular order.
    pub fn vizlets(&self) -> impl Iterator<Item = &Vizlet> {
        self.vizlets.values()
    }

    /// The name `typed` gives the Vizlet `id`, or `None` if that is its name already.
    ///
    /// # Errors
    ///
    /// A name that is blank, or that another Vizlet has.
    pub fn new_name_of_vizlet(
        &self,
        id: VizletId,
        typed: &str,
    ) -> Result<Option<String>, NameError> {
        let unchanged = self
            .vizlet(id)
            .is_some_and(|vizlet| vizlet.name == typed.trim());
        if unchanged {
            return Ok(None);
        }
        let others = self
            .vizlets()
            .filter(|vizlet| vizlet.id() != id)
            .map(|vizlet| vizlet.name.as_str());
        checked_name(typed, others).map(Some)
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
            NodeKind::Signal(_) | NodeKind::Source(_) => None,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CaptureBackground, WindowPosition, WindowSettings, WindowSize};

    fn vizlet(name: &str) -> Vizlet {
        let window = WindowSettings {
            size: WindowSize::new(100.0, 100.0).unwrap(),
            position: WindowPosition { x: 0.0, y: 0.0 },
            always_on_top: true,
            click_through: false,
            locked: false,
            overlay: true,
            capture_window: false,
            capture_background: CaptureBackground::Transparent,
            open_at_start: false,
        };
        Vizlet::new(name, "", window)
    }

    #[test]
    fn a_vizlet_takes_a_trimmed_name_that_no_other_vizlet_has() {
        let mut library = Library::default();
        let stick = vizlet("Stick");
        let id = stick.id();
        library.insert_vizlet(stick);
        library.insert_vizlet(vizlet("Throttle"));
        library.insert_synapse(Synapse::new("Gear"));

        let named = |typed| library.new_name_of_vizlet(id, typed);

        assert_eq!(named("  Gear "), Ok(Some("Gear".to_owned())), "a Synapse's");
        assert_eq!(named(" Stick "), Ok(None), "its own");
        assert_eq!(named("   "), Err(NameError::Blank));
        assert_eq!(
            named("Throttle"),
            Err(NameError::Taken("Throttle".to_owned()))
        );
    }
}
