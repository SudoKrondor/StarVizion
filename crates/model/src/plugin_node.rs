//! A plugin's node as a Vizlet's graph stores it (D71, D83): which plugin, which of its items have
//! their In Synapse switch on, the numbers the user set on it, and its folded groups. What the
//! plugin offers is in its description, which this crate does not read: a node only names items
//! by their ids, so it keeps them when the plugin is not installed.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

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
    fn a_node_with_nothing_set_stores_only_its_plugin() {
        let node = PluginNode::new("youtube", "YouTube");
        let json = serde_json::to_string(&node).unwrap();
        assert_eq!(json, r#"{"plugin":"youtube","name":"YouTube"}"#);
        assert_eq!(serde_json::from_str::<PluginNode>(&json).unwrap(), node);
    }
}
