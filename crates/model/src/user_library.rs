//! The User Library: what the user saved to use again (D60, D77). Each thing in it is a separate
//! copy, so changing or deleting it never touches a Vizlet, and the other way round.
//!
//! Only its names are in memory. What a thing holds is read when it is used.

use crate::{
    Engram, Glia, GliaId, Item, ItemId, Kinesis, KinesisId, NameError, NeuroNode, NeuroNodeId,
    NodeKind, PluginNode, Synapse, SynapseId, WholeVizlet, checked_name, free_name,
};

/// What kind of thing is saved. Names are unique within one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SavedKind {
    Vizlet,
    Synapse,
    Engram,
    Kinesis,
    Glia,
    NeuroNode,
    Plugin,
}

/// One thing in the User Library, in full.
#[derive(Debug, Clone, PartialEq)]
pub enum Saved {
    Vizlet(Box<WholeVizlet>),
    Part(Box<Part>),
}

/// A node that can be saved by itself. Its wires and its place on a graph are not part of it.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Synapse(Synapse),
    Engram(Engram),
    Kinesis(Kinesis),
    Glia(Glia),
    NeuroNode(NeuroNode),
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
}

/// A Vizlet that comes with StarVizion. The user makes copies of it and never changes it (D60).
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pub whole: WholeVizlet,
    /// What it is for and what it needs, for its card.
    pub description: String,
}

/// What is known of a template without reading it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateSummary {
    pub id: ItemId,
    pub name: String,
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
            Saved::Part(part) => part.id(),
        }
    }

    pub fn kind(&self) -> SavedKind {
        match self {
            Saved::Vizlet(_) => SavedKind::Vizlet,
            Saved::Part(part) => part.kind(),
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Saved::Vizlet(whole) => &whole.vizlet.name,
            Saved::Part(part) => part.name(),
        }
    }

    pub fn set_name(&mut self, name: &str) {
        let of = match self {
            Saved::Vizlet(whole) => &mut whole.vizlet.name,
            Saved::Part(part) => part.name_mut(),
        };
        name.clone_into(of);
    }

    /// Every Engram in it.
    pub(crate) fn engrams_mut(&mut self) -> &mut [Engram] {
        match self {
            Saved::Vizlet(whole) => &mut whole.engrams,
            Saved::Part(part) => match &mut **part {
                Part::Engram(engram) => std::slice::from_mut(engram),
                _ => &mut [],
            },
        }
    }

    pub fn summary(&self) -> SavedSummary {
        SavedSummary {
            id: self.id(),
            kind: self.kind(),
            name: self.name().to_owned(),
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
            Part::NeuroNode(neuronode) => neuronode.id = NeuroNodeId::generate(),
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
            Part::NeuroNode(neuronode) => neuronode.id().0,
            Part::Plugin(plugin) => plugin.id.0,
        })
    }

    pub fn kind(&self) -> SavedKind {
        match self {
            Part::Synapse(_) => SavedKind::Synapse,
            Part::Engram(_) => SavedKind::Engram,
            Part::Kinesis(_) => SavedKind::Kinesis,
            Part::Glia(_) => SavedKind::Glia,
            Part::NeuroNode(_) => SavedKind::NeuroNode,
            Part::Plugin(_) => SavedKind::Plugin,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Part::Synapse(synapse) => &synapse.name,
            Part::Engram(engram) => &engram.name,
            Part::Kinesis(kinesis) => &kinesis.name,
            Part::Glia(glia) => &glia.name,
            Part::NeuroNode(neuronode) => &neuronode.name,
            Part::Plugin(plugin) => &plugin.name,
        }
    }

    fn name_mut(&mut self) -> &mut String {
        match self {
            Part::Synapse(synapse) => &mut synapse.name,
            Part::Engram(engram) => &mut engram.name,
            Part::Kinesis(kinesis) => &mut kinesis.name,
            Part::Glia(glia) => &mut glia.name,
            Part::NeuroNode(neuronode) => &mut neuronode.name,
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
            Part::NeuroNode(neuronode) => NodeKind::NeuroNode(neuronode.id()),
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
            Part::NeuroNode(neuronode) => Item::NeuroNode(neuronode),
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
        match saved {
            Saved::Vizlet(whole) => Saved::Vizlet(Box::new(whole.copy(&name))),
            Saved::Part(part) => Saved::Part(Box::new(part.copy(&name))),
        }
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
