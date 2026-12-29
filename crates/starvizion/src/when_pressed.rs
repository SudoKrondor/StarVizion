//! WHEN PRESSED on a Synapse (D99): one button, and what the drawing does while it is pressed. Each
//! [`Effect`] fills rows of the Synapse with the formulas a button dropped on them would get (D98), which read
//! that one button by its name, and switches on the In Synapse switches it needs. Nothing else is kept: which
//! effects are on is read back from the formulas.
//!
//! Plain data, tested without a window. The group on the node is `graph_editor/when_pressed_box.rs`.

use starvizion_model::{
    Endpoint, Engram, FIELD_COLOUR, FIELD_FILL, FIELD_OPACITY, FIELD_OUTER_GLOW, FIELD_OUTLINE_ON,
    FIELD_SCALE_X, FIELD_SCALE_Y, FIELD_VISIBLE, Graph, Item, Library, NodeId, Port, RowInput,
    Shape, Synapse, ValueInput, ValueType,
};

use crate::button_values::ButtonValues;
use crate::synapse_check::{PluggedNodes, engram_takes, suggest_name};
use crate::synapse_rows::{self, NodeOf, NodeValue, PropertyRow};

/// The name of the row the button is on, among the Synapse's rows ([`RowInput::field`]). No Engram has a
/// property called so, and formulas cannot read it.
pub const WHEN_PRESSED: &str = "WhenPressed";

/// How much larger Grow makes a drawing.
const GROWN: f64 = 1.3;

/// What a drawing can do while its button is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Effect {
    FillIn,
    ChangeColour,
    LightUp,
    Brighten,
    Grow,
    Appear,
}

/// How things are with an effect on a Synapse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Off,
    On,
    /// It cannot be turned on, and why.
    Refused(String),
}

/// What is on a row an effect fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    Free,
    /// What an effect put there.
    Effect,
    /// A Signal, a value or a formula of the user's.
    User,
}

impl Effect {
    pub const ALL: [Effect; 6] = [
        Effect::FillIn,
        Effect::ChangeColour,
        Effect::LightUp,
        Effect::Brighten,
        Effect::Grow,
        Effect::Appear,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Effect::FillIn => "Fill in",
            Effect::ChangeColour => "Change colour",
            Effect::LightUp => "Light up",
            Effect::Brighten => "Brighten",
            Effect::Grow => "Grow",
            Effect::Appear => "Appear",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            Effect::FillIn => "An outline while the button is up, filled while it is pressed",
            Effect::ChangeColour => "Another colour while the button is pressed",
            Effect::LightUp => "Glows while the button is pressed",
            Effect::Brighten => "Dim while the button is up, bright while it is pressed",
            Effect::Grow => "Larger while the button is pressed",
            Effect::Appear => "Hidden while the button is up, there while it is pressed",
        }
    }

    /// The rows it fills. Fill in also keeps the outline on, on a row it leaves alone if the user has it.
    fn fields(self) -> &'static [&'static str] {
        match self {
            Effect::FillIn => &[FIELD_FILL],
            Effect::ChangeColour => &[FIELD_COLOUR],
            Effect::LightUp => &[FIELD_OUTER_GLOW],
            Effect::Brighten => &[FIELD_OPACITY],
            Effect::Grow => &[FIELD_SCALE_X, FIELD_SCALE_Y],
            Effect::Appear => &[FIELD_VISIBLE],
        }
    }

    /// The node whose properties those are; `None` for the Engrams.
    pub fn node(self) -> Option<NodeOf> {
        match self {
            Effect::LightUp | Effect::Brighten => Some(NodeOf::Glia),
            Effect::Grow => Some(NodeOf::Kinesis),
            Effect::FillIn | Effect::ChangeColour | Effect::Appear => None,
        }
    }

    /// Whether it shows on `engram`.
    fn shows_on(self, engram: &Engram) -> bool {
        self != Effect::FillIn || engram.has_inside()
    }
}

/// The input of the button on WHEN PRESSED.
pub fn button_on(synapse: &Synapse) -> Option<&ValueInput> {
    let row = synapse.slots.row(WHEN_PRESSED).next()?;
    let mut inputs = synapse.inputs().iter();
    inputs.find(|input| input.id() == row.input)
}

/// Whether what the row driving `field` of `synapse` has is what an effect put there.
pub fn is_filled(synapse: &Synapse, field: &str) -> bool {
    use_of(synapse, field) == Use::Effect
}

fn use_of(synapse: &Synapse, field: &str) -> Use {
    if synapse.slots.row(field).next().is_some() {
        return Use::User;
    }
    let Some(formula) = synapse.slots.formula(field) else {
        return Use::Free;
    };
    match button_on(synapse) {
        Some(button) if is_effects(&button.name, field, formula) => Use::Effect,
        _ => Use::User,
    }
}

/// Whether `formula` is one an effect gives the row driving `field` for the button called `name`, also with
/// other values in it.
fn is_effects(name: &str, field: &str, formula: &str) -> bool {
    match field {
        FIELD_FILL | FIELD_VISIBLE => formula == name,
        FIELD_OUTLINE_ON => formula == always_on(name),
        FIELD_COLOUR | FIELD_OUTER_GLOW | FIELD_OPACITY | FIELD_SCALE_X | FIELD_SCALE_Y => {
            ButtonValues::in_formula(name, field, formula).is_some()
        }
        _ => false,
    }
}

/// What keeps an outline on for Fill in.
// WHY: a plain `true` could be the user's own, and then Fill in would take that off with it.
fn always_on(name: &str) -> String {
    format!("{name} ? true : true")
}

/// How things are with `effect` on `synapse`, which `engrams` reach and `plugged` is on.
pub fn state(
    synapse: &Synapse,
    engrams: &[&Engram],
    plugged: PluggedNodes,
    effect: Effect,
) -> State {
    let has_row = |field: &str| {
        let mut engrams = engrams.iter();
        engrams.any(|engram| engram_takes(field, engram, plugged))
    };
    let mut fields = effect.fields().iter();
    if fields.any(|field| is_filled(synapse, field) && has_row(field)) {
        return State::On;
    }
    match refusal(synapse, engrams, effect) {
        Some(reason) => State::Refused(reason),
        None => State::Off,
    }
}

/// Why `effect` cannot be turned on, if it cannot.
fn refusal(synapse: &Synapse, engrams: &[&Engram], effect: Effect) -> Option<String> {
    let mut fields = effect.fields().iter();
    if let Some(field) = fields.find(|field| use_of(synapse, field) == Use::User) {
        return Some(format!(
            "{} has a Signal, a value or a formula already, which stays as it is",
            synapse_rows::label(field)
        ));
    }
    let shows = engrams.iter().any(|engram| effect.shows_on(engram));
    (!shows).then(|| "This shape is only a line, with no inside to fill".to_owned())
}

/// What goes on by itself with a button just plugged in, so that it is seen to work: Fill in, or Light up on
/// what has no inside. `None` if an effect is on already, or neither can be.
pub fn first_effect(graph: &Graph, library: &Library, node: NodeId) -> Option<Effect> {
    let synapse = synapse_rows::synapse_at(graph, library, node).ok()?;
    let engrams = synapse_rows::engrams_reaching(graph, node, library);
    let plugged = synapse_rows::plugged_on(graph, node, library);
    let state = |effect| state(&synapse, &engrams, plugged, effect);
    if Effect::ALL
        .into_iter()
        .any(|effect| state(effect) == State::On)
    {
        return None;
    }
    [Effect::FillIn, Effect::LightUp]
        .into_iter()
        .find(|&effect| state(effect) == State::Off)
}

/// Plugs the button at `from`, called `label`, onto WHEN PRESSED of the Synapse at `node`. One whose source has
/// gone gives its place, and its effects, to the new one. Returns the Synapse, already in the library.
///
/// # Errors
///
/// Why it was refused; nothing is changed. It is no button, there is one already, or nothing is drawn yet.
pub fn plug(
    graph: &mut Graph,
    library: &mut Library,
    node: NodeId,
    (from, label): (Endpoint, &str),
) -> Result<Synapse, String> {
    let before = synapse_rows::synapse_at(graph, library, node)?;
    if synapse_rows::value_type_at(graph, library, from)? != ValueType::Boolean {
        return Err(
            "WHEN PRESSED takes a button. An axis goes onto the row it moves, such as Position X, \
             Rotation or Width"
                .to_owned(),
        );
    }
    if synapse_rows::engrams_reaching(graph, node, library).is_empty() {
        return Err("drop an Engram on it first, then the button".to_owned());
    }
    let end = |input| Endpoint {
        node,
        port: Port::Pin(input),
    };
    let mut synapse = before.clone();
    let input = match button_on(&before) {
        Some(button) if graph.wires().iter().any(|wire| wire.to == end(button.id())) => {
            return Err(format!(
                "{} is on WHEN PRESSED already: drop {label} on its name to put it in its place",
                button.name
            ));
        }
        Some(button) => button.id(),
        None => {
            let input = synapse.add_input(&suggest_name(label, &before), ValueType::Boolean);
            synapse.slots.rows.push(RowInput {
                field: WHEN_PRESSED.to_owned(),
                input,
                inverted: false,
            });
            input
        }
    };
    library.insert_synapse(synapse.clone());
    if let Err(error) = graph.connect(from, end(input), library) {
        library.insert_synapse(before);
        return Err(error.to_string());
    }
    Ok(synapse)
}

/// Turns `effect` on for the button of the Synapse at `node`: switches on what it needs In Synapse, and fills its
/// rows. Returns everything changed, each once and already in the library.
///
/// # Errors
///
/// Why it cannot be; nothing is changed. There is no button, the user has something on its rows, nothing it
/// shows on is plugged in, or the Synapse lacks its [`Effect::node`].
pub fn turn_on(
    graph: &Graph,
    library: &mut Library,
    node: NodeId,
    effect: Effect,
) -> Result<Vec<Item>, String> {
    let mut synapse = synapse_rows::synapse_at(graph, library, node)?;
    let Some(button) = button_on(&synapse).map(|button| button.name.clone()) else {
        return Err("drop a button on WHEN PRESSED first".to_owned());
    };
    let engrams = synapse_rows::engrams_reaching(graph, node, library);
    if let Some(reason) = refusal(&synapse, &engrams, effect) {
        return Err(reason);
    }
    let mut items = switch_on(graph, library, node, effect)?;
    let rows = synapse_rows::rows_at(graph, library, node, &synapse);
    for row in &rows {
        if effect.fields().contains(&row.field.as_str())
            && let Some(formula) = formula(row, &button, effect)
        {
            synapse.slots.set_formula(&row.field, Some(&formula));
        }
    }
    let outline_is_free = use_of(&synapse, FIELD_OUTLINE_ON) == Use::Free;
    if effect == Effect::FillIn && outline_is_free && lacks_outline(graph, library, node) {
        (synapse.slots).set_formula(FIELD_OUTLINE_ON, Some(&always_on(&button)));
    }
    library.insert_synapse(synapse.clone());
    items.push(Item::Synapse(synapse));
    Ok(items)
}

/// What `effect` puts on `row` for the button called `name`: what the button would get dropped there (D98), and for
/// Grow so many times what the row has.
fn formula(row: &PropertyRow, name: &str, effect: Effect) -> Option<String> {
    if row.value_type == ValueType::Boolean {
        return Some(name.to_owned());
    }
    let mut values = row.starting_values()?;
    if let (Effect::Grow, Some(NodeValue::Number(now)), Some(numbers)) =
        (effect, row.now, &row.numbers)
    {
        let grown = numbers.fitted(now * GROWN);
        if grown != now {
            values.pressed = Some(NodeValue::Number(grown));
        }
    }
    Some(values.formula(name, &row.field))
}

/// Whether an Engram that Fill in changes has no outline on its node, so nothing of it would be seen while the
/// button is up. A Path is drawn as a line anyway.
fn lacks_outline(graph: &Graph, library: &Library, node: NodeId) -> bool {
    let engrams = synapse_rows::engrams_reaching(graph, node, library);
    engrams.into_iter().any(needs_outline)
}

fn needs_outline(engram: &Engram) -> bool {
    let is_line_anyway = matches!(engram.shape(), Shape::Path(_));
    engram.has_inside() && !is_line_anyway && !engram.look.outline && engram.in_synapse(FIELD_FILL)
}

/// Switches on In Synapse what `effect` drives on the Synapse at `node`. Returns what changed, already in the
/// library.
fn switch_on(
    graph: &Graph,
    library: &mut Library,
    node: NodeId,
    effect: Effect,
) -> Result<Vec<Item>, String> {
    let fields = effect.fields();
    match effect.node() {
        None => Ok(switch_engrams_on(graph, library, node, effect)),
        Some(NodeOf::Glia) => {
            let glia = synapse_rows::glia_on(graph, node, library);
            let before = glia.ok_or("it needs a Glia on the Synapse")?;
            let mut glia = before.clone();
            for field in fields {
                glia.set_in_synapse(field, true);
            }
            if glia == *before {
                return Ok(Vec::new());
            }
            library.insert_glia(glia.clone());
            Ok(vec![Item::Glia(glia)])
        }
        Some(NodeOf::Kinesis) => {
            let kinesis = synapse_rows::kinesis_on(graph, node, library);
            let before = kinesis.ok_or("it needs a Kinesis on the Synapse")?;
            let mut kinesis = before.clone();
            for field in fields {
                kinesis.set_in_synapse(field, true);
            }
            if kinesis == *before {
                return Ok(Vec::new());
            }
            library.insert_kinesis(kinesis.clone());
            Ok(vec![Item::Kinesis(kinesis)])
        }
    }
}

/// The same on the Engrams reaching the Synapse at `node`. Where some of them have the switch on, the user has picked
/// which, and the others stay as they are.
fn switch_engrams_on(
    graph: &Graph,
    library: &mut Library,
    node: NodeId,
    effect: Effect,
) -> Vec<Item> {
    let engrams = synapse_rows::engrams_reaching(graph, node, library);
    let shown: Vec<&Engram> = (engrams.into_iter())
        .filter(|engram| effect.shows_on(engram))
        .collect();
    let mut changed: Vec<Engram> = shown.iter().map(|&engram| engram.clone()).collect();
    for field in effect.fields() {
        if !shown.iter().any(|engram| engram.in_synapse(field)) {
            for engram in &mut changed {
                engram.set_in_synapse(field, true);
            }
        }
    }
    if effect == Effect::FillIn {
        for engram in changed.iter_mut().filter(|engram| needs_outline(engram)) {
            engram.set_in_synapse(FIELD_OUTLINE_ON, true);
        }
    }
    let is_new = |engram: &Engram| shown.iter().all(|&before| before != engram);
    let changed: Vec<Engram> = changed.into_iter().filter(is_new).collect();
    let items = changed.iter().cloned().map(Item::Engram).collect();
    for engram in changed {
        library.insert_engram(engram);
    }
    items
}

/// Takes `effect` off `synapse`: its rows are empty again. What it switched on stays on.
pub fn turn_off(synapse: &mut Synapse, effect: Effect) {
    let outline = (effect == Effect::FillIn).then_some(&FIELD_OUTLINE_ON);
    for field in effect.fields().iter().chain(outline) {
        if is_filled(synapse, field) {
            synapse.slots.set_formula(field, None);
        }
    }
}

/// Takes every effect off `synapse`.
pub fn turn_all_off(synapse: &mut Synapse) {
    for effect in Effect::ALL {
        turn_off(synapse, effect);
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU16;

    use starvizion_model::{
        DeviceIdentity, DeviceNode, Glia, GraphPosition, Kinesis, Look, NodeKind, Preset, Rgba,
        SignalKind,
    };

    use super::*;
    use crate::synapse_rows::{engrams_reaching, plug_row, plugged_on, property_rows};

    /// A Synapse with Engrams, a Glia and a Kinesis plugged in, every In Synapse switch off, and a stick with an
    /// axis and two buttons.
    struct Bench {
        graph: Graph,
        library: Library,
        synapse: NodeId,
        stick: NodeId,
    }

    fn add(graph: &mut Graph, library: &Library, kind: NodeKind) -> NodeId {
        let at = GraphPosition::default();
        graph.add_node(kind, at, library).unwrap()
    }

    fn fixed(node: NodeId) -> Endpoint {
        Endpoint {
            node,
            port: Port::Fixed,
        }
    }

    impl Bench {
        fn new(presets: &[&str]) -> Bench {
            let (mut graph, mut library) = (Graph::default(), Library::default());
            let mut synapse = Synapse::new("Key");
            let objects: Vec<_> = presets.iter().map(|_| synapse.add_object()).collect();
            let kind = NodeKind::Synapse(synapse.id());
            library.insert_synapse(synapse);
            let node = add(&mut graph, &library, kind);
            for (preset, object) in presets.iter().zip(objects) {
                let look = Look::solid(Rgba::WHITE);
                let engram = Engram::new(preset, Preset::named(preset).unwrap(), look);
                let kind = NodeKind::Engram(engram.id());
                library.insert_engram(engram);
                let from = add(&mut graph, &library, kind);
                let port = Port::Pin(object);
                let to = Endpoint { node, port };
                graph.connect(fixed(from), to, &library).unwrap();
            }
            let (glia, mut kinesis) = (Glia::new("Shine"), Kinesis::new("Move"));
            kinesis.scale_y = 2.0;
            let kinds = [
                (NodeKind::Glia(glia.id()), Port::Glia),
                (NodeKind::Kinesis(kinesis.id()), Port::Kinesis),
            ];
            library.insert_glia(glia);
            library.insert_kinesis(kinesis);
            for (kind, port) in kinds {
                let from = add(&mut graph, &library, kind);
                let to = Endpoint { node, port };
                graph.connect(fixed(from), to, &library).unwrap();
            }
            let device = DeviceIdentity::new(0x231d, 0x0200, None, "a");
            let stick = NodeKind::Device(DeviceNode::new(device, "Stick", 1, 2));
            let stick = add(&mut graph, &library, stick);
            Bench {
                graph,
                library,
                synapse: node,
                stick,
            }
        }

        fn with_button(presets: &[&str]) -> Bench {
            let mut bench = Bench::new(presets);
            bench.plug(SignalKind::Button, 1, "Fire").unwrap();
            bench
        }

        fn signal(&self, kind: SignalKind, number: u16) -> Endpoint {
            let number = NonZeroU16::new(number).unwrap();
            Endpoint {
                node: self.stick,
                port: Port::Signal(kind, number),
            }
        }

        fn plug(&mut self, kind: SignalKind, number: u16, label: &str) -> Result<Synapse, String> {
            let from = self.signal(kind, number);
            let (graph, library) = (&mut self.graph, &mut self.library);
            plug(graph, library, self.synapse, (from, label))
        }

        fn plug_on_row(&mut self, field: &str, number: u16) -> Result<Synapse, String> {
            let from = self.signal(SignalKind::Button, number);
            let (graph, library) = (&mut self.graph, &mut self.library);
            plug_row(graph, library, (self.synapse, field), from, "Trigger")
        }

        fn on(&mut self, effect: Effect) -> Result<Vec<Item>, String> {
            turn_on(&self.graph, &mut self.library, self.synapse, effect)
        }

        fn edit(&mut self, edit: impl FnOnce(&mut Synapse)) {
            let mut synapse = self.synapse();
            edit(&mut synapse);
            self.library.insert_synapse(synapse);
        }

        fn off(&mut self, effect: Effect) {
            self.edit(|synapse| turn_off(synapse, effect));
        }

        fn synapse(&self) -> Synapse {
            synapse_rows::synapse_at(&self.graph, &self.library, self.synapse).unwrap()
        }

        fn formula(&self, field: &str) -> Option<String> {
            self.synapse().slots.formula(field).map(str::to_owned)
        }

        fn state(&self, effect: Effect) -> State {
            let engrams = engrams_reaching(&self.graph, self.synapse, &self.library);
            let plugged = plugged_on(&self.graph, self.synapse, &self.library);
            state(&self.synapse(), &engrams, plugged, effect)
        }

        fn rows(&self) -> Vec<PropertyRow> {
            let engrams = engrams_reaching(&self.graph, self.synapse, &self.library);
            let plugged = plugged_on(&self.graph, self.synapse, &self.library);
            property_rows(&self.synapse(), &engrams, plugged)
        }

        fn first(&self) -> Option<Effect> {
            first_effect(&self.graph, &self.library, self.synapse)
        }

        fn engram(&self, at: usize) -> Engram {
            engrams_reaching(&self.graph, self.synapse, &self.library)[at].clone()
        }

        /// What the graph does after every edit.
        fn drop_rows(&mut self) {
            synapse_rows::drop_rows_without_engram(&mut self.graph, &mut self.library);
        }

        fn wires_from_the_stick(&self) -> usize {
            let wires = self.graph.wires().iter();
            wires.filter(|wire| wire.from.node == self.stick).count()
        }

        fn unplug(&mut self) {
            let button = button_on(&self.synapse()).unwrap().id();
            let (graph, library) = (&mut self.graph, &mut self.library);
            synapse_rows::unplug_signal(graph, library, self.synapse, button).unwrap();
        }
    }

    #[test]
    fn each_effect_fills_its_rows_and_empties_them_again() {
        for (effect, filled) in [
            (
                Effect::FillIn,
                &[("Fill", "Fire"), ("OutlineOn", "Fire ? true : true")][..],
            ),
            (
                Effect::ChangeColour,
                &[("Colour", "Fire ? #FF0000FF : engram.Colour")],
            ),
            (
                Effect::LightUp,
                &[("OuterGlow", "Fire ? 1 : glia.OuterGlow")],
            ),
            (Effect::Brighten, &[("Opacity", "Fire ? 1 : 0.35")]),
            (
                Effect::Grow,
                &[
                    ("ScaleX", "Fire ? 1.3 : kinesis.ScaleX"),
                    ("ScaleY", "Fire ? 2.6 : kinesis.ScaleY"),
                ],
            ),
            (Effect::Appear, &[("Visible", "Fire")]),
        ] {
            let mut bench = Bench::with_button(&["Circle"]);
            let empty = bench.synapse();
            for _ in 0..2 {
                assert_eq!(bench.state(effect), State::Off, "{effect:?}");
                bench.on(effect).unwrap();
                bench.drop_rows();
                assert_eq!(bench.state(effect), State::On, "{effect:?}");
                for &(field, formula) in filled {
                    assert_eq!(bench.formula(field).as_deref(), Some(formula));
                }
                let rows = bench.rows();
                let rows: Vec<&PropertyRow> = rows.iter().filter(|row| row.when_pressed).collect();
                assert_eq!(rows.len(), filled.len(), "{effect:?}");
                assert!(rows.iter().all(|row| row.signals.is_empty() && !row.typed));
                bench.off(effect);
                assert_eq!(bench.synapse(), empty, "{effect:?}");
            }
        }
    }

    #[test]
    fn five_effects_read_one_wire_and_its_close_takes_them_all_off() {
        let mut bench = Bench::with_button(&["Circle"]);
        for effect in Effect::ALL {
            bench.on(effect).unwrap();
        }
        bench.drop_rows();
        assert!(
            Effect::ALL
                .iter()
                .all(|&effect| bench.state(effect) == State::On)
        );
        assert_eq!(bench.wires_from_the_stick(), 1);
        assert_eq!(bench.synapse().inputs().len(), 1);
        bench.unplug();
        assert_eq!(bench.wires_from_the_stick(), 0);
        assert!(bench.synapse().inputs().is_empty());
        assert!(!bench.rows().iter().any(PropertyRow::in_use));
    }

    #[test]
    fn a_formula_of_the_users_keeps_the_button_when_it_leaves_when_pressed() {
        let mut bench = Bench::with_button(&["Circle"]);
        bench.on(Effect::FillIn).unwrap();
        let mut circle = bench.engram(0);
        circle.set_in_synapse("Width", true);
        bench.library.insert_engram(circle);
        bench.edit(|synapse| synapse.slots.set_formula("Width", Some("Fire ? 9 : 4 + 1")));
        bench.unplug();
        let rows = bench.rows();
        let row = |field: &str| rows.iter().find(|row| row.field == field).unwrap();
        assert_eq!(row("Width").signals.len(), 1);
        assert!(!row("Fill").in_use());
    }

    #[test]
    fn what_the_user_has_on_a_row_is_never_written_over() {
        let mut bench = Bench::with_button(&["Circle"]);
        bench.on(Effect::Grow).unwrap();
        bench.off(Effect::Grow);
        bench.edit(|synapse| synapse.slots.set_formula("ScaleY", Some("3")));
        let before = bench.synapse();
        assert!(
            matches!(bench.state(Effect::Grow), State::Refused(why) if why.contains("Scale Y"))
        );
        assert!(bench.on(Effect::Grow).is_err());
        assert_eq!(bench.synapse(), before);

        bench.on(Effect::FillIn).unwrap();
        bench.off(Effect::FillIn);
        bench.edit(|synapse| synapse.slots.set_formula("OutlineOn", Some("true")));
        bench.on(Effect::FillIn).unwrap();
        bench.off(Effect::FillIn);
        assert_eq!(bench.formula("OutlineOn").as_deref(), Some("true"));
    }

    #[test]
    fn a_button_dropped_on_a_row_an_effect_fills_is_refused() {
        let mut bench = Bench::with_button(&["Circle"]);
        bench.on(Effect::FillIn).unwrap();
        let before = bench.synapse();
        assert!(bench.plug_on_row("Fill", 2).is_err());
        assert_eq!(bench.synapse(), before);
        bench.off(Effect::FillIn);
        bench.plug_on_row("Fill", 2).unwrap();
        assert!(matches!(bench.state(Effect::FillIn), State::Refused(_)));
    }

    #[test]
    fn fill_in_draws_an_outline_in_this_synapse_only_and_only_where_there_is_none() {
        let mut bench = Bench::with_button(&["Circle"]);
        bench.on(Effect::FillIn).unwrap();
        assert!(!bench.engram(0).look.outline, "its node stays as it is");

        let mut bench = Bench::with_button(&["Circle"]);
        let mut circle = bench.engram(0);
        circle.look.outline = true;
        bench.library.insert_engram(circle);
        bench.on(Effect::FillIn).unwrap();
        assert_eq!(bench.formula("OutlineOn"), None);
    }

    #[test]
    fn a_shape_without_an_inside_lights_up_and_cannot_be_filled() {
        let mut bench = Bench::with_button(&["Line"]);
        assert!(matches!(bench.state(Effect::FillIn), State::Refused(_)));
        assert_eq!(bench.first(), Some(Effect::LightUp));
        bench.on(Effect::LightUp).unwrap();
        assert_eq!(bench.first(), None, "an effect is on");

        let bench = Bench::with_button(&["Line", "Circle"]);
        assert_eq!(bench.first(), Some(Effect::FillIn));
    }

    #[test]
    fn only_shapes_with_an_inside_get_fill_switched_on_and_a_choice_of_the_users_stays() {
        let mut bench = Bench::with_button(&["Line", "Circle", "Square"]);
        bench.on(Effect::FillIn).unwrap();
        let has = |bench: &Bench| [0, 1, 2].map(|at| bench.engram(at).in_synapse("Fill"));
        assert_eq!(has(&bench), [false, true, true]);

        let mut bench = Bench::with_button(&["Line", "Circle", "Square"]);
        let mut circle = bench.engram(1);
        circle.set_in_synapse("Fill", true);
        bench.library.insert_engram(circle);
        bench.on(Effect::FillIn).unwrap();
        assert_eq!(has(&bench), [false, true, false]);
    }

    #[test]
    fn only_one_button_goes_on_it_and_no_axis() {
        let mut bench = Bench::new(&["Circle"]);
        let before = bench.synapse();
        let refused = bench.plug(SignalKind::Axis, 1, "Roll").unwrap_err();
        assert!(refused.contains("Position X"), "{refused}");
        assert_eq!(bench.synapse(), before);
        bench.plug(SignalKind::Button, 1, "Fire").unwrap();
        let before = bench.synapse();
        assert!(bench.plug(SignalKind::Button, 2, "Trigger").is_err());
        assert_eq!(bench.synapse(), before);
        assert_eq!(bench.wires_from_the_stick(), 1);

        let mut bare = Bench::new(&[]);
        assert!(bare.plug(SignalKind::Button, 1, "Fire").is_err());
        assert_eq!(bare.wires_from_the_stick(), 0);
    }

    #[test]
    fn a_new_button_takes_the_place_of_one_whose_source_is_gone_with_its_effects() {
        let mut bench = Bench::with_button(&["Circle"]);
        bench.on(Effect::LightUp).unwrap();
        bench.graph.remove_node(bench.stick).unwrap();
        let device = DeviceIdentity::new(0x231d, 0x0201, None, "b");
        let stick = NodeKind::Device(DeviceNode::new(device, "Pad", 0, 1));
        bench.stick = add(&mut bench.graph, &bench.library, stick);
        assert_eq!(bench.state(Effect::LightUp), State::On);
        bench.plug(SignalKind::Button, 1, "A").unwrap();
        assert_eq!(bench.synapse().inputs().len(), 1);
        assert_eq!(bench.state(Effect::LightUp), State::On);
        assert_eq!(bench.first(), None);
    }

    #[test]
    fn the_values_of_an_effect_can_be_changed_and_it_stays_on() {
        let mut bench = Bench::with_button(&["Circle"]);
        bench.on(Effect::Brighten).unwrap();
        let rows = bench.rows();
        let row = rows.iter().find(|row| row.field == "Opacity").unwrap();
        let mut values = row.values.unwrap();
        values.released = Some(NodeValue::Number(0.1));
        bench.edit(|synapse| synapse_rows::set_values(synapse, row, values));
        assert_eq!(bench.formula("Opacity").as_deref(), Some("Fire ? 1 : 0.1"));
        assert_eq!(bench.state(Effect::Brighten), State::On);
    }

    #[test]
    fn the_button_and_its_effects_go_with_the_last_engram() {
        let mut bench = Bench::with_button(&["Circle"]);
        bench.on(Effect::LightUp).unwrap();
        bench.drop_rows();
        assert!(button_on(&bench.synapse()).is_some());
        let object = bench.synapse().objects()[0];
        bench.graph.disconnect(Endpoint {
            node: bench.synapse,
            port: Port::Pin(object),
        });
        bench.drop_rows();
        assert_eq!(bench.formula("OuterGlow"), None);
        assert!(bench.synapse().inputs().is_empty());
        assert_eq!(bench.wires_from_the_stick(), 0);
    }

    #[test]
    fn saved_to_the_library_a_synapse_leaves_the_button_and_its_effects_behind() {
        let mut bench = Bench::with_button(&["Circle"]);
        bench.on(Effect::FillIn).unwrap();
        let alone = synapse_rows::without_what_is_plugged_in(&bench.synapse());
        assert!(alone.inputs().is_empty() && alone.slots.rows.is_empty());
        assert_eq!(alone.slots.formula("Fill"), None);
        assert_eq!(alone.slots.formula("OutlineOn"), None);
    }
}
