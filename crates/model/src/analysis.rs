//! What a Vizlet's graph implies but never stores: the order its nodes are evaluated in (D22).

use std::collections::{HashMap, VecDeque};

use crate::{Graph, GraphError, Library, NodeId};

/// The derived facts of one graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analysis {
    order: Vec<NodeId>,
}

impl Analysis {
    /// Every node, each after all the nodes that feed it. Nodes that do not depend on each other
    /// keep the order they were added in.
    pub fn evaluation_order(&self) -> &[NodeId] {
        &self.order
    }
}

impl Graph {
    /// Works out the evaluation order.
    ///
    /// # Errors
    ///
    /// A graph whose wires form a loop, or name a node it does not have, cannot be ordered. Wires
    /// are checked as they are added, so only a hand-edited file gets here.
    pub fn analyse(&self, library: &Library) -> Result<Analysis, GraphError> {
        let order = self.evaluation_order(library)?;
        Ok(Analysis { order })
    }

    /// Kahn's algorithm, taking ready nodes in the order they were added.
    fn evaluation_order(&self, library: &Library) -> Result<Vec<NodeId>, GraphError> {
        let mut waiting_on: HashMap<NodeId, usize> =
            self.nodes().iter().map(|node| (node.id, 0)).collect();
        for wire in self.wires() {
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
                "cortexes": [],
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
            r#"{{"from": {{"node": {from}, "port": "fixed"}}, "to": {{"node": {to}, "port": {{"pin": 1}}}}}}"#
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
