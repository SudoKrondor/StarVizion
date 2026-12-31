//! What StarVizion does by itself when two nodes meet on a Synapse (D110).
//!
//! **The first text.** When a Text canvas and a plugin that keeps a history, such as YouTube's chat,
//! meet, an empty Canvas formula becomes that history, so the chat shows without another step. A
//! formula that is there is never changed.
//!
//! **The Kinesis's rows fold.** When a plugin and a Kinesis meet where no Signal is wired in, its rows
//! fold: a chat needs no Position X and Y.
//!
//! Both happen only as the two meet. What the user empties or opens afterwards stays so.

use std::collections::HashSet;

use starvizion_model::{
    FIELD_CANVAS, Graph, KINESIS_PROPERTIES, Library, NodeId, NodeKind, Section, Synapse, ValueType,
};
use starvizion_provider_api::Behaviour;

use crate::multiplier;
use crate::plugins::{self, Plugins};

/// The Synapses of a graph where two nodes have not met: they are not both plugged in.
pub struct Apart {
    /// A Text canvas and a plugin with a history.
    texts: HashSet<NodeId>,
    /// A plugin and a Kinesis.
    kineses: HashSet<NodeId>,
}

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
        let synapses = || {
            let nodes = graph.nodes().iter();
            let synapses = nodes.filter(|node| matches!(node.kind, NodeKind::Synapse(_)));
            synapses.map(|node| node.id)
        };
        Apart {
            texts: synapses()
                .filter(|&at| met(graph, at, library, plugins).is_none())
                .collect(),
            kineses: synapses()
                .filter(|&at| !has_plugin_and_kinesis(graph, at))
                .collect(),
        }
    }

    /// After the edit: where a plugin and a Kinesis have met since, the Kinesis's rows fold, unless a
    /// Signal is wired in or one of them is in use. Returns whether any did.
    pub fn fold_where_met(&self, graph: &mut Graph, library: &Library) -> bool {
        let mut folded = false;
        for &at in &self.kineses {
            let is_unused = |synapse: &Synapse| {
                let mut rows = KINESIS_PROPERTIES.iter();
                synapse.inputs().is_empty()
                    && rows.all(|field| synapse.slots.formula(field).is_none())
            };
            let is_open =
                (graph.node(at)).is_some_and(|node| !node.folded.contains(&Section::KinesisRows));
            if is_open
                && has_plugin_and_kinesis(graph, at)
                && synapse_at(graph, library, at).is_some_and(is_unused)
            {
                folded |= graph.toggle_section(at, Section::KinesisRows).is_ok();
            }
        }
        folded
    }

    /// After the edit: where a Text canvas and a history have met since, the empty Canvas formula becomes the history, and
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
        for &at in &self.texts {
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

fn has_plugin_and_kinesis(graph: &Graph, synapse: NodeId) -> bool {
    graph.kinesis_on(synapse).is_some() && graph.plugins_on(synapse).next().is_some()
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
