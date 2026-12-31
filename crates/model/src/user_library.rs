//! The User Library: what the user saved to use again (D60, D77). Each thing in it is a separate
//! copy, so changing or deleting it never touches a Vizlet, and the other way round.
//!
//! Only its names are in memory. What a thing holds is read when it is used.

use serde::Serialize;

use crate::{
    Engram, Glia, GliaId, Item, ItemId, Kinesis, KinesisId, NameError, Node, NodeKind, PluginNode,
    Synapse, SynapseId, VizletId, WholeCortex, WholeHoloFrame, WholeVizlet, checked_name,
    free_name,
};

/// What kind of thing is saved. Names are unique within one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SavedKind {
    Vizlet,
    #[serde(rename = "holoframe")]
    HoloFrame,
    Cortex,
    Synapse,
    Engram,
    Kinesis,
    Glia,
    Plugin,
}

/// One thing in the User Library, in full.
#[derive(Debug, Clone, PartialEq)]
pub enum Saved {
    Vizlet(Box<WholeVizlet>),
    /// With Vizlets of its own, which are in no other and not among the user's.
    HoloFrame(Box<WholeHoloFrame>),
    Cortex(Box<SavedCortex>),
    Part(Box<Part>),
}

/// A Cortex with everything in it (D75). In a Vizlet it has only a number, so the card's id is kept beside it.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedCortex {
    pub id: ItemId,
    pub whole: WholeCortex,
}

impl SavedCortex {
    /// A card called `name` for a separate copy of `whole`, with an id of its own.
    pub fn new(name: &str, whole: &WholeCortex) -> SavedCortex {
        SavedCortex {
            id: ItemId::generate(),
            whole: whole.copy(name),
        }
    }
}

/// A node that can be saved by itself. Its wires and its place on a graph are not part of it.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Synapse(Synapse),
    Engram(Engram),
    Kinesis(Kinesis),
    Glia(Glia),
    Plugin(SavedPlugin),
}

/// A plugin's node by itself, as a card has it. Unlike the other parts, a plugin's node is not an
/// item of its own on a graph, so the card's id and name are kept beside it: the node's own name
/// stays the plugin's.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedPlugin {
    pub id: ItemId,
    /// The card's name: `YouTube`, or `Chat for the stream`.
    pub name: String,
    pub node: PluginNode,
}

impl SavedPlugin {
    /// A card called `name` for `node`, with an id of its own.
    pub fn new(name: &str, node: PluginNode) -> SavedPlugin {
        SavedPlugin {
            id: ItemId::generate(),
            name: name.to_owned(),
            node,
        }
    }
}

/// What is known of a saved thing without reading it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedSummary {
    pub id: ItemId,
    pub kind: SavedKind,
    pub name: String,
    /// What is in a Cortex; none of anything else.
    pub parts: PartCounts,
    /// The Vizlets in a HoloFrame, in the order they were put in; none of anything else.
    pub vizlets: Vec<VizletId>,
}

impl SavedSummary {
    /// The items whose pictures its card shows, in the same order for every copy of it: the Vizlets in a HoloFrame,
    /// and of anything else itself.
    pub fn pictured(&self) -> Vec<ItemId> {
        match self.kind {
            SavedKind::HoloFrame => self.vizlets.iter().map(|&id| id.into()).collect(),
            _ => vec![self.id],
        }
    }
}

/// How many nodes of each kind a Cortex has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PartCounts {
    pub devices: usize,
    pub plugins: usize,
    pub engrams: usize,
    pub kineses: usize,
    pub glias: usize,
    pub synapses: usize,
}

impl PartCounts {
    pub fn of(nodes: &[Node]) -> PartCounts {
        let mut counts = PartCounts::default();
        for node in nodes {
            match node.kind {
                NodeKind::Device(_) => counts.devices += 1,
                NodeKind::Plugin(_) => counts.plugins += 1,
                NodeKind::Engram(_) => counts.engrams += 1,
                NodeKind::Kinesis(_) => counts.kineses += 1,
                NodeKind::Glia(_) => counts.glias += 1,
                NodeKind::Synapse(_) => counts.synapses += 1,
            }
        }
        counts
    }
}

/// A Vizlet or a HoloFrame that comes with StarVizion. The user makes copies of it and never changes it (D60).
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pub saved: Saved,
    /// What it is for and what it needs, for its card.
    pub description: String,
}

/// What is known of a template without reading it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateSummary {
    pub saved: SavedSummary,
    pub description: String,
}

/// Everything in the User Library, by name.
#[derive(Debug, Clone, Default)]
pub struct UserLibrary {
    saved: Vec<SavedSummary>,
}

impl Saved {
    pub fn id(&self) -> ItemId {
        match self {
            Saved::Vizlet(whole) => whole.vizlet.id().into(),
            Saved::HoloFrame(whole) => whole.holoframe.id().into(),
            Saved::Cortex(cortex) => cortex.id,
            Saved::Part(part) => part.id(),
        }
    }

    pub fn kind(&self) -> SavedKind {
        match self {
            Saved::Vizlet(_) => SavedKind::Vizlet,
            Saved::HoloFrame(_) => SavedKind::HoloFrame,
            Saved::Cortex(_) => SavedKind::Cortex,
            Saved::Part(part) => part.kind(),
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Saved::Vizlet(whole) => &whole.vizlet.name,
            Saved::HoloFrame(whole) => &whole.holoframe.name,
            Saved::Cortex(cortex) => &cortex.whole.cortex().name,
            Saved::Part(part) => part.name(),
        }
    }

    pub fn set_name(&mut self, name: &str) {
        let of = match self {
            Saved::Vizlet(whole) => &mut whole.vizlet.name,
            Saved::HoloFrame(whole) => &mut whole.holoframe.name,
            Saved::Cortex(cortex) => return cortex.whole.set_name(name),
            Saved::Part(part) => part.name_mut(),
        };
        name.clone_into(of);
    }

    /// Every Engram in it.
    pub(crate) fn engrams_mut(&mut self) -> Vec<&mut Engram> {
        match self {
            Saved::Vizlet(whole) => whole.engrams.iter_mut().collect(),
            Saved::HoloFrame(whole) => {
                let vizlets = whole.vizlets.iter_mut();
                vizlets.flat_map(|vizlet| &mut vizlet.engrams).collect()
            }
            Saved::Cortex(cortex) => cortex.whole.engrams_mut().collect(),
            Saved::Part(part) => match &mut **part {
                Part::Engram(engram) => vec![engram],
                _ => Vec::new(),
            },
        }
    }

    /// Leaves out what tells its devices from others of their model ([`crate::Graph::forget_which_devices`]).
    pub(crate) fn forget_which_devices(&mut self) {
        match self {
            Saved::Vizlet(whole) => whole.vizlet.graph.forget_which_devices(),
            Saved::HoloFrame(whole) => {
                for vizlet in &mut whole.vizlets {
                    vizlet.vizlet.graph.forget_which_devices();
                }
            }
            Saved::Cortex(cortex) => cortex.whole.forget_which_devices(),
            // WHY: a device's node is not saved by itself.
            Saved::Part(_) => {}
        }
    }

    /// A separate one called `name` that is otherwise the same: it and every part have an id of their own.
    pub fn copy(&self, name: &str) -> Saved {
        match self {
            Saved::Vizlet(whole) => Saved::Vizlet(Box::new(whole.copy(name))),
            Saved::HoloFrame(whole) => Saved::HoloFrame(Box::new(whole.copy(name))),
            Saved::Cortex(cortex) => Saved::Cortex(Box::new(SavedCortex::new(name, &cortex.whole))),
            Saved::Part(part) => Saved::Part(Box::new(part.copy(name))),
        }
    }

    pub fn summary(&self) -> SavedSummary {
        SavedSummary {
            id: self.id(),
            kind: self.kind(),
            name: self.name().to_owned(),
            parts: match self {
                Saved::Cortex(cortex) => PartCounts::of(cortex.whole.graph().nodes()),
                Saved::Vizlet(_) | Saved::HoloFrame(_) | Saved::Part(_) => PartCounts::default(),
            },
            vizlets: match self {
                Saved::HoloFrame(whole) => whole.holoframe.vizlets().collect(),
                Saved::Vizlet(_) | Saved::Cortex(_) | Saved::Part(_) => Vec::new(),
            },
        }
    }
}

impl Part {
    /// A separate one called `name` that is otherwise the same: it has an id of its own.
    pub fn copy(&self, name: &str) -> Part {
        let mut copy = self.clone();
        name.clone_into(copy.name_mut());
        match &mut copy {
            Part::Synapse(synapse) => synapse.id = SynapseId::generate(),
            Part::Engram(engram) => engram.renew_id(),
            Part::Kinesis(kinesis) => kinesis.id = KinesisId::generate(),
            Part::Glia(glia) => glia.id = GliaId::generate(),
            Part::Plugin(plugin) => plugin.id = ItemId::generate(),
        }
        copy
    }

    pub fn id(&self) -> ItemId {
        ItemId(match self {
            Part::Synapse(synapse) => synapse.id().0,
            Part::Engram(engram) => engram.id().0,
            Part::Kinesis(kinesis) => kinesis.id().0,
            Part::Glia(glia) => glia.id().0,
            Part::Plugin(plugin) => plugin.id.0,
        })
    }

    pub fn kind(&self) -> SavedKind {
        match self {
            Part::Synapse(_) => SavedKind::Synapse,
            Part::Engram(_) => SavedKind::Engram,
            Part::Kinesis(_) => SavedKind::Kinesis,
            Part::Glia(_) => SavedKind::Glia,
            Part::Plugin(_) => SavedKind::Plugin,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Part::Synapse(synapse) => &synapse.name,
            Part::Engram(engram) => &engram.name,
            Part::Kinesis(kinesis) => &kinesis.name,
            Part::Glia(glia) => &glia.name,
            Part::Plugin(plugin) => &plugin.name,
        }
    }

    fn name_mut(&mut self) -> &mut String {
        match self {
            Part::Synapse(synapse) => &mut synapse.name,
            Part::Engram(engram) => &mut engram.name,
            Part::Kinesis(kinesis) => &mut kinesis.name,
            Part::Glia(glia) => &mut glia.name,
            Part::Plugin(plugin) => &mut plugin.name,
        }
    }

    /// The node it is on a graph.
    pub fn node_kind(&self) -> NodeKind {
        match self {
            Part::Synapse(synapse) => NodeKind::Synapse(synapse.id()),
            Part::Engram(engram) => NodeKind::Engram(engram.id()),
            Part::Kinesis(kinesis) => NodeKind::Kinesis(kinesis.id()),
            Part::Glia(glia) => NodeKind::Glia(glia.id()),
            Part::Plugin(plugin) => NodeKind::Plugin(plugin.node.clone()),
        }
    }

    /// What it puts in the library besides its node: nothing for a plugin, whose node holds all
    /// of it.
    pub fn into_item(self) -> Option<Item> {
        Some(match self {
            Part::Synapse(synapse) => Item::Synapse(synapse),
            Part::Engram(engram) => Item::Engram(engram),
            Part::Kinesis(kinesis) => Item::Kinesis(kinesis),
            Part::Glia(glia) => Item::Glia(glia),
            Part::Plugin(_) => return None,
        })
    }
}

impl UserLibrary {
    pub fn of(mut saved: Vec<SavedSummary>) -> UserLibrary {
        saved.sort_by(|one, other| one.name.cmp(&other.name));
        UserLibrary { saved }
    }

    /// Everything in it, by name.
    pub fn saved(&self) -> &[SavedSummary] {
        &self.saved
    }

    pub fn get(&self, id: ItemId) -> Option<&SavedSummary> {
        self.saved.iter().find(|saved| saved.id == id)
    }

    /// Adds a thing, replacing the one with its id.
    pub fn insert(&mut self, new: SavedSummary) {
        self.remove(new.id);
        let at = self.saved.partition_point(|saved| saved.name <= new.name);
        self.saved.insert(at, new);
    }

    pub fn remove(&mut self, id: ItemId) {
        self.saved.retain(|saved| saved.id != id);
    }

    /// `saved`, out of a backup (D78), as it can be added without changing anything here: as itself if it was deleted, else a copy.
    /// A name that is taken gets a number.
    pub fn as_new(&self, mut saved: Saved) -> Saved {
        let name = self.free_name(saved.kind(), saved.name());
        if self.get(saved.id()).is_none() {
            saved.set_name(&name);
            return saved;
        }
        saved.copy(&name)
    }

    /// `base`, numbered if something of this kind has that name.
    pub fn free_name(&self, kind: SavedKind, base: &str) -> String {
        let of_kind = self.saved.iter().filter(|saved| saved.kind == kind);
        let taken: Vec<String> = of_kind.map(|saved| saved.name.clone()).collect();
        free_name(base, &taken)
    }

    /// The name `typed` gives the thing `id`, or `None` if that is its name already.
    ///
    /// # Errors
    ///
    /// A name that is blank, or that another thing of its kind has.
    pub fn new_name(&self, id: ItemId, typed: &str) -> Result<Option<String>, NameError> {
        let Some(now) = self.get(id).filter(|saved| saved.name != typed.trim()) else {
            return Ok(None);
        };
        let of_kind = self.saved.iter().filter(|saved| saved.kind == now.kind);
        let others = of_kind.filter(|saved| saved.id != id);
        checked_name(typed, others.map(|saved| saved.name.as_str())).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(part: &Part) -> SavedSummary {
        Saved::Part(Box::new(part.clone())).summary()
    }

    #[test]
    fn a_name_is_taken_only_within_its_kind() {
        let gear = Part::Synapse(Synapse::new("Gear"));
        let swing = Part::Kinesis(Kinesis::new("Swing"));
        let turn = Part::Kinesis(Kinesis::new("Turn"));
        let library = UserLibrary::of(vec![saved(&swing), saved(&gear), saved(&turn)]);
        let names: Vec<&str> = library.saved().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Gear", "Swing", "Turn"]);

        assert_eq!(library.free_name(SavedKind::Kinesis, "Gear"), "Gear");
        assert_eq!(library.free_name(SavedKind::Synapse, "Gear"), "Gear 2");
        let named = |typed| library.new_name(swing.id(), typed);
        assert_eq!(named(" Gear "), Ok(Some("Gear".to_owned())));
        assert_eq!(named("Swing"), Ok(None));
        assert_eq!(named("Turn"), Err(NameError::Taken("Turn".to_owned())));
        assert_eq!(named(" "), Err(NameError::Blank));
    }

    #[test]
    fn a_copy_differs_in_its_id_and_name_only() {
        let mut kinesis = Kinesis::new("Swing");
        *kinesis.value_mut("Rotation").unwrap() = 30.0;
        let part = Part::Kinesis(kinesis);

        let copy = part.copy("Swing 2");

        assert_ne!(copy.id(), part.id());
        assert_eq!(copy.name(), "Swing 2");
        let Part::Kinesis(copy) = copy else {
            unreachable!("a copy is of the same kind");
        };
        assert_eq!(copy.value("Rotation"), Some(30.0));
    }

    #[test]
    fn a_plugins_copy_keeps_the_plugins_name_on_its_node() {
        let mut node = PluginNode::new("youtube", "YouTube");
        node.switch("chat.count", true);
        let part = Part::Plugin(SavedPlugin::new("YouTube", node.clone()));

        let copy = part.copy("Stream chat");

        assert_ne!(copy.id(), part.id());
        assert_eq!(
            (copy.name(), copy.kind()),
            ("Stream chat", SavedKind::Plugin)
        );
        assert_eq!(copy.node_kind(), NodeKind::Plugin(node));
        assert!(copy.into_item().is_none(), "its node holds all of it");
    }
}
