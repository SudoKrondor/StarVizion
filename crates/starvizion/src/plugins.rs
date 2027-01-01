//! The plugins StarVizion has, as the editor and a running Vizlet use them (D71, D83): each one's
//! description, from which its node is built, and the values of its items now.
//!
//! Nothing here names a plugin's items: they all come from its description, so a plugin with
//! other items gets its node with no change here. How StarVizion runs a plugin stays inside
//! StarVizion, behind [`Plugin`] and [`Control`], until the plugin trial in D8 settles it.

use std::collections::BTreeMap;

use eframe::egui;
use starvizion_model::{
    Endpoint, Graph, NodeId, NodeKind, PluginNode, PluginState, Synapse, ValueType,
};
use starvizion_provider_api::{self as api, Behaviour, Description, Item};
use starvizion_starcalc::{Color, Value};
use starvizion_streaming::{Feed, FieldValue, SHOWING_SECONDS};

use crate::synapse_check::{self, PluginInput};

/// A plugin as it is now: what it says about itself, and what each of its items gives.
pub trait Plugin {
    fn description(&self) -> &Description;

    /// What `item` gives now on `node`, which has the numbers the user set ([`number_of`]): a
    /// history's lines, or the seconds an event shows, on which the other items of its group can
    /// depend too; `None` while it has nothing to give. A Showing is off for an event whose pick
    /// is off there ([`PluginNode::is_picked`]).
    fn value(&self, item: &Item, node: &PluginNode) -> Option<Value<'_>>;

    /// Whether `item` is changing on `node` with time alone, such as an age still counting, a
    /// Showing still on or a Super Chat waiting for its turn: what reads it is evaluated every frame
    /// until then.
    fn is_changing(&self, item: &Item, node: &PluginNode) -> bool;

    /// The plugin with nothing received yet, to send made-up events to without the real one, and so
    /// without a Vizlet's window, noticing; `None` if it has none to send.
    fn trial(&self) -> Option<Box<dyn Trial>> {
        None
    }
}

/// A plugin apart from the real one, for Try it in a Synapse's editor (Refactor 25c).
pub trait Trial {
    /// Feeds the next made-up event of the Try button `id` of its description.
    fn try_event(&mut self, id: &str);

    /// The plugin as a preview reads it, now.
    fn plugin(&self) -> Box<dyn Plugin + '_>;
}

/// A plugin as Input sources shows and drives it: its icon, and for a streaming plugin its
/// connection, built from what its description says it needs (`Description::connection`). The
/// ids handed in are those of that description.
pub trait Control {
    fn description(&self) -> &Description;

    /// Where its connection is now.
    fn status(&self) -> Status;

    /// True from Connect until Disconnect, or until the connection ends by itself. The boxes are
    /// locked meanwhile, as they are what it connected with.
    fn is_running(&self) -> bool;

    /// The text of the connection's box `id`, which the plugin keeps; `None` for a box it does
    /// not have.
    fn input(&mut self, id: &str) -> Option<&mut String>;

    /// What is wrong with what is in the box `id` now, to show under it.
    fn input_problem(&self, id: &str) -> Option<String>;

    /// Why Connect cannot be clicked now; `None` once it can.
    fn not_ready(&self) -> Option<String>;

    /// Whose account it connects with, for a plugin whose connection signs in
    /// (`Connection::signs_in`).
    fn account(&self) -> Account {
        Account::None
    }

    /// Forgets the account, and disconnects.
    fn sign_out(&mut self) {}

    /// Starts connecting. Every event repaints `context`.
    fn connect(&mut self, context: &egui::Context);

    fn disconnect(&mut self);

    /// Feeds the next made-up event of the Try button `id`. Nothing leaves StarVizion.
    fn try_event(&mut self, id: &str);

    /// Feeds the made-up event of the form `form`, with what was typed in its boxes.
    fn send(&mut self, form: &str, answers: &Answers);

    /// Whether what it shows is changing with time alone, such as an age still counting: the
    /// panel is drawn again soon until then.
    fn is_counting(&self) -> bool;
}

/// The account a plugin connects with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Account {
    /// None yet: Connect asks for it.
    None,
    /// The user is to allow it on the page `address`, which shows them `code`.
    Asked { code: String, address: String },
    /// The one of this name.
    Of(String),
}

/// Where a plugin's connection is, in words, and how that is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub words: String,
    pub state: State,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Off,
    /// Connecting, or connecting again after a drop.
    Busy,
    Connected,
    /// It stopped, and why is in the words.
    Failed,
}

/// What was typed in a form's boxes, by each box's id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answers(BTreeMap<String, Answer>);

/// What was typed in one box, of the kind the box takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Text(String),
    Number(u16),
    /// The id of the choice picked.
    Choice(String),
}

impl Answers {
    /// What a form's boxes start with, as its description says.
    pub fn first(form: &api::Form) -> Answers {
        let first = form.boxes.iter().filter_map(|input| {
            let answer = match &input.kind {
                api::BoxKind::Line { first, .. } | api::BoxKind::Lines { first } => {
                    Answer::Text(first.clone())
                }
                api::BoxKind::Secret => Answer::Text(String::new()),
                api::BoxKind::WholeNumber { first, .. } => Answer::Number(*first),
                api::BoxKind::Choice(choices) => Answer::Choice(choices.first()?.id.clone()),
                // WHY: a kind this StarVizion does not know, which a newer plugin may have, is
                // not shown, so it has nothing to send.
                _ => return None,
            };
            Some((input.id.clone(), answer))
        });
        Answers(first.collect())
    }

    pub fn get(&self, id: &str) -> Option<&Answer> {
        self.0.get(id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Answer> {
        self.0.get_mut(id)
    }

    /// The text typed in the box `id`; empty if it is not a text box.
    pub fn text(&self, id: &str) -> &str {
        match self.get(id) {
            Some(Answer::Text(text)) => text,
            _ => "",
        }
    }

    /// The number in the box `id`, if it is a number box.
    pub fn number(&self, id: &str) -> Option<u16> {
        match self.get(id) {
            Some(Answer::Number(number)) => Some(*number),
            _ => None,
        }
    }

    /// The id of the choice picked in the box `id`, if it is a choice.
    pub fn choice(&self, id: &str) -> Option<&str> {
        match self.get(id) {
            Some(Answer::Choice(choice)) => Some(choice),
            _ => None,
        }
    }
}

/// Every plugin StarVizion has, as it is this frame.
#[derive(Clone, Copy)]
pub struct Plugins<'a> {
    list: &'a [&'a dyn Plugin],
}

impl std::fmt::Debug for Plugins<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ids = self.list.iter().map(|plugin| &plugin.description().id);
        f.debug_list().entries(ids).finish()
    }
}

impl<'a> Plugins<'a> {
    /// The plugins in `list`. One whose description has a problem is left out.
    pub fn new(list: &'a [&'a dyn Plugin]) -> Plugins<'a> {
        Plugins { list }
    }

    /// No plugins at all.
    #[cfg(test)]
    pub fn none() -> Plugins<'static> {
        Plugins { list: &[] }
    }

    /// Every plugin that can be used, in the order Input sources shows them.
    pub fn iter(&self) -> impl Iterator<Item = &'a dyn Plugin> + 'a {
        self.list
            .iter()
            .copied()
            .filter(|plugin| plugin.description().problems().is_empty())
    }

    /// The plugin with the id `id`, if StarVizion has it.
    pub fn get(&self, id: &str) -> Option<&'a dyn Plugin> {
        self.iter().find(|plugin| plugin.description().id == id)
    }

    /// The description of the plugin of `node`, if StarVizion has it.
    pub fn description(&self, node: &PluginNode) -> Option<&'a Description> {
        Some(self.get(&node.plugin)?.description())
    }

    /// What the item `item` of the plugin at `node` gives now, with the node's own number for it.
    pub fn value(&self, node: &PluginNode, item: &str) -> Option<Value<'a>> {
        let plugin = self.get(&node.plugin)?;
        let item = plugin.description().item(item)?;
        plugin.value(item, node)
    }

    /// How it is now with the event of the trigger `item` of the plugin at `node`; `None` if StarVizion does not have
    /// it.
    pub fn event(&self, node: &PluginNode, item: &str) -> Option<EventNow> {
        let groups = &self.description(node)?.groups;
        let has_it = |group: &&api::Group| group.items.iter().any(|other| other.id == item);
        let mut items = groups.iter().find(has_it)?.items.iter();
        let count = items.find(|item| item.behaviour == Behaviour::Count);
        let count = count.and_then(|count| self.value(node, &count.id));
        Some(EventNow {
            is_on: self.value(node, item) == Some(Value::Boolean(true)),
            count: match count {
                Some(Value::Number(count)) => Some(count),
                _ => None,
            },
        })
    }

    /// Whether StarVizion has the plugin of `state`, and that has such a state.
    pub fn has_state(&self, state: &PluginState) -> bool {
        self.lasting(state).is_some()
    }

    /// Whether `state` is on now; `None` while nothing says so, such as without its plugin.
    pub fn is_on(&self, state: &PluginState) -> Option<bool> {
        let (plugin, item) = self.lasting(state)?;
        let Description { id, name, .. } = plugin.description();
        // WHY: a lasting state does not depend on a node's own numbers and picks, and a trigger needs no node.
        match plugin.value(item, &PluginNode::new(id, name))? {
            Value::Boolean(is_on) => Some(is_on),
            _ => None,
        }
    }

    fn lasting(&self, state: &PluginState) -> Option<(&'a dyn Plugin, &'a Item)> {
        let plugin = self.get(&state.plugin)?;
        let item = states(plugin.description()).find(|item| item.id == state.state)?;
        Some((plugin, item))
    }

    /// Whether the item `item` of the plugin at `node` is changing with time alone.
    pub fn is_changing(&self, node: &PluginNode, item: &str) -> bool {
        let Some(plugin) = self.get(&node.plugin) else {
            return false;
        };
        let Some(item) = plugin.description().item(item) else {
            return false;
        };
        plugin.is_changing(item, node)
    }
}

/// A trigger's event now, to tell a new one from the last one still showing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EventNow {
    /// Whether its Showing is on.
    pub is_on: bool,
    /// How many there were, if the plugin counts them: a Showing has no gap between two that take turns (D94).
    pub count: Option<f64>,
}

impl EventNow {
    /// Whether this is an event that was not there `before`.
    pub fn is_new_since(self, before: EventNow) -> bool {
        self.is_on
            && match (before.count, self.count) {
                (Some(before), Some(now)) => now > before,
                _ => !before.is_on,
            }
    }

    /// What to compare the next one with, after `before`.
    // WHY: more seconds set on the node take the count back, and those counted again are not new (D94).
    pub fn after(self, before: Option<EventNow>) -> EventNow {
        let highest = before.and_then(|before| before.count);
        EventNow {
            count: self
                .count
                .map(|now| highest.map_or(now, |highest| highest.max(now))),
            ..self
        }
    }
}

/// The number `node` uses for `item`: the user's, or the plugin's first, inside its range. 0 for
/// an item that has none.
pub fn number_of(node: &PluginNode, item: &Item) -> u16 {
    let Some(range) = item.number() else {
        return 0;
    };
    range.clamp(node.number(&item.id).unwrap_or(range.first))
}

/// The items of `description` that are triggers: an event's Showing, which is on for a while after it (D104).
pub fn triggers(description: &Description) -> impl Iterator<Item = &Item> {
    let items = description.items();
    items.filter(|item| matches!(item.behaviour, Behaviour::Showing(_)))
}

/// The items of `description` that are lasting states, on or off, which can show and hide Vizlets (D113). An event's
/// Showing is none: it goes off by itself.
pub fn states(description: &Description) -> impl Iterator<Item = &Item> {
    let items = description.items();
    items.filter(|item| {
        item.value_type == api::ValueType::OnOff && item.behaviour == Behaviour::Value
    })
}

/// What a show/hide trigger keeps of the state `item`.
pub fn state_of(description: &Description, item: &Item) -> PluginState {
    PluginState {
        plugin: description.id.clone(),
        state: item.id.clone(),
    }
}

/// `graph` with a piece for each trigger its plugins have that their nodes do not, such as one a newer version of the
/// plugin brought; `None` if none is missing.
pub fn with_triggers(graph: &Graph, plugins: Plugins) -> Option<Graph> {
    let mut changed = None;
    for node in graph.nodes() {
        let NodeKind::Plugin(plugin) = &node.kind else {
            continue;
        };
        let Some(description) = plugins.description(plugin) else {
            continue;
        };
        let has = |item: &Item| plugin.triggers().any(|(_, known)| known == item.id);
        for item in triggers(description).filter(|item| !has(item)) {
            let graph = changed.get_or_insert_with(|| graph.clone());
            if let Some(plugin) = graph.plugin_mut(node.id) {
                plugin.add_trigger(&item.id);
            }
        }
    }
    changed
}

/// A new node of the plugin `description`: the items it starts with switched on, the groups it
/// starts with folded, and a piece for each of its triggers.
pub fn new_node(description: &Description) -> PluginNode {
    let mut node = PluginNode::new(&description.id, &description.name);
    for item in description.items().filter(|item| item.starts_on) {
        node.switch(&item.id, true);
    }
    for group in description.groups.iter().filter(|group| !group.starts_open) {
        node.toggle_group(&group.id);
    }
    for item in triggers(description) {
        node.add_trigger(&item.id);
    }
    node
}

/// An item's name in formulas: the plugin's name, then the item's id, as one word (Alan,
/// 2026-12-26). `chat.author` of YouTube is `YouTubeChatAuthor`.
pub fn formula_name(description: &Description, item: &Item) -> String {
    item_name(&description.name, &item.id)
}

/// What an item's button is called: its group, then the word on its row, "Chat History" (D110).
pub fn button_label(description: &Description, item: &Item) -> String {
    let mut groups = description.groups.iter();
    let group = groups.find(|group| group.items.iter().any(|other| other.id == item.id));
    let Some(group) = group else {
        return item.label.clone();
    };
    // WHY: a group's title is in capitals on the node. One a plugin wrote otherwise stays as it is.
    let is_capitals = group.title.to_uppercase() == group.title;
    let words = group.title.split_whitespace().map(|word| {
        let mut letters = word.chars();
        match letters.next() {
            Some(first) if is_capitals => format!("{first}{}", letters.as_str().to_lowercase()),
            _ => word.to_owned(),
        }
    });
    let mut words: Vec<String> = words.collect();
    words.push(item.label.clone());
    words.join(" ")
}

/// As [`formula_name`], from the plugin's name and the item's id alone, for a plugin that may not be installed.
pub fn item_name(plugin: &str, item: &str) -> String {
    let plugin = synapse_check::formula_name(plugin);
    let item = synapse_check::formula_name(item);
    format!("{plugin}{item}")
}

/// The number the name of the trigger from `from` starts at on the Synapse at `synapse`: 2 where the Synapse reads
/// an item of another node by that name already, so the trigger gets `_2`; otherwise 1.
pub fn first_number(graph: &Graph, synapse: NodeId, from: Endpoint) -> u32 {
    let Some((plugin, item)) = graph.trigger_at(from) else {
        return 1;
    };
    let name = item_name(&plugin.name, item);
    let mut others = graph.plugins_on(synapse).filter(|&node| node != from.node);
    let is_taken = others.any(|node| match graph.node(node).map(|node| &node.kind) {
        Some(NodeKind::Plugin(other)) => {
            let mut on = other.in_synapse.iter();
            on.any(|item| item_name(&other.name, item) == name)
        }
        _ => false,
    });
    if is_taken { 2 } else { 1 }
}

/// A free name on `synapse`, which is at `node`, for an input fed by the piece from `from`, called `label`.
pub fn input_name(
    graph: &Graph,
    (node, synapse): (NodeId, &Synapse),
    from: Endpoint,
    label: &str,
) -> String {
    synapse_check::suggest_name_from(first_number(graph, node, from), label, synapse)
}

/// The type an item gives, as the model has it; `None` for a type this StarVizion does not know,
/// which a newer plugin may have.
pub fn value_type(item: &Item) -> Option<ValueType> {
    match item.value_type {
        api::ValueType::Number => Some(ValueType::Number),
        api::ValueType::OnOff => Some(ValueType::Boolean),
        api::ValueType::Colour => Some(ValueType::Color),
        api::ValueType::Text => Some(ValueType::Text),
        _ => None,
    }
}

/// One item a Synapse's formulas read: which node and item, and the name and type they read.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadItem {
    pub node: PluginNode,
    pub item: String,
    pub input: PluginInput,
}

/// The items of the plugin at `node` whose In Synapse switch is on, in its order, as a Synapse's
/// formulas read them. None if StarVizion does not have the plugin.
pub fn read_items(node: &PluginNode, plugins: Plugins) -> Vec<ReadItem> {
    let Some(description) = plugins.description(node) else {
        return Vec::new();
    };
    let items = description.items().filter(|item| node.is_on(&item.id));
    items
        .filter_map(|item| {
            let value_type = synapse_check::starcalc_type(value_type(item)?);
            Some(ReadItem {
                node: node.clone(),
                item: item.id.clone(),
                input: PluginInput {
                    name: formula_name(description, item),
                    value_type,
                },
            })
        })
        .collect()
}

/// Every item the Synapse at `synapse` reads by name from the plugins plugged into it, in the order they
/// are plugged in. One that is also wired in as a trigger is left out: the wire's input has its name (D104).
pub fn read_by(graph: &Graph, synapse: NodeId, plugins: Plugins) -> Vec<ReadItem> {
    let mut read = switched_on(graph, synapse, plugins);
    let into = graph.wires().iter().filter(|wire| wire.to.node == synapse);
    for (from, item) in
        into.filter_map(|wire| Some((wire.from.node, graph.trigger_at(wire.from)?.1)))
    {
        read.retain(|(node, read)| *node != from || read.item != item);
    }
    read.into_iter().map(|(_, read)| read).collect()
}

/// Every item switched on in the plugins plugged into the Synapse at `synapse`, with the plugin's node.
pub fn switched_on(graph: &Graph, synapse: NodeId, plugins: Plugins) -> Vec<(NodeId, ReadItem)> {
    let on = graph.plugins_on(synapse);
    on.filter_map(|node| match &graph.node(node)?.kind {
        NodeKind::Plugin(plugin) => Some((node, read_items(plugin, plugins))),
        _ => None,
    })
    .flat_map(|(node, read)| read.into_iter().map(move |read| (node, read)))
    .collect()
}

/// The names and types the Synapse at `synapse` reads from its plugins, for checking its formulas.
pub fn inputs_of(graph: &Graph, synapse: NodeId, plugins: Plugins) -> Vec<PluginInput> {
    let read = read_by(graph, synapse, plugins).into_iter();
    read.map(|read| read.input).collect()
}

/// A streaming plugin built into StarVizion, on its feed's own clock.
pub struct Streaming<'a, F> {
    pub feed: &'a F,
    pub now: f64,
}

/// YouTube's live chat as a plugin.
pub type YouTube<'a> = Streaming<'a, starvizion_youtube::ChatFeed>;

/// A Twitch channel as a plugin.
pub type Twitch<'a> = Streaming<'a, starvizion_twitch::ChatFeed>;

/// The chat of every platform as a plugin.
pub type Mixed<'a> = Streaming<'a, starvizion_streaming::MixedChat>;

/// A feed that made-up events can be sent to.
pub trait MadeUp: Feed {
    /// One with nothing received yet, apart from the real one.
    fn trial() -> Box<dyn Trial>;
}

/// How many seconds an event of `kind` shows on the `node` of `F`'s plugin: the number of that kind's Showing,
/// with its switch on or off.
fn showing_seconds<F: Feed>(node: &PluginNode, kind: F::Kind) -> f64 {
    let mut items = F::description().items();
    let showing = items.find(|item| {
        matches!(item.behaviour, Behaviour::Showing(_)) && F::kind_of(&item.id) == Some(kind)
    });
    let showing = showing.expect("every kind of event has a Showing");
    f64::from(number_of(node, showing))
}

impl<F: Feed> Streaming<'_, F> {
    /// Whether `node` lets the event of `kind` on the screen turn the Showing `item` on: that its
    /// pick is on, such as a Super Chat's tier (D104).
    fn is_picked(&self, item: &Item, node: &PluginNode, kind: F::Kind) -> bool {
        let seconds = showing_seconds::<F>(node, kind);
        let pick = self.feed.pick(kind, self.now, seconds);
        pick.is_none_or(|pick| node.is_picked(&item.id, pick))
    }
}

impl<F: MadeUp> Plugin for Streaming<'_, F> {
    fn description(&self) -> &Description {
        F::description()
    }

    fn value(&self, item: &Item, node: &PluginNode) -> Option<Value<'_>> {
        if let Behaviour::History(_) = item.behaviour {
            let lines = usize::from(number_of(node, item));
            return Some(Value::Text(self.feed.history(lines)));
        }
        // WHY: the connection's items belong to no event, and do not read the seconds.
        let kind = F::kind_of(&item.id);
        if let (Behaviour::Showing(_), Some(kind)) = (item.behaviour, kind)
            && !self.is_picked(item, node, kind)
        {
            return Some(Value::Boolean(false));
        }
        let seconds = kind.map_or(SHOWING_SECONDS, |kind| showing_seconds::<F>(node, kind));
        Some(match self.feed.field(&item.id, self.now, seconds)? {
            FieldValue::Boolean(value) => Value::Boolean(value),
            FieldValue::Number(value) => Value::Number(value),
            FieldValue::Colour([r, g, b]) => Value::Color(Color { r, g, b, a: 0xFF }),
            FieldValue::Text(value) => Value::Text(value),
        })
    }

    fn is_changing(&self, item: &Item, node: &PluginNode) -> bool {
        let Some(kind) = F::kind_of(&item.id) else {
            return false;
        };
        let (feed, now) = (self.feed, self.now);
        let seconds = showing_seconds::<F>(node, kind);
        let changing = match item.behaviour {
            Behaviour::Age => feed.is_counting(kind, now, seconds),
            Behaviour::Showing(_) => {
                feed.showing(kind, now, seconds) && self.is_picked(item, node, kind)
            }
            _ => false,
        };
        changing || feed.is_waiting(kind, now, seconds)
    }

    fn trial(&self) -> Option<Box<dyn Trial>> {
        Some(F::trial())
    }
}

#[cfg(test)]
pub mod tests {
    use std::num::NonZeroU16;

    use starvizion_provider_api::{
        BoxKind, Connection, Group, Icon, InputBox, NodeNumber, TryButton, Unit,
    };
    use starvizion_youtube::{ChatFeed, ChatMessage, SuperChat};

    use super::*;

    /// A made-up plugin with items unlike YouTube's, to show StarVizion builds a node and reads
    /// items from any description.
    pub struct Weather {
        pub description: Description,
        pub wind: f64,
        /// What its one connection box holds.
        pub station: String,
        pub running: bool,
        /// The Try buttons clicked and the forms sent, in order.
        pub tried: Vec<String>,
    }

    impl Weather {
        pub fn new() -> Weather {
            let gusts = NodeNumber::new(1, 9, 3, Unit::Lines);
            let air = Group::new("air", "AIR", true)
                .item(
                    api::Item::new(
                        "wind.speed",
                        "Wind",
                        api::ValueType::Number,
                        Behaviour::Value,
                        "Knots.",
                    )
                    .switched_on(),
                )
                .item(api::Item::new(
                    "sky.colour",
                    "Sky",
                    api::ValueType::Colour,
                    Behaviour::Value,
                    "",
                ))
                .item(api::Item::new(
                    "gust.log",
                    "Gusts",
                    api::ValueType::Text,
                    Behaviour::History(gusts),
                    "",
                ));
            let rain = Group::new("rain", "RAIN", false).item(
                api::Item::new(
                    "rain.on",
                    "Raining",
                    api::ValueType::OnOff,
                    Behaviour::Value,
                    "",
                )
                .switched_on(),
            );
            let icon = Icon::letters("WX", [0, 120, 200]);
            let description = Description::new("weather", "Weather Station", "0.1.0", icon)
                .group(air)
                .group(rain)
                .connection(Self::connection());
            Weather {
                description,
                wind: 12.5,
                station: String::new(),
                running: false,
                tried: Vec::new(),
            }
        }

        /// A station to connect to, a gust to try and a wind to type, unlike YouTube's.
        fn connection() -> Connection {
            Connection::new("A made-up weather station.")
                .input(InputBox::new(
                    "station",
                    "Station",
                    BoxKind::line("", "Station code"),
                    "",
                ))
                .try_button(TryButton::new("gust", "Try a gust", ""))
                .form(
                    api::Form::new("wind", "Wind")
                        .input(InputBox::new(
                            "speed",
                            "Speed",
                            BoxKind::whole_number(0, 200, 10),
                            "",
                        ))
                        .input(InputBox::new(
                            "from",
                            "From",
                            BoxKind::choice(&[("north", "North"), ("south", "South")]),
                            "",
                        )),
                )
        }
    }

    impl Control for Weather {
        fn description(&self) -> &Description {
            &self.description
        }

        fn status(&self) -> Status {
            let (words, state) = if self.running {
                ("Reading the station.", State::Connected)
            } else {
                ("Not connected.", State::Off)
            };
            Status {
                words: words.to_owned(),
                state,
            }
        }

        fn is_running(&self) -> bool {
            self.running
        }

        fn input(&mut self, id: &str) -> Option<&mut String> {
            (id == "station").then_some(&mut self.station)
        }

        fn input_problem(&self, id: &str) -> Option<String> {
            let bad = id == "station" && self.station.contains(' ');
            bad.then(|| "No spaces in a station code.".to_owned())
        }

        fn not_ready(&self) -> Option<String> {
            let empty = self.station.trim().is_empty();
            (empty || self.input_problem("station").is_some())
                .then(|| "Enter a station code first".to_owned())
        }

        fn connect(&mut self, _: &egui::Context) {
            self.running = true;
        }

        fn disconnect(&mut self) {
            self.running = false;
        }

        fn try_event(&mut self, id: &str) {
            self.tried.push(id.to_owned());
        }

        fn send(&mut self, form: &str, answers: &Answers) {
            let speed = answers.number("speed").unwrap_or_default();
            let from = answers.choice("from").unwrap_or_default();
            self.tried.push(format!("{form} {speed} {from}"));
            self.wind = f64::from(speed);
        }

        fn is_counting(&self) -> bool {
            false
        }
    }

    impl Plugin for Weather {
        fn description(&self) -> &Description {
            &self.description
        }

        fn value(&self, item: &Item, node: &PluginNode) -> Option<Value<'_>> {
            let number = number_of(node, item);
            Some(match item.id.as_str() {
                "wind.speed" => Value::Number(self.wind),
                "rain.on" => Value::Boolean(true),
                "gust.log" => Value::Text(
                    ["one", "one\ntwo", "one\ntwo\nthree"][usize::from(number.min(3)) - 1],
                ),
                _ => return None,
            })
        }

        fn is_changing(&self, _: &Item, _: &PluginNode) -> bool {
            false
        }
    }

    #[test]
    fn an_items_button_has_its_group_and_its_word_in_small_letters() {
        let youtube = starvizion_youtube::description();
        let label = |id: &str| button_label(youtube, youtube.item(id).unwrap());
        assert_eq!(label("chat.history"), "Chat History");
        assert_eq!(label("superchat.amount"), "Super Chat Amount");
        let own = Group::new("air", "Air over LAX", true);
        let own = own.item(Item::new(
            "wind",
            "Wind",
            api::ValueType::Number,
            Behaviour::Value,
            "",
        ));
        let mut description = youtube.clone();
        description.groups = vec![own];
        let wind = description.item("wind").unwrap();
        assert_eq!(button_label(&description, wind), "Air over LAX Wind");
    }

    #[test]
    fn a_forms_answers_start_as_its_description_says() {
        let weather = Weather::new();
        let connection = weather.description.connection.as_ref().unwrap();
        let answers = Answers::first(&connection.forms[0]);
        assert_eq!(answers.number("speed"), Some(10));
        assert_eq!(answers.choice("from"), Some("north"));
        assert_eq!(answers.text("speed"), "");
        let youtube = starvizion_youtube::description()
            .connection
            .as_ref()
            .unwrap();
        let super_chat = Answers::first(&youtube.forms[1]);
        assert_eq!(super_chat.text("author"), "StarVizion test");
        assert_eq!(super_chat.text("amount"), "$5.00");
        assert_eq!(super_chat.number("tier"), Some(2));
    }

    fn youtube_at(feed: &ChatFeed, now: f64) -> YouTube<'_> {
        YouTube { feed, now }
    }

    #[test]
    fn a_new_node_has_the_switches_and_folds_its_description_starts_with() {
        let weather = Weather::new();
        let node = new_node(&weather.description);
        assert_eq!(node.plugin, "weather");
        assert_eq!(node.name, "Weather Station");
        assert!(node.is_on("wind.speed") && node.is_on("rain.on"));
        assert!(!node.is_on("sky.colour"));
        assert!(node.is_folded("rain") && !node.is_folded("air"));
    }

    #[test]
    fn the_items_a_synapse_reads_have_the_plugins_name_in_front() {
        let weather = Weather::new();
        let list: [&dyn Plugin; 1] = [&weather];
        let plugins = Plugins::new(&list);
        let mut node = new_node(&weather.description);
        node.switch("sky.colour", true);
        let names: Vec<String> = read_items(&node, plugins)
            .into_iter()
            .map(|read| read.input.name)
            .collect();
        assert_eq!(
            names,
            [
                "WeatherStationWindSpeed",
                "WeatherStationSkyColour",
                "WeatherStationRainOn"
            ]
        );
        let youtube = PluginNode::new("youtube", "YouTube");
        assert!(
            read_items(&youtube, plugins).is_empty(),
            "not a plugin it has"
        );
    }

    #[test]
    fn a_number_is_the_nodes_own_or_the_plugins_first_inside_its_range() {
        let weather = Weather::new();
        let list: [&dyn Plugin; 1] = [&weather];
        let plugins = Plugins::new(&list);
        let mut node = new_node(&weather.description);
        assert_eq!(
            plugins.value(&node, "gust.log"),
            Some(Value::Text("one\ntwo\nthree"))
        );
        node.set_number("gust.log", NonZeroU16::new(2).unwrap());
        assert_eq!(
            plugins.value(&node, "gust.log"),
            Some(Value::Text("one\ntwo"))
        );
        node.set_number("gust.log", NonZeroU16::new(500).unwrap());
        let item = weather.description.item("gust.log").unwrap();
        assert_eq!(number_of(&node, item), 9);
        assert_eq!(
            plugins.value(&node, "wind.speed"),
            Some(Value::Number(12.5))
        );
        assert_eq!(plugins.value(&node, "nothing"), None);
    }

    #[test]
    fn a_plugin_whose_description_has_a_problem_is_left_out() {
        let mut weather = Weather::new();
        let again = Group::new("air", "AIR AGAIN", true);
        weather.description = weather.description.clone().group(again);
        let list: [&dyn Plugin; 1] = [&weather];
        assert!(Plugins::new(&list).get("weather").is_none());
    }

    #[test]
    fn youtube_and_twitch_give_every_item_with_its_type() {
        gives_every_item_with_its_type(&youtube_at(&ChatFeed::default(), 0.0));
        let feed = starvizion_twitch::ChatFeed::default();
        gives_every_item_with_its_type(&Twitch {
            feed: &feed,
            now: 0.0,
        });
    }

    fn gives_every_item_with_its_type(plugin: &dyn Plugin) {
        let node = new_node(plugin.description());
        for item in plugin.description().items() {
            let value = plugin.value(item, &node);
            let same = matches!(
                (value_type(item), value),
                (Some(ValueType::Number), Some(Value::Number(_)))
                    | (Some(ValueType::Boolean), Some(Value::Boolean(_)))
                    | (Some(ValueType::Color), Some(Value::Color(_)))
                    | (Some(ValueType::Text), Some(Value::Text(_)))
            );
            assert!(same, "{} is a {:?}", item.id, item.value_type);
        }
    }

    #[test]
    fn a_youtube_showing_lasts_the_nodes_seconds_and_an_age_counts_until_the_limit() {
        let mut feed = ChatFeed::default();
        let super_chat = ChatMessage::SuperChat(SuperChat {
            author: "Viewer".to_owned(),
            comment: "o7".to_owned(),
            amount: "$5.00".to_owned(),
            tier: 2,
        });
        feed.receive(super_chat, 10.0);
        let youtube = youtube_at(&feed, 16.0);
        let list: [&dyn Plugin; 1] = [&youtube];
        let plugins = Plugins::new(&list);
        let mut node = PluginNode::new("youtube", "YouTube");
        assert_eq!(
            plugins.value(&node, "superchat.showing"),
            Some(Value::Boolean(false))
        );
        node.set_number("superchat.showing", NonZeroU16::new(8).unwrap());
        assert_eq!(
            plugins.value(&node, "superchat.showing"),
            Some(Value::Boolean(true))
        );
        assert!(plugins.is_changing(&node, "superchat.showing"));
        assert!(plugins.is_changing(&node, "superchat.age"));
        assert!(!plugins.is_changing(&node, "superchat.author"));
        let later = youtube_at(&feed, 611.0);
        let list: [&dyn Plugin; 1] = [&later];
        let plugins = Plugins::new(&list);
        assert!(!plugins.is_changing(&node, "superchat.age"));
        assert!(!plugins.is_changing(&node, "superchat.showing"));
    }

    #[test]
    fn super_chats_take_turns_for_the_nodes_seconds_whatever_it_reads() {
        let mut feed = ChatFeed::default();
        for author in ["Ann", "Bo"] {
            let super_chat = SuperChat {
                author: author.to_owned(),
                comment: "o7".to_owned(),
                amount: "$5.00".to_owned(),
                tier: 2,
            };
            feed.receive(ChatMessage::SuperChat(super_chat), 10.0);
        }
        let short = PluginNode::new("youtube", "YouTube");
        let mut long = short.clone();
        long.set_number("superchat.showing", NonZeroU16::new(60).unwrap());
        let read = |now: f64, node: &PluginNode| {
            let youtube = youtube_at(&feed, now);
            let list: [&dyn Plugin; 1] = [&youtube];
            let plugins = Plugins::new(&list);
            let author = plugins.value(node, "superchat.author");
            let Some(Value::Text(author)) = author else {
                panic!("the author is {author:?}");
            };
            let changing = plugins.is_changing(node, "superchat.author");
            (author.to_owned(), changing)
        };
        assert_eq!(read(10.0, &short), ("Ann".to_owned(), true));
        assert_eq!(read(16.0, &short), ("Bo".to_owned(), false));
        assert_eq!(read(16.0, &long), ("Ann".to_owned(), true));
        assert_eq!(read(70.0, &long), ("Bo".to_owned(), false));
    }

    #[test]
    fn a_super_chat_of_a_tier_that_is_off_has_its_turn_and_only_its_showing_stays_off() {
        let mut feed = ChatFeed::default();
        for (author, tier) in [("Small", 1), ("Large", 6), ("Again", 1)] {
            let super_chat = SuperChat {
                author: author.to_owned(),
                comment: "o7".to_owned(),
                amount: "$5.00".to_owned(),
                tier,
            };
            feed.receive(ChatMessage::SuperChat(super_chat), 10.0);
        }
        let all = PluginNode::new("youtube", "YouTube");
        let mut large = all.clone();
        large.set_picked("superchat.showing", "1", false);
        let read = |now: f64, node: &PluginNode| {
            let youtube = youtube_at(&feed, now);
            let list: [&dyn Plugin; 1] = [&youtube];
            let plugins = Plugins::new(&list);
            let showing = plugins.value(node, "superchat.showing");
            let changing = plugins.is_changing(node, "superchat.showing");
            (showing == Some(Value::Boolean(true)), changing)
        };
        assert_eq!(read(10.0, &large), (false, true), "others wait");
        assert_eq!(read(15.0, &large), (true, true));
        assert_eq!(read(20.0, &large), (false, false), "nothing is to come");
        for now in [10.0, 15.0, 20.0] {
            assert_eq!(read(now, &all), (true, true));
            let youtube = youtube_at(&feed, now);
            let items = youtube.description().items();
            for item in items.filter(|item| item.id != "superchat.showing") {
                assert_eq!(youtube.value(item, &large), youtube.value(item, &all));
            }
        }
    }

    #[test]
    fn a_youtube_history_holds_the_nodes_own_line_count() {
        let mut feed = ChatFeed::default();
        for author in ["Ann", "Bo", "Cy"] {
            let text = "hi".to_owned();
            feed.receive(
                ChatMessage::Chat {
                    author: author.to_owned(),
                    text,
                },
                1.0,
            );
        }
        let youtube = youtube_at(&feed, 1.0);
        let list: [&dyn Plugin; 1] = [&youtube];
        let plugins = Plugins::new(&list);
        let mut node = PluginNode::new("youtube", "YouTube");
        let all = Value::Text("Ann: hi\nBo: hi\nCy: hi");
        assert_eq!(plugins.value(&node, "chat.history"), Some(all));
        node.set_number("chat.history", NonZeroU16::new(1).unwrap());
        assert_eq!(
            plugins.value(&node, "chat.history"),
            Some(Value::Text("Cy: hi"))
        );
        assert!(!plugins.is_changing(&node, "chat.history"));
    }

    #[test]
    fn every_showing_is_a_trigger_and_a_node_without_its_pieces_gets_them() {
        let feed = ChatFeed::default();
        let youtube = youtube_at(&feed, 0.0);
        let list: [&dyn Plugin; 1] = [&youtube];
        let plugins = Plugins::new(&list);
        let items = |node: &PluginNode| -> Vec<String> {
            node.triggers().map(|(_, item)| item.to_owned()).collect()
        };
        let new = new_node(youtube.description());
        let all = ["chat.showing", "superchat.showing", "membership.showing"];
        assert_eq!(items(&new), all);
        assert_eq!(new_node(&Weather::new().description).triggers().count(), 0);

        let library = starvizion_model::Library::default();
        let mut graph = Graph::default();
        let mut old = PluginNode::new("youtube", "YouTube");
        old.add_trigger("superchat.showing");
        let at = starvizion_model::GraphPosition::default();
        let node = graph.add_node(NodeKind::Plugin(old), at, &library).unwrap();
        let gone = PluginNode::new("gone", "Gone");
        graph
            .add_node(NodeKind::Plugin(gone), at, &library)
            .unwrap();
        let mut graph = with_triggers(&graph, plugins).expect("two are missing");
        let kept = ["superchat.showing", "chat.showing", "membership.showing"];
        assert_eq!(items(graph.plugin_mut(node).unwrap()), kept);
        assert_eq!(with_triggers(&graph, plugins), None);
    }

    #[test]
    fn an_event_is_new_when_the_count_rises_and_without_a_count_when_its_showing_goes_on() {
        let feed = ChatFeed::default();
        let youtube = youtube_at(&feed, 0.0);
        let list: [&dyn Plugin; 1] = [&youtube];
        let node = new_node(youtube.description());
        let now = Plugins::new(&list).event(&node, "superchat.showing");
        let count = Some(0.0);
        assert_eq!(
            now,
            Some(EventNow {
                is_on: false,
                count
            })
        );
        assert_eq!(Plugins::none().event(&node, "superchat.showing"), None);

        let (on, off) = (true, false);
        let event = |is_on, count| EventNow { is_on, count };
        for (before, now, is_new) in [
            (event(off, Some(0.0)), event(on, Some(1.0)), true),
            (event(on, Some(1.0)), event(on, Some(2.0)), true),
            (event(on, Some(1.0)), event(on, Some(1.0)), false),
            (event(off, Some(1.0)), event(on, Some(1.0)), false),
            (event(off, Some(1.0)), event(off, Some(2.0)), false),
            (event(off, None), event(on, None), true),
            (event(on, None), event(on, None), false),
        ] {
            assert_eq!(now.is_new_since(before), is_new, "{before:?}, {now:?}");
        }
        let back = event(on, Some(2.0)).after(Some(event(on, Some(5.0))));
        assert_eq!(back.count, Some(5.0), "one counted again is not new");
    }

    #[test]
    fn only_what_lasts_and_is_on_or_off_is_a_state() {
        let weather = Weather::new();
        let of = |description: &Description| -> Vec<String> {
            let states = states(description).map(|item| state_of(description, item));
            states
                .map(|it| format!("{}/{}", it.plugin, it.state))
                .collect()
        };
        assert_eq!(of(&weather.description), ["weather/rain.on"]);
        let feed = ChatFeed::default();
        let youtube = YouTube {
            feed: &feed,
            now: 0.0,
        };
        assert_eq!(
            of(youtube.description()),
            ["youtube/connected"],
            "no Showing of an event"
        );

        let list: [&dyn Plugin; 1] = [&youtube];
        let plugins = Plugins::new(&list);
        let is_on = |plugin: &str, state: &str| {
            plugins.is_on(&PluginState {
                plugin: plugin.to_owned(),
                state: state.to_owned(),
            })
        };
        assert_eq!(is_on("youtube", "connected"), Some(false));
        assert_eq!(is_on("youtube", "chat.author"), None, "it is a text");
        assert_eq!(is_on("elite", "star_map"), None, "no such plugin");
    }
}
