//! The rows of a Synapse node (D48, Mockup E): one row in the Engram properties box for each
//! property of the Engrams plugged in, and one row in the Outputs box for each value output. What
//! each row shows is worked out here from the model, and what is done on a row is turned into a
//! model edit here, so both are tested without a window.
//!
//! A row is a slot (D33) seen another way. A Signal or another Synapse's value plugged onto a row
//! becomes a value input of the Synapse, wired from that piece, and the row's slot gets the
//! formula that reads it (`Axis1`, `-Axis1` inverted). The runtime runs the formulas as before;
//! the Synapse remembers which input is on which row ([`RowInput`]), so a formula typed over it
//! still shows the Signal on the row.

use std::collections::HashSet;

use starvizion_model::{
    Endpoint, Engram, FIELD_COLOUR, FIELD_GLOW, FIELD_OPACITY, FIELD_ROTATION, FIELD_TEXT, FIELD_X,
    FIELD_Y, Graph, Library, NodeId, NodeKind, PinId, PinType, Port, RowInput, RowsView, Synapse,
    Units, ValueType,
};
use starvizion_starcalc as starcalc;

use crate::synapse_check::{engram_fields, engram_has, formula_name, suggest_name};

/// One row of the Engram properties box.
#[derive(Debug, Clone, PartialEq)]
pub struct PropertyRow {
    /// The field it drives, as formulas name it: `X`, `Colour`, `CornerRadius`.
    pub field: String,
    /// What the row's tooltip calls it: "Position X", "Corner radius".
    pub label: String,
    pub value_type: ValueType,
    /// Shown before "+ More" is opened: Position X and Y and Fill colour.
    pub main: bool,
    /// The Engrams that have it, when not all of them do: "New Square only".
    pub only: Option<String>,
    pub drive: Drive,
    /// X and Y: the plugged Signal runs the other way.
    pub inverted: bool,
    /// X and Y: what 1 means.
    pub units: Option<Units>,
    /// The slot's formula, as stored.
    pub formula: Option<String>,
    /// A piece is plugged on and its formula was typed by hand, not the one the piece gives.
    pub typed: bool,
}

/// What drives a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drive {
    /// Nothing: each Engram keeps its own value (D48, answer 1).
    NotWired,
    /// A Signal or another Synapse's value, wired into this value input.
    Plugged { input: PinId, name: String },
    /// A formula typed by hand, with nothing plugged on: "ƒ time * 90" (D48, answer 6a).
    Formula(String),
}

impl PropertyRow {
    /// Whether the row is shown while "+ More" is closed: a main row, or one that drives
    /// something, which is never hidden.
    pub fn shown_closed(&self) -> bool {
        self.main || self.in_use()
    }

    /// Whether something is on the row: a Signal, another Synapse's value or a typed formula.
    pub fn in_use(&self) -> bool {
        self.drive != Drive::NotWired
    }

    /// Whether the row shows in `view`.
    pub fn shown_in(&self, view: RowsView) -> bool {
        match view {
            RowsView::Usual => self.shown_closed(),
            RowsView::All => true,
            RowsView::Filled => self.in_use(),
        }
    }
}

/// The rows for the Engrams reaching a Synapse: the main ones first, then the rest in the order
/// formulas list them, each a property at least one of them has. None without an Engram (D48,
/// answer 6b).
pub fn property_rows(synapse: &Synapse, engrams: &[&Engram]) -> Vec<PropertyRow> {
    if engrams.is_empty() {
        return Vec::new();
    }
    let fields = engram_fields(engrams.iter().copied());
    let order = |name: &str| match name {
        FIELD_X => 0,
        FIELD_Y => 1,
        FIELD_COLOUR => 2,
        FIELD_TEXT => 3,
        FIELD_GLOW => 4,
        FIELD_OPACITY => 5,
        FIELD_ROTATION => 6,
        _ => 7,
    };
    let mut fields: Vec<_> = fields.into_iter().enumerate().collect();
    fields.sort_by_key(|(index, field)| (order(field.kind.name()), *index));
    fields
        .into_iter()
        .filter_map(|(_, field)| {
            let name = field.kind.name();
            let having: Vec<&str> = engrams
                .iter()
                .filter(|engram| engram_has(name, engram))
                .map(|engram| engram.name.as_str())
                .collect();
            if having.is_empty() {
                return None;
            }
            let only =
                (having.len() < engrams.len()).then(|| format!("{} only", having.join(", ")));
            Some(row(synapse, name, model_type(field.value_type), only))
        })
        .collect()
}

fn row(synapse: &Synapse, field: &str, value_type: ValueType, only: Option<String>) -> PropertyRow {
    let slots = &synapse.slots;
    let formula = slots.formula(field).map(str::to_owned);
    let plugged = slots.row(field).and_then(|row| {
        let input = synapse
            .inputs()
            .iter()
            .find(|input| input.id() == row.input)?;
        Some((row, input))
    });
    let (drive, inverted, typed) = match (plugged, &formula) {
        (Some((row, input)), _) => {
            let made = auto_formula(value_type, input.value_type, &input.name, row.inverted);
            let typed = formula.is_some() && formula != made;
            let drive = Drive::Plugged {
                input: input.id(),
                name: input.name.clone(),
            };
            (drive, row.inverted, typed)
        }
        (None, Some(formula)) => (Drive::Formula(formula.clone()), false, false),
        (None, None) => (Drive::NotWired, false, false),
    };
    let units = match field {
        FIELD_X => Some(slots.x_units),
        FIELD_Y => Some(slots.y_units),
        _ => None,
    };
    PropertyRow {
        field: field.to_owned(),
        label: label(field),
        value_type,
        // WHY: words are what a Text Engram is for, so its Text row is never behind "+ More"
        // (Krondor, 2026-12-21). Only a Text Engram has the row at all.
        main: matches!(field, FIELD_X | FIELD_Y | FIELD_COLOUR | FIELD_TEXT),
        only,
        drive,
        inverted,
        units,
        formula,
        typed,
    }
}

/// What a row is called in its tooltip.
/// What an input is called on its Synapse's node: its row, or its own name on none.
pub fn input_label(synapse: &Synapse, input: PinId) -> Option<String> {
    let mut rows = synapse.slots.rows.iter();
    if let Some(row) = rows.find(|row| row.input == input) {
        return Some(label(&row.field));
    }
    let mut inputs = synapse.inputs().iter();
    Some(inputs.find(|found| found.id() == input)?.name.clone())
}

fn label(field: &str) -> String {
    match field {
        FIELD_X => "Position X".to_owned(),
        FIELD_Y => "Position Y".to_owned(),
        FIELD_COLOUR => "Fill colour".to_owned(),
        starvizion_model::FILL_SETTING => "Filled".to_owned(),
        _ => words(field),
    }
}

/// A setting's name as words: `CornerRadius` is "Corner radius".
fn words(name: &str) -> String {
    let mut out = String::new();
    for (at, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() && at > 0 {
            out.push(' ');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The formula a row gets for a piece of type `piece` plugged on as the input `name`: the value
/// itself, a button as 0 or 1 on a number row, an axis as on above 0 on an on/off row. `None` if
/// the row cannot take it: a colour row takes only a colour and a text row only text for now
/// (a button or an axis on a colour row comes with the colour picker, Render 13f).
pub fn auto_formula(
    row: ValueType,
    piece: ValueType,
    name: &str,
    inverted: bool,
) -> Option<String> {
    let value = match (row, piece) {
        (ValueType::Number, ValueType::Number) => name.to_owned(),
        (ValueType::Number, ValueType::Boolean) => format!("({name} ? 1 : 0)"),
        (ValueType::Boolean, ValueType::Boolean) => return Some(name.to_owned()),
        (ValueType::Boolean, ValueType::Number) => return Some(format!("{name} > 0")),
        (ValueType::Color, ValueType::Color) | (ValueType::Text, ValueType::Text) => {
            return Some(name.to_owned());
        }
        _ => return None,
    };
    Some(if inverted { format!("-{value}") } else { value })
}

fn refusal(row: ValueType) -> &'static str {
    match row {
        ValueType::Color => {
            "Fill colour takes a colour for now; a button or an axis on it comes with the colour \
             picker"
        }
        ValueType::Text => "this row takes text",
        ValueType::Number | ValueType::Boolean => "this row takes a number or on/off",
    }
}

/// The Synapse at `node` and the Engrams reaching it, straight or through other Synapses'
/// drawings.
pub fn engrams_reaching<'a>(graph: &Graph, node: NodeId, library: &'a Library) -> Vec<&'a Engram> {
    crate::node_panel::engrams_reaching(graph, node, library)
}

fn synapse_at(graph: &Graph, library: &Library, node: NodeId) -> Result<Synapse, String> {
    match graph.node(node).map(|node| &node.kind) {
        Some(NodeKind::Synapse(id)) => library
            .synapse(*id)
            .cloned()
            .ok_or_else(|| format!("{} is not in the library", graph.label(node, library))),
        _ => Err("only a Synapse has rows".to_owned()),
    }
}

/// Plugs the piece at `from`, called `label`, onto the row driving `field` of the Synapse at
/// `node`, in place of what was there (D43): a new value input, wired from the piece, read by the
/// row's formula. Returns the Synapse, already in the library. Refused, nothing changed, if the
/// piece is not a value or the row cannot take its type.
///
/// # Errors
///
/// Why the piece was refused.
pub fn plug_row(
    graph: &mut Graph,
    library: &mut Library,
    (node, field): (NodeId, &str),
    from: Endpoint,
    label: &str,
) -> Result<Synapse, String> {
    let before = synapse_at(graph, library, node)?;
    let engrams = engrams_reaching(graph, node, library);
    let Some(row) = property_rows(&before, &engrams)
        .into_iter()
        .find(|row| row.field == field)
    else {
        return Err("no Engram on this Synapse has that property".to_owned());
    };
    let piece = match graph.output_type(from, library) {
        Ok(PinType::Value(piece)) => piece,
        Ok(PinType::Object) => {
            return Err("an Engram or a drawing goes into \"drop an Engram here\"".to_owned());
        }
        Err(error) => return Err(error.to_string()),
    };
    if auto_formula(row.value_type, piece, "x", false).is_none() {
        return Err(refusal(row.value_type).to_owned());
    }
    let graph_before = graph.clone();
    let mut synapse = before.clone();
    unplug(graph, &mut synapse, node, field);
    let name = suggest_name(label, &synapse);
    let input = synapse.add_input(&name, piece);
    synapse.slots.rows.push(RowInput {
        field: field.to_owned(),
        input,
        inverted: false,
    });
    let formula = auto_formula(row.value_type, piece, &name, false);
    synapse.slots.set_formula(field, formula.as_deref());
    library.insert_synapse(synapse.clone());
    let to = Endpoint {
        node,
        port: Port::Pin(input),
    };
    if let Err(error) = graph.connect(from, to, library) {
        *graph = graph_before;
        library.insert_synapse(before);
        return Err(error.to_string());
    }
    Ok(synapse)
}

/// Takes what is plugged onto the row driving `field` off: the row stays, not wired (D48, ×).
/// Returns the Synapse, already in the library, or `None` if nothing was on the row.
pub fn unplug_row(
    graph: &mut Graph,
    library: &mut Library,
    node: NodeId,
    field: &str,
) -> Option<Synapse> {
    let mut synapse = synapse_at(graph, library, node).ok()?;
    if !unplug(graph, &mut synapse, node, field) {
        return None;
    }
    library.insert_synapse(synapse.clone());
    Some(synapse)
}

/// Takes every row off the Synapses of `graph` that no Engram reaching them has any more, with
/// what is plugged onto it and its wire (D48): when an Engram leaves a Synapse, nothing stays wired
/// to a row that is no longer shown. A row another Engram still has stays. Returns every Synapse
/// changed, already in the library.
pub fn drop_rows_without_engram(graph: &mut Graph, library: &mut Library) -> Vec<Synapse> {
    let synapses: Vec<NodeId> = graph
        .nodes()
        .iter()
        .filter(|node| matches!(node.kind, NodeKind::Synapse(_)))
        .map(|node| node.id)
        .collect();
    let mut changed = Vec::new();
    for node in synapses {
        let Ok(mut synapse) = synapse_at(graph, library, node) else {
            continue;
        };
        let engrams = engrams_reaching(graph, node, library);
        let shown: HashSet<String> = property_rows(&synapse, &engrams)
            .into_iter()
            .map(|row| row.field)
            .collect();
        let gone: Vec<String> = synapse
            .slots
            .rows
            .iter()
            .map(|row| row.field.clone())
            .filter(|field| !shown.contains(field))
            .collect();
        if gone.is_empty() {
            continue;
        }
        for field in gone {
            unplug(graph, &mut synapse, node, &field);
        }
        library.insert_synapse(synapse.clone());
        changed.push(synapse);
    }
    changed
}

/// Takes the piece off the row driving `field` and empties the row's formula. Its input goes
/// too, unless another formula of the Synapse reads it. Returns whether a piece was on the row.
fn unplug(graph: &mut Graph, synapse: &mut Synapse, node: NodeId, field: &str) -> bool {
    let Some(row) = synapse.slots.row(field).cloned() else {
        return false;
    };
    graph.disconnect(Endpoint {
        node,
        port: Port::Pin(row.input),
    });
    synapse.slots.rows.retain(|other| other.field != field);
    synapse.slots.set_formula(field, None);
    let name = synapse
        .inputs()
        .iter()
        .find(|input| input.id() == row.input)
        .map(|input| input.name.clone());
    if name.is_none_or(|name| !reads(synapse, &name)) {
        synapse.remove_pin(row.input);
    }
    true
}

/// Whether any formula of `synapse` reads `name`.
fn reads(synapse: &Synapse, name: &str) -> bool {
    // WHY: renaming finds whole names the way StarCalc reads them, skipping `engram.<name>`,
    // quoted text and numbers; a name it would rename is one the formula reads.
    let mentions = |text: &str| starcalc::rename_names(text, &[(name, "_")]).is_some();
    let slots = &synapse.slots;
    let fixed = [
        &slots.x,
        &slots.y,
        &slots.rotation,
        &slots.color,
        &slots.glow,
        &slots.opacity,
        &slots.text,
    ];
    synapse
        .locals
        .iter()
        .map(|local| local.expression.as_str())
        .chain(
            synapse
                .outputs()
                .iter()
                .map(|output| output.expression.as_str()),
        )
        .chain(fixed.into_iter().flatten().map(String::as_str))
        .chain(slots.settings.iter().map(|slot| slot.formula.as_str()))
        .any(mentions)
}

/// Turns the Signal on the X or Y row the other way, its formula made again (D48). Returns
/// whether anything changed: nothing does on a row with nothing plugged on.
pub fn toggle_inverted(synapse: &mut Synapse, field: &str) -> bool {
    if !matches!(field, FIELD_X | FIELD_Y) {
        return false;
    }
    let Some(at) = synapse.slots.rows.iter().position(|row| row.field == field) else {
        return false;
    };
    let row = &mut synapse.slots.rows[at];
    row.inverted = !row.inverted;
    let (input, inverted) = (row.input, row.inverted);
    let Some(input) = synapse.inputs().iter().find(|found| found.id() == input) else {
        return false;
    };
    let formula = auto_formula(ValueType::Number, input.value_type, &input.name, inverted);
    synapse.slots.set_formula(field, formula.as_deref());
    true
}

/// Switches X or Y between Fit and Pixels (D48). The formula stays as it is.
pub fn toggle_units(synapse: &mut Synapse, field: &str) {
    let units = match field {
        FIELD_X => &mut synapse.slots.x_units,
        FIELD_Y => &mut synapse.slots.y_units,
        _ => return,
    };
    *units = match units {
        Units::Fit => Units::Pixels,
        Units::Pixels => Units::Fit,
    };
}

/// Gives the row driving `field` the formula `text`, typed by hand. Blank text gives a row with
/// a piece on it its piece's formula back, and empties any other.
pub fn set_row_formula(synapse: &mut Synapse, row: &PropertyRow, text: &str) {
    if text.trim().is_empty()
        && let Drive::Plugged { input, name } = &row.drive
    {
        let piece = synapse
            .inputs()
            .iter()
            .find(|found| found.id() == *input)
            .map(|found| found.value_type);
        let made = piece.and_then(|piece| auto_formula(row.value_type, piece, name, row.inverted));
        synapse.slots.set_formula(&row.field, made.as_deref());
        return;
    }
    synapse.slots.set_formula(&row.field, Some(text));
}

/// Adds an output of `value_type` named `Out1`, or the lowest number no output has, reading its
/// type's unset default (D48). Returns its pin.
pub fn add_output(synapse: &mut Synapse, value_type: ValueType) -> PinId {
    let name = (1..)
        .map(|number| format!("Out{number}"))
        .find(|name| synapse.outputs().iter().all(|output| output.name != *name))
        .expect("an unbounded range always yields an unused name");
    synapse.add_output(&name, value_type, value_type.default_literal())
}

/// An output row's one text box: `timer = 60`.
pub fn output_text(name: &str, expression: &str) -> String {
    format!("{name} = {expression}")
}

/// Takes what was typed in an output row's box: before `=` the output's name, as a StarCalc name
/// (the pull-off piece's name, D48), after it its value or formula. Without `=` all of it is the
/// value; a name with nothing usable in it keeps the old one. Returns whether anything changed.
pub fn set_output_text(synapse: &mut Synapse, pin: PinId, text: &str) -> bool {
    let Some(output) = synapse.output_mut(pin) else {
        return false;
    };
    let (name, value) = match text.split_once('=') {
        Some((name, value)) => (formula_name(name), value.trim()),
        None => (String::new(), text.trim()),
    };
    let before = (output.name.clone(), output.expression.clone());
    if !name.is_empty() {
        output.name = name;
    }
    value.clone_into(&mut output.expression);
    before != (output.name.clone(), output.expression.clone())
}

/// Whether an on/off output's value is the literal on (dark) or off; `None` for a formula.
pub fn switch_state(expression: &str) -> Option<bool> {
    match expression.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// Flips an on/off output's switch (D48: the button is the switch). An output driven by a
/// formula is left as it is. Returns whether it flipped.
pub fn flip_switch(synapse: &mut Synapse, pin: PinId) -> bool {
    let Some(output) = synapse.output_mut(pin) else {
        return false;
    };
    let Some(on) = switch_state(&output.expression) else {
        return false;
    };
    output.expression = if on { "false" } else { "true" }.to_owned();
    true
}

/// Deletes the output `pin` of the Synapse at `node` (D48, × on the piece). Each row it is
/// plugged onto, on any Synapse of this graph, is left not wired. Returns every Synapse changed,
/// already in the library.
pub fn delete_output(
    graph: &mut Graph,
    library: &mut Library,
    node: NodeId,
    pin: PinId,
) -> Vec<Synapse> {
    let from = Endpoint {
        node,
        port: Port::Pin(pin),
    };
    let fed: Vec<Endpoint> = graph
        .wires()
        .iter()
        .filter(|wire| wire.from == from)
        .map(|wire| wire.to)
        .collect();
    let mut changed: Vec<Synapse> = Vec::new();
    for to in fed {
        let Port::Pin(input) = to.port else {
            graph.disconnect(to);
            continue;
        };
        let field = synapse_at(graph, library, to.node)
            .ok()
            .and_then(|other| other.slots.row_of(input).map(|row| row.field.clone()));
        match field {
            Some(field) => {
                if let Some(other) = unplug_row(graph, library, to.node, &field) {
                    changed.retain(|done| done.id() != other.id());
                    changed.push(other);
                }
            }
            None => {
                graph.disconnect(to);
            }
        }
    }
    let Ok(mut synapse) = synapse_at(graph, library, node) else {
        return changed;
    };
    if synapse.remove_pin(pin) {
        graph.remove_pin_wires(synapse.id(), Port::Pin(pin));
        library.insert_synapse(synapse.clone());
        changed.retain(|done| done.id() != synapse.id());
        changed.push(synapse);
    }
    changed
}

/// A colour typed as a literal, `#RRGGBBAA`, which a colour button can show.
pub fn literal_colour(formula: &str) -> Option<starvizion_model::Rgba> {
    starvizion_model::Rgba::try_from(formula.trim().to_owned()).ok()
}

/// The model's type for a StarCalc type: the two have the same four.
fn model_type(value_type: starcalc::ValueType) -> ValueType {
    match value_type {
        starcalc::ValueType::Number => ValueType::Number,
        starcalc::ValueType::Boolean => ValueType::Boolean,
        starcalc::ValueType::Color => ValueType::Color,
        starcalc::ValueType::Text => ValueType::Text,
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU16;

    use starvizion_model::{
        DeviceIdentity, DeviceNode, GraphPosition, Look, Preset, Rgba, SignalKind,
    };

    use super::*;

    /// A Synapse with `engrams` plugged in, and an axis and a button on the graph.
    struct Bench {
        graph: Graph,
        library: Library,
        synapse: NodeId,
        axis: Endpoint,
        button: Endpoint,
    }

    fn engram(name: &str, preset: &str) -> Engram {
        Engram::new(
            name,
            Preset::named(preset).unwrap(),
            Look::solid(Rgba::WHITE),
        )
    }

    fn bench(engrams: &[(&str, &str)]) -> Bench {
        let mut library = Library::default();
        let mut graph = Graph::default();
        let mut synapse = Synapse::new("Dot");
        let objects: Vec<PinId> = engrams.iter().map(|_| synapse.add_object()).collect();
        let synapse_kind = NodeKind::Synapse(synapse.id());
        library.insert_synapse(synapse);
        let at = GraphPosition::default();
        let node = graph.add_node(synapse_kind, at, &library).unwrap();
        for ((name, preset), object) in engrams.iter().zip(objects) {
            let engram = engram(name, preset);
            let kind = NodeKind::Engram(engram.id());
            library.insert_engram(engram);
            let from = graph.add_node(kind, at, &library).unwrap();
            let fixed = Endpoint {
                node: from,
                port: Port::Fixed,
            };
            let to = Endpoint {
                node,
                port: Port::Pin(object),
            };
            graph.connect(fixed, to, &library).unwrap();
        }
        let device = DeviceIdentity::new(0x231d, 0x0200, None, "/dev/input/event5");
        let stick = NodeKind::Device(DeviceNode::new(device, "Stick", 1, 1));
        let stick = graph.add_node(stick, at, &library).unwrap();
        let signal = |kind| Endpoint {
            node: stick,
            port: Port::Signal(kind, NonZeroU16::MIN),
        };
        let axis = signal(SignalKind::Axis);
        let button = signal(SignalKind::Button);
        Bench {
            graph,
            library,
            synapse: node,
            axis,
            button,
        }
    }

    impl Bench {
        fn synapse(&self) -> &Synapse {
            let NodeKind::Synapse(id) = self.graph.node(self.synapse).unwrap().kind else {
                unreachable!()
            };
            self.library.synapse(id).unwrap()
        }

        fn rows(&self) -> Vec<PropertyRow> {
            let engrams = engrams_reaching(&self.graph, self.synapse, &self.library);
            property_rows(self.synapse(), &engrams)
        }

        fn row(&self, field: &str) -> PropertyRow {
            self.rows()
                .into_iter()
                .find(|row| row.field == field)
                .unwrap()
        }

        fn plug(&mut self, field: &str, from: Endpoint, label: &str) -> Result<Synapse, String> {
            plug_row(
                &mut self.graph,
                &mut self.library,
                (self.synapse, field),
                from,
                label,
            )
        }
    }

    #[test]
    fn what_a_devices_signals_feed_is_named_by_the_row_and_the_synapse() {
        let mut bench = bench(&[("Circle", "Circle")]);
        bench.plug("X", bench.axis, "Axis1").unwrap();
        let feeds =
            crate::node_panel::fed_by_signals(&bench.graph, bench.axis.node, &bench.library);
        let to = "Position X on Dot".to_owned();
        assert_eq!(feeds, [(SignalKind::Axis, NonZeroU16::MIN, to)]);
    }

    #[test]
    fn a_synapse_without_an_engram_has_no_rows() {
        let bench = bench(&[]);
        assert!(bench.rows().is_empty());
    }

    #[test]
    fn rows_list_the_main_properties_first_and_say_which_engrams_have_the_rest() {
        let bench = bench(&[("New Circle", "Circle"), ("New Square", "Square")]);
        let rows = bench.rows();
        let fields: Vec<&str> = rows.iter().map(|row| row.field.as_str()).collect();
        assert_eq!(&fields[..3], ["X", "Y", "Colour"]);
        assert!(rows[..3].iter().all(|row| row.main && row.only.is_none()));
        assert!(!fields.contains(&"Text"), "no Text Engram is plugged in");
        let corner = bench.row("CornerRadius");
        assert_eq!(corner.only.as_deref(), Some("New Square only"));
        assert_eq!(corner.label, "Corner radius");
        assert!(rows.iter().all(|row| row.drive == Drive::NotWired));
        assert_eq!(bench.row("X").units, Some(Units::Fit));
    }

    #[test]
    fn a_text_engrams_text_row_is_a_main_row_after_colour() {
        let bench = bench(&[("Chat", "Text"), ("Box", "Rectangle")]);
        let rows = bench.rows();
        let fields: Vec<&str> = rows.iter().map(|row| row.field.as_str()).collect();
        assert_eq!(&fields[..4], ["X", "Y", "Colour", "Text"]);
        let text = bench.row("Text");
        assert!(text.main && text.shown_closed());
        assert_eq!(text.only.as_deref(), Some("Chat only"));
    }

    #[test]
    fn a_signal_on_a_row_is_a_wired_input_read_by_the_rows_formula() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let synapse = bench.plug("X", bench.axis, "Axis1").unwrap();

        assert_eq!(synapse.slots.x.as_deref(), Some("Axis1"));
        let input = synapse.inputs()[0].id();
        assert_eq!(synapse.slots.row("X").unwrap().input, input);
        assert_eq!(bench.graph.wires().len(), 2, "the Engram's and the axis's");
        let row = bench.row("X");
        assert_eq!(
            row.drive,
            Drive::Plugged {
                input,
                name: "Axis1".to_owned()
            }
        );
        assert!(!row.typed);
    }

    #[test]
    fn a_button_on_a_number_row_is_0_or_1_and_an_axis_on_an_on_off_row_is_on_above_0() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        bench.plug("Y", bench.button, "Button1").unwrap();
        let synapse = bench.plug("Fill", bench.axis, "Axis1").unwrap();
        assert_eq!(synapse.slots.y.as_deref(), Some("(Button1 ? 1 : 0)"));
        assert_eq!(synapse.slots.setting("Fill"), Some("Axis1 > 0"));
    }

    #[test]
    fn a_row_refuses_an_engram_and_a_colour_row_a_signal_for_now() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let circle = bench.graph.wires()[0].from;
        let wires = bench.graph.wires().len();

        assert!(bench.plug("X", circle, "New Circle").is_err());
        assert!(bench.plug("Colour", bench.axis, "Axis1").is_err());
        assert!(
            bench.plug("Text", bench.axis, "Axis1").is_err(),
            "no such row"
        );

        assert_eq!(bench.graph.wires().len(), wires);
        assert!(bench.synapse().inputs().is_empty());
    }

    #[test]
    fn a_piece_dropped_on_a_filled_row_replaces_what_was_there() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        bench.plug("X", bench.axis, "Axis1").unwrap();
        let synapse = bench.plug("X", bench.button, "Button1").unwrap();

        assert_eq!(synapse.inputs().len(), 1, "the axis's input went");
        assert_eq!(synapse.inputs()[0].name, "Button1");
        assert_eq!(synapse.slots.rows.len(), 1);
        assert_eq!(bench.graph.wires().len(), 2);
    }

    #[test]
    fn x_on_a_row_unplugs_it_and_the_row_stays_not_wired() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        bench.plug("X", bench.axis, "Axis1").unwrap();
        let (synapse, node) = (bench.synapse, "X");

        let after = unplug_row(&mut bench.graph, &mut bench.library, synapse, node).unwrap();

        assert!(after.inputs().is_empty() && after.slots.rows.is_empty());
        assert_eq!(after.slots.x, None);
        assert_eq!(bench.graph.wires().len(), 1, "only the Engram's");
        assert_eq!(bench.row("X").drive, Drive::NotWired);
        assert!(unplug_row(&mut bench.graph, &mut bench.library, synapse, node).is_none());
    }

    #[test]
    fn an_input_another_formula_reads_stays_when_its_row_is_unplugged() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let mut synapse = bench.plug("X", bench.axis, "Axis1").unwrap();
        synapse.slots.y = Some("Axis1 * 2".to_owned());
        bench.library.insert_synapse(synapse);

        let after = unplug_row(&mut bench.graph, &mut bench.library, bench.synapse, "X").unwrap();

        assert_eq!(after.inputs().len(), 1);
        assert!(after.slots.rows.is_empty());
    }

    #[test]
    fn inverting_x_runs_its_signal_the_other_way_and_units_switch_fit_and_pixels() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let mut synapse = bench.plug("X", bench.axis, "Axis1").unwrap();

        assert!(toggle_inverted(&mut synapse, "X"));
        assert_eq!(synapse.slots.x.as_deref(), Some("-Axis1"));
        assert!(!toggle_inverted(&mut synapse, "Y"), "nothing on Y");
        toggle_units(&mut synapse, "X");
        assert_eq!(synapse.slots.x_units, Units::Pixels);
        assert_eq!(
            synapse.slots.x.as_deref(),
            Some("-Axis1"),
            "the formula stays"
        );
        bench.library.insert_synapse(synapse.clone());
        let row = bench.row("X");
        assert!(row.inverted && !row.typed);

        assert!(toggle_inverted(&mut synapse, "X"));
        toggle_units(&mut synapse, "X");
        assert_eq!(synapse.slots.x.as_deref(), Some("Axis1"));
        assert_eq!(synapse.slots.x_units, Units::Fit);
    }

    #[test]
    fn a_typed_formula_keeps_the_signal_on_its_row_and_blank_gives_its_formula_back() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let mut synapse = bench.plug("X", bench.axis, "Axis1").unwrap();
        let row = bench.row("X");

        set_row_formula(&mut synapse, &row, "Axis1 * 0.5");
        bench.library.insert_synapse(synapse.clone());
        let typed = bench.row("X");
        assert!(typed.typed && matches!(typed.drive, Drive::Plugged { .. }));

        set_row_formula(&mut synapse, &typed, "  ");
        assert_eq!(synapse.slots.x.as_deref(), Some("Axis1"));
    }

    #[test]
    fn a_formula_typed_on_a_row_with_nothing_plugged_shows_on_the_row() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let mut synapse = bench.synapse().clone();
        let row = bench.row("Rotation");
        assert!(!row.shown_closed());

        set_row_formula(&mut synapse, &row, "time * 90");
        bench.library.insert_synapse(synapse.clone());
        let row = bench.row("Rotation");
        assert_eq!(row.drive, Drive::Formula("time * 90".to_owned()));
        assert!(row.shown_closed(), "a driven row is never hidden");

        set_row_formula(&mut synapse, &row, "");
        assert_eq!(synapse.slots.rotation, None);
    }

    #[test]
    fn outputs_are_numbered_from_out1_and_typed_as_name_equals_value() {
        let mut synapse = Synapse::new("Constants");
        let first = add_output(&mut synapse, ValueType::Number);
        let switch = add_output(&mut synapse, ValueType::Boolean);
        assert_eq!(synapse.outputs()[1].name, "Out2");
        assert_eq!(synapse.outputs()[1].expression, "false");

        assert!(set_output_text(
            &mut synapse,
            first,
            "axes multiplier = 200"
        ));
        let out = &synapse.outputs()[0];
        assert_eq!(
            (out.name.as_str(), out.expression.as_str()),
            ("AxesMultiplier", "200")
        );
        assert!(set_output_text(&mut synapse, first, "150"));
        assert_eq!(
            synapse.outputs()[0].name,
            "AxesMultiplier",
            "no = keeps the name"
        );
        assert!(!set_output_text(
            &mut synapse,
            first,
            "AxesMultiplier = 150"
        ));
        assert_eq!(output_text("timer", "60"), "timer = 60");

        assert!(flip_switch(&mut synapse, switch));
        assert_eq!(switch_state(&synapse.outputs()[1].expression), Some(true));
        set_output_text(&mut synapse, switch, "Out2 = time > 3");
        assert!(
            !flip_switch(&mut synapse, switch),
            "a formula is not a switch"
        );

        synapse.remove_pin(first);
        add_output(&mut synapse, ValueType::Color);
        assert_eq!(synapse.outputs()[1].name, "Out1", "the lowest number free");
        assert_eq!(
            literal_colour(&synapse.outputs()[1].expression),
            Some(Rgba::WHITE)
        );
    }

    #[test]
    fn a_deleted_output_leaves_every_row_it_was_plugged_onto_not_wired() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let mut constants = Synapse::new("Constants");
        let speed = add_output(&mut constants, ValueType::Number);
        let kind = NodeKind::Synapse(constants.id());
        bench.library.insert_synapse(constants);
        let node = bench
            .graph
            .add_node(kind, GraphPosition::default(), &bench.library)
            .unwrap();
        let from = Endpoint {
            node,
            port: Port::Pin(speed),
        };
        bench.plug("X", from, "Out1").unwrap();

        let changed = delete_output(&mut bench.graph, &mut bench.library, node, speed);

        assert_eq!(changed.len(), 2, "the row's Synapse and the output's");
        assert_eq!(bench.row("X").drive, Drive::NotWired);
        assert!(bench.synapse().inputs().is_empty());
        assert_eq!(bench.graph.wires().len(), 1, "only the Engram's");
    }
}
