//! A Kinesis or a Glia dropped on a Synapse that has one already (D69, D70): the user is asked
//! whether to put the one there back to how a new one starts. Either way the one dropped leaves the
//! graph, unless another Synapse has it.

use eframe::egui::{self, Id, Ui};
use starvizion_model::{Endpoint, Graph, Item, Library, NodeId, Port};

use super::Edits;
use super::kinesis_node::save_kinesis;
use crate::synapse_rows;

/// What a Synapse takes one of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OneEach {
    Kinesis,
    Glia,
}

impl OneEach {
    fn word(self) -> &'static str {
        match self {
            OneEach::Kinesis => "Kinesis",
            OneEach::Glia => "Glia",
        }
    }

    fn port(self) -> Port {
        match self {
            OneEach::Kinesis => Port::Kinesis,
            OneEach::Glia => Port::Glia,
        }
    }

    /// The node of this kind plugged into `synapse`.
    fn on(self, graph: &Graph, synapse: NodeId) -> Option<NodeId> {
        match self {
            OneEach::Kinesis => graph.kinesis_on(synapse),
            OneEach::Glia => graph.glia_on(synapse),
        }
    }

    /// The Synapses the node of this kind at `node` is plugged into.
    fn synapses_of(self, graph: &Graph, node: NodeId) -> Vec<NodeId> {
        match self {
            OneEach::Kinesis => graph.synapses_of_kinesis(node).collect(),
            OneEach::Glia => graph.synapses_of_glia(node).collect(),
        }
    }
}

/// A Kinesis or a Glia dropped on a Synapse that has one: the user is asked what to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SecondOne {
    pub synapse: NodeId,
    pub dropped: NodeId,
    pub of: OneEach,
}

/// Plugs the Kinesis or Glia at `from`, already known to be `of`, into the Synapse at `synapse`.
/// If that has another one already, the user is asked instead.
pub(super) fn plug_one(
    graph: &mut Graph,
    library: &Library,
    (from, of): (Endpoint, OneEach),
    synapse: NodeId,
) -> Edits {
    match of.on(graph, synapse) {
        Some(first) if first == from.node => Edits::default(),
        Some(_) => Edits {
            second_one: Some(SecondOne {
                synapse,
                dropped: from.node,
                of,
            }),
            ..Edits::default()
        },
        None => {
            let to = Endpoint {
                node: synapse,
                port: of.port(),
            };
            Edits::from_result(graph.connect(from, to, library).map(|_| ()))
        }
    }
}

impl SecondOne {
    /// What the question says: about the one there, where else it is plugged in, and what becomes
    /// of the one dropped. `None` if either has gone.
    fn words(self, graph: &Graph, library: &Library) -> Option<String> {
        let first = self.of.on(graph, self.synapse)?;
        graph.node(self.dropped)?;
        let name = |node| graph.label(node, library);
        let others: Vec<String> = (self.of.synapses_of(graph, first).into_iter())
            .filter(|&synapse| synapse != self.synapse)
            .map(name)
            .collect();
        let mut words = format!(
            "Yes puts the settings of {} back to how a new {} starts. Its In Synapse switches \
             and what is on their rows stay.",
            name(first),
            self.of.word()
        );
        if !others.is_empty() {
            words += &format!(" It is also plugged into {}.", others.join(", "));
        }
        words += " No leaves it as it is.";
        if self.goes(graph) {
            words += &format!(
                " Either way, {}, the one you dropped, goes away.",
                name(self.dropped)
            );
        }
        Some(words)
    }

    /// Whether the one dropped leaves the graph: it is plugged in nowhere (ours, 2026-12-25).
    fn goes(self, graph: &Graph) -> bool {
        self.of.synapses_of(graph, self.dropped).is_empty()
    }

    /// Asks. `Some(true)` for Yes, `Some(false)` for No, Escape or a click outside, `None` while
    /// it is still open.
    pub(super) fn ask(self, ui: &Ui, graph: &Graph, library: &Library) -> Option<bool> {
        let Some(words) = self.words(graph, library) else {
            return Some(false);
        };
        let mut answer = None;
        let modal = egui::Modal::new(question_id()).show(ui.ctx(), |ui| {
            ui.set_max_width(400.0);
            ui.heading(format!(
                "This Synapse already has a {}. Reset it to defaults?",
                self.of.word()
            ));
            ui.label(words);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Yes").clicked() {
                    answer = Some(true);
                }
                if ui.button("No").clicked() {
                    answer = Some(false);
                }
            });
        });
        if answer.is_none() && modal.should_close() {
            answer = Some(false);
        }
        answer
    }

    /// Does what was answered: resets the one there on `yes`, and takes the one dropped off the
    /// graph.
    pub(super) fn answered(
        self,
        yes: bool,
        graph: &mut Graph,
        library: &mut Library,
        size: starvizion_starcalc::VizletSize,
    ) -> Edits {
        let mut edits = Edits::default();
        if yes {
            edits.items = self.reset(graph, library, size);
        }
        if self.goes(graph) {
            edits.graph_changed = graph.remove_node(self.dropped).is_ok();
        }
        edits
    }

    /// Puts the one there back to how a new one starts. Returns what changed, to be saved.
    fn reset(
        self,
        graph: &Graph,
        library: &mut Library,
        size: starvizion_starcalc::VizletSize,
    ) -> Vec<Item> {
        match self.of {
            OneEach::Kinesis => {
                let Some(before) = synapse_rows::kinesis_on(graph, self.synapse, library).cloned()
                else {
                    return Vec::new();
                };
                let mut after = before.clone();
                after.reset();
                if after == before {
                    return Vec::new();
                }
                save_kinesis(graph, library, &before, after, size)
            }
            OneEach::Glia => {
                let Some(before) = synapse_rows::glia_on(graph, self.synapse, library).cloned()
                else {
                    return Vec::new();
                };
                let mut after = before.clone();
                after.reset();
                if after == before {
                    return Vec::new();
                }
                library.insert_glia(after.clone());
                vec![Item::Glia(after)]
            }
        }
    }
}

pub(super) fn question_id() -> Id {
    Id::unique("second_one_modal")
}
