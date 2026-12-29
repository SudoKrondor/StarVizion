//! A plugin's node as a Vizlet's graph stores it (D71, D83): which plugin, which of its items have
//! their In Synapse switch on, the numbers the user set on it, and its folded groups. What the
//! plugin offers is in its description, which this crate does not read: a node only names items
//! by their ids, so it keeps them when the plugin is not installed.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

/// A trigger of a plugin's node (D104), as a wire names it: the item at this place in
/// [`PluginNode::triggers`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TriggerId(pub(crate) u32);

/// One plugin's node. A graph can have several of the same plugin, each with its own switches.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PluginNode {
    /// The plugin's id: `youtube`.
    pub plugin: String,
    /// The plugin's name when the node was last saved, for when it is not installed: `YouTube`.
    pub name: String,
    /// The ids of the items whose In Synapse switch is on. An item that is not here is off.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub in_synapse: BTreeSet<String>,
    /// The number the user set on an item, such as a Showing's seconds. An item that has a number
    /// and is not here has its plugin's first one.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub numbers: BTreeMap<String, NonZeroU16>,
    /// The ids of its folded groups. A group that is not here is open.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub folded: BTreeSet<String>,
    /// The ids of the items with a piece of their own, which goes wherever a button goes (D104). A wire names one
    /// by its place here, so none is ever moved or taken out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) triggers: Vec<String>,
    /// The picks the user switched off, each as its item's id and its own (D104): the kinds of event that do not
    /// start that trigger. One that is not here is on, so one a newer plugin brings is too.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) picks_off: BTreeSet<(String, String)>,
}

impl PluginNode {
    /// The node of the plugin `plugin`, named `name`, with every switch off and every group open.
    pub fn new(plugin: &str, name: &str) -> PluginNode {
        PluginNode {
            plugin: plugin.to_owned(),
            name: name.to_owned(),
            in_synapse: BTreeSet::new(),
            numbers: BTreeMap::new(),
            folded: BTreeSet::new(),
            triggers: Vec::new(),
            picks_off: BTreeSet::new(),
        }
    }

    /// Its triggers, each with its item.
    pub fn triggers(&self) -> impl Iterator<Item = (TriggerId, &str)> {
        let ids = (0..).map(TriggerId);
        ids.zip(self.triggers.iter().map(String::as_str))
    }

    /// The item the trigger `id` is; `None` if the node has no such trigger.
    pub fn trigger_item(&self, id: TriggerId) -> Option<&str> {
        let mut triggers = self.triggers();
        triggers.find_map(|(known, item)| (known == id).then_some(item))
    }

    /// Gives the item `item` a piece of its own. Returns whether it had none.
    pub fn add_trigger(&mut self, item: &str) -> bool {
        let is_new = !self.triggers.iter().any(|known| known == item);
        if is_new {
            self.triggers.push(item.to_owned());
        }
        is_new
    }

    /// Whether the pick `pick` of the item `item` is on, as each is at first.
    pub fn is_picked(&self, item: &str, pick: &str) -> bool {
        let mut off = self.picks_off.iter();
        !off.any(|(of, id)| of == item && id == pick)
    }

    /// Switches the pick `pick` of the item `item` on or off. Returns whether that changed anything.
    pub fn set_picked(&mut self, item: &str, pick: &str, on: bool) -> bool {
        let pick = (item.to_owned(), pick.to_owned());
        if on {
            self.picks_off.remove(&pick)
        } else {
            self.picks_off.insert(pick)
        }
    }

    /// Whether the item `item`'s In Synapse switch is on.
    pub fn is_on(&self, item: &str) -> bool {
        self.in_synapse.contains(item)
    }

    /// Switches the item `item` on or off. Returns whether that changed anything.
    pub fn switch(&mut self, item: &str, on: bool) -> bool {
        if on {
            self.in_synapse.insert(item.to_owned())
        } else {
            self.in_synapse.remove(item)
        }
    }

    /// The number the user set on the item `item`, if any.
    pub fn number(&self, item: &str) -> Option<u16> {
        self.numbers.get(item).map(|number| number.get())
    }

    /// Sets the item `item`'s number. Returns whether that changed anything.
    pub fn set_number(&mut self, item: &str, number: NonZeroU16) -> bool {
        self.numbers.insert(item.to_owned(), number) != Some(number)
    }

    /// Whether the group `group` is folded.
    pub fn is_folded(&self, group: &str) -> bool {
        self.folded.contains(group)
    }

    /// Folds the group `group` if it is open, and opens it if it is folded.
    pub fn toggle_group(&mut self, group: &str) {
        if !self.folded.remove(group) {
            self.folded.insert(group.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_a_number_and_a_group_change_only_when_they_differ() {
        let mut node = PluginNode::new("youtube", "YouTube");
        assert!(!node.is_on("chat.author"));
        assert!(node.switch("chat.author", true));
        assert!(!node.switch("chat.author", true));
        assert!(node.is_on("chat.author"));
        let eight = NonZeroU16::new(8).unwrap();
        assert!(node.set_number("chat.showing", eight));
        assert!(!node.set_number("chat.showing", eight));
        assert_eq!(node.number("chat.showing"), Some(8));
        assert_eq!(node.number("chat.history"), None);
        node.toggle_group("membership");
        assert!(node.is_folded("membership"));
        node.toggle_group("membership");
        assert!(!node.is_folded("membership"));
    }

    #[test]
    fn a_trigger_keeps_its_id_when_the_node_gets_more() {
        let mut node = PluginNode::new("youtube", "YouTube");
        assert!(node.add_trigger("superchat.showing"));
        let (id, _) = node.triggers().next().unwrap();
        assert!(node.add_trigger("chat.showing"));
        assert!(!node.add_trigger("superchat.showing"));
        assert_eq!(node.triggers().count(), 2);
        assert_eq!(node.trigger_item(id), Some("superchat.showing"));
        assert_eq!(node.trigger_item(TriggerId(2)), None);
    }

    #[test]
    fn every_pick_is_on_until_it_is_switched_off() {
        let mut node = PluginNode::new("youtube", "YouTube");
        assert!(node.is_picked("superchat.showing", "1"));
        assert!(!node.set_picked("superchat.showing", "1", true));
        assert!(node.set_picked("superchat.showing", "1", false));
        assert!(!node.is_picked("superchat.showing", "1"));
        assert!(node.is_picked("superchat.showing", "2"));
        assert!(node.is_picked("chat.showing", "1"));
        assert!(node.set_picked("superchat.showing", "1", true));
        assert_eq!(node, PluginNode::new("youtube", "YouTube"));
    }

    #[test]
    fn a_node_with_nothing_set_stores_only_its_plugin() {
        let node = PluginNode::new("youtube", "YouTube");
        let json = serde_json::to_string(&node).unwrap();
        assert_eq!(json, r#"{"plugin":"youtube","name":"YouTube"}"#);
        assert_eq!(serde_json::from_str::<PluginNode>(&json).unwrap(), node);
    }
}
