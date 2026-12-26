//! The contract between StarVizion and anything that feeds it. So far it holds one thing: the
//! [`Description`] a plugin gives of itself, from which StarVizion builds the plugin's node (D71,
//! D83). This is the API third-party developers will write against, so it is versioned and changes
//! only compatibly.
//!
//! **A draft, not public yet** (Alan, 2026-12-26). What a plugin makes available to StarVizion is
//! settled once Alan and Krondor have talked through how Elite Intel sends its data
//! (`docs/decisions/Plugin-Answers-2026-12-26.md`). Until then it may still change.
//!
//! **Only ever added to.** Every type is `#[non_exhaustive]` and is made with the functions on it,
//! never written out field by field. So a field, an item type (a list whose entries have their own
//! details, such as a route; one of a set of options, such as the game mode) or a behaviour can be
//! added later without breaking a plugin built against an older version. A plugin that matches on
//! one of the enums has to have an arm for the others.
//!
//! How StarVizion runs a plugin, asks it for values and connects it is not here: that waits for
//! the plugin trial in D8, and stays inside StarVizion until then.

#![forbid(unsafe_code)]

/// What a plugin says about itself: who it is, and the items it offers, in groups.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Description {
    /// Never changes, because saved Vizlets name it: `youtube`.
    pub id: String,
    /// What the user sees, and what goes in front of every item's name in formulas: `YouTube`.
    pub name: String,
    /// The plugin's own version, such as `1.0.0`.
    pub version: String,
    pub icon: Icon,
    /// How many times the plugin can be used, such as one YouTube channel or several.
    pub uses: Uses,
    /// Its groups, in the order its node shows them.
    pub groups: Vec<Group>,
}

/// The plugin's icon. In 0.5 a coloured button with a few letters on it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Icon {
    /// One to three letters: `YT`.
    pub letters: String,
    /// The button's colour, red, green and blue.
    pub colour: [u8; 3],
}

/// How many times a plugin can be used at once: one channel, or several. Whether it can is up to
/// the plugin (Alan, 2026-12-26).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Uses {
    /// Once: one connection, such as one YouTube channel.
    Once,
}

/// A group of items, which folds on the node: CHAT. A bundle of data, such as a ship, its cargo
/// or its route, is one group.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Group {
    /// Never changes, because saved nodes remember which groups are folded: `chat`.
    pub id: String,
    /// What the node shows: `CHAT`.
    pub title: String,
    /// Whether it is open on a new node.
    pub starts_open: bool,
    pub items: Vec<Item>,
}

/// One thing a plugin offers, a row on its node: the latest chat author.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Item {
    /// Never changes, because saved Vizlets use it. Its name in formulas is made from it, after
    /// the plugin's: `chat.author` is `YouTubeChatAuthor`.
    pub id: String,
    /// The word on its row: `Author`.
    pub label: String,
    pub value_type: ValueType,
    pub behaviour: Behaviour,
    /// One line on how to use it, shown when the mouse is over its row.
    pub hint: String,
    /// Whether its In Synapse switch is on in a new node.
    pub starts_on: bool,
}

/// The type of an item's value, one of StarCalc's four. StarCalc converts nothing by itself, so an
/// item of one type always gives that type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ValueType {
    Number,
    OnOff,
    Colour,
    Text,
}

/// How an item's value behaves over time. StarVizion needs to know, for example to keep redrawing
/// while an age counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Behaviour {
    /// A value that changes when the plugin says so, such as the latest author.
    Value,
    /// A count that rises by one with each event.
    Count,
    /// The seconds since the latest event of its group, which keeps rising by itself.
    Age,
    /// On for a while after each event of its group. The user sets how many seconds on the node.
    Showing(NodeNumber),
    /// The latest few lines, as one text. The user sets how many on the node.
    History(NodeNumber),
}

/// A whole number the user sets on the node for one item, such as the seconds a Showing lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct NodeNumber {
    /// The smallest it can be, at least 1.
    pub least: u16,
    /// The largest it can be.
    pub most: u16,
    /// What a new node starts with.
    pub first: u16,
    pub unit: Unit,
}

/// What a [`NodeNumber`] counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unit {
    Seconds,
    Lines,
}

impl Description {
    /// A plugin used once, with no groups yet. `icon` is its letters and colour.
    pub fn new(id: &str, name: &str, version: &str, icon: Icon) -> Description {
        Description {
            id: id.to_owned(),
            name: name.to_owned(),
            version: version.to_owned(),
            icon,
            uses: Uses::Once,
            groups: Vec::new(),
        }
    }

    /// With `group` after the ones it has.
    #[must_use]
    pub fn group(mut self, group: Group) -> Description {
        self.groups.push(group);
        self
    }

    /// Every item, group by group.
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.groups.iter().flat_map(|group| &group.items)
    }

    /// The item with this id.
    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items().find(|item| item.id == id)
    }

    /// What is wrong with it: an empty id or name, an id used twice, or a number whose range is
    /// empty or does not hold its first value. StarVizion leaves out a plugin that has any.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if self.id.trim().is_empty() || self.name.trim().is_empty() {
            problems.push("the plugin has no id or no name".to_owned());
        }
        let mut groups = std::collections::BTreeSet::new();
        let mut items = std::collections::BTreeSet::new();
        for group in &self.groups {
            if group.id.trim().is_empty() || !groups.insert(group.id.as_str()) {
                problems.push(format!(
                    "group \"{}\" has no id or one used before",
                    group.id
                ));
            }
            for item in &group.items {
                if item.id.trim().is_empty() || !items.insert(item.id.as_str()) {
                    problems.push(format!("item \"{}\" has no id or one used before", item.id));
                }
                if let Behaviour::Showing(number) | Behaviour::History(number) = item.behaviour
                    && !(1 <= number.least
                        && number.least <= number.first
                        && number.first <= number.most)
                {
                    problems.push(format!(
                        "the number of item \"{}\" is not in order",
                        item.id
                    ));
                }
            }
        }
        problems
    }
}

impl Icon {
    /// A button with `letters` on it, in `colour` (red, green and blue).
    pub fn letters(letters: &str, colour: [u8; 3]) -> Icon {
        Icon {
            letters: letters.to_owned(),
            colour,
        }
    }
}

impl Group {
    /// An empty group. `starts_open`: whether it is open on a new node.
    pub fn new(id: &str, title: &str, starts_open: bool) -> Group {
        Group {
            id: id.to_owned(),
            title: title.to_owned(),
            starts_open,
            items: Vec::new(),
        }
    }

    /// With `item` after the ones it has.
    #[must_use]
    pub fn item(mut self, item: Item) -> Group {
        self.items.push(item);
        self
    }
}

impl Item {
    /// An item whose switch starts off. `hint` is the line shown when the mouse is over its row.
    pub fn new(
        id: &str,
        label: &str,
        value_type: ValueType,
        behaviour: Behaviour,
        hint: &str,
    ) -> Item {
        Item {
            id: id.to_owned(),
            label: label.to_owned(),
            value_type,
            behaviour,
            hint: hint.to_owned(),
            starts_on: false,
        }
    }

    /// With its In Synapse switch on in a new node.
    #[must_use]
    pub fn switched_on(mut self) -> Item {
        self.starts_on = true;
        self
    }

    /// The number the user sets on the node for it, if it has one.
    pub fn number(&self) -> Option<NodeNumber> {
        match self.behaviour {
            Behaviour::Showing(number) | Behaviour::History(number) => Some(number),
            Behaviour::Value | Behaviour::Count | Behaviour::Age => None,
        }
    }
}

impl NodeNumber {
    /// From `least` to `most`, starting at `first`.
    pub fn new(least: u16, most: u16, first: u16, unit: Unit) -> NodeNumber {
        NodeNumber {
            least,
            most,
            first,
            unit,
        }
    }

    /// `number` kept inside the range.
    pub fn clamp(&self, number: u16) -> u16 {
        number.clamp(self.least, self.most.max(self.least))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds() -> NodeNumber {
        NodeNumber::new(1, 600, 5, Unit::Seconds)
    }

    fn plugin() -> Description {
        let chat = Group::new("chat", "CHAT", true)
            .item(
                Item::new(
                    "chat.author",
                    "Author",
                    ValueType::Text,
                    Behaviour::Value,
                    "",
                )
                .switched_on(),
            )
            .item(Item::new(
                "chat.showing",
                "Showing",
                ValueType::OnOff,
                Behaviour::Showing(seconds()),
                "",
            ));
        Description::new("test", "Test", "1.0.0", Icon::letters("T", [0, 0, 0])).group(chat)
    }

    #[test]
    fn a_description_finds_its_items_and_their_numbers() {
        let plugin = plugin();
        assert!(plugin.problems().is_empty());
        assert_eq!(plugin.items().count(), 2);
        assert!(plugin.item("chat.author").unwrap().starts_on);
        assert_eq!(plugin.item("chat.author").unwrap().number(), None);
        assert_eq!(
            plugin.item("chat.showing").unwrap().number(),
            Some(seconds())
        );
        assert_eq!(plugin.uses, Uses::Once);
    }

    #[test]
    fn an_id_used_twice_or_a_number_out_of_order_is_a_problem() {
        let twice = Group::new("again", "AGAIN", false).item(Item::new(
            "chat.author",
            "Author",
            ValueType::Text,
            Behaviour::Value,
            "",
        ));
        assert_eq!(plugin().group(twice).problems().len(), 1);
        let backwards = NodeNumber::new(5, 1, 3, Unit::Lines);
        let lines = Group::new("lines", "LINES", false).item(Item::new(
            "lines",
            "Lines",
            ValueType::Text,
            Behaviour::History(backwards),
            "",
        ));
        assert_eq!(plugin().group(lines).problems().len(), 1);
    }

    #[test]
    fn a_number_is_kept_in_its_range() {
        assert_eq!(seconds().clamp(0), 1);
        assert_eq!(seconds().clamp(5000), 600);
        assert_eq!(seconds().clamp(30), 30);
    }
}
