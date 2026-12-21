//! What a Vizlet's graph implies but never stores: the order its nodes are evaluated in, whether
//! each Synapse is Plain, Motor or Sensory, and whether each NeuroNode is Live or Static
//! (`docs/signals-and-synapses.md`, Sensory and Motor; `docs/vizlet-and-node-system.md`, NeuroNode
//! Modes; D22, D26, D43).

use std::collections::{HashMap, HashSet, VecDeque};

use crate::{Graph, GraphError, Library, NodeId, NodeKind, Port};

/// What is plugged into a Synapse decides its kind (D43); it is never set by hand. Engrams read
/// nothing, so they never make a Synapse Sensory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SynapseKind {
    /// Data reaches it: a Signal, directly or through other Synapses, with or without Engrams.
    Sensory,
    /// No data, but an Engram reaches it: from an Engram or another Synapse's drawing.
    Motor,
    /// Neither: it may still have locals and outputs that feed other Synapses.
    Plain,
}

/// A NeuroNode is Live if what feeds its Draw pin carries data, else Static.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeuroNodeMode {
    Live,
    Static,
}

/// The derived facts of one graph, worked out together in one pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analysis {
    order: Vec<NodeId>,
    synapse_kinds: HashMap<NodeId, SynapseKind>,
    neuronode_modes: HashMap<NodeId, NeuroNodeMode>,
}

impl Analysis {
    /// Every node, each after all the nodes that feed it. Nodes that do not depend on each other
    /// keep the order they were added in.
    pub fn evaluation_order(&self) -> &[NodeId] {
        &self.order
    }

    /// The kind of a Synapse node; `None` if `node` is not one.
    pub fn synapse_kind(&self, node: NodeId) -> Option<SynapseKind> {
        self.synapse_kinds.get(&node).copied()
    }

    /// The mode of a NeuroNode node; `None` if `node` is not one.
    pub fn neuronode_mode(&self, node: NodeId) -> Option<NeuroNodeMode> {
        self.neuronode_modes.get(&node).copied()
    }
}

impl Graph {
    /// Works out the evaluation order, Synapse kinds and NeuroNode modes.
    ///
    /// # Errors
    ///
    /// A graph whose wires form a loop, or name a node it does not have, cannot be ordered. Wires
    /// are checked as they are added, so only a hand-edited file gets here.
    pub fn analyse(&self, library: &Library) -> Result<Analysis, GraphError> {
        let order = self.evaluation_order(library)?;
        let mut carries_data = HashSet::new();
        let mut synapse_kinds = HashMap::new();
        let mut neuronode_modes = HashMap::new();
        for &id in &order {
            let fed = self
                .wires()
                .iter()
                .any(|wire| wire.to.node == id && carries_data.contains(&wire.from.node));
            let kind = &self.node(id).expect("ordered nodes are in the graph").kind;
            let data = match kind {
                NodeKind::Signal(_) | NodeKind::Source(_) => true,
                NodeKind::Engram(_) => false,
                NodeKind::Synapse(_) => {
                    let synapse_kind = if fed {
                        SynapseKind::Sensory
                    } else if self.takes_an_engram(id) {
                        SynapseKind::Motor
                    } else {
                        SynapseKind::Plain
                    };
                    synapse_kinds.insert(id, synapse_kind);
                    fed
                }
                NodeKind::NeuroNode(_) => {
                    let mode = if fed {
                        NeuroNodeMode::Live
                    } else {
                        NeuroNodeMode::Static
                    };
                    neuronode_modes.insert(id, mode);
                    fed
                }
            };
            if data {
                carries_data.insert(id);
            }
        }
        Ok(Analysis {
            order,
            synapse_kinds,
            neuronode_modes,
        })
    }

    /// Whether an Engram is plugged into `node`: a wire from an Engram, or from a Synapse's
    /// drawing (its fixed pin).
    fn takes_an_engram(&self, node: NodeId) -> bool {
        self.wires()
            .iter()
            .filter(|wire| wire.to.node == node && wire.from.port == Port::Fixed)
            .filter_map(|wire| self.node(wire.from.node))
            .any(|from| matches!(from.kind, NodeKind::Engram(_) | NodeKind::Synapse(_)))
    }

    /// Kahn's algorithm, taking ready nodes in the order they were added.
    fn evaluation_order(&self, library: &Library) -> Result<Vec<NodeId>, GraphError> {
        let mut waiting_on: HashMap<NodeId, usize> =
            self.nodes().iter().map(|node| (node.id, 0)).collect();
        // WHY: the Vizlet node is not a node to order; its size is there before anything runs.
        let ordered = self
            .wires()
            .iter()
            .filter(|wire| wire.from.node != NodeId::VIZLET);
        for wire in ordered.clone() {
            for end in [wire.from.node, wire.to.node] {
                if !waiting_on.contains_key(&end) {
                    return Err(GraphError::UnknownNode(end));
                }
            }
            *waiting_on.get_mut(&wire.to.node).expect("checked above") += 1;
        }
        let mut ready: VecDeque<NodeId> = self
            .nodes()
            .iter()
            .map(|node| node.id)
            .filter(|id| waiting_on[id] == 0)
            .collect();
        let mut order = Vec::with_capacity(self.nodes().len());
        while let Some(id) = ready.pop_front() {
            order.push(id);
            for wire in self.wires().iter().filter(|wire| wire.from.node == id) {
                let count = waiting_on.get_mut(&wire.to.node).expect("checked above");
                *count -= 1;
                if *count == 0 {
                    ready.push_back(wire.to.node);
                }
            }
        }
        if order.len() < self.nodes().len() {
            let in_loop = self
                .nodes()
                .iter()
                .filter(|node| !order.contains(&node.id))
                .map(|node| self.label(node.id, library))
                .collect();
            return Err(GraphError::Loop { nodes: in_loop });
        }
        Ok(order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A graph as a hand-edited file could hold it: two Synapses, with `wires` between them.
    fn stored_graph(wires: &str) -> Graph {
        let json = format!(
            r#"{{
                "nodes": [
                    {{"id": 0, "kind": {{"synapse": "{a}"}}, "position": {{"x": 0, "y": 0}}}},
                    {{"id": 1, "kind": {{"synapse": "{b}"}}, "position": {{"x": 0, "y": 0}}}}
                ],
                "wires": {wires},
                "layers": [],
                "groups": [],
                "vizlet_node_position": {{"x": 0, "y": 0}},
                "next_node": 2
            }}"#,
            a = crate::SynapseId::generate(),
            b = crate::SynapseId::generate(),
        );
        serde_json::from_str(&json).unwrap()
    }

    fn wire(from: u32, to: u32) -> String {
        format!(
            r#"{{"from": {{"node": {from}, "port": {{"pin": 0}}}}, "to": {{"node": {to}, "port": {{"pin": 1}}}}}}"#
        )
    }

    #[test]
    fn a_stored_loop_cannot_be_ordered() {
        let graph = stored_graph(&format!("[{}, {}]", wire(0, 1), wire(1, 0)));
        let result = graph.analyse(&Library::default());
        assert!(
            matches!(&result, Err(GraphError::Loop { nodes }) if nodes.len() == 2),
            "{result:?}"
        );
    }

    #[test]
    fn a_stored_wire_to_a_missing_node_cannot_be_ordered() {
        let graph = stored_graph(&format!("[{}]", wire(0, 9)));
        let result = graph.analyse(&Library::default());
        assert!(
            matches!(result, Err(GraphError::UnknownNode(_))),
            "{result:?}"
        );
    }
}
