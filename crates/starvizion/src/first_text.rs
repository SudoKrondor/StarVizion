//! The text a Text canvas starts with (D110): when a Text canvas and a plugin that keeps a history, such
//! as YouTube's chat, meet on a Synapse, an empty Canvas formula becomes that history, so the
//! chat shows without another step.
//!
//! It is filled in only as they meet. A formula the user empties afterwards stays empty, and one that
//! is there is never changed.

use std::collections::HashSet;

use starvizion_model::{FIELD_CANVAS, Graph, Library, NodeId, NodeKind, Synapse, ValueType};
use starvizion_provider_api::Behaviour;

use crate::multiplier;
use crate::plugins::{self, Plugins};

/// The Synapses of a graph where a Text canvas and a plugin with a history are not both plugged in.
pub struct Apart(HashSet<NodeId>);

/// A plugin's history, plugged into a Synapse.
struct History {
    node: NodeId,
    item: String,
    /// What formulas call it.
    name: String,
}

impl Apart {
    /// Those of `graph` now, before an edit.
    pub fn on(graph: &Graph, library: &Library, plugins: Plugins) -> Apart {
        let synapses = graph
            .nodes()
            .iter()
            .filter(|node| matches!(node.kind, NodeKind::Synapse(_)));
        let apart = synapses.filter(|node| met(graph, node.id, library, plugins).is_none());
        Apart(apart.map(|node| node.id).collect())
    }

    /// After the edit: where the two have met since, the empty Canvas formula becomes the history, and
    /// the history is switched on. Returns every Synapse changed, already in the library; the switch is
    /// on the graph.
    // WHY: a Synapse that was not there before, such as a pasted one, is as its original was.
    pub fn fill_where_met(
        &self,
        graph: &mut Graph,
        library: &mut Library,
        plugins: Plugins,
    ) -> Vec<Synapse> {
        let mut changed = Vec::new();
        for &at in &self.0 {
            let Some(history) = met(graph, at, library, plugins) else {
                continue;
            };
            let Some(mut synapse) = synapse_at(graph, library, at).cloned() else {
                continue;
            };
            if !is_canvas_empty(&synapse) {
                continue;
            }
            if let Some(plugin) = graph.plugin_mut(history.node) {
                plugin.switch(&history.item, true);
            }
            synapse.slots.set_formula(FIELD_CANVAS, Some(&history.name));
            library.insert_synapse(synapse.clone());
            changed.push(synapse);
        }
        changed
    }
}

fn synapse_at<'a>(graph: &Graph, library: &'a Library, node: NodeId) -> Option<&'a Synapse> {
    match graph.node(node)?.kind {
        NodeKind::Synapse(id) => library.synapse(id),
        _ => None,
    }
}

fn is_canvas_empty(synapse: &Synapse) -> bool {
    let formula = synapse.slots.formula(FIELD_CANVAS);
    formula.is_none_or(|formula| formula.trim().is_empty())
        && synapse.slots.row(FIELD_CANVAS).next().is_none()
}

/// The first history plugged into the Synapse at `synapse`, if a Text canvas is plugged straight into it too.
// WHY: one that comes through an earlier Synapse may have its text from there, which this would replace.
fn met(graph: &Graph, synapse: NodeId, library: &Library, plugins: Plugins) -> Option<History> {
    let history = graph
        .plugins_on(synapse)
        .find_map(|node| history_of(graph, node, plugins))?;
    let engrams = multiplier::straight_engrams(graph, synapse, library);
    let has_canvas = engrams
        .iter()
        .any(|engram| engram.has_property(FIELD_CANVAS));
    has_canvas.then_some(history)
}

fn history_of(graph: &Graph, node: NodeId, plugins: Plugins) -> Option<History> {
    let NodeKind::Plugin(plugin) = &graph.node(node)?.kind else {
        return None;
    };
    let description = plugins.description(plugin)?;
    let item = description.items().find(|item| {
        matches!(item.behaviour, Behaviour::History(_))
            && plugins::value_type(item) == Some(ValueType::Text)
    })?;
    Some(History {
        node,
        item: item.id.clone(),
        name: plugins::formula_name(description, item),
    })
}
