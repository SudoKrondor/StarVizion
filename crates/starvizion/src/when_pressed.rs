//! WHEN PRESSED on a Synapse (D99): a button, and what the drawing does while it is pressed. Each
//! [`Effect`] fills rows of the Synapse with the formulas a button dropped on them would get (D98), which read
//! that one button by its name, and switches on the In Synapse switches it needs. Nothing else is kept: which
//! effects are on is read back from the formulas.
//!
//! With several buttons the Synapse draws a copy for each (D100), and the effects read `Pressed`, which is each
//! copy's own button. What that takes in the Multiplier box is in `many_buttons.rs`.
//!
//! Plain data, tested without a window. The group on the node is `graph_editor/when_pressed_box.rs`.

use starvizion_model::{
    Endpoint, Engram, EngramId, FIELD_COLOUR, FIELD_FILL, FIELD_OPACITY, FIELD_OUTER_GLOW,
    FIELD_OUTLINE_ON, FIELD_SCALE_X, FIELD_SCALE_Y, FIELD_VISIBLE, Graph, Item, Library, NodeId,
    Port, RowInput, Shape, Synapse, ValueInput, ValueType, WindowSize,
};
use starvizion_starcalc::{self as starcalc, PRESSED};

use crate::button_values::ButtonValues;
use crate::many_buttons;
use crate::multiplier;
use crate::plugins;
use crate::synapse_area::Sizes;
use crate::synapse_check::{PluggedNodes, engram_takes};
use crate::synapse_rows::{self, NodeOf, NodeValue, PropertyRow};

/// The name of the row the buttons are on, among the Synapse's rows ([`RowInput::field`]). No Engram has a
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
        engram.is_drawn() && (self != Effect::FillIn || engram.has_inside())
    }
}

/// The inputs of the buttons on WHEN PRESSED, one for each copy.
pub fn buttons_on(synapse: &Synapse) -> impl Iterator<Item = &ValueInput> {
    let rows = synapse.slots.row(WHEN_PRESSED);
    rows.filter_map(|row| {
        let mut inputs = synapse.inputs().iter();
        inputs.find(|input| input.id() == row.input)
    })
}

/// What the effects of `synapse` read: its one button by name, or [`PRESSED`]. `None` without a button.
fn read_as(synapse: &Synapse) -> Option<&str> {
    let mut buttons = buttons_on(synapse);
    let first = buttons.next()?;
    let has_copies = buttons.next().is_some() || many_buttons::is_picking(synapse);
    Some(if has_copies { PRESSED } else { &first.name })
}

/// What the formula an effect put on the row driving `field` reads: [`PRESSED`] or its button. `None` if none did.
pub fn read_by<'a>(synapse: &'a Synapse, field: &str) -> Option<&'a str> {
    let formula = synapse.slots.formula(field)?;
    let first = buttons_on(synapse).next()?;
    let mut names = [PRESSED, first.name.as_str()].into_iter();
    names.find(|name| is_effects(name, field, formula))
}

/// Whether what the row driving `field` of `synapse` has is what an effect put there.
pub fn is_filled(synapse: &Synapse, field: &str) -> bool {
    use_of(synapse, field) == Use::Effect
}

fn use_of(synapse: &Synapse, field: &str) -> Use {
    if synapse.slots.row(field).next().is_some() {
        return Use::User;
    }
    if synapse.slots.formula(field).is_none() {
        return Use::Free;
    }
    match read_by(synapse, field) {
        Some(_) => Use::Effect,
        None => Use::User,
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
    if !engrams.iter().any(|engram| engram.is_drawn()) {
        return Some("There is only a sound here, and nothing to see".to_owned());
    }
    let shows = engrams.iter().any(|engram| effect.shows_on(engram));
    (!shows).then(|| "This shape is only a line, with no inside to fill".to_owned())
}

/// What goes on by itself with a button just plugged in, so that it is seen to work: Fill in, or Light up on
/// what has no inside. With a trigger it is Appear: what an event starts is not there before it (ours, D104).
/// `None` if an effect is on already, or none of them can be.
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
    let first: &[Effect] = if has_trigger(graph, &synapse, node) {
        &[Effect::Appear, Effect::FillIn, Effect::LightUp]
    } else {
        &[Effect::FillIn, Effect::LightUp]
    };
    first
        .iter()
        .copied()
        .find(|&effect| state(effect) == State::Off)
}

/// Whether one of the buttons on WHEN PRESSED of `synapse`, at `node`, is a plugin's trigger.
fn has_trigger(graph: &Graph, synapse: &Synapse, node: NodeId) -> bool {
    sources(graph, synapse, node).any(|from| graph.trigger_at(from).is_some())
}

/// What is wired into the buttons on WHEN PRESSED of `synapse`, at `node`.
fn sources<'a>(
    graph: &'a Graph,
    synapse: &'a Synapse,
    node: NodeId,
) -> impl Iterator<Item = Endpoint> + 'a {
    buttons_on(synapse).filter_map(move |button| {
        let port = Port::Pin(button.id());
        let to = Endpoint { node, port };
        let mut wires = graph.wires().iter();
        Some(wires.find(|wire| wire.to == to)?.from)
    })
}

/// The names of the Audios among `engrams`, which reach `synapse` at `node`, if they stay silent: there are only a
/// controller's buttons on WHEN PRESSED, and only a plugin's event plays a sound (D105).
pub fn silent_sounds(
    graph: &Graph,
    (node, synapse): (NodeId, &Synapse),
    engrams: &[&Engram],
) -> Option<String> {
    sources(graph, synapse, node).next()?;
    let sounds = engrams.iter().filter(|engram| !engram.is_drawn());
    let names: Vec<&str> = sounds.map(|engram| engram.name.as_str()).collect();
    let is_silent = !names.is_empty() && !has_trigger(graph, synapse, node);
    is_silent.then(|| names.join(", "))
}

/// Plugs `buttons`, each with its name, onto WHEN PRESSED of the Synapse at `node`, beside those that are there. One
/// whose source has gone gives its place, and its effects, to a new one. With more than one the Synapse draws a copy
/// for each, in a ring that fits it in a window of `size` (D100). Returns the Synapse, already in the library.
///
/// # Errors
///
/// Why it was refused; nothing is changed. One is no button, they are all there already, nothing is drawn yet, or
/// what is drawn cannot be copied ([`many_buttons::write`]).
pub fn plug(
    graph: &mut Graph,
    library: &mut Library,
    node: NodeId,
    buttons: &[(Endpoint, String)],
    size: WindowSize,
) -> Result<Synapse, String> {
    let before = synapse_rows::synapse_at(graph, library, node)?;
    for (from, _) in buttons {
        if synapse_rows::value_type_at(graph, library, *from)? != ValueType::Boolean {
            return Err(
                "WHEN PRESSED takes a button or a trigger. An axis goes on \"drop here to attach\", or onto a \
                 row such as Position X"
                    .to_owned(),
            );
        }
    }
    if synapse_rows::engrams_reaching(graph, node, library).is_empty() {
        return Err("drop an Engram on it first, then the button".to_owned());
    }
    let end = |input| Endpoint {
        node,
        port: Port::Pin(input),
    };
    let wired_from = |input| {
        let mut wires = graph.wires().iter();
        let wire = wires.find(|wire| wire.to == end(input));
        wire.map(|wire| wire.from)
    };
    let (sourceless, wired): (Vec<_>, Vec<_>) = buttons_on(&before)
        .map(|button| (button.id(), wired_from(button.id())))
        .partition(|(_, from)| from.is_none());
    let is_on_it = |from: Endpoint| wired.iter().any(|(_, on_it)| *on_it == Some(from));
    let new = buttons.iter().filter(|(from, _)| !is_on_it(*from));
    let new: Vec<&(Endpoint, String)> = new.collect();
    if new.is_empty() {
        return Err(match buttons {
            [(_, label)] => format!("{label} is on WHEN PRESSED already"),
            _ => "these buttons are all on WHEN PRESSED already".to_owned(),
        });
    }
    let mut synapse = before.clone();
    let mut free = sourceless.into_iter().map(|(input, _)| input);
    let mut wires = Vec::with_capacity(new.len());
    for (from, label) in new {
        let input = free.next().unwrap_or_else(|| {
            let name = plugins::input_name(graph, (node, &synapse), *from, label);
            let input = synapse.add_input(&name, ValueType::Boolean);
            synapse.slots.rows.push(RowInput {
                field: WHEN_PRESSED.to_owned(),
                input,
                inverted: false,
            });
            input
        });
        wires.push((*from, end(input)));
    }
    let is_seen = synapse_rows::engrams_reaching(graph, node, library)
        .iter()
        .any(|engram| engram.is_drawn());
    // WHY: each of several triggers plays a sound without a copy of it.
    if is_seen && read_as(&synapse) == Some(PRESSED) {
        let straight = multiplier::straight_engrams(graph, node, library);
        draw_for_each(&mut synapse, &straight, size)?;
    }
    library.insert_synapse(synapse.clone());
    let unwired = graph.clone();
    for (from, to) in wires {
        if let Err(error) = graph.connect(from, to, library) {
            *graph = unwired;
            library.insert_synapse(before);
            return Err(error.to_string());
        }
    }
    Ok(synapse)
}

/// Makes the Synapse at `node`, in a window of `size`, draw a copy for each of its buttons if it does not yet: they
/// were all plugged in while there was only a sound on it. Returns it if it changed, already in the library.
///
/// # Errors
///
/// Why it cannot ([`many_buttons::write`]); nothing is changed.
pub fn copy_for_buttons(
    graph: &Graph,
    library: &mut Library,
    node: NodeId,
    size: WindowSize,
) -> Result<Option<Synapse>, String> {
    let mut synapse = synapse_rows::synapse_at(graph, library, node)?;
    let engrams = synapse_rows::engrams_reaching(graph, node, library);
    let is_seen = engrams.iter().any(|engram| engram.is_drawn());
    let lacks_them = read_as(&synapse) == Some(PRESSED) && !many_buttons::is_picking(&synapse);
    if !is_seen || !lacks_them {
        return Ok(None);
    }
    let straight = multiplier::straight_engrams(graph, node, library);
    draw_for_each(&mut synapse, &straight, size)?;
    library.insert_synapse(synapse.clone());
    Ok(Some(synapse))
}

/// Makes `synapse`, with `straight` plugged straight in, draw a copy for each of its buttons, whose own button the
/// effects follow.
fn draw_for_each(
    synapse: &mut Synapse,
    straight: &[&Engram],
    size: WindowSize,
) -> Result<(), String> {
    let names: Vec<String> = buttons_on(synapse)
        .map(|button| button.name.clone())
        .collect();
    let called: Vec<&str> = names.iter().map(String::as_str).collect();
    let sizes = Sizes::of(synapse, size, None);
    many_buttons::write(synapse, &called, straight, sizes)?;
    let fields = Effect::ALL.iter().flat_map(|effect| effect.fields());
    for field in fields.chain([&FIELD_OUTLINE_ON]) {
        if read_by(synapse, field) == Some(&names[0])
            && let Some(formula) = synapse.slots.formula(field)
        {
            let formula = starcalc::rename_names(formula, &[(&names[0], PRESSED)]);
            synapse.slots.set_formula(field, formula.as_deref());
        }
    }
    Ok(())
}

/// Takes the copy of a button that `synapse` lost, one of several, out of what it draws.
pub fn follow_lost_button(synapse: &mut Synapse) {
    let names: Vec<String> = buttons_on(synapse)
        .map(|button| button.name.clone())
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    many_buttons::follow_lost(synapse, &names);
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
    let Some(button) = read_as(&synapse).map(str::to_owned) else {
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
        // WHY: its own size and place are always rows; they have no switch.
        Some(NodeOf::Synapse) => Ok(Vec::new()),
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

/// Has the effects of the Synapse at `node` show on its `engram`, which got its first button (D101): switches on In
/// Synapse there what they drive. Returns what changed, each once and already in the library.
pub fn show_on(graph: &Graph, library: &mut Library, node: NodeId, engram: EngramId) -> Vec<Item> {
    let Ok(mut synapse) = synapse_rows::synapse_at(graph, library, node) else {
        return Vec::new();
    };
    let Some(before) = library.engram(engram).cloned() else {
        return Vec::new();
    };
    let mut engram = before.clone();
    let of_engrams = Effect::ALL.iter().filter(|effect| effect.node().is_none());
    for effect in of_engrams.filter(|effect| effect.shows_on(&before)) {
        for field in effect.fields() {
            if is_filled(&synapse, field) {
                engram.set_in_synapse(field, true);
            }
        }
    }
    let mut items = Vec::new();
    if is_filled(&synapse, FIELD_FILL) && needs_outline(&engram) {
        engram.set_in_synapse(FIELD_OUTLINE_ON, true);
        if use_of(&synapse, FIELD_OUTLINE_ON) == Use::Free
            && let Some(button) = read_as(&synapse).map(str::to_owned)
        {
            (synapse.slots).set_formula(FIELD_OUTLINE_ON, Some(&always_on(&button)));
            library.insert_synapse(synapse.clone());
            items.push(Item::Synapse(synapse));
        }
    }
    if engram != before {
        library.insert_engram(engram.clone());
        items.push(Item::Engram(engram));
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

/// Takes every effect off `synapse`, and the copies it draws for its buttons.
pub fn clear(synapse: &mut Synapse) {
    for effect in Effect::ALL {
        turn_off(synapse, effect);
    }
    many_buttons::clear(synapse);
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

    fn window() -> WindowSize {
        WindowSize::new(300.0, 300.0).unwrap()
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
            let stick = NodeKind::Device(DeviceNode::new(device, "Stick", 1, 120));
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
            let buttons = [(from, label.to_owned())];
            plug(graph, library, self.synapse, &buttons, window())
        }

        /// The first `count` buttons of the stick at once, as its BUTTONS gives them.
        fn plug_all(&mut self, count: u16) -> Result<Synapse, String> {
            let buttons: Vec<_> = (1..=count)
                .map(|at| (self.signal(SignalKind::Button, at), format!("Button{at}")))
                .collect();
            let (graph, library) = (&mut self.graph, &mut self.library);
            plug(graph, library, self.synapse, &buttons, window())
        }

        /// The names on WHEN PRESSED, in order.
        fn names(&self) -> Vec<String> {
            let synapse = self.synapse();
            let names = buttons_on(&synapse).map(|button| button.name.clone());
            names.collect()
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
            self.unplug_at(0);
        }

        fn unplug_at(&mut self, at: usize) {
            let button = buttons_on(&self.synapse()).nth(at).unwrap().id();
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
    fn a_button_goes_on_it_once_and_no_axis() {
        let mut bench = Bench::new(&["Circle"]);
        let before = bench.synapse();
        let refused = bench.plug(SignalKind::Axis, 1, "Roll").unwrap_err();
        assert!(refused.contains("Position X"), "{refused}");
        assert_eq!(bench.synapse(), before);
        bench.plug(SignalKind::Button, 1, "Fire").unwrap();
        let before = bench.synapse();
        assert!(bench.plug(SignalKind::Button, 1, "Fire").is_err());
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
    fn a_device_taken_off_takes_its_buttons_and_the_effects_go_with_the_last_one() {
        let mut bench = Bench::with_button(&["Circle"]);
        bench.on(Effect::LightUp).unwrap();
        bench.edit(|synapse| synapse.slots.set_formula("PositionX", Some("Fire ? 1 : 0")));
        let first = bench.stick;
        let device = DeviceIdentity::new(0x231d, 0x0201, None, "b");
        let other = NodeKind::Device(DeviceNode::new(device, "Pad", 0, 2));
        bench.stick = add(&mut bench.graph, &bench.library, other);
        bench.plug(SignalKind::Button, 2, "Pad2").unwrap();
        assert_eq!(bench.names(), ["Fire", "Pad2"]);

        synapse_rows::unplug_source(&mut bench.graph, &mut bench.library, first);
        assert_eq!(bench.names(), ["Pad2"]);
        assert_eq!(bench.wires_from_the_stick(), 1);

        synapse_rows::unplug_source(&mut bench.graph, &mut bench.library, bench.stick);
        assert!(bench.names().is_empty() && bench.synapse().inputs().is_empty());
        assert_eq!(bench.formula("OuterGlow"), None);
        let typed = bench.formula("PositionX");
        assert_eq!(typed.as_deref(), Some("Fire ? 1 : 0"), "it was typed");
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
        assert_eq!(bench.names(), ["Fire"]);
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

    #[test]
    fn many_buttons_at_once_give_a_copy_each_and_the_effects_read_each_ones_own() {
        let mut bench = Bench::new(&["Capsule"]);
        bench.plug_all(24).unwrap();
        assert_eq!(bench.names().len(), 24);
        assert_eq!(bench.wires_from_the_stick(), 24);
        let copies = bench.synapse().copies;
        assert!(
            copies.on
                && copies
                    .text
                    .starts_with("Capsule * 24\n  Pressed = pick(copy, Button1,")
        );
        for effect in Effect::ALL {
            bench.on(effect).unwrap();
            assert_eq!(bench.state(effect), State::On, "{effect:?}");
        }
        assert_eq!(bench.formula("Fill").as_deref(), Some("Pressed"));
        let glow = bench.formula("OuterGlow");
        assert_eq!(glow.as_deref(), Some("Pressed ? 1 : glia.OuterGlow"));
        let rows = bench.rows();
        let row = rows.iter().find(|row| row.field == "Opacity").unwrap();
        let mut values = row.values.unwrap();
        values.released = Some(NodeValue::Number(0.1));
        bench.edit(|synapse| synapse_rows::set_values(synapse, row, values));
        let opacity = bench.formula("Opacity");
        assert_eq!(opacity.as_deref(), Some("Pressed ? 1 : 0.1"));
        for effect in Effect::ALL {
            bench.off(effect);
            assert_eq!(bench.state(effect), State::Off, "{effect:?}");
        }
    }

    #[test]
    fn a_second_button_makes_a_second_copy_and_the_look_stays() {
        let mut bench = Bench::with_button(&["Capsule"]);
        bench.on(Effect::FillIn).unwrap();
        bench.on(Effect::LightUp).unwrap();
        bench.plug(SignalKind::Button, 2, "Trigger").unwrap();
        assert_eq!(bench.names(), ["Fire", "Trigger"]);
        assert_eq!(bench.formula("Fill").as_deref(), Some("Pressed"));
        let outline = bench.formula("OutlineOn");
        assert_eq!(outline.as_deref(), Some("Pressed ? true : true"));
        assert_eq!(bench.state(Effect::LightUp), State::On);
        assert_eq!(bench.first(), None);

        bench.plug_all(3).unwrap();
        assert_eq!(bench.names(), ["Fire", "Trigger", "Button3"], "each once");
        assert!(bench.plug_all(3).is_err());
    }

    #[test]
    fn taking_a_button_off_takes_its_copy_and_the_last_one_leaves_nothing() {
        let mut bench = Bench::new(&["Capsule"]);
        let empty = bench.synapse();
        bench.plug_all(3).unwrap();
        bench.on(Effect::FillIn).unwrap();
        bench.unplug_at(1);
        assert_eq!(bench.names(), ["Button1", "Button3"]);
        assert_eq!(bench.wires_from_the_stick(), 2);
        let text = bench.synapse().copies.text;
        assert!(text.starts_with("Capsule * 2\n  Pressed = pick(copy, Button1, Button3)\n"));

        bench.unplug_at(0);
        assert_eq!(bench.state(Effect::FillIn), State::On, "with one copy");
        bench.unplug_at(0);
        let left = bench.synapse();
        assert!(left.inputs().is_empty());
        assert_eq!((left.slots, left.copies), (empty.slots, empty.copies));
        assert_eq!(bench.wires_from_the_stick(), 0);
    }

    #[test]
    fn what_is_refused_changes_nothing() {
        let mut bench = Bench::new(&["Capsule"]);
        let (graph, synapse) = (bench.graph.clone(), bench.synapse());
        let refused = bench.plug_all(101).unwrap_err();
        assert!(refused.contains("101 buttons"), "{refused}");
        assert_eq!((&bench.graph, bench.synapse()), (&graph, synapse));

        bench.plug(SignalKind::Button, 1, "Fire").unwrap();
        bench.edit(|synapse| {
            synapse.copies.on = true;
            synapse.copies.text = "Capsule * 4\n  OffsetX = 20 * copy".to_owned();
        });
        let (graph, synapse) = (bench.graph.clone(), bench.synapse());
        let refused = bench.plug_all(8).unwrap_err();
        assert!(refused.contains("copies of its own"), "{refused}");
        assert_eq!((&bench.graph, bench.synapse()), (&graph, synapse));
    }

    #[test]
    fn many_buttons_leave_with_the_last_engram_and_stay_out_of_the_library() {
        let mut bench = Bench::new(&["Capsule"]);
        bench.plug_all(3).unwrap();
        bench.on(Effect::FillIn).unwrap();
        let alone = synapse_rows::without_what_is_plugged_in(&bench.synapse());
        assert!(alone.inputs().is_empty() && alone.slots.formula("Fill").is_none());
        assert_eq!(alone.copies, starvizion_model::Copies::default());
        let object = bench.synapse().objects()[0];
        bench.graph.disconnect(Endpoint {
            node: bench.synapse,
            port: Port::Pin(object),
        });
        bench.drop_rows();
        assert!(bench.synapse().inputs().is_empty());
        assert_eq!(bench.synapse().copies.text, "");
    }

    #[test]
    fn a_button_read_on_a_row_of_the_users_goes_there_when_its_copy_goes() {
        let mut bench = Bench::new(&["Capsule"]);
        bench.plug_all(2).unwrap();
        let mut capsule = bench.engram(0);
        capsule.set_in_synapse("Width", true);
        bench.library.insert_engram(capsule);
        bench.edit(|synapse| {
            synapse
                .slots
                .set_formula("Width", Some("Button2 ? 90 : 60 + 0"))
        });
        bench.unplug_at(1);
        assert_eq!(bench.names(), ["Button1"]);
        let rows = bench.rows();
        let width = rows.iter().find(|row| row.field == "Width").unwrap();
        assert_eq!(width.signals.len(), 1);
    }

    #[test]
    fn many_buttons_copy_the_drawing_under_a_sound_and_the_effects_leave_the_sound_alone() {
        let mut bench = Bench::new(&["Audio", "Circle"]);
        let synapse = bench.plug_all(2).unwrap();
        assert!(synapse.copies.text.starts_with("Circle * 2\n"));
        bench.on(Effect::Appear).unwrap();
        assert!(bench.engram(1).in_synapse(FIELD_VISIBLE));
        assert_eq!(bench.engram(0).properties_in_synapse().count(), 0);
        assert!(
            bench
                .plug_all(3)
                .unwrap()
                .copies
                .text
                .contains("Circle * 3")
        );
    }

    #[test]
    fn a_sound_alone_takes_buttons_without_copies_and_no_effect_until_a_drawing_comes() {
        let mut bench = Bench::new(&["Audio"]);
        let synapse = bench.plug_all(2).unwrap();
        assert_eq!(synapse.copies, starvizion_model::Copies::default());
        assert_eq!(
            first_effect(&bench.graph, &bench.library, bench.synapse),
            None
        );
        for effect in Effect::ALL {
            let refused = bench.on(effect).unwrap_err();
            assert!(refused.contains("only a sound"), "{refused}");
        }
        let copied = |bench: &mut Bench| {
            copy_for_buttons(&bench.graph, &mut bench.library, bench.synapse, window()).unwrap()
        };
        assert_eq!(copied(&mut bench), None);

        let look = Look::solid(Rgba::WHITE);
        let circle = Engram::new("Circle", Preset::named("Circle").unwrap(), look);
        let kind = NodeKind::Engram(circle.id());
        bench.library.insert_engram(circle);
        let from = fixed(add(&mut bench.graph, &bench.library, kind));
        let mut object = None;
        bench.edit(|synapse| object = Some(synapse.add_object()));
        let to = Endpoint {
            node: bench.synapse,
            port: Port::Pin(object.unwrap()),
        };
        bench.graph.connect(from, to, &bench.library).unwrap();
        let synapse = copied(&mut bench).unwrap();
        assert!(synapse.copies.text.starts_with("Circle * 2\n"));
        assert_eq!(copied(&mut bench), None, "once");
    }

    #[test]
    fn a_sound_with_only_a_controllers_button_is_said_to_stay_silent() {
        let note = |bench: &Bench| {
            let engrams = engrams_reaching(&bench.graph, bench.synapse, &bench.library);
            let on = (bench.synapse, &bench.synapse());
            silent_sounds(&bench.graph, on, &engrams)
        };
        assert_eq!(note(&Bench::with_button(&["Circle"])), None);
        let mut bench = Bench::new(&["Audio", "Circle"]);
        assert_eq!(note(&bench), None, "nothing is on it yet");
        bench.plug(SignalKind::Button, 1, "Fire").unwrap();
        assert_eq!(note(&bench).as_deref(), Some("Audio"));

        let youtube = plugins::new_node(starvizion_youtube::description());
        let trigger = youtube.triggers().next().unwrap().0;
        let kind = NodeKind::Plugin(youtube);
        let from = Endpoint {
            node: add(&mut bench.graph, &bench.library, kind),
            port: Port::Trigger(trigger),
        };
        let buttons = [(from, "Chat".to_owned())];
        let (graph, library) = (&mut bench.graph, &mut bench.library);
        plug(graph, library, bench.synapse, &buttons, window()).unwrap();
        assert_eq!(note(&bench), None, "an event is on it too");
    }
}
