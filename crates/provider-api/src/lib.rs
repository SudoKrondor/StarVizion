//! The contract between StarVizion and anything that feeds it. So far it holds one thing: the
//! [`Description`] a plugin gives of itself, from which StarVizion builds the plugin's node and, for
//! a streaming plugin, its [`Connection`] under its icon (D71, D83). This is the API third-party
//! developers will write against, so it is versioned and changes only compatibly.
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
    /// What its connection needs and how it is tried, for a streaming plugin; `None` for one
    /// that connects by itself.
    pub connection: Option<Connection>,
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
    /// The kinds of event the user can pick from for a [`Behaviour::Showing`], such as how much was
    /// given. Empty where there is nothing to pick.
    pub picks: Vec<Pick>,
}

/// One kind of event of a [`Behaviour::Showing`], such as a tier of what was given: a small square in
/// its colour on the node, which the user clicks on or off. All are on in a new node. An event whose
/// pick is off does not turn the Showing on; the other items of its group give it as any other.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Pick {
    /// Never changes, because saved nodes remember which are off: `4`.
    pub id: String,
    /// What it is, shown when the mouse is over its square: `Tier 4`.
    pub label: String,
    /// Its square's colour, red, green and blue.
    pub colour: [u8; 3],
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

/// What a streaming plugin's connection needs, and how a Vizlet is tried without one: shown under
/// its icon in Input sources when the icon is clicked.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Connection {
    /// One line on what the connection is for and what it costs, shown when the mouse is over the
    /// plugin's icon.
    pub hint: String,
    /// What the user fills in before connecting, such as a key and the stream's address. They are
    /// locked while it is connected. Each takes text: [`BoxKind::Line`], [`BoxKind::Lines`] or
    /// [`BoxKind::Secret`].
    pub boxes: Vec<InputBox>,
    /// Whether it connects with the user's account, which they allow in their browser, instead of a
    /// key they type in. It can still have boxes.
    pub signs_in: bool,
    /// Buttons that each feed a made-up event, such as a chat line, so a Vizlet can be tried
    /// without a stream.
    pub tries: Vec<TryButton>,
    /// Made-up events the user types themselves, such as a chat line with exactly this text.
    pub forms: Vec<Form>,
}

/// A box the user fills in: one for the connection, or one of a [`Form`]'s.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct InputBox {
    /// Never changes, because what the user typed is handed back by it: `api_key`.
    pub id: String,
    /// The word beside it: `API key`.
    pub label: String,
    /// One line on what goes in it, shown when the mouse is over its word.
    pub hint: String,
    pub kind: BoxKind,
}

/// What a box takes.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BoxKind {
    /// One line of text. `example` shows, greyed, while it is empty.
    Line { first: String, example: String },
    /// One line that is shown as dots, such as a key. StarVizion never logs it.
    Secret,
    /// A few lines of text.
    Lines { first: String },
    /// A whole number in a range.
    WholeNumber { least: u16, most: u16, first: u16 },
    /// One of a few choices, each a button. The first is picked at first.
    Choice(Vec<Choice>),
}

/// One choice of a [`BoxKind::Choice`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Choice {
    /// Never changes, because the choice is handed back by it: `new_member`.
    pub id: String,
    /// What its button says: `New member`.
    pub label: String,
}

/// A button that feeds the next made-up event of one kind: `Try chat line`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TryButton {
    /// Never changes, because the click is handed back by it: `chat`.
    pub id: String,
    /// What the button says.
    pub label: String,
    /// One line on what it does, shown when the mouse is over it.
    pub hint: String,
}

/// A made-up event of one kind that the user types: a chat line, a Super Chat.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Form {
    /// Never changes, because what was typed is handed back by it: `superchat`.
    pub id: String,
    /// What its button says, among the forms: `Super Chat`.
    pub label: String,
    pub boxes: Vec<InputBox>,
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
            connection: None,
        }
    }

    /// With `connection` as what its connection needs.
    #[must_use]
    pub fn connection(mut self, connection: Connection) -> Description {
        self.connection = Some(connection);
        self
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

    /// What is wrong with it: an empty id or name, an id used twice, a number whose range is
    /// empty or does not hold its first value, or picks on an item that is not a Showing. StarVizion
    /// leaves out a plugin that has any.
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
                problems.extend(item.pick_problems());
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
        if let Some(connection) = &self.connection {
            problems.extend(connection.problems());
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
            picks: Vec::new(),
        }
    }

    /// With its In Synapse switch on in a new node.
    #[must_use]
    pub fn switched_on(mut self) -> Item {
        self.starts_on = true;
        self
    }

    /// With `pick` after the picks it has. Only a [`Behaviour::Showing`] takes any.
    #[must_use]
    pub fn pick(mut self, pick: Pick) -> Item {
        self.picks.push(pick);
        self
    }

    /// Picks on an item that is not a Showing; a pick's id that is empty or used twice.
    fn pick_problems(&self) -> Vec<String> {
        let ids = self.picks.iter().map(|pick| pick.id.as_str());
        let mut problems = unused_ids(&format!("pick of item \"{}\"", self.id), ids);
        if !self.picks.is_empty() && !matches!(self.behaviour, Behaviour::Showing(_)) {
            problems.push(format!("item \"{}\" has picks and is no Showing", self.id));
        }
        problems
    }

    /// The number the user sets on the node for it, if it has one.
    pub fn number(&self) -> Option<NodeNumber> {
        match self.behaviour {
            Behaviour::Showing(number) | Behaviour::History(number) => Some(number),
            Behaviour::Value | Behaviour::Count | Behaviour::Age => None,
        }
    }
}

impl Pick {
    /// A pick called `label`, whose square is in `colour` (red, green and blue).
    pub fn new(id: &str, label: &str, colour: [u8; 3]) -> Pick {
        Pick {
            id: id.to_owned(),
            label: label.to_owned(),
            colour,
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

impl Connection {
    /// A connection that needs nothing and has no Try buttons yet. `hint` is the line shown when
    /// the mouse is over the plugin's icon.
    pub fn new(hint: &str) -> Connection {
        Connection {
            hint: hint.to_owned(),
            boxes: Vec::new(),
            signs_in: false,
            tries: Vec::new(),
            forms: Vec::new(),
        }
    }

    /// With `input` after the boxes it has.
    #[must_use]
    pub fn input(mut self, input: InputBox) -> Connection {
        self.boxes.push(input);
        self
    }

    /// Connecting with the user's account, which they allow in their browser.
    #[must_use]
    pub fn signing_in(mut self) -> Connection {
        self.signs_in = true;
        self
    }

    /// With `button` after the Try buttons it has.
    #[must_use]
    pub fn try_button(mut self, button: TryButton) -> Connection {
        self.tries.push(button);
        self
    }

    /// With `form` after the forms it has.
    #[must_use]
    pub fn form(mut self, form: Form) -> Connection {
        self.forms.push(form);
        self
    }

    /// An id that is empty or used twice among its boxes, its buttons, its forms or one form's
    /// boxes; a connection box that does not take text; a number whose range does not hold its
    /// first value; a choice of nothing.
    fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for input in &self.boxes {
            if !matches!(
                input.kind,
                BoxKind::Line { .. } | BoxKind::Lines { .. } | BoxKind::Secret
            ) {
                problems.push(format!(
                    "connection box \"{}\" does not take text",
                    input.id
                ));
            }
        }
        let boxes = self.boxes.iter().map(|input| input.id.as_str());
        problems.extend(unused_ids("connection box", boxes));
        let tries = self.tries.iter().map(|button| button.id.as_str());
        problems.extend(unused_ids("Try button", tries));
        let forms = self.forms.iter().map(|form| form.id.as_str());
        problems.extend(unused_ids("form", forms));
        for form in &self.forms {
            let boxes = form.boxes.iter().map(|input| input.id.as_str());
            problems.extend(unused_ids(&format!("box of form \"{}\"", form.id), boxes));
        }
        let all = self.forms.iter().flat_map(|form| &form.boxes);
        for input in self.boxes.iter().chain(all) {
            match &input.kind {
                BoxKind::WholeNumber { least, most, first }
                    if !(least <= first && first <= most) =>
                {
                    problems.push(format!(
                        "the number of box \"{}\" is not in order",
                        input.id
                    ));
                }
                BoxKind::Choice(choices) if choices.is_empty() => {
                    problems.push(format!("box \"{}\" has nothing to choose", input.id));
                }
                _ => {}
            }
        }
        problems
    }
}

/// A problem for each id among `ids` that is empty or was used before.
fn unused_ids<'a>(what: &str, ids: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    ids.filter(|id| id.trim().is_empty() || !seen.insert(*id))
        .map(|id| format!("{what} \"{id}\" has no id or one used before"))
        .collect()
}

impl InputBox {
    /// A box called `label`, which takes `kind`. `hint` is the line shown when the mouse is over
    /// its word.
    pub fn new(id: &str, label: &str, kind: BoxKind, hint: &str) -> InputBox {
        InputBox {
            id: id.to_owned(),
            label: label.to_owned(),
            hint: hint.to_owned(),
            kind,
        }
    }
}

impl BoxKind {
    /// One line of text, starting as `first`, with `example` greyed while it is empty.
    pub fn line(first: &str, example: &str) -> BoxKind {
        BoxKind::Line {
            first: first.to_owned(),
            example: example.to_owned(),
        }
    }

    /// A few lines of text, starting as `first`.
    pub fn lines(first: &str) -> BoxKind {
        BoxKind::Lines {
            first: first.to_owned(),
        }
    }

    /// A whole number from `least` to `most`, starting at `first`.
    pub fn whole_number(least: u16, most: u16, first: u16) -> BoxKind {
        BoxKind::WholeNumber { least, most, first }
    }

    /// One of `choices`, each an id and the label of its button.
    pub fn choice(choices: &[(&str, &str)]) -> BoxKind {
        let choices = choices.iter().map(|&(id, label)| Choice {
            id: id.to_owned(),
            label: label.to_owned(),
        });
        BoxKind::Choice(choices.collect())
    }
}

impl TryButton {
    /// A button that says `label`. `hint` is the line shown when the mouse is over it.
    pub fn new(id: &str, label: &str, hint: &str) -> TryButton {
        TryButton {
            id: id.to_owned(),
            label: label.to_owned(),
            hint: hint.to_owned(),
        }
    }
}

impl Form {
    /// A form with no boxes yet, whose button says `label`.
    pub fn new(id: &str, label: &str) -> Form {
        Form {
            id: id.to_owned(),
            label: label.to_owned(),
            boxes: Vec::new(),
        }
    }

    /// With `input` after the boxes it has.
    #[must_use]
    pub fn input(mut self, input: InputBox) -> Form {
        self.boxes.push(input);
        self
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
    fn a_pick_used_twice_or_on_an_item_that_is_no_showing_is_a_problem() {
        let small = || Pick::new("1", "Small", [0, 0, 255]);
        let with = |behaviour, picks: &[Pick]| {
            let item = Item::new("bits.showing", "Showing", ValueType::OnOff, behaviour, "");
            let item = picks.iter().cloned().fold(item, Item::pick);
            let group = Group::new("bits", "BITS", true).item(item);
            plugin().group(group).problems().len()
        };
        let showing = Behaviour::Showing(seconds());
        let large = Pick::new("2", "Large", [255, 0, 0]);
        assert_eq!(with(showing, &[small(), large]), 0);
        assert_eq!(with(showing, &[small(), small()]), 1);
        assert_eq!(with(Behaviour::Value, &[small()]), 1);
        assert_eq!(with(Behaviour::Value, &[]), 0);
    }

    #[test]
    fn a_number_is_kept_in_its_range() {
        assert_eq!(seconds().clamp(0), 1);
        assert_eq!(seconds().clamp(5000), 600);
        assert_eq!(seconds().clamp(30), 30);
    }

    #[test]
    fn a_connection_with_an_id_twice_a_number_out_of_order_or_no_choice_is_a_problem() {
        let key = || InputBox::new("key", "Key", BoxKind::Secret, "");
        let good = Connection::new("")
            .input(key())
            .try_button(TryButton::new("chat", "Try chat line", ""))
            .form(Form::new("chat", "Chat line").input(InputBox::new(
                "key",
                "Key",
                BoxKind::line("", ""),
                "",
            )));
        assert!(plugin().connection(good.clone()).problems().is_empty());
        assert_eq!(
            plugin()
                .connection(good.clone().input(key()))
                .problems()
                .len(),
            1
        );
        let backwards = InputBox::new("tier", "Tier", BoxKind::whole_number(5, 1, 3), "");
        let nothing = InputBox::new("kind", "Kind", BoxKind::choice(&[]), "");
        let form = Form::new("odd", "Odd").input(backwards).input(nothing);
        assert_eq!(
            plugin()
                .connection(good.clone().form(form))
                .problems()
                .len(),
            2
        );
        let number = InputBox::new("port", "Port", BoxKind::whole_number(1, 9, 1), "");
        assert_eq!(plugin().connection(good.input(number)).problems().len(), 1);
    }
}
