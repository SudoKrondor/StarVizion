//! The rows of a Synapse node (D48, Mockup E; D66): one row in the Synapse properties box for each
//! property the Synapse may change: each property of the Kinesis, the Glia
//! and an Engram plugged in whose In Synapse switch is on (D69, D70). What each row shows is worked out here from
//! the model, and what is done on a row is turned into a model edit here, so both are tested
//! without a window.
//!
//! A row is a slot (D33) seen another way. A Signal plugged onto a row becomes a value input of
//! the Synapse, wired from that piece, and the row's slot gets the formula that reads it (`Axis1`,
//! `-Axis1` inverted). Another Signal plugged onto it is an input too, which changes nothing until
//! a formula typed there reads it (Alan, 2026-12-22). The runtime runs the formulas; the Synapse
//! remembers which inputs are on which row ([`RowInput`]), so a formula typed over it still shows
//! the Signals on the row.

use std::collections::HashSet;

use starvizion_model::{
    Endpoint, Engram, EngramId, FIELD_CANVAS, FIELD_COLOUR, FIELD_DASH_SPACING, FIELD_FILL,
    FIELD_FILL_ALPHA, FIELD_OUTER_GLOW_COLOUR, FIELD_OUTLINE, FIELD_OUTLINE_ALIGN,
    FIELD_OUTLINE_ALPHA, FIELD_OUTLINE_COLOUR, FIELD_OUTLINE_ON, FIELD_POSITION_X,
    FIELD_POSITION_Y, FIELD_ROTATION, FIELD_TEXT, FIELD_VISIBLE, Glia, Gradient, GradientProperty,
    Graph, KINESIS_PROPERTIES, Kinesis, Library, Node, NodeId, NodeKind, PinId, PinType, Port,
    Renumbered, Rgba, RowInput, RowsView, SettingValue, Shape, Synapse, Units, ValueInput,
    ValueType, WindowSize, is_glia_property, list_options, point_of_coordinate,
};
use starvizion_starcalc::{self as starcalc, VIZLET_HEIGHT, VIZLET_WIDTH, VizletSize};

use crate::signal_reach::{Amount, Reach};
use crate::starcalc_area::{self, Piece};
use crate::synapse_check::{
    PluggedNodes, PluginInput, engram_fields, engram_takes, filled_slots, suggest_name,
};
use crate::{glia_rows, kinesis_rows, multiplier, pin_names};

/// The colour a Signal on a colour row goes to until another is picked.
const FIRST_PICKED: Rgba = Rgba::opaque(0xFF, 0x00, 0x00);

/// One row of the Synapse properties box.
#[derive(Debug, Clone, PartialEq)]
pub struct PropertyRow {
    /// The field it drives, as formulas name it: `PositionX`, `Colour`, `CornerRadius`.
    pub field: String,
    /// What the row is called: "Position X", "Corner radius".
    pub label: String,
    pub value_type: ValueType,
    /// The Engrams it changes, when not all of them: "New Square only".
    pub only: Option<String>,
    /// The value its Engrams have on their nodes, which they keep while nothing is on the row;
    /// several different ones with commas between. `None` on a row of the Kinesis or the Glia.
    pub own: Option<String>,
    /// On a row of the Kinesis or the Glia, that node and its number.
    pub on_node: Option<OnNode>,
    /// On such a row with no Signal and a plain value for its formula: that value, which was set for
    /// this Synapse only (D88).
    pub only_here: Option<NodeValue>,
    /// The Signals and values plugged on, the first one the one its formula was made for.
    pub signals: Vec<RowSignal>,
    /// Position X and Y, and Rotation: the first Signal runs the other way.
    pub inverted: bool,
    /// Position X and Y: what 1 means, as the Kinesis says.
    pub units: Option<Units>,
    /// The slot's formula, as stored.
    pub formula: Option<String>,
    /// A Signal is plugged on and the formula was typed by hand, not the one the Signal gives.
    pub typed: bool,
    /// A colour row whose Signal goes between the Engram's own colour and this one.
    pub picked: Option<Rgba>,
    /// A row in degrees or pixels, while its first Signal has the formula StarVizion made for it: how far that
    /// Signal goes (D95).
    pub amount: Option<f64>,
    /// The number the property has on the node of the first Engram it changes, or on the Kinesis or the
    /// Glia; 0 if it is none. An amount starts from it.
    own_number: f64,
    /// A setting picked from a list (D66): its options, and the two a button picks between.
    pub list: Option<ListRow>,
}

/// What a row of a setting picked from a list has besides what every row has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListRow {
    /// Its options, as a formula names them.
    pub options: &'static [&'static str],
    /// The option of the first Engram it changes, or of the Kinesis, where Off starts.
    pub now: &'static str,
    /// While its first Signal is a button with the formula StarVizion made for it: the two
    /// options that button picks between.
    pub picks: Option<Picks>,
}

/// The two options a button on a list row picks between: the Off = and On = pickers (D66).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picks {
    pub off: &'static str,
    pub on: &'static str,
}

impl Picks {
    /// What a button dropped on the row starts with: Off on the option the Engram has now, and On
    /// on the first other one (plan 1.4, The In Synapse switch).
    fn starting(options: &'static [&'static str], now: &str) -> Picks {
        let off = options
            .iter()
            .copied()
            .find(|&option| option == now)
            .unwrap_or(options[0]);
        let on = options.iter().copied().find(|&option| option != off);
        Picks {
            off,
            on: on.unwrap_or(off),
        }
    }

    /// The formula the button called `name` gets: `Fire ? Dashed : Solid`.
    fn formula(self, name: &str) -> String {
        format!("{name} ? {} : {}", self.on, self.off)
    }

    /// The two options in `formula`, if it is [`Picks::formula`] for `name`.
    fn in_formula(name: &str, formula: &str, options: &'static [&'static str]) -> Option<Picks> {
        let rest = formula.strip_prefix(name)?.strip_prefix(" ? ")?;
        let (on, off) = rest.split_once(" : ")?;
        let option = |text: &str| options.iter().copied().find(|&option| option == text);
        Some(Picks {
            off: option(off)?,
            on: option(on)?,
        })
    }
}

/// What a formula StarVizion makes for a row goes to, besides reading its Signal.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Picked {
    /// On a colour row: the colour its Signal goes to.
    colour: Rgba,
    /// On a list row: the two options a button picks between. `None` starts them on the first.
    options: Option<Picks>,
    /// On a row in degrees or pixels: how far the Signal goes.
    amount: Amount,
}

impl Picked {
    fn colour(colour: Rgba) -> Picked {
        Picked {
            colour,
            options: None,
            amount: Amount::Plain,
        }
    }

    /// What `row` has picked now, or starts with.
    fn on(row: &PropertyRow) -> Picked {
        let options = row.list.map(|list| {
            list.picks
                .unwrap_or(Picks::starting(list.options, list.now))
        });
        Picked {
            colour: row.picked.unwrap_or(FIRST_PICKED),
            options,
            amount: row.amount.map_or(row.first_amount(), Amount::Set),
        }
    }
}

/// The value a row's Kinesis or Glia has, which counts while nothing is on the row.
#[derive(Debug, Clone, PartialEq)]
pub struct OnNode {
    pub of: NodeOf,
    /// The Kinesis's or the Glia's name.
    pub name: String,
    pub value: NodeValue,
}

/// A value on a Kinesis or a Glia: a number, a colour such as the shadow's, or an option picked from
/// a list, such as Slide from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NodeValue {
    Number(f64),
    Colour(Rgba),
    Option(&'static str),
}

impl NodeValue {
    /// The value of this kind that `formula` is, if it is a plain one, for the row driving `field`.
    fn written_in(self, field: &str, formula: &str) -> Option<NodeValue> {
        let formula = formula.trim();
        match self {
            NodeValue::Number(_) => {
                let number = formula.parse::<f64>().ok();
                number
                    .filter(|number| number.is_finite())
                    .map(NodeValue::Number)
            }
            NodeValue::Colour(_) => literal_colour(formula).map(NodeValue::Colour),
            NodeValue::Option(_) => {
                let mut options = list_options(field)?.iter().copied();
                options
                    .find(|&option| option == formula)
                    .map(NodeValue::Option)
            }
        }
    }

    /// This value as a formula; a number rounded to what nobody can see, so it stays short.
    pub fn formula(self) -> String {
        match self {
            NodeValue::Number(number) => ((number * 1_000_000.0).round() / 1_000_000.0).to_string(),
            NodeValue::Colour(colour) => colour.to_string(),
            NodeValue::Option(option) => option.to_owned(),
        }
    }
}

/// Which node a row's own number is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeOf {
    Kinesis,
    Glia,
}

/// A Signal or a value on a row, wired into the value input `input`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowSignal {
    pub input: PinId,
    pub name: String,
}

/// One of the two rows every Synapse starts with (D66): the Vizlet's width or height, which its
/// formulas read by name. Nothing plugs into it.
#[derive(Debug, Clone, PartialEq)]
pub struct SizeRow {
    /// What formulas call it: `VizletWidth`.
    pub name: &'static str,
    /// What the row is called: "Vizlet Width".
    pub label: &'static str,
    /// The size now, in logical pixels.
    pub value: f64,
    /// The rows and Variables whose formulas read it.
    pub used_by: Vec<String>,
}

/// The Vizlet's size as a Synapse's formulas read it.
pub fn vizlet_size(size: WindowSize) -> VizletSize {
    VizletSize {
        width: f64::from(size.width()),
        height: f64::from(size.height()),
    }
}

/// Vizlet Width and Vizlet Height, as they are in a Vizlet of this size.
pub fn size_rows(synapse: &Synapse, size: VizletSize) -> [SizeRow; 2] {
    [
        (VIZLET_WIDTH, "Vizlet Width", size.width),
        (VIZLET_HEIGHT, "Vizlet Height", size.height),
    ]
    .map(|(name, title, value)| SizeRow {
        name,
        label: title,
        value,
        used_by: used_by(synapse, name),
    })
}

/// The rows and Variables of `synapse` whose formulas read `name`, as they are called, and its
/// Multiplier box if one there does.
fn used_by(synapse: &Synapse, name: &str) -> Vec<String> {
    let slots = filled_slots(&synapse.slots).into_iter();
    let rows = slots
        .filter(|(_, formula)| reads(formula, name))
        .map(|(field, _)| label(field));
    let locals = synapse.locals.iter();
    let variables = locals
        .filter(|local| reads(&local.expression, name))
        .map(|local| local.name.clone());
    let copies = &synapse.copies;
    let copies = copies.on && multiplier::box_reads(&copies.text, name);
    let copies = copies.then(|| "Multiplier box".to_owned());
    rows.chain(variables).chain(copies).collect()
}

impl PropertyRow {
    /// The part of the Glia's gradient it drives, if it drives one: its rows are one group (D88).
    pub fn gradient_part(&self) -> Option<GradientProperty> {
        GradientProperty::named(&self.field)
    }

    /// How far a Signal put on it goes at first.
    fn first_amount(&self) -> Amount {
        Amount::First {
            own: self.own_number,
        }
    }

    /// Whether something is on the row: a Signal, a value or a formula.
    pub fn in_use(&self) -> bool {
        !self.signals.is_empty() || self.formula.is_some()
    }

    /// Whether the first Signal, or a Vizlet size, dropped on the row gives it its formula: nothing is
    /// on it but, at most, a value set for this Synapse, which gives way.
    pub fn takes_a_first(&self) -> bool {
        self.formula.is_none() || self.only_here.is_some()
    }

    /// Whether the row shows in `view`.
    pub fn shown_in(&self, view: RowsView) -> bool {
        match view {
            RowsView::All => true,
            RowsView::Filled => self.in_use(),
        }
    }
}

/// The rows for the Engrams reaching a Synapse and the Kinesis and Glia on it: the Kinesis's in
/// the order its node has them, the fill's colour and the words, the Glia's, then the
/// rest in the order formulas list them, each a property the Kinesis, the Glia or at least one of
/// the Engrams takes ([`engram_takes`]). None without an Engram (D48, answer 6b).
pub fn property_rows(
    synapse: &Synapse,
    engrams: &[&Engram],
    plugged: PluggedNodes,
) -> Vec<PropertyRow> {
    let order = |name: &str| match name {
        name if KINESIS_PROPERTIES.contains(&name) => 0,
        FIELD_COLOUR => 2,
        FIELD_TEXT | FIELD_CANVAS => 3,
        name if is_glia_property(name) => 4,
        _ => 5,
    };
    let mut fields = engram_fields(engrams.iter().copied(), plugged);
    fields.sort_by_key(|field| order(field.kind.name()));
    fields
        .into_iter()
        .filter_map(|field| {
            let name = field.kind.name();
            let taking: Vec<&Engram> = engrams
                .iter()
                .copied()
                .filter(|engram| engram_takes(name, engram, plugged))
                .collect();
            if taking.is_empty() {
                return None;
            }
            Some(row(
                synapse,
                (name, model_type(field.value_type)),
                &taking,
                plugged,
                taking.len() < engrams.len(),
            ))
        })
        .collect()
}

fn row(
    synapse: &Synapse,
    (field, value_type): (&str, ValueType),
    taking: &[&Engram],
    plugged: PluggedNodes,
    not_all: bool,
) -> PropertyRow {
    let kinesis = plugged
        .kinesis
        .filter(|kinesis| kinesis.value(field).is_some());
    let slots = &synapse.slots;
    let formula = slots.formula(field).map(str::to_owned);
    let signals: Vec<(&RowInput, &ValueInput)> = slots
        .row(field)
        .filter_map(|row| Some((row, input_of(synapse, row.input)?)))
        .collect();
    let made = signals
        .first()
        .zip(formula.as_deref())
        .and_then(|((row, input), formula)| made_from(field, input, row.inverted, formula));
    let names: Vec<&str> = taking.iter().map(|engram| engram.name.as_str()).collect();
    let list = list_options(field).map(|options| ListRow {
        options,
        now: (taking.iter())
            .find_map(|engram| engram.option(field))
            .or_else(|| plugged.option(field))
            .unwrap_or(options[0]),
        picks: made.and_then(|made| made.picks),
    });
    let on_node = on_node(field, plugged, taking);
    let own_number = own_number(field, on_node.as_ref(), taking);
    let only_here = (on_node.as_ref().zip(formula.as_deref()))
        .filter(|_| signals.is_empty())
        .and_then(|(on_node, formula)| on_node.value.written_in(field, formula));
    PropertyRow {
        field: field.to_owned(),
        label: label(field),
        value_type,
        only: not_all.then(|| format!("{} only", names.join(", "))),
        own: own_values(field, taking),
        on_node,
        only_here,
        inverted: signals.first().is_some_and(|(row, _)| row.inverted),
        units: kinesis.and_then(|kinesis| kinesis.units(field)),
        typed: !signals.is_empty() && formula.is_some() && made.is_none(),
        picked: made.and_then(|made| made.picked),
        amount: made.and_then(|made| made.amount),
        own_number,
        list,
        formula,
        signals: signals
            .into_iter()
            .map(|(_, input)| RowSignal {
                input: input.id(),
                name: input.name.clone(),
            })
            .collect(),
    }
}

/// The value the Kinesis or the Glia of `plugged` has for `field`, if one has it. A glow without a
/// colour of its own has that of the first of `engrams`.
fn on_node(field: &str, plugged: PluggedNodes, engrams: &[&Engram]) -> Option<OnNode> {
    if let Some(kinesis) = plugged.kinesis
        && let Some(value) = (kinesis.value(field).map(NodeValue::Number))
            .or_else(|| kinesis.option(field).map(NodeValue::Option))
    {
        return Some(OnNode {
            of: NodeOf::Kinesis,
            name: kinesis.name.clone(),
            value,
        });
    }
    let glia = plugged.glia?;
    let as_drawn = || {
        let first = engrams
            .first()
            .filter(|_| field == FIELD_OUTER_GLOW_COLOUR)?;
        Some(first.look.color)
    };
    let colour = || glia.colour(field).or_else(as_drawn);
    let value = (glia.value(field).map(NodeValue::Number))
        .or_else(|| colour().map(NodeValue::Colour))
        .or_else(|| glia.option(field).map(NodeValue::Option))?;
    Some(OnNode {
        of: NodeOf::Glia,
        name: glia.name.clone(),
        value,
    })
}

/// The number of `field` on the Kinesis or the Glia, or else on the first of `engrams`; 0 if it is none.
fn own_number(field: &str, on_node: Option<&OnNode>, engrams: &[&Engram]) -> f64 {
    if let Some(NodeValue::Number(number)) = on_node.map(|on_node| on_node.value) {
        return number;
    }
    let first = engrams.first();
    let number = first.and_then(|engram| match field {
        FIELD_OUTLINE => Some(engram.look.outline_thickness),
        FIELD_DASH_SPACING => Some(engram.look.dash_spacing),
        _ => engram.number(field).map(|number| number.value),
    });
    number.unwrap_or_default()
}

fn input_of(synapse: &Synapse, input: PinId) -> Option<&ValueInput> {
    synapse.inputs().iter().find(|found| found.id() == input)
}

/// What the property `field` is on the nodes of `engrams`, each different value once.
fn own_values(field: &str, engrams: &[&Engram]) -> Option<String> {
    let mut values: Vec<String> = Vec::new();
    for value in engrams.iter().filter_map(|engram| own_value(field, engram)) {
        if !values.contains(&value) {
            values.push(value);
        }
    }
    (!values.is_empty()).then(|| values.join(", "))
}

fn own_value(field: &str, engram: &Engram) -> Option<String> {
    if let Some(option) = engram.option(field) {
        return Some(option.to_owned());
    }
    let look = &engram.look;
    let number = |value: f64| format!("{}", (value * 100.0).round() / 100.0);
    let on_off = |on: bool| if on { "on" } else { "off" }.to_owned();
    Some(match field {
        FIELD_VISIBLE => on_off(look.shown),
        FIELD_FILL => on_off(look.fill),
        FIELD_COLOUR => look.color.to_string(),
        FIELD_FILL_ALPHA => number(look.fill_alpha),
        FIELD_OUTLINE_ON => on_off(look.outline),
        FIELD_OUTLINE => number(look.outline_thickness),
        FIELD_DASH_SPACING => number(look.dash_spacing),
        FIELD_OUTLINE_COLOUR => match look.outline_color {
            Some(colour) => colour.to_string(),
            None => look.color.to_string(),
        },
        FIELD_OUTLINE_ALPHA => number(look.outline_alpha),
        FIELD_TEXT => match engram.shape() {
            Shape::TextBox(text) => format!("\"{}\"", text.content),
            _ => return None,
        },
        // WHY: a Text canvas has no words of its own; without a formula it draws nothing (D68).
        FIELD_CANVAS => "empty".to_owned(),
        own => match (engram.number(own), engram.setting(own)) {
            (Some(found), _) => number(found.value),
            (None, Some(SettingValue::OnOff(on))) => on_off(on),
            (None, _) => return None,
        },
    })
}

/// What an input is called on its Synapse's node: its row; its own name if a hand-edited file has
/// it on none.
pub fn input_label(synapse: &Synapse, input: PinId) -> Option<String> {
    let mut rows = synapse.slots.rows.iter();
    if let Some(row) = rows.find(|row| row.input == input) {
        return Some(label(&row.field));
    }
    Some(input_of(synapse, input)?.name.clone())
}

/// What a row is called: as on the Engram's node.
fn label(field: &str) -> String {
    match field {
        _ if KINESIS_PROPERTIES.contains(&field) => kinesis_rows::label(field),
        _ if is_glia_property(field) => glia_rows::row_label(field),
        _ if point_of_coordinate(field).is_some() => axis_label(field),
        FIELD_COLOUR => "Fill colour".to_owned(),
        FIELD_OUTLINE_ON => "Outline".to_owned(),
        FIELD_OUTLINE => "Outline thickness".to_owned(),
        FIELD_OUTLINE_ALIGN => "Outline alignment".to_owned(),
        _ => words(field),
    }
}

/// What a property that may be for one axis is called: `PositionX` is "Position X", `P5X` is "P5 X".
pub fn axis_label(field: &str) -> String {
    match field.strip_suffix(['X', 'Y']) {
        Some(name) => format!("{name} {}", &field[name.len()..]),
        None => field.to_owned(),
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

/// The formula a row gets for its first Signal, `piece` being its type and its input's name: the
/// value itself; a button as 0 or 1 on a number row and as a word on a text row; either of them as far as
/// its amount on a row in degrees or pixels ([`Reach`]); an axis as on
/// above 0 on an on/off row and with two decimals on a text row; and on a colour row either of
/// them going from the Engram's own colour, or the Glia's, to `picked`; on a list row a button picking between
/// two options, and nothing else (`docs/signals-and-synapses.md`, Engrams and property rows; D66).
/// `None` if the row cannot take it.
fn auto_formula(
    (field, row): (&str, ValueType),
    (piece, name): (ValueType, &str),
    inverted: bool,
    picked: Picked,
) -> Option<String> {
    if let Some(options) = list_options(field) {
        let picks = (picked.options).unwrap_or_else(|| Picks::starting(options, options[0]));
        return (piece == ValueType::Boolean).then(|| picks.formula(name));
    }
    // WHY: "the node's own colour" is the Glia's for a colour of the Glia, the Engram's otherwise.
    let owner = if is_glia_property(field) {
        "glia"
    } else {
        "engram"
    };
    let Picked { colour, amount, .. } = picked;
    let value = match (row, piece) {
        (ValueType::Number, ValueType::Number | ValueType::Boolean) => {
            let is_button = piece == ValueType::Boolean;
            let reach = Reach::of(field);
            let made =
                reach.and_then(|reach| reach.formula(field, (name, is_button), (amount, inverted)));
            match made {
                Some(made) => return Some(made),
                None if is_button => format!("({name} ? 1 : 0)"),
                None => name.to_owned(),
            }
        }
        (ValueType::Boolean, ValueType::Number) => return Some(format!("{name} > 0")),
        (ValueType::Text, ValueType::Number) => return Some(format!("format({name}, 2)")),
        (ValueType::Text, ValueType::Boolean) => {
            return Some(format!("{name} ? \"on\" : \"off\""));
        }
        (ValueType::Color, ValueType::Number) => {
            return Some(format!("lerp({owner}.{field}, {colour}, ({name} + 1) / 2)"));
        }
        (ValueType::Color, ValueType::Boolean) => {
            return Some(format!("{name} ? {colour} : {owner}.{field}"));
        }
        (row, piece) if row == piece => return Some(name.to_owned()),
        _ => return None,
    };
    Some(if inverted { format!("-{value}") } else { value })
}

/// A formula StarVizion made: the type of the row it was made for, and the colour, the two
/// options or the amount picked in it.
#[derive(Debug, Clone, Copy)]
struct Made {
    row: ValueType,
    picked: Option<Rgba>,
    picks: Option<Picks>,
    amount: Option<f64>,
}

/// Whether `formula` is one [`auto_formula`] gives a row driving `field` for the Signal on
/// `input`; `None` if it was typed by hand.
fn made_from(field: &str, input: &ValueInput, inverted: bool, formula: &str) -> Option<Made> {
    let piece = (input.value_type, input.name.as_str());
    if let Some(options) = list_options(field) {
        let picks = Picks::in_formula(&input.name, formula, options)?;
        return (input.value_type == ValueType::Boolean).then_some(Made {
            row: ValueType::Text,
            picked: None,
            picks: Some(picks),
            amount: None,
        });
    }
    let picked = colour_in(formula);
    let amount = Reach::of(field).and_then(|_| Reach::amount_in(field, formula));
    let amounts = [amount.map(Amount::Set), Some(Amount::Plain)];
    [
        ValueType::Number,
        ValueType::Boolean,
        ValueType::Color,
        ValueType::Text,
    ]
    .into_iter()
    .find_map(|row| {
        let amount = amounts.into_iter().flatten().find(|&amount| {
            let goes_to = Picked {
                amount,
                ..Picked::colour(picked.unwrap_or(FIRST_PICKED))
            };
            let made = auto_formula((field, row), piece, inverted, goes_to);
            made.as_deref() == Some(formula)
        })?;
        let blends = row == ValueType::Color && input.value_type != ValueType::Color;
        Some(Made {
            row,
            picked: picked.filter(|_| blends),
            picks: None,
            amount: match amount {
                Amount::Set(amount) if row == ValueType::Number => Some(amount),
                _ => None,
            },
        })
    })
}

/// `synapse` as it is saved to the Library, by itself: with no Signals, no Engram, no Kinesis and
/// no Glia plugged in, and without the formulas StarVizion wrote for its Signals. Typed formulas and the
/// Variables stay.
pub fn without_what_is_plugged_in(synapse: &Synapse) -> Synapse {
    let mut alone = synapse.clone();
    for row in &synapse.slots.rows {
        let formula = synapse.slots.formula(&row.field);
        let made = formula
            .zip(input_of(synapse, row.input))
            .and_then(|(formula, input)| made_from(&row.field, input, row.inverted, formula));
        if made.is_some() {
            alone.slots.set_formula(&row.field, None);
        }
    }
    let inputs = synapse.inputs().iter().map(ValueInput::id);
    for pin in inputs.chain(synapse.objects().iter().copied()) {
        alone.remove_pin(pin);
    }
    alone
}

/// The first colour written in `formula` with its alpha, as [`auto_formula`] writes one.
fn colour_in(formula: &str) -> Option<Rgba> {
    const LENGTH: usize = "#RRGGBBAA".len();
    let from = formula.find('#')?;
    literal_colour(formula.get(from..from + LENGTH)?)
}

fn refusal(row: &PropertyRow) -> &'static str {
    if row.list.is_some() {
        return "this row takes a button, which picks between two of its options";
    }
    match row.value_type {
        ValueType::Color => "this row takes a number, on/off or a colour",
        ValueType::Text => "this row takes text, a number or on/off",
        ValueType::Number | ValueType::Boolean => "this row takes a number or on/off",
    }
}

/// The Synapse at `node` and the Engrams reaching it, straight or through other Synapses'
/// drawings.
pub fn engrams_reaching<'a>(graph: &Graph, node: NodeId, library: &'a Library) -> Vec<&'a Engram> {
    crate::node_panel::engrams_reaching(graph, node, library)
}

/// The Kinesis plugged into the Synapse at `synapse`.
pub fn kinesis_on<'a>(graph: &Graph, synapse: NodeId, library: &'a Library) -> Option<&'a Kinesis> {
    let node = graph.node(graph.kinesis_on(synapse)?)?;
    match node.kind {
        NodeKind::Kinesis(id) => library.kinesis(id),
        _ => None,
    }
}

/// The Glia plugged into the Synapse at `synapse`.
pub fn glia_on<'a>(graph: &Graph, synapse: NodeId, library: &'a Library) -> Option<&'a Glia> {
    let node = graph.node(graph.glia_on(synapse)?)?;
    match node.kind {
        NodeKind::Glia(id) => library.glia(id),
        _ => None,
    }
}

/// The Kinesis and the Glia plugged into the Synapse at `synapse`.
pub fn plugged_on<'a>(graph: &Graph, synapse: NodeId, library: &'a Library) -> PluggedNodes<'a> {
    PluggedNodes {
        kinesis: kinesis_on(graph, synapse, library),
        glia: glia_on(graph, synapse, library),
    }
}

/// The rows of the Synapse at `node`, as it is now.
fn rows_at(graph: &Graph, library: &Library, node: NodeId, synapse: &Synapse) -> Vec<PropertyRow> {
    let engrams = engrams_reaching(graph, node, library);
    property_rows(synapse, &engrams, plugged_on(graph, node, library))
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
/// `node`: a new value input, wired from the piece. A row without a formula, or with only a value
/// set there, gets the formula that reads it; on any other it is one more Signal, which a formula can read. A Signal of the same
/// type whose source has gone is wired again instead. Returns the Synapse, already in the
/// library.
///
/// # Errors
///
/// Why the piece was refused; nothing is changed. It is not a value, it is on the row already, or
/// the row cannot take its type.
pub fn plug_row(
    graph: &mut Graph,
    library: &mut Library,
    (node, field): (NodeId, &str),
    from: Endpoint,
    label: &str,
) -> Result<Synapse, String> {
    let before = synapse_at(graph, library, node)?;
    let Some(row) = rows_at(graph, library, node, &before)
        .into_iter()
        .find(|row| row.field == field)
    else {
        return Err("nothing on this Synapse has that property switched on".to_owned());
    };
    let piece = match graph.output_type(from, library) {
        Ok(PinType::Value(piece)) => piece,
        Ok(PinType::Object) => {
            return Err("an Engram or a drawing goes into \"drop an Engram here\"".to_owned());
        }
        Ok(PinType::Kinesis) => {
            return Err("a Kinesis goes into \"drop a Kinesis here\"".to_owned());
        }
        Ok(PinType::Glia) => {
            return Err("a Glia goes into \"drop a Glia here\"".to_owned());
        }
        Ok(PinType::Plugin) => {
            return Err(
                "a plugin goes into \"drop a Plugin here\"; its items are read by name".to_owned(),
            );
        }
        Err(error) => return Err(error.to_string()),
    };
    let end = |input| Endpoint {
        node,
        port: Port::Pin(input),
    };
    let wired_from = |input| {
        let mut wires = graph.wires().iter();
        wires
            .find(|wire| wire.to == end(input))
            .map(|wire| wire.from)
    };
    let mut signals = row.signals.iter().map(|signal| signal.input);
    if signals.clone().any(|input| wired_from(input) == Some(from)) {
        return Err(format!("{label} is on this row already"));
    }
    let sourceless = signals.find(|&input| {
        wired_from(input).is_none()
            && input_of(&before, input).is_some_and(|input| input.value_type == piece)
    });
    let mut synapse = before.clone();
    let input = match sourceless {
        Some(input) => input,
        None => {
            let name = suggest_name(label, &synapse);
            if row.takes_a_first() {
                let target = (field, row.value_type);
                let Some(formula) = auto_formula(target, (piece, &name), false, Picked::on(&row))
                else {
                    return Err(refusal(&row).to_owned());
                };
                synapse.slots.set_formula(field, Some(&formula));
            }
            let input = synapse.add_input(&name, piece);
            let on_row = RowInput {
                field: field.to_owned(),
                input,
                inverted: false,
            };
            // WHY: the formula was made for this one, so it is the row's first.
            let at = if row.takes_a_first() {
                0
            } else {
                synapse.slots.rows.len()
            };
            synapse.slots.rows.insert(at, on_row);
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

/// Writes the Vizlet size called `name`, its number dropped on `row`, into the row's formula. No
/// wire is needed: formulas read it by name (D66).
///
/// # Errors
///
/// What to do instead, if something is on the row already.
pub fn drop_size(synapse: &mut Synapse, row: &PropertyRow, name: &str) -> Result<(), String> {
    if row.in_use() && row.only_here.is_none() {
        return Err(format!(
            "{} is in use already: type {name} into its formula",
            row.label
        ));
    }
    let target = (row.field.as_str(), row.value_type);
    let piece = (ValueType::Number, name);
    let Some(formula) = auto_formula(target, piece, false, Picked::colour(FIRST_PICKED)) else {
        return Err(format!("{} takes no number: {}", row.label, refusal(row)));
    };
    synapse.slots.set_formula(&row.field, Some(&formula));
    Ok(())
}

/// Takes the Signal on `input` off its row (D48, ×). If the formula of another row reads it, it
/// goes onto that row; else it is unplugged. A formula StarVizion made for it is made
/// again for the next Signal on the row, or goes with the last one; one typed by hand stays, and
/// shows what it no longer finds. Returns the Synapse, already in the library, or `None` if
/// `input` is on no row.
pub fn unplug_signal(
    graph: &mut Graph,
    library: &mut Library,
    node: NodeId,
    input: PinId,
) -> Option<Synapse> {
    let mut synapse = synapse_at(graph, library, node).ok()?;
    let at = synapse
        .slots
        .rows
        .iter()
        .position(|row| row.input == input)?;
    let field = synapse.slots.rows[at].field.clone();
    let gone_type = input_of(&synapse, input).map(|input| input.value_type);
    let shown = rows_at(graph, library, node, &synapse);
    let first_amount = (shown.iter().find(|row| row.field == field))
        .map_or(Amount::Plain, PropertyRow::first_amount);
    let rows = &mut synapse.slots.rows;
    let was_first = rows.iter().position(|row| row.field == field) == Some(at);
    let gone = rows.remove(at);
    let formula = synapse.slots.formula(&field);
    let made = formula
        .filter(|_| was_first)
        .zip(input_of(&synapse, input))
        .and_then(|(formula, input)| made_from(&field, input, gone.inverted, formula));
    if let Some(made) = made {
        let next = synapse.slots.rows.iter().position(|row| row.field == field);
        let formula = next.and_then(|next| {
            let row = &mut synapse.slots.rows[next];
            row.inverted = gone.inverted;
            let next = row.input;
            let next = input_of(&synapse, next)?;
            let picked = Picked {
                colour: made.picked.unwrap_or(FIRST_PICKED),
                options: made.picks,
                // WHY: as far as an axis takes a size is where a button starts from, so it would do nothing.
                amount: match made.amount {
                    Some(amount) if Some(next.value_type) == gone_type => Amount::Set(amount),
                    _ => first_amount,
                },
            };
            let piece = (next.value_type, next.name.as_str());
            auto_formula((&field, made.row), piece, gone.inverted, picked)
        });
        synapse.slots.set_formula(&field, formula.as_deref());
    }
    let shown = shown_fields(graph, library, node, &synapse);
    let others: Vec<String> = shown.into_iter().filter(|other| *other != field).collect();
    move_or_unplug(graph, &mut synapse, node, input, &others);
    library.insert_synapse(synapse.clone());
    Some(synapse)
}

/// Takes the rows driving `fields` off the Synapse at `node`, with their formulas and Signals. A Signal
/// that a row which stays reads goes onto that row. Returns the Synapse, already in the library.
pub fn take_rows_off(
    graph: &mut Graph,
    library: &mut Library,
    node: NodeId,
    fields: &[String],
) -> Option<Synapse> {
    let mut synapse = synapse_at(graph, library, node).ok()?;
    let mut shown = shown_fields(graph, library, node, &synapse);
    shown.retain(|field| !fields.contains(field));
    for field in fields {
        clear_row(graph, &mut synapse, node, field, &shown);
    }
    library.insert_synapse(synapse.clone());
    Some(synapse)
}

/// The fields of the rows the Synapse at `node` shows, in their order.
fn shown_fields(graph: &Graph, library: &Library, node: NodeId, synapse: &Synapse) -> Vec<String> {
    let rows = rows_at(graph, library, node, synapse).into_iter();
    rows.map(|row| row.field).collect()
}

/// Takes the row driving `field` off `synapse`: its Signals and its formula. `shown` are the rows
/// that stay.
fn clear_row(
    graph: &mut Graph,
    synapse: &mut Synapse,
    node: NodeId,
    field: &str,
    shown: &[String],
) {
    let inputs: Vec<PinId> = synapse.slots.row(field).map(|row| row.input).collect();
    synapse.slots.rows.retain(|row| row.field != field);
    synapse.slots.set_formula(field, None);
    for input in inputs {
        move_or_unplug(graph, synapse, node, input, shown);
    }
}

/// Puts `input`, just taken off its row, on the first of `rows` whose formula reads it, so every
/// Signal of a Synapse is on a row; if none does, it goes, with its wire.
fn move_or_unplug(
    graph: &mut Graph,
    synapse: &mut Synapse,
    node: NodeId,
    input: PinId,
    rows: &[String],
) {
    let reading = input_of(synapse, input).and_then(|input| row_reading(synapse, input, rows));
    if let Some(field) = reading {
        synapse.slots.rows.push(RowInput {
            field,
            input,
            inverted: false,
        });
        return;
    }
    graph.disconnect(Endpoint {
        node,
        port: Port::Pin(input),
    });
    synapse.remove_pin(input);
}

/// The first of `rows` whose formula reads `input`, itself or through Variables.
fn row_reading(synapse: &Synapse, input: &ValueInput, rows: &[String]) -> Option<String> {
    let mut names = vec![input.name.as_str()];
    // WHY: a Variable reads only those above it, so once down the list finds them all.
    for local in &synapse.locals {
        if names.iter().any(|name| reads(&local.expression, name)) {
            names.push(&local.name);
        }
    }
    let is_reading = |field: &&String| {
        let formula = synapse.slots.formula(field);
        formula.is_some_and(|formula| names.iter().any(|name| reads(formula, name)))
    };
    rows.iter().find(is_reading).cloned()
}

/// Takes every row off the Synapses of `graph` that nothing on them takes any more, with
/// what is plugged onto it and its wires (D48, D66): when an Engram, the Kinesis or the Glia leaves a Synapse
/// or switches a property off, nothing stays wired to a row that is no longer shown. A row another Engram still
/// takes stays. A formula typed on a row goes only when a switch took the row away: without its
/// Engram, Kinesis or Glia it waits for the next one. One typed for a Text canvas also stays while its switch is
/// off (D68). Returns every Synapse changed, already in the library.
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
        let plugged = plugged_on(graph, node, library);
        let taken = |field: &str| {
            let mut engrams = engrams.iter();
            engrams.any(|engram| engram_takes(field, engram, plugged))
        };
        let switched_off = |field: &str| match plugged.in_synapse(field) {
            Some(on) => !on,
            None => !taken(field) && engrams.iter().any(|engram| engram.has_property(field)),
        };
        let on_rows = synapse.slots.rows.iter().map(|row| row.field.as_str());
        let formulas = filled_slots(&synapse.slots);
        let gone: HashSet<String> = on_rows
            .filter(|field| !taken(field))
            .chain(
                formulas
                    .into_iter()
                    .map(|(field, _)| field)
                    .filter(|&field| field != FIELD_CANVAS && switched_off(field)),
            )
            .map(str::to_owned)
            .collect();
        if gone.is_empty() {
            continue;
        }
        let shown = shown_fields(graph, library, node, &synapse);
        let canvas = (gone.contains(FIELD_CANVAS) && switched_off(FIELD_CANVAS))
            .then(|| typed_formula(&synapse, FIELD_CANVAS))
            .flatten();
        for field in gone {
            clear_row(graph, &mut synapse, node, &field, &shown);
        }
        if let Some(formula) = canvas {
            synapse.slots.set_formula(FIELD_CANVAS, Some(&formula));
        }
        library.insert_synapse(synapse.clone());
        changed.push(synapse);
    }
    changed
}

/// Follows the points of the Path `engram`, just renumbered, on every Synapse of `graph` it reaches
/// (Refactor 23c): the rows of the points that went are taken off first, with what was plugged onto
/// them, then the rows of the points that moved take their new names (`P5X` becomes `P6X`), and so
/// does what any formula there reads of the Engram (`engram.P5X`). Returns every Synapse changed,
/// already in the library.
pub fn renumber_points(
    graph: &mut Graph,
    library: &mut Library,
    engram: EngramId,
    renumbered: &Renumbered,
) -> Vec<Synapse> {
    let coordinates = |point: &str| [format!("{point}X"), format!("{point}Y")];
    let gone: Vec<String> = renumbered
        .gone
        .iter()
        .flat_map(|p| coordinates(p))
        .collect();
    let renamed: Vec<(String, String)> = (renumbered.renamed.iter())
        .flat_map(|(old, new)| coordinates(old).into_iter().zip(coordinates(new)))
        .collect();
    let renames: Vec<(&str, &str)> = renamed.iter().map(|(old, new)| (&**old, &**new)).collect();
    let synapses: Vec<NodeId> = graph
        .nodes()
        .iter()
        .filter(|node| matches!(node.kind, NodeKind::Synapse(_)))
        .map(|node| node.id)
        .filter(|&node| {
            let reaching = engrams_reaching(graph, node, library);
            reaching.iter().any(|reached| reached.id() == engram)
        })
        .collect();
    let mut changed = Vec::new();
    for node in synapses {
        let Ok(before) = synapse_at(graph, library, node) else {
            continue;
        };
        let mut synapse = before.clone();
        let shown = shown_fields(graph, library, node, &synapse);
        let shown: Vec<String> = shown.into_iter().filter(|f| !gone.contains(f)).collect();
        for field in &gone {
            clear_row(graph, &mut synapse, node, field, &shown);
        }
        rename_fields(&mut synapse, &renames);
        if synapse != before {
            library.insert_synapse(synapse.clone());
            changed.push(synapse);
        }
    }
    changed
}

/// Gives the rows and slots of `synapse` that drive a field in `renames` its new name, all at once,
/// and so what its formulas read of the Engram.
fn rename_fields(synapse: &mut Synapse, renames: &[(&str, &str)]) {
    let new_name = |name: &str| {
        let renamed = renames.iter().find(|(old, _)| *old == name);
        renamed.map(|(_, new)| (*new).to_owned())
    };
    for row in &mut synapse.slots.rows {
        if let Some(new) = new_name(&row.field) {
            row.field = new;
        }
    }
    for slot in &mut synapse.slots.settings {
        if let Some(new) = new_name(&slot.name) {
            slot.name = new;
        }
    }
    pin_names::rename_engram_fields(synapse, renames);
    let copies = &mut synapse.copies;
    if let Some(text) = starcalc::rename_in_copies(&copies.text, renames, |_| None) {
        copies.text = text;
    }
}

/// The formula of the row driving `field` if it was typed by hand, not made for its first Signal.
fn typed_formula(synapse: &Synapse, field: &str) -> Option<String> {
    let formula = synapse.slots.formula(field)?;
    let made = synapse.slots.row(field).next().and_then(|row| {
        let input = input_of(synapse, row.input)?;
        made_from(field, input, row.inverted, formula)
    });
    made.is_none().then(|| formula.to_owned())
}

/// Empties the Canvas formula of every Synapse that `before`, an Engram just edited, reaches, if
/// its shape went from a Text box to a Text canvas or back (D68). A Synapse another Text canvas
/// reaches keeps it. Returns every Synapse changed, already in the library.
pub fn clear_canvas_on_shape_change(
    graph: &Graph,
    library: &mut Library,
    before: &Engram,
) -> Vec<Synapse> {
    let id = before.id();
    let Some(after) = library.engram(id) else {
        return Vec::new();
    };
    let switched = matches!(
        (before.shape(), after.shape()),
        (Shape::TextBox(_), Shape::TextCanvas(_)) | (Shape::TextCanvas(_), Shape::TextBox(_))
    );
    if !switched {
        return Vec::new();
    }
    let mut changed = Vec::new();
    for node in graph.nodes() {
        let Ok(mut synapse) = synapse_at(graph, library, node.id) else {
            continue;
        };
        if synapse.slots.formula(FIELD_CANVAS).is_none()
            || !loses_its_canvas(&engrams_reaching(graph, node.id, library), id)
        {
            continue;
        }
        synapse.slots.set_formula(FIELD_CANVAS, None);
        library.insert_synapse(synapse.clone());
        changed.push(synapse);
    }
    changed
}

/// Whether the Engram `switched` is among `engrams` and no other one is a Text canvas.
fn loses_its_canvas(engrams: &[&Engram], switched: EngramId) -> bool {
    engrams.iter().any(|engram| engram.id() == switched)
        && !engrams
            .iter()
            .any(|engram| engram.id() != switched && engram.has_property(FIELD_CANVAS))
}

/// Whether `formula` reads `name`.
fn reads(formula: &str, name: &str) -> bool {
    // WHY: renaming finds whole names the way StarCalc reads them, skipping `engram.<name>`,
    // quoted text and numbers; a name it would rename is one the formula reads.
    starcalc::rename_names(formula, &[(name, "_")]).is_some()
}

/// Turns the first Signal on the Position X or Y row, or on Rotation, the other way, its formula made
/// again (D48). Returns whether anything changed: nothing does on a row with nothing plugged on.
pub fn toggle_inverted(synapse: &mut Synapse, field: &str) -> bool {
    if !matches!(field, FIELD_POSITION_X | FIELD_POSITION_Y | FIELD_ROTATION) {
        return false;
    }
    let formula = synapse.slots.formula(field).map(str::to_owned);
    let Some(at) = synapse.slots.rows.iter().position(|row| row.field == field) else {
        return false;
    };
    let row = &mut synapse.slots.rows[at];
    row.inverted = !row.inverted;
    let (input, inverted) = (row.input, row.inverted);
    let Some(input) = input_of(synapse, input) else {
        return false;
    };
    let piece = (input.value_type, input.name.as_str());
    let target = (field, ValueType::Number);
    let made = formula.and_then(|formula| made_from(field, input, !inverted, &formula));
    let picked = Picked {
        amount: made
            .and_then(|made| made.amount)
            .map_or(Amount::First { own: 0.0 }, Amount::Set),
        ..Picked::colour(FIRST_PICKED)
    };
    let formula = auto_formula(target, piece, inverted, picked);
    synapse.slots.set_formula(field, formula.as_deref());
    true
}

/// Half the window that way: how many pixels it is from its centre to the edge that Position X or Y
/// goes to.
pub fn half_window(field: &str, size: VizletSize) -> f64 {
    let length = if field == FIELD_POSITION_Y {
        size.height
    } else {
        size.width
    };
    length / 2.0
}

/// Gives the plain numbers typed on the Position rows that a Kinesis feeds its other units, where
/// `after` switched them, so the drawing stays where it is in a Vizlet of `size` (D69). Any other
/// formula stays as it was typed. Returns every Synapse changed, already in the library.
pub fn convert_typed_positions(
    graph: &Graph,
    library: &mut Library,
    (before, after): (&Kinesis, &Kinesis),
    size: VizletSize,
) -> Vec<Synapse> {
    let is_it = |node: &&Node| node.kind == NodeKind::Kinesis(after.id());
    let Some(kinesis) = graph.nodes().iter().find(is_it).map(|node| node.id) else {
        return Vec::new();
    };
    let mut changed = Vec::new();
    for node in graph.synapses_of_kinesis(kinesis) {
        let Ok(before_edit) = synapse_at(graph, library, node) else {
            continue;
        };
        let mut synapse = before_edit.clone();
        for field in [FIELD_POSITION_X, FIELD_POSITION_Y] {
            let Some(units) = before
                .units(field)
                .filter(|_| before.units(field) != after.units(field))
            else {
                continue;
            };
            let typed = synapse.slots.formula(field);
            if let Some(number) = typed.and_then(|text| text.trim().parse::<f64>().ok()) {
                let number = units.converted(number, half_window(field, size));
                synapse.slots.set_formula(field, Some(&number.to_string()));
            }
        }
        if synapse != before_edit {
            library.insert_synapse(synapse.clone());
            changed.push(synapse);
        }
    }
    changed
}

/// Gives the row driving `field` the formula `text`, typed by hand. Blank text gives a row with
/// a Signal on it that Signal's formula back, and empties any other.
pub fn set_row_formula(synapse: &mut Synapse, row: &PropertyRow, text: &str) {
    if text.trim().is_empty() {
        remake(synapse, row, Picked::on(row));
    } else {
        synapse.slots.set_formula(&row.field, Some(text));
    }
}

/// Gives `row`, one of the Kinesis or the Glia, `value` in this Synapse only: it becomes the row's
/// formula, and the node keeps its own (Alan, 2026-12-27, D88).
pub fn set_only_here(synapse: &mut Synapse, row: &PropertyRow, value: NodeValue) {
    synapse
        .slots
        .set_formula(&row.field, Some(&value.formula()));
}

/// The gradient `rows`, a Synapse's, show on its bar: the Glia's, with the values set there by hand.
/// What a Signal or a formula drives is as on the Glia.
pub fn gradient_on(gradient: &Gradient, rows: &[&PropertyRow]) -> Gradient {
    let mut shown = gradient.clone();
    for row in rows {
        match (row.gradient_part(), row.only_here) {
            (Some(part), Some(NodeValue::Number(number))) => shown.set_number(part, number),
            (Some(GradientProperty::Colour(at)), Some(NodeValue::Colour(colour))) => {
                if let Some(own) = shown.colour_mut(at) {
                    *own = colour;
                }
            }
            _ => {}
        }
    }
    shown
}

/// Sets on their rows, in this Synapse only, the stops that were changed on its bar from `before` to
/// `after`.
pub fn set_on_bar(
    synapse: &mut Synapse,
    rows: &[&PropertyRow],
    (before, after): (&Gradient, &Gradient),
) {
    for row in rows {
        let Some(part) = row.gradient_part() else {
            continue;
        };
        if let Some(number) = after.number(part)
            && before.number(part) != Some(number)
        {
            set_only_here(synapse, row, NodeValue::Number(number));
        }
        if let Some(colour) = after.colour(part)
            && before.colour(part) != Some(colour)
        {
            set_only_here(synapse, row, NodeValue::Colour(colour));
        }
    }
}

/// What a plugin's item writes into a Canvas formula (D72): its name for a text, and what a Signal
/// of its type gives on a text row otherwise, in brackets where `+` would split it. `None` for a
/// colour, which a text row refuses.
pub fn item_formula(item: &PluginInput) -> Option<String> {
    let piece = (model_type(item.value_type), item.name.as_str());
    let formula = auto_formula(
        (FIELD_CANVAS, ValueType::Text),
        piece,
        false,
        Picked::colour(FIRST_PICKED),
    )?;
    Some(match piece.0 {
        ValueType::Boolean => format!("({formula})"),
        _ => formula,
    })
}

/// Puts `piece`, what a plugin's item writes, into the formula of `row` at the character `at`, or
/// at its end (D72).
pub fn put_in_formula(synapse: &mut Synapse, row: &PropertyRow, piece: &str, at: Option<usize>) {
    let formula = synapse.slots.formula(&row.field).unwrap_or_default();
    let joined = joined(formula, at, piece);
    set_row_formula(synapse, row, &joined);
}

/// Puts `piece` of the StarCalc area into the formula of `row`, let go on the row. On a row with nothing
/// on it, a piece that holds a value gets the formula a Signal of its type does; otherwise it goes at
/// the end, or into the first gap.
///
/// # Errors
///
/// Why the piece was refused; nothing is changed.
pub fn put_piece(synapse: &mut Synapse, row: &PropertyRow, piece: &Piece) -> Result<(), String> {
    let Some(inside) = &piece.inside else {
        return Err("this goes on a line of its own in STARCALC".to_owned());
    };
    let is_first = row.takes_a_first();
    let is_words = row.value_type == ValueType::Text && row.list.is_none();
    let written = match piece.value_type {
        Some(value_type) if is_first || is_words => {
            let target = (row.field.as_str(), row.value_type);
            let value = (value_type, inside.as_str());
            // WHY: a Signal goes from -1 to 1 or is on or off; any other number may be in the row's unit.
            let is_signal = synapse.inputs().iter().any(|input| input.name == *inside);
            let mut picked = Picked::on(row);
            if !is_signal && value_type != ValueType::Boolean {
                picked.amount = Amount::Plain;
            }
            let formula = auto_formula(target, value, false, picked);
            let formula = formula.ok_or_else(|| refusal(row).to_owned())?;
            match value_type {
                // WHY: a `+` after it would be part of its last choice.
                ValueType::Boolean if !is_first => format!("({formula})"),
                _ => formula,
            }
        }
        _ => inside.clone(),
    };
    let before = row.formula.as_deref().filter(|_| !is_first);
    let formula = starcalc_area::at_the_end(before.unwrap_or_default(), &written);
    synapse.slots.set_formula(&row.field, Some(&formula));
    Ok(())
}

/// `formula` with `piece` put in at the character `at`, or at its end, with ` + ` between it and a
/// name, words or a bracket beside it. It never goes inside "words" or a name: after them.
fn joined(formula: &str, at: Option<usize>, piece: &str) -> String {
    let chars: Vec<char> = formula.chars().collect();
    let mut at = at.unwrap_or(chars.len()).min(chars.len());
    let quotes = chars[..at].iter().filter(|&&c| c == '"').count();
    if quotes % 2 == 1 {
        let closing = chars[at..].iter().position(|&c| c == '"');
        at = closing.map_or(chars.len(), |closing| at + closing + 1);
    }
    let in_name = |c: char| c.is_alphanumeric() || c == '_';
    while at > 0 && at < chars.len() && in_name(chars[at - 1]) && in_name(chars[at]) {
        at += 1;
    }
    let before: String = chars[..at].iter().collect();
    let after: String = chars[at..].iter().collect();
    let (before, after) = (before.trim_end(), after.trim_start());
    let ends_a_value = |c: char| in_name(c) || c == '"' || c == ')';
    let starts_a_value = |c: char| in_name(c) || c == '"' || c == '(';
    let before = match before.chars().last() {
        None => String::new(),
        Some(last) if ends_a_value(last) => format!("{before} + "),
        Some(_) => format!("{before} "),
    };
    let after = match after.chars().next() {
        None => String::new(),
        Some(first) if starts_a_value(first) => format!(" + {after}"),
        Some(_) => format!(" {after}"),
    };
    format!("{before}{piece}{after}")
}

/// Gives `row` the formula made for its first Signal, going to `picked` on a colour row. Without
/// a Signal it is emptied.
pub fn set_picked(synapse: &mut Synapse, row: &PropertyRow, picked: Rgba) {
    remake(
        synapse,
        row,
        Picked {
            colour: picked,
            ..Picked::on(row)
        },
    );
}

/// Gives `row`, one in degrees or pixels, the formula made for its first Signal, going as far as
/// `amount`.
pub fn set_amount(synapse: &mut Synapse, row: &PropertyRow, amount: f64) {
    let picked = Picked {
        amount: Amount::Set(amount),
        ..Picked::on(row)
    };
    remake(synapse, row, picked);
}

/// Gives `row` the formula made for its first Signal, a button, picking between the two options
/// of `picks` (the Off = and On = pickers, D66).
pub fn set_picks(synapse: &mut Synapse, row: &PropertyRow, picks: Picks) {
    let picked = Picked {
        options: Some(picks),
        ..Picked::on(row)
    };
    remake(synapse, row, picked);
}

/// Gives `row` the formula made for its first Signal, going to what `picked` holds. Without a
/// Signal it is emptied.
fn remake(synapse: &mut Synapse, row: &PropertyRow, picked: Picked) {
    let first = row.signals.first();
    let made = first
        .and_then(|signal| input_of(synapse, signal.input))
        .and_then(|input| {
            let piece = (input.value_type, input.name.as_str());
            let target = (row.field.as_str(), row.value_type);
            auto_formula(target, piece, row.inverted, picked)
        });
    synapse.slots.set_formula(&row.field, made.as_deref());
}

/// A colour typed as a literal, `#RRGGBBAA`, which a colour button can show.
pub fn literal_colour(formula: &str) -> Option<Rgba> {
    Rgba::try_from(formula.trim().to_owned()).ok()
}

/// The model's type for a StarCalc type: the two have the same four.
pub fn model_type(value_type: starcalc::ValueType) -> ValueType {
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

    /// A Synapse with `engrams` and a Kinesis with Rotation switched on plugged in, and an axis and a button on the graph.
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
        let mut kinesis = Kinesis::new("Move");
        kinesis.set_in_synapse("Rotation", true);
        let kind = NodeKind::Kinesis(kinesis.id());
        library.insert_kinesis(kinesis);
        let from = graph.add_node(kind, at, &library).unwrap();
        let end = |node, port| Endpoint { node, port };
        let (from, to) = (end(from, Port::Fixed), end(node, Port::Kinesis));
        graph.connect(from, to, &library).unwrap();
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
            let plugged = plugged_on(&self.graph, self.synapse, &self.library);
            property_rows(self.synapse(), &engrams, plugged)
        }

        fn kinesis(&self) -> Kinesis {
            let kinesis = kinesis_on(&self.graph, self.synapse, &self.library);
            kinesis.unwrap().clone()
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

        /// × on the Signal at `at` of the row driving `field`.
        fn unplug(&mut self, field: &str, at: usize) -> Synapse {
            let input = self.row(field).signals[at].input;
            let (graph, library) = (&mut self.graph, &mut self.library);
            unplug_signal(graph, library, self.synapse, input).unwrap()
        }

        /// Edits the Engram plugged in at place `at`.
        fn edit(&mut self, at: usize, edit: impl FnOnce(&mut Engram)) {
            let mut engrams = self
                .graph
                .nodes()
                .iter()
                .filter_map(|node| match node.kind {
                    NodeKind::Engram(id) => Some(id),
                    _ => None,
                });
            let id = engrams.nth(at).unwrap();
            let mut engram = self.library.engram(id).unwrap().clone();
            edit(&mut engram);
            self.library.insert_engram(engram);
        }

        fn switch(&mut self, at: usize, field: &str, on: bool) {
            self.edit(at, |engram| engram.set_in_synapse(field, on));
        }

        fn drop_rows(&mut self) -> Vec<Synapse> {
            drop_rows_without_engram(&mut self.graph, &mut self.library)
        }
    }

    #[test]
    fn a_point_switched_on_has_a_row_for_x_and_one_for_y() {
        let mut path = engram("Zigzag", "Path");
        path.set_in_synapse("Colour", false);
        path.set_in_synapse("P2", true);
        let synapse = Synapse::new("Pull");
        let rows = property_rows(&synapse, &[&path], PluggedNodes::default());
        let shown: Vec<(&str, &str, Option<&str>)> = rows
            .iter()
            .map(|row| (row.field.as_str(), row.label.as_str(), row.own.as_deref()))
            .collect();
        assert_eq!(
            shown,
            [("P2X", "P2 X", Some("0")), ("P2Y", "P2 Y", Some("-10"))]
        );
        assert_eq!(label("StartX"), "Start X");
    }

    #[test]
    fn a_point_taken_away_takes_its_rows_and_those_after_it_are_renumbered() {
        use starvizion_model::Local;
        let mut bench = bench(&[("Zigzag", "Path")]);
        bench.switch(0, "P2", true);
        bench.switch(0, "P3", true);
        bench.plug("P3X", bench.axis, "Axis1").unwrap();
        bench.plug("P2X", bench.button, "Button1").unwrap();
        let mut synapse = bench.synapse().clone();
        synapse.slots.set_setting("P2Y", "time * 5");
        synapse.locals.push(Local {
            name: "Far".to_owned(),
            expression: "engram.P3X + engram.P2X * 0".to_owned(),
        });
        bench.library.insert_synapse(synapse);
        let mut renumbered = None;
        bench.edit(0, |engram| {
            let points = engram.points().to_vec();
            let kept = [0, 2].map(|was| (Some(was), points[was].clone()));
            renumbered = Some(engram.set_path_points(kept.to_vec()));
        });
        let engram = engrams_reaching(&bench.graph, bench.synapse, &bench.library)[0].id();
        let (graph, library) = (&mut bench.graph, &mut bench.library);
        let changed = renumber_points(graph, library, engram, &renumbered.unwrap());
        assert_eq!(changed.len(), 1);

        let synapse = bench.synapse();
        let fields: Vec<&str> = synapse
            .slots
            .rows
            .iter()
            .map(|row| row.field.as_str())
            .collect();
        assert_eq!(fields, ["P2X"], "P3's Signal is P2's now, and P2's went");
        assert_eq!(synapse.slots.setting("P2Y"), None, "with its formula");
        assert_eq!(synapse.locals[0].expression, "engram.P2X + engram.P2X * 0");
        assert_eq!(bench.row("P2X").signals.len(), 1);
        let button = bench.button;
        let wired = bench
            .graph
            .wires()
            .iter()
            .filter(|wire| wire.from == button);
        assert_eq!(wired.count(), 0, "unplugged");
    }

    #[test]
    fn what_a_devices_signals_feed_is_named_by_the_row_and_the_synapse() {
        let mut bench = bench(&[("Circle", "Circle")]);
        bench.plug("PositionX", bench.axis, "Axis1").unwrap();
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
    fn a_new_engrams_rows_are_the_synapses_own_and_its_fill_colour() {
        let bench = bench(&[("New Circle", "Circle"), ("New Square", "Square")]);
        let rows = bench.rows();
        let fields: Vec<&str> = rows.iter().map(|row| row.field.as_str()).collect();
        let own = ["PositionX", "PositionY", "Rotation", "Colour"];
        assert_eq!(fields, own);
        assert!(rows.iter().all(|row| !row.in_use() && row.only.is_none()));
        assert_eq!(bench.row("PositionX").units, Some(Units::Fit));
    }

    #[test]
    fn a_text_engrams_text_row_comes_after_colour() {
        let bench = bench(&[("Chat", "Text box"), ("Box", "Rectangle")]);
        let rows = bench.rows();
        let fields: Vec<&str> = rows.iter().map(|row| row.field.as_str()).collect();
        assert_eq!(
            &fields[..5],
            ["PositionX", "PositionY", "Rotation", "Colour", "Text"]
        );
        assert_eq!(bench.row("Text").only.as_deref(), Some("Chat only"));
    }

    #[test]
    fn a_switched_on_property_is_a_row_with_the_value_from_its_node() {
        let mut bench = bench(&[("Dot", "Square"), ("Box", "Square")]);
        bench.switch(0, "CornerRadius", true);
        let row = bench.row("CornerRadius");
        assert_eq!(row.label, "Corner radius");
        assert_eq!(row.only.as_deref(), Some("Dot only"));

        for engram in [0, 1] {
            bench.switch(engram, "Width", true);
            bench.switch(engram, "Outline", true);
        }
        bench.edit(1, |engram| engram.look.outline_thickness = 7.126);
        let row = bench.row("Width");
        assert_eq!(row.only, None);
        assert_eq!(row.own.as_deref(), Some("40"));
        assert_eq!(bench.row("Outline").own.as_deref(), Some("2, 7.13"));
        assert_eq!(bench.row("Outline").label, "Outline thickness");
        assert_eq!(bench.row("Colour").own.as_deref(), Some("#FFFFFFFF"));
        assert_eq!(bench.row("PositionX").own, None, "an Engram has no place");
    }

    #[test]
    fn a_property_switched_off_takes_its_signals_and_its_formula_along() {
        let mut bench = bench(&[("Dot", "Square"), ("Box", "Square")]);
        for engram in [0, 1] {
            bench.switch(engram, "Width", true);
        }
        bench.switch(0, "Height", true);
        bench.plug("Width", bench.axis, "Axis1").unwrap();
        let mut synapse = bench.synapse().clone();
        synapse.slots.set_setting("Height", "time * 5");
        bench.library.insert_synapse(synapse);

        bench.switch(0, "Width", false);
        assert!(bench.drop_rows().is_empty(), "Box still takes it");
        bench.switch(1, "Width", false);
        bench.switch(0, "Height", false);
        assert_eq!(bench.drop_rows().len(), 1);

        assert!(bench.synapse().inputs().is_empty());
        assert_eq!(bench.synapse().slots, Default::default());
        assert_eq!(bench.graph.wires().len(), 3, "the Engrams'");
        bench.switch(0, "Width", true);
        assert!(!bench.row("Width").in_use());
    }

    #[test]
    fn a_signal_another_row_reads_moves_there_when_its_row_goes() {
        let mut bench = bench(&[("Dot", "Square")]);
        bench.switch(0, "Width", true);
        let mut synapse = bench.plug("Width", bench.axis, "Axis1").unwrap();
        synapse.slots.set_formula("PositionY", Some("Axis1 * 2"));
        bench.library.insert_synapse(synapse);

        bench.switch(0, "Width", false);
        bench.drop_rows();

        assert_eq!(bench.row("PositionY").signals.len(), 1);
        assert_eq!(bench.row("PositionY").formula.as_deref(), Some("Axis1 * 2"));
        assert_eq!(bench.graph.wires().len(), 3, "still wired");
    }

    #[test]
    fn a_signal_on_a_row_is_a_wired_input_read_by_the_rows_formula() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let synapse = bench.plug("PositionX", bench.axis, "Axis1").unwrap();

        assert_eq!(synapse.slots.formula("PositionX"), Some("Axis1"));
        let input = synapse.inputs()[0].id();
        assert_eq!(synapse.slots.row("PositionX").next().unwrap().input, input);
        assert_eq!(bench.graph.wires().len(), 3, "the Engram's and the axis's");
        let row = bench.row("PositionX");
        let signal = RowSignal {
            input,
            name: "Axis1".to_owned(),
        };
        assert_eq!(row.signals, [signal]);
        assert!(!row.typed);
    }

    #[test]
    fn a_button_on_a_number_row_is_0_or_1_and_an_axis_on_an_on_off_row_is_on_above_0() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        bench.switch(0, "Fill", true);
        bench.plug("PositionY", bench.button, "Button1").unwrap();
        let synapse = bench.plug("Fill", bench.axis, "Axis1").unwrap();
        assert_eq!(
            synapse.slots.formula("PositionY"),
            Some("(Button1 ? 1 : 0)")
        );
        assert_eq!(synapse.slots.setting("Fill"), Some("Axis1 > 0"));
    }

    #[test]
    fn a_signal_on_the_glias_shadow_colour_goes_from_the_glias_colour_to_the_one_picked() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let mut glia = Glia::new("Shade");
        glia.set_in_synapse("ShadowAlpha", true);
        glia.set_in_synapse("ShadowColour", true);
        let kind = NodeKind::Glia(glia.id());
        bench.library.insert_glia(glia);
        let at = GraphPosition::default();
        let node = bench.graph.add_node(kind, at, &bench.library).unwrap();
        let end = |node, port| Endpoint { node, port };
        let (from, to) = (end(node, Port::Fixed), end(bench.synapse, Port::Glia));
        bench.graph.connect(from, to, &bench.library).unwrap();

        let row = bench.row("ShadowColour");
        assert_eq!(
            (row.label.as_str(), row.value_type),
            ("Shadow colour", ValueType::Color)
        );
        let own = row.on_node.map(|on| on.value);
        assert_eq!(
            own,
            Some(NodeValue::Colour(Rgba::BLACK)),
            "the Glia's colour"
        );
        assert_eq!(
            bench.row("ShadowAlpha").on_node.unwrap().value,
            NodeValue::Number(0.0)
        );

        let synapse = bench.plug("ShadowColour", bench.button, "Fire").unwrap();
        let formula = Some("Fire ? #FF0000FF : glia.ShadowColour");
        assert_eq!(synapse.slots.formula("ShadowColour"), formula);
        bench.unplug("ShadowColour", 0);
        let synapse = bench.plug("ShadowColour", bench.axis, "Axis1").unwrap();
        assert_eq!(
            synapse.slots.formula("ShadowColour"),
            Some("lerp(glia.ShadowColour, #FF0000FF, (Axis1 + 1) / 2)")
        );
        let row = bench.row("ShadowColour");
        assert_eq!((row.picked, row.typed), (Some(FIRST_PICKED), false));
        let blue = Rgba::opaque(0, 0, 0xFF);
        let mut synapse = bench.synapse().clone();
        set_picked(&mut synapse, &row, blue);
        bench.library.insert_synapse(synapse);
        assert_eq!(bench.row("ShadowColour").picked, Some(blue));
    }

    #[test]
    fn a_text_row_takes_a_number_and_a_button_as_words() {
        let mut bench = bench(&[("Chat", "Text box")]);
        let synapse = bench.plug("Text", bench.axis, "Axis1").unwrap();
        assert_eq!(synapse.slots.text.as_deref(), Some("format(Axis1, 2)"));
        bench.unplug("Text", 0);
        let synapse = bench.plug("Text", bench.button, "Button1").unwrap();
        let words = Some("Button1 ? \"on\" : \"off\"");
        assert_eq!(synapse.slots.text.as_deref(), words);
    }

    #[test]
    fn a_signal_on_a_colour_row_goes_to_a_colour_picked_beside_it() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        bench.switch(0, "OutlineColour", true);
        let synapse = bench.plug("Colour", bench.button, "Fire").unwrap();
        let formula = Some("Fire ? #FF0000FF : engram.Colour");
        assert_eq!(synapse.slots.color.as_deref(), formula);
        let synapse = bench.plug("OutlineColour", bench.axis, "Axis1").unwrap();
        assert_eq!(
            synapse.slots.formula("OutlineColour"),
            Some("lerp(engram.OutlineColour, #FF0000FF, (Axis1 + 1) / 2)")
        );

        let blue = Rgba::opaque(0, 0, 0xFF);
        for field in ["Colour", "OutlineColour"] {
            let row = bench.row(field);
            assert_eq!(row.picked, Some(FIRST_PICKED));
            let mut synapse = bench.synapse().clone();
            set_picked(&mut synapse, &row, blue);
            bench.library.insert_synapse(synapse);
            let row = bench.row(field);
            assert_eq!((row.picked, row.typed), (Some(blue), false));
        }

        let mut synapse = bench.synapse().clone();
        set_row_formula(&mut synapse, &bench.row("Colour"), "#00FF00FF");
        bench.library.insert_synapse(synapse);
        let row = bench.row("Colour");
        assert_eq!((row.picked, row.typed), (None, true));
    }

    #[test]
    fn a_button_on_a_list_row_picks_between_two_options_and_an_axis_or_a_text_is_refused() {
        let mut bench = bench(&[("New Star", "Star")]);
        bench.switch(0, "OutlineStyle", true);
        let row = bench.row("OutlineStyle");
        assert_eq!(row.label, "Outline style");
        assert_eq!(row.own.as_deref(), Some("Solid"));
        let list = row.list.unwrap();
        assert_eq!(list.options, ["Solid", "Dashed", "Dotted"]);
        assert_eq!((list.now, list.picks), ("Solid", None));
        let before = (bench.synapse().clone(), bench.graph.clone());
        let refused = bench.plug("OutlineStyle", bench.axis, "Axis1").unwrap_err();
        assert!(refused.contains("takes a button"), "{refused}");
        let mut synapse = bench.synapse().clone();
        assert!(drop_size(&mut synapse, &row, VIZLET_WIDTH).is_err());
        assert_eq!((bench.synapse().clone(), bench.graph.clone()), before);

        let synapse = bench.plug("OutlineStyle", bench.button, "Fire").unwrap();

        let formula = synapse.slots.formula("OutlineStyle");
        assert_eq!(
            formula,
            Some("Fire ? Dashed : Solid"),
            "Off on its own, On the next"
        );
        let row = bench.row("OutlineStyle");
        let picks = Picks {
            off: "Solid",
            on: "Dashed",
        };
        assert_eq!((row.list.unwrap().picks, row.typed), (Some(picks), false));
        bench.plug("OutlineStyle", bench.axis, "Axis1").unwrap();
        assert_eq!(
            bench.row("OutlineStyle").signals.len(),
            2,
            "a second of any type"
        );
    }

    #[test]
    fn off_starts_on_the_engrams_option_and_the_pickers_are_kept_in_the_formula() {
        let mut bench = bench(&[("New Star", "Star")]);
        bench.edit(0, |engram| {
            engram.set_in_synapse("OutlineAlign", true);
            engram.set_option("OutlineAlign", "Outside");
        });
        bench.plug("OutlineAlign", bench.button, "Fire").unwrap();
        let row = bench.row("OutlineAlign");
        assert_eq!(
            row.formula.as_deref(),
            Some("Fire ? Inside : Outside"),
            "On is the first other one"
        );

        let mut synapse = bench.synapse().clone();
        let picks = Picks {
            off: "Centre",
            on: "Outside",
        };
        set_picks(&mut synapse, &row, picks);
        bench.library.insert_synapse(synapse);
        let row = bench.row("OutlineAlign");
        assert_eq!(row.formula.as_deref(), Some("Fire ? Outside : Centre"));
        assert_eq!(row.list.unwrap().picks, Some(picks));

        let mut synapse = bench.synapse().clone();
        set_row_formula(&mut synapse, &row, "Fire ? Inside : Wavy");
        bench.library.insert_synapse(synapse);
        let row = bench.row("OutlineAlign");
        assert_eq!((row.list.unwrap().picks, row.typed), (None, true), "typed");
        let mut synapse = bench.synapse().clone();
        set_row_formula(&mut synapse, &row, " ");
        bench.library.insert_synapse(synapse);
        let row = bench.row("OutlineAlign");
        assert_eq!(row.formula.as_deref(), Some("Fire ? Inside : Outside"));
        assert!(
            without_what_is_plugged_in(bench.synapse())
                .slots
                .settings
                .is_empty()
        );
    }

    #[test]
    fn a_grid_that_stops_using_a_setting_takes_its_row_along() {
        let mut bench = bench(&[("Back", "Grid")]);
        bench.switch(0, "Columns", true);
        bench.switch(0, "Border", true);
        bench.plug("Columns", bench.button, "Fire").unwrap();
        bench.plug("Border", bench.button, "Fire").unwrap();
        assert_eq!(bench.drop_rows(), []);
        bench.edit(0, |engram| {
            engram.set_option("GridStyle", "Polar");
        });
        assert_eq!(bench.drop_rows().len(), 1);
        assert_eq!(bench.synapse().slots.formula("Columns"), None);
        assert!(bench.synapse().slots.formula("Border").is_some());
    }

    #[test]
    fn x_on_a_list_rows_button_gives_its_pickers_to_the_next_button() {
        let mut bench = bench(&[("New Line", "Line"), ("Label", "Text box")]);
        bench.switch(0, "EndCaps", true);
        bench.switch(1, "LinesGrow", true);
        assert_eq!(bench.row("EndCaps").only.as_deref(), Some("New Line only"));
        assert_eq!(bench.row("LinesGrow").own.as_deref(), Some("Both"));
        bench.plug("EndCaps", bench.button, "Fire").unwrap();
        let mut synapse = bench.synapse().clone();
        let picks = Picks {
            off: "Square",
            on: "Flat",
        };
        set_picks(&mut synapse, &bench.row("EndCaps"), picks);
        bench.library.insert_synapse(synapse);
        let other = Endpoint {
            port: Port::Signal(SignalKind::Button, NonZeroU16::new(2).unwrap()),
            ..bench.button
        };
        bench.plug("EndCaps", other, "Fire 2").unwrap();

        let synapse = bench.unplug("EndCaps", 0);

        assert_eq!(
            synapse.slots.formula("EndCaps"),
            Some("Fire2 ? Flat : Square")
        );
        let synapse = bench.unplug("EndCaps", 0);
        assert_eq!(
            synapse.slots.formula("EndCaps"),
            None,
            "it went with the last"
        );
    }

    #[test]
    fn a_row_refuses_an_engram_and_a_first_signal_it_cannot_show() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let circle = bench.graph.wires()[0].from;
        let before = (bench.synapse().clone(), bench.graph.clone());

        assert!(bench.plug("PositionX", circle, "New Circle").is_err());
        assert!(
            bench.plug("Width", bench.axis, "Axis1").is_err(),
            "switched off"
        );

        assert_eq!((bench.synapse().clone(), bench.graph.clone()), before);
    }

    #[test]
    fn a_second_signal_of_any_type_is_listed_and_changes_nothing() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        bench.plug("PositionX", bench.axis, "Axis1").unwrap();
        let synapse = bench.plug("PositionX", bench.button, "Button1").unwrap();

        assert_eq!(synapse.slots.formula("PositionX"), Some("Axis1"));
        let row = bench.row("PositionX");
        let names: Vec<&str> = row.signals.iter().map(|on| on.name.as_str()).collect();
        assert_eq!(names, ["Axis1", "Button1"]);
        assert!(!row.typed);
        assert_eq!(bench.graph.wires().len(), 4);
        let again = bench.plug("PositionX", bench.button, "Button1");
        assert!(again.is_err(), "it is there already");
    }

    #[test]
    fn taking_signals_off_one_by_one_leaves_a_typed_formula_and_no_made_one() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        for field in ["PositionX", "Rotation"] {
            bench.plug(field, bench.axis, "Axis1").unwrap();
            bench.plug(field, bench.button, "Button1").unwrap();
        }
        let row = bench.row("Rotation");
        let both = format!(
            "{} * 90 + ({} ? 1 : 0)",
            row.signals[0].name, row.signals[1].name
        );
        let mut synapse = bench.synapse().clone();
        set_row_formula(&mut synapse, &row, &both);
        bench.library.insert_synapse(synapse);

        let made = Some("(Button1 ? 1 : 0)");
        assert_eq!(
            bench.unplug("PositionX", 0).slots.formula("PositionX"),
            made
        );
        assert_eq!(
            bench.unplug("PositionX", 0).slots.formula("PositionX"),
            None
        );
        assert_eq!(
            bench.unplug("Rotation", 1).slots.formula("Rotation"),
            Some(both.as_str())
        );
        let after = bench.unplug("Rotation", 0);
        assert_eq!(after.slots.formula("Rotation"), Some(both.as_str()));
        assert!(after.inputs().is_empty() && after.slots.rows.is_empty());
        let errors = crate::synapse_check::formula_errors(
            &after,
            &[],
            (PluggedNodes::kinesis(&bench.kinesis()), &[]),
        );
        assert!(errors.fields.contains("Rotation"), "the names are missing");
    }

    #[test]
    fn a_signal_whose_source_went_is_wired_again_by_the_next_of_its_type() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let before = bench.plug("PositionX", bench.axis, "Axis1").unwrap();
        bench.graph.disconnect(Endpoint {
            node: bench.synapse,
            port: Port::Pin(before.inputs()[0].id()),
        });
        let after = bench.plug("PositionX", bench.axis, "Axis1").unwrap();
        assert_eq!(after, before);
        assert_eq!(bench.graph.wires().len(), 3);
    }

    #[test]
    fn x_on_a_signal_unplugs_it_and_the_row_stays_empty() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let input = bench
            .plug("PositionX", bench.axis, "Axis1")
            .unwrap()
            .inputs()[0]
            .id();

        let after = bench.unplug("PositionX", 0);

        assert!(after.inputs().is_empty() && after.slots.rows.is_empty());
        assert_eq!(after.slots.formula("PositionX"), None);
        assert_eq!(bench.graph.wires().len(), 2, "only the Engram's");
        assert!(!bench.row("PositionX").in_use());
        let (graph, library) = (&mut bench.graph, &mut bench.library);
        assert!(unplug_signal(graph, library, bench.synapse, input).is_none());
    }

    #[test]
    fn x_on_a_signal_moves_it_to_the_first_row_reading_it_itself_or_through_variables() {
        let local = |name: &str, expression: &str| starvizion_model::Local {
            name: name.to_owned(),
            expression: expression.to_owned(),
        };
        for y in ["Axis1 * 2", "quarter"] {
            let mut bench = bench(&[("New Circle", "Circle")]);
            let mut synapse = bench.plug("PositionX", bench.axis, "Axis1").unwrap();
            synapse.locals = vec![local("half", "Axis1 / 2"), local("quarter", "half / 2")];
            synapse.slots.set_formula("PositionY", Some(y));
            bench.library.insert_synapse(synapse);

            let after = bench.unplug("PositionX", 0);

            assert_eq!(after.slots.formula("PositionX"), None);
            assert_eq!(bench.row("PositionY").signals[0].name, "Axis1", "{y}");
            assert_eq!(bench.graph.wires().len(), 3, "still wired");

            let after = bench.unplug("PositionY", 0);
            assert!(after.inputs().is_empty(), "no row but its own reads it");
            assert_eq!(bench.graph.wires().len(), 2);
        }
    }

    #[test]
    fn a_signal_only_an_unused_variable_reads_is_unplugged() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let mut synapse = bench.plug("PositionX", bench.axis, "Axis1").unwrap();
        synapse.locals.push(starvizion_model::Local {
            name: "half".to_owned(),
            expression: "Axis1 / 2".to_owned(),
        });
        bench.library.insert_synapse(synapse);
        assert!(bench.unplug("PositionX", 0).inputs().is_empty());
    }

    #[test]
    fn the_vizlets_size_dropped_on_an_empty_row_is_its_formula_and_is_used_by_it() {
        let mut bench = bench(&[("Chat", "Text box")]);
        let mut synapse = bench.plug("PositionX", bench.axis, "Axis1").unwrap();
        for (field, formula) in [
            ("PositionY", "VizletWidth"),
            ("Text", "format(VizletWidth, 2)"),
        ] {
            let row = bench.row(field);
            assert_eq!(drop_size(&mut synapse, &row, "VizletWidth"), Ok(()));
            assert_eq!(synapse.slots.formula(field), Some(formula));
        }
        let before = synapse.clone();
        assert!(drop_size(&mut synapse, &bench.row("PositionX"), "VizletWidth").is_err());
        assert_eq!(synapse, before);

        let size = VizletSize {
            width: 300.0,
            height: 200.0,
        };
        let [width, height] = size_rows(&synapse, size);
        assert_eq!((width.value, height.value), (300.0, 200.0));
        assert_eq!(width.used_by, ["Text", "Position Y"]);
        assert!(height.used_by.is_empty());
        bench.library.insert_synapse(synapse);
        assert!(bench.row("PositionY").shown_in(RowsView::Filled));
    }

    #[test]
    fn inverting_x_runs_its_signal_the_other_way() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let mut synapse = bench.plug("PositionX", bench.axis, "Axis1").unwrap();

        assert!(toggle_inverted(&mut synapse, "PositionX"));
        assert_eq!(synapse.slots.formula("PositionX"), Some("-Axis1"));
        assert!(!toggle_inverted(&mut synapse, "PositionY"), "nothing on Y");
        bench.library.insert_synapse(synapse.clone());
        let row = bench.row("PositionX");
        assert!(row.inverted && !row.typed);

        assert!(toggle_inverted(&mut synapse, "PositionX"));
        assert_eq!(synapse.slots.formula("PositionX"), Some("Axis1"));
    }

    #[test]
    fn a_signal_on_rotation_turns_a_quarter_turn_until_other_degrees_are_set() {
        let ring = [("Ring", "Ring")];
        for (is_axis, first, wheel, inverted) in [
            (true, "In * 90", "In * 450", "- In * 450"),
            (false, "(In ? 90 : 0)", "(In ? 450 : 0)", "- (In ? 450 : 0)"),
        ] {
            let mut bench = bench(&ring);
            let from = if is_axis { bench.axis } else { bench.button };
            let mut synapse = bench.plug("Rotation", from, "In").unwrap();
            let from_kinesis = |way: &str| Some(format!("kinesis.Rotation {way}"));
            let on_row = |synapse: &Synapse| synapse.slots.formula("Rotation").map(str::to_owned);
            assert_eq!(on_row(&synapse), from_kinesis(&format!("+ {first}")));
            let row = bench.row("Rotation");
            assert_eq!((row.amount, row.typed), (Some(90.0), false));

            set_amount(&mut synapse, &row, 450.0);
            assert_eq!(on_row(&synapse), from_kinesis(&format!("+ {wheel}")));
            assert!(toggle_inverted(&mut synapse, "Rotation"));
            assert_eq!(on_row(&synapse), from_kinesis(inverted));
            bench.library.insert_synapse(synapse.clone());
            let row = bench.row("Rotation");
            assert_eq!(
                (row.amount, row.inverted, row.typed),
                (Some(450.0), true, false)
            );

            set_row_formula(&mut synapse, &row, "In * 45 + 5");
            bench.library.insert_synapse(synapse.clone());
            let row = bench.row("Rotation");
            assert_eq!((row.amount, row.typed), (None, true));
            set_row_formula(&mut synapse, &row, "");
            let made = synapse.slots.formula("Rotation").unwrap();
            assert!(made.contains("90"), "{made}");
        }
    }

    #[test]
    fn a_signal_on_a_size_starts_from_what_the_engram_has_and_is_set_in_its_box() {
        let mut bench = bench(&[("Throttle", "Bar"), ("Dot", "Circle")]);
        for engram in [0, 1] {
            bench.switch(engram, "Width", true);
        }
        bench.plug("Width", bench.axis, "Axis1").unwrap();
        let mut synapse = bench.plug("Width", bench.button, "Fire").unwrap();
        let row = bench.row("Width");
        assert_eq!(row.formula.as_deref(), Some("(Axis1 + 1) / 2 * 100"));
        assert_eq!((row.amount, row.typed), (Some(100.0), false));

        set_amount(&mut synapse, &row, 250.0);
        assert_eq!(
            synapse.slots.formula("Width"),
            Some("(Axis1 + 1) / 2 * 250")
        );
        bench.library.insert_synapse(synapse);
        assert_eq!(bench.row("Width").amount, Some(250.0));

        let synapse = bench.unplug("Width", 0);
        let made = synapse.slots.formula("Width");
        assert_eq!(made, Some("Fire ? 200 : engram.Width"), "a button's own");
    }

    #[test]
    fn the_formula_made_for_every_row_of_every_shape_works() {
        use crate::synapse_check::formula_messages;
        let names: Vec<&str> = starvizion_model::PRESETS.iter().map(Preset::name).collect();
        for name in names {
            let mut bench = bench(&[(name, name)]);
            let mut numbers = Vec::new();
            bench.edit(0, |engram| {
                let settings = engram.used_settings();
                let own = settings.filter(|setting| engram.number(setting.name()).is_some());
                numbers = own.map(|setting| setting.name().to_owned()).collect();
                numbers.extend([FIELD_OUTLINE, FIELD_DASH_SPACING].map(str::to_owned));
                for name in &numbers {
                    engram.set_in_synapse(name, true);
                }
            });
            for from in [bench.axis, bench.button] {
                for field in &numbers {
                    bench.plug(field, from, "In").unwrap();
                    let row = bench.row(field);
                    assert_eq!(row.amount.is_some(), Reach::of(field).is_some(), "{field}");
                    assert!(!row.typed, "{field}");
                }
                let engrams = engrams_reaching(&bench.graph, bench.synapse, &bench.library);
                let plugged = plugged_on(&bench.graph, bench.synapse, &bench.library);
                let wrong = formula_messages(bench.synapse(), &engrams, (plugged, &[]));
                assert!(wrong.is_empty(), "{name}: {wrong:?}");
                for field in &numbers {
                    bench.unplug(field, 0);
                }
            }
        }
    }

    #[test]
    fn an_axis_by_itself_on_rotation_gives_way_to_the_formula_that_shows() {
        let mut bench = bench(&[("Ring", "Ring")]);
        let mut synapse = bench.plug("Rotation", bench.axis, "Axis1").unwrap();
        synapse.slots.set_formula("Rotation", Some("Axis1"));
        bench.library.insert_synapse(synapse);
        let row = bench.row("Rotation");
        assert_eq!((row.amount, row.typed), (None, false));

        bench.unplug("Rotation", 0);
        let synapse = bench.plug("Rotation", bench.axis, "Axis1").unwrap();
        let made = synapse.slots.formula("Rotation");
        assert_eq!(made, Some("kinesis.Rotation + Axis1 * 90"));
    }

    #[test]
    fn only_a_signals_name_put_on_rotation_is_given_degrees() {
        let mut bench = bench(&[("Ring", "Ring")]);
        let mut synapse = bench.plug("PositionX", bench.axis, "Axis1").unwrap();
        let row = bench.row("Rotation");
        for (name, formula) in [
            ("Axis1", "kinesis.Rotation + Axis1 * 90"),
            ("Heading", "Heading"),
        ] {
            let piece = Piece {
                label: name.to_owned(),
                hint: String::new(),
                value_type: Some(ValueType::Number),
                inside: Some(name.to_owned()),
                alone: None,
            };
            assert_eq!(put_piece(&mut synapse, &row, &piece), Ok(()));
            assert_eq!(synapse.slots.formula("Rotation"), Some(formula));
        }
        assert_eq!(drop_size(&mut synapse, &row, "VizletWidth"), Ok(()));
        assert_eq!(synapse.slots.formula("Rotation"), Some("VizletWidth"));
    }

    #[test]
    fn a_typed_number_goes_along_with_the_kinesis_units_and_a_formula_stays() {
        let size = VizletSize {
            width: 300.0,
            height: 200.0,
        };
        for (typed, x_after) in [("0.5", "75"), ("-1", "-150"), ("time / 2", "time / 2")] {
            let mut bench = bench(&[("New Circle", "Circle")]);
            let mut synapse = bench.synapse().clone();
            synapse.slots.set_formula("PositionX", Some(typed));
            synapse.slots.set_formula("PositionY", Some("0.5"));
            bench.library.insert_synapse(synapse);
            let before = bench.kinesis();
            let mut after = before.clone();
            after.switch_units("PositionX", half_window("PositionX", size));

            let (graph, library) = (&bench.graph, &mut bench.library);
            let changed = convert_typed_positions(graph, library, (&before, &after), size);

            assert_eq!(changed.len(), usize::from(typed != x_after));
            let slots = &bench.synapse().slots;
            assert_eq!(slots.formula("PositionX"), Some(x_after));
            assert_eq!(slots.formula("PositionY"), Some("0.5"), "Y has its own");
        }
    }

    #[test]
    fn a_value_set_on_a_row_is_its_formula_and_the_node_keeps_its_own() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let mut kinesis = bench.kinesis();
        kinesis.set_in_synapse("SlideFrom", true);
        bench.library.insert_kinesis(kinesis.clone());
        for (field, value, formula) in [
            ("Rotation", NodeValue::Number(-0.1 - 0.2), "-0.3"),
            ("SlideFrom", NodeValue::Option("Top"), "Top"),
        ] {
            let row = bench.row(field);
            assert_eq!(row.only_here, None);
            let mut synapse = bench.synapse().clone();
            set_only_here(&mut synapse, &row, value);
            assert_eq!(synapse.slots.formula(field), Some(formula));
            bench.library.insert_synapse(synapse);
            let row = bench.row(field);
            assert!(row.only_here.is_some() && row.shown_in(RowsView::Filled));
        }
        assert_eq!(bench.kinesis(), kinesis);

        let mut synapse = bench.synapse().clone();
        for other in ["time * 90", "Rotation", "inf"] {
            synapse.slots.set_formula("Rotation", Some(other));
            bench.library.insert_synapse(synapse.clone());
            assert_eq!(bench.row("Rotation").only_here, None, "{other}");
        }
    }

    #[test]
    fn a_signal_or_a_size_dropped_on_a_row_with_only_its_own_value_takes_over() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let mut synapse = bench.synapse().clone();
        synapse.slots.set_formula("PositionX", Some("0.5"));
        synapse.slots.set_formula("PositionY", Some("0.5"));
        synapse.slots.set_formula("Rotation", Some("time * 90"));
        let y = bench.row("PositionY");
        assert!(drop_size(&mut synapse, &y, "VizletWidth").is_ok(), "empty");
        synapse.slots.set_formula("PositionY", Some("0.5"));
        bench.library.insert_synapse(synapse.clone());
        let y = bench.row("PositionY");
        assert_eq!(drop_size(&mut synapse, &y, "VizletWidth"), Ok(()));
        assert_eq!(synapse.slots.formula("PositionY"), Some("VizletWidth"));

        let synapse = bench.plug("PositionX", bench.axis, "Axis1").unwrap();
        assert_eq!(synapse.slots.formula("PositionX"), Some("Axis1"));
        assert!(!bench.row("PositionX").typed);
        let synapse = bench.plug("Rotation", bench.axis, "Axis1").unwrap();
        let typed = synapse.slots.formula("Rotation");
        assert_eq!(typed, Some("time * 90"), "a typed formula stays");

        let synapse = bench.unplug("PositionX", 0);
        assert_eq!(synapse.slots.formula("PositionX"), None, "the node's again");
    }

    #[test]
    fn the_rows_of_a_kinesis_follow_its_switches_and_show_its_numbers() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let mut kinesis = bench.kinesis();
        kinesis.set_in_synapse("PositionY", false);
        kinesis.set_in_synapse("PivotX", true);
        kinesis.pivot_x = -1.0;
        bench.library.insert_kinesis(kinesis);
        let rows = bench.rows();
        let fields: Vec<&str> = rows.iter().map(|row| row.field.as_str()).collect();
        assert_eq!(&fields[..3], ["PositionX", "Rotation", "PivotX"]);
        let own = OnNode {
            of: NodeOf::Kinesis,
            name: "Move".to_owned(),
            value: NodeValue::Number(-1.0),
        };
        assert_eq!(bench.row("PivotX").on_node, Some(own));

        bench.plug("PivotX", bench.axis, "Axis1").unwrap();
        let mut kinesis = bench.kinesis();
        kinesis.set_in_synapse("PivotX", false);
        bench.library.insert_kinesis(kinesis);
        assert_eq!(bench.drop_rows().len(), 1);
        assert_eq!(bench.synapse().slots, Default::default());
    }

    #[test]
    fn a_kinesis_unplugged_takes_its_rows_and_their_signals_along() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        bench.plug("PositionX", bench.axis, "Axis1").unwrap();
        bench.graph.disconnect(Endpoint {
            node: bench.synapse,
            port: Port::Kinesis,
        });
        assert_eq!(bench.drop_rows().len(), 1);
        assert!(bench.synapse().inputs().is_empty());
        let rows = bench.rows();
        let fields: Vec<&str> = rows.iter().map(|row| row.field.as_str()).collect();
        assert_eq!(fields, ["Colour"]);
    }

    #[test]
    fn a_typed_formula_keeps_the_signal_on_its_row_and_blank_gives_its_formula_back() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let mut synapse = bench.plug("PositionX", bench.axis, "Axis1").unwrap();
        let row = bench.row("PositionX");

        set_row_formula(&mut synapse, &row, "Axis1 * 0.5");
        bench.library.insert_synapse(synapse.clone());
        let typed = bench.row("PositionX");
        assert!(typed.typed && typed.signals.len() == 1);

        set_row_formula(&mut synapse, &typed, "  ");
        assert_eq!(synapse.slots.formula("PositionX"), Some("Axis1"));
    }

    #[test]
    fn a_formula_typed_on_a_row_with_nothing_plugged_shows_on_the_row() {
        let mut bench = bench(&[("New Circle", "Circle")]);
        let mut synapse = bench.synapse().clone();
        let row = bench.row("Rotation");
        assert!(!row.shown_in(RowsView::Filled));

        set_row_formula(&mut synapse, &row, "time * 90");
        bench.library.insert_synapse(synapse.clone());
        let row = bench.row("Rotation");
        assert_eq!(row.formula.as_deref(), Some("time * 90"));
        assert!(row.shown_in(RowsView::Filled) && !row.typed);

        set_row_formula(&mut synapse, &row, "");
        assert_eq!(synapse.slots.formula("Rotation"), None);
    }

    fn reshape(bench: &mut Bench, at: usize, preset: &str) -> Vec<Synapse> {
        let mut before = None;
        bench.edit(at, |engram| {
            before = Some(engram.clone());
            engram.apply_preset(Preset::named(preset).unwrap());
        });
        let before = before.unwrap();
        clear_canvas_on_shape_change(&bench.graph, &mut bench.library, &before)
    }

    #[test]
    fn a_text_canvas_has_an_empty_canvas_row_and_no_text_row() {
        let bench = bench(&[("Chat", "Text canvas"), ("Label", "Text box")]);
        let row = bench.row("Canvas");
        assert!(!row.in_use());
        assert_eq!(row.own.as_deref(), Some("empty"));
        assert_eq!(row.only.as_deref(), Some("Chat only"));
        assert_eq!(bench.row("Text").only.as_deref(), Some("Label only"));
    }

    #[test]
    fn a_canvas_turned_into_a_text_box_clears_its_formula_unless_another_canvas_has_it() {
        let typed = "\"o7\"";
        for (other, kept) in [("Text canvas", Some(typed)), ("Circle", None)] {
            let mut bench = bench(&[("Chat", "Text canvas"), ("Other", other)]);
            let mut synapse = bench.synapse().clone();
            synapse.slots.set_formula("Canvas", Some(typed));
            bench.library.insert_synapse(synapse);

            let cleared = reshape(&mut bench, 0, "Text box");
            bench.drop_rows();

            assert_eq!(cleared.len(), usize::from(kept.is_none()), "{other}");
            assert_eq!(bench.synapse().slots.formula("Canvas"), kept, "{other}");
        }
    }

    #[test]
    fn a_synapse_saved_by_itself_keeps_what_was_typed_and_nothing_plugged_in() {
        let mut bench = bench(&[("Ring", "Ring")]);
        let (node, axis) = (bench.synapse, bench.axis);
        let (graph, library) = (&mut bench.graph, &mut bench.library);
        for field in ["Rotation", FIELD_COLOUR] {
            plug_row(graph, library, (node, field), axis, "Axis1").unwrap();
        }
        let mut synapse = synapse_at(graph, library, node).unwrap();
        assert!(synapse.slots.formula(FIELD_COLOUR).is_some());
        synapse
            .slots
            .set_formula("Rotation", Some("Axis1 * 45 + 5"));

        let alone = without_what_is_plugged_in(&synapse);

        assert!(alone.inputs().is_empty() && alone.objects().is_empty());
        assert!(alone.slots.rows.is_empty());
        assert_eq!(alone.slots.formula(FIELD_COLOUR), None);
        assert_eq!(alone.slots.formula("Rotation"), Some("Axis1 * 45 + 5"));
        assert_eq!(alone.name, synapse.name);
    }

    #[test]
    fn a_plugin_item_writes_its_name_or_what_a_signal_of_its_type_gives_a_text_row() {
        let item = |name: &str, value_type| PluginInput {
            name: name.to_owned(),
            value_type,
        };
        let written = [
            item("YouTubeChatAuthor", starcalc::ValueType::Text),
            item("YouTubeChatCount", starcalc::ValueType::Number),
            item("YouTubeChatShowing", starcalc::ValueType::Boolean),
            item("WeatherSky", starcalc::ValueType::Color),
        ]
        .map(|item| item_formula(&item));
        assert_eq!(
            written,
            [
                Some("YouTubeChatAuthor".to_owned()),
                Some("format(YouTubeChatCount, 2)".to_owned()),
                Some("(YouTubeChatShowing ? \"on\" : \"off\")".to_owned()),
                None,
            ]
        );
    }

    #[test]
    fn a_piece_is_joined_with_a_plus_and_never_goes_inside_words_or_a_name() {
        let cases = [
            ("", None, "Message"),
            ("Author", None, "Author + Message"),
            ("Author + \": \"", None, "Author + \": \" + Message"),
            ("Author + ", None, "Author + Message"),
            ("format(Count, 0)", None, "format(Count, 0) + Message"),
            ("\": \" + Author", Some(0), "Message + \": \" + Author"),
            ("\": \" + Author", Some(2), "\": \" + Message + Author"),
            ("Author", Some(3), "Author + Message"),
            (
                "Showing ? Author : \"\"",
                Some(10),
                "Showing ? Message + Author : \"\"",
            ),
            ("é", Some(9), "é + Message"),
        ];
        for (formula, at, wanted) in cases {
            assert_eq!(
                joined(formula, at, "Message"),
                wanted,
                "{formula:?} at {at:?}"
            );
        }
    }

    #[test]
    fn a_glias_rows_are_in_the_order_of_its_groups_the_edge_fade_after_the_gradient() {
        let circle = engram("Circle", "Circle");
        let mut glia = Glia::new("Look");
        for name in starvizion_model::glia_properties() {
            glia.set_in_synapse(name, true);
        }
        glia.set_in_synapse(starvizion_model::FIELD_GRADIENT, true);
        let rows = property_rows(&Synapse::new("All"), &[&circle], PluggedNodes::glia(&glia));
        let rows = rows.iter().map(|row| row.field.as_str());
        let of_glia: Vec<&str> = rows.filter(|field| is_glia_property(field)).collect();
        let expected: Vec<String> = (glia.properties())
            .map(starvizion_model::GliaProperty::name)
            .collect();
        assert_eq!(of_glia, expected);
        assert_eq!((of_glia[0], of_glia[1]), ("Opacity", "OuterGlow"));
        assert_eq!(of_glia.last(), Some(&"EdgeFade"));
    }

    #[test]
    fn what_is_changed_on_the_gradients_bar_is_set_on_its_row_and_the_rest_follows_the_glia() {
        let circle = engram("Circle", "Circle");
        let mut glia = Glia::new("Look");
        glia.set_in_synapse(starvizion_model::FIELD_GRADIENT, true);
        let mut synapse = Synapse::new("Changing");
        let rows = property_rows(&synapse, &[&circle], PluggedNodes::glia(&glia));
        let of_gradient: Vec<&PropertyRow> = (rows.iter())
            .filter(|row| row.gradient_part().is_some())
            .collect();
        assert_eq!(of_gradient.len(), 9);
        let mut changed = glia.gradient.clone();
        *changed.colour_mut(starvizion_model::StopAt::End).unwrap() = Rgba::WHITE;
        set_on_bar(&mut synapse, &of_gradient, (&glia.gradient, &changed));
        assert_eq!(
            filled_slots(&synapse.slots),
            [("GradientEndColour", "#FFFFFFFF")]
        );

        glia.gradient.start = Rgba::BLACK;
        glia.gradient.end = Rgba::BLACK;
        let rows = property_rows(&synapse, &[&circle], PluggedNodes::glia(&glia));
        let rows: Vec<&PropertyRow> = rows.iter().collect();
        let shown = gradient_on(&glia.gradient, &rows);
        assert_eq!((shown.start, shown.end), (Rgba::BLACK, Rgba::WHITE));
    }
}
