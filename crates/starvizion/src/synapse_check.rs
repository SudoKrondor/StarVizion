//! A Synapse compiled as it runs, with what is wrong with each of its parts. The Selected Node
//! panel shows the errors under their fields as the user types (`docs/ui-layout.md`, Expression
//! Editing Design) and the runtime runs the result, so the two cannot disagree.
//!
//! Plain data, tested without a window.

use std::collections::{HashMap, HashSet};

use starvizion_model::{
    Engram, EngramId, FIELD_CANVAS, FIELD_COLOUR, FIELD_DASH_SPACING, FIELD_FILL, FIELD_FILL_ALPHA,
    FIELD_INNER_GLOW_COLOUR, FIELD_OUTER_GLOW_COLOUR, FIELD_OUTLINE, FIELD_OUTLINE_ALIGN,
    FIELD_OUTLINE_ALPHA, FIELD_OUTLINE_COLOUR, FIELD_OUTLINE_ON, FIELD_OUTLINE_STYLE,
    FIELD_SHADOW_COLOUR, FIELD_TEXT, FIELD_TINT_COLOUR, FIELD_VISIBLE, Glia, GliaProperty,
    GradientProperty, KINESIS_PROPERTIES, Kinesis, LIST_PROPERTIES, LOOK_PROPERTIES, NodeId, Rgba,
    SettingValue, Slots, Synapse, ValueType, is_glia_property, list_options,
};
use starvizion_starcalc::{
    self as starcalc, AreaPart, CompileError, CompiledSynapse, Context, Expect, FieldOwner,
    LocalError, NameError, SlotError, SynapseBuilder, compile,
};

use crate::multiplier::{LineError, Plan, Status};

/// What is wrong with each part of one Synapse, in the order the Synapse lists them; `None` where
/// nothing is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SynapseCheck {
    pub inputs: Vec<InputCheck>,
    /// The plugin items it reads, in the order they were given: a name another input has.
    pub plugins: Vec<Option<NameError>>,
    pub locals: Vec<Option<LocalError>>,
    /// What is wrong with the formulas of its own size and place.
    pub area: Vec<(AreaPart, CompileError)>,
    /// The filled slots, in the order of [`filled_slots`].
    pub slots: Vec<Option<SlotError>>,
    /// The lines of the Multiplier box that are wrong, top to bottom.
    pub copies: Vec<LineError>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputCheck {
    pub name: Option<NameError>,
    pub default: Option<CompileError>,
}

/// A plugin's item a Synapse's formulas read, after its own inputs (D83): `YouTubeChatAuthor`.
#[derive(Debug, Clone, PartialEq)]
pub struct PluginInput {
    pub name: String,
    pub value_type: starcalc::ValueType,
}

/// What is plugged into a Synapse besides its Engrams and plugins: its Kinesis and its Glia, each
/// if it has one.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PluggedNodes<'a> {
    pub kinesis: Option<&'a Kinesis>,
    pub glia: Option<&'a Glia>,
}

impl<'a> PluggedNodes<'a> {
    /// Only a Kinesis.
    #[cfg(test)]
    pub fn kinesis(kinesis: &'a Kinesis) -> PluggedNodes<'a> {
        PluggedNodes {
            kinesis: Some(kinesis),
            glia: None,
        }
    }

    /// Only a Glia.
    #[cfg(test)]
    pub fn glia(glia: &'a Glia) -> PluggedNodes<'a> {
        PluggedNodes {
            kinesis: None,
            glia: Some(glia),
        }
    }

    /// The number the Kinesis or the Glia has for the property called `name`, if one has it.
    pub fn value(&self, name: &str) -> Option<f64> {
        let of_kinesis = self.kinesis.and_then(|kinesis| kinesis.value(name));
        of_kinesis.or_else(|| self.glia.and_then(|glia| glia.value(name)))
    }

    /// The switch of the property called `name`, if the Kinesis has it or a Glia can; off for a stop the
    /// Glia's gradient does not have (any more).
    pub fn in_synapse(&self, name: &str) -> Option<bool> {
        if let Some(kinesis) = self.kinesis.filter(|kinesis| kinesis.has(name)) {
            return Some(kinesis.in_synapse(name));
        }
        let glia = self.glia.filter(|_| is_glia_property(name))?;
        Some(glia.in_synapse(name))
    }

    /// The colour the Glia has for the property called `name`, if it is one of its colours.
    pub fn colour(&self, name: &str) -> Option<Rgba> {
        self.glia.and_then(|glia| glia.colour(name))
    }

    /// The option the Kinesis or the Glia has for the property called `name`, if it is picked from a
    /// list.
    pub fn option(&self, name: &str) -> Option<&'static str> {
        let of_kinesis = self.kinesis.and_then(|kinesis| kinesis.option(name));
        of_kinesis.or_else(|| self.glia.and_then(|glia| glia.option(name)))
    }

    /// Owned copies, to be kept.
    pub fn owned(&self) -> (Option<Kinesis>, Option<Glia>) {
        (self.kinesis.cloned(), self.glia.cloned())
    }
}

/// A value an Engram, the Kinesis or the Glia comes into a Synapse with, which slots read as
/// `engram.<name>`, `kinesis.<name>` or `glia.<name>` and drive.
#[derive(Debug, Clone, PartialEq)]
pub struct EngramField {
    pub kind: FieldKind,
    pub value_type: starcalc::ValueType,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FieldKind {
    /// One of [`KINESIS_PROPERTIES`].
    Kinesis(&'static str),
    /// One with an In Synapse switch of its own.
    Glia(&'static str),
    /// A part of the Glia's gradient, with its name: `GradientStop2Place`.
    Gradient(GradientProperty, String),
    Colour,
    /// A Text box's words; no other shape has it.
    Text,
    /// A Text canvas's words; no other shape has it.
    Canvas,
    Visible,
    Fill,
    FillAlpha,
    /// Whether there is an outline.
    OutlineOn,
    OutlineThickness,
    /// The gap between the outline's dashes or dots.
    DashSpacing,
    OutlineColour,
    OutlineAlpha,
    /// A setting picked from a list, one of [`LIST_PROPERTIES`]: text that is one of its options.
    List(&'static str),
    /// A shape's own setting, by name.
    Setting(String),
    /// A coordinate of a Line's or Path's point, by name: `P5X`.
    Coordinate(String),
}

/// The check of the Synapse last shown, kept until that Synapse or what reaches it changes, so
/// nothing is compiled on a frame where nothing was typed.
#[derive(Debug, Default)]
pub struct CheckCache {
    checked: Option<(Synapse, Reaching, SynapseCheck)>,
}

/// What reaches a Synapse besides its own inputs: the fields of its Engrams and Kinesis, and its
/// plugins' items.
type Reaching = (Vec<EngramField>, Vec<PluginInput>);

impl CheckCache {
    pub fn check(
        &mut self,
        synapse: &Synapse,
        fields: Vec<EngramField>,
        plugins: Vec<PluginInput>,
    ) -> &SynapseCheck {
        let reaching = (fields, plugins);
        let stale = self
            .checked
            .as_ref()
            .is_none_or(|(checked, with, _)| checked != synapse || *with != reaching);
        if stale {
            let (_, check) = build(synapse, &reaching.0, &reaching.1);
            self.checked = Some((synapse.clone(), reaching, check));
        }
        &self.checked.as_ref().expect("filled just above").2
    }
}

impl FieldKind {
    /// The name a formula reads it by.
    pub fn name(&self) -> &str {
        match self {
            FieldKind::Kinesis(name) | FieldKind::Glia(name) | FieldKind::List(name) => name,
            FieldKind::Gradient(_, name) => name,
            FieldKind::Colour => FIELD_COLOUR,
            FieldKind::Text => FIELD_TEXT,
            FieldKind::Canvas => FIELD_CANVAS,
            FieldKind::Visible => FIELD_VISIBLE,
            FieldKind::Fill => FIELD_FILL,
            FieldKind::FillAlpha => FIELD_FILL_ALPHA,
            FieldKind::OutlineOn => FIELD_OUTLINE_ON,
            FieldKind::OutlineThickness => FIELD_OUTLINE,
            FieldKind::DashSpacing => FIELD_DASH_SPACING,
            FieldKind::OutlineColour => FIELD_OUTLINE_COLOUR,
            FieldKind::OutlineAlpha => FIELD_OUTLINE_ALPHA,
            FieldKind::Setting(name) | FieldKind::Coordinate(name) => name,
        }
    }

    fn owner(&self) -> FieldOwner {
        match self {
            FieldKind::Kinesis(_) => FieldOwner::Kinesis,
            FieldKind::Glia(_) | FieldKind::Gradient(..) => FieldOwner::Glia,
            _ => FieldOwner::Engram,
        }
    }
}

/// The fields of what reaches a Synapse: its Kinesis's and its Glia's, if it has them, what every
/// Synapse can drive, then each shape setting and point coordinate any of the Engrams has, once, in
/// the order met.
pub fn engram_fields<'a>(
    engrams: impl IntoIterator<Item = &'a Engram>,
    plugged: PluggedNodes,
) -> Vec<EngramField> {
    use starcalc::ValueType::{Boolean, Color, Number, Text};
    let of_kinesis = plugged
        .kinesis
        .map(|_| KINESIS_PROPERTIES.map(FieldKind::Kinesis));
    let of_kinesis = of_kinesis.into_iter().flatten().map(|kind| {
        let is_list = list_options(kind.name()).is_some();
        (kind, if is_list { Text } else { Number })
    });
    let of_glia = plugged.glia.map(|glia| glia.properties());
    let of_glia = of_glia
        .into_iter()
        .flatten()
        .map(|property| match property {
            GliaProperty::Own(
                name @ (FIELD_OUTER_GLOW_COLOUR
                | FIELD_INNER_GLOW_COLOUR
                | FIELD_SHADOW_COLOUR
                | FIELD_TINT_COLOUR),
            ) => (FieldKind::Glia(name), Color),
            GliaProperty::Own(name) => {
                let is_list = list_options(name).is_some();
                (FieldKind::Glia(name), if is_list { Text } else { Number })
            }
            GliaProperty::Gradient(part) => {
                let value_type = match part {
                    GradientProperty::Kind | GradientProperty::Over => Text,
                    GradientProperty::Colour(_) => Color,
                    GradientProperty::Amount
                    | GradientProperty::Angle
                    | GradientProperty::Place(_) => Number,
                };
                (FieldKind::Gradient(part, part.name()), value_type)
            }
        });
    let common = [
        (FieldKind::Colour, Color),
        (FieldKind::Text, Text),
        (FieldKind::Canvas, Text),
        (FieldKind::Visible, Boolean),
        (FieldKind::Fill, Boolean),
        (FieldKind::FillAlpha, Number),
        (FieldKind::OutlineOn, Boolean),
        (FieldKind::OutlineThickness, Number),
        (FieldKind::List(FIELD_OUTLINE_ALIGN), Text),
        (FieldKind::List(FIELD_OUTLINE_STYLE), Text),
        (FieldKind::DashSpacing, Number),
        (FieldKind::OutlineColour, Color),
        (FieldKind::OutlineAlpha, Number),
    ];
    let mut fields: Vec<EngramField> = of_kinesis
        .chain(of_glia)
        .chain(common)
        .map(|(kind, value_type)| EngramField { kind, value_type })
        .collect();
    for field in engrams.into_iter().flat_map(own_fields) {
        if fields
            .iter()
            .all(|met| met.kind.name() != field.kind.name())
        {
            fields.push(field);
        }
    }
    fields
}

/// The fields only this shape has: its settings, then the coordinates of its points, then what it
/// picks from a list (End caps, Direction, Lines align, Lines grow, a Grid's style and size). Settings a Grid does not
/// use as it is now are left out.
fn own_fields(engram: &Engram) -> impl Iterator<Item = EngramField> {
    use starcalc::ValueType::{Boolean, Number, Text};
    let settings = engram.used_settings().map(|setting| EngramField {
        kind: FieldKind::Setting(setting.name().to_owned()),
        value_type: match setting.value() {
            SettingValue::Number(_) => Number,
            SettingValue::OnOff(_) => Boolean,
        },
    });
    let points = 0..engram.points().len();
    let coordinates = points.flat_map(|point| {
        let point = engram.point_name(point);
        ["X", "Y"].map(|axis| EngramField {
            kind: FieldKind::Coordinate(format!("{point}{axis}")),
            value_type: Number,
        })
    });
    // WHY: the outline's two are every Engram's, and listed with the look.
    let lists = LIST_PROPERTIES
        .into_iter()
        .filter(|name| !LOOK_PROPERTIES.contains(name));
    let lists = lists.filter(|name| engram.option(name).is_some());
    let lists = lists.map(|name| EngramField {
        kind: FieldKind::List(name),
        value_type: Text,
    });
    settings.chain(coordinates).chain(lists)
}

/// Whether a Synapse with `plugged` plugged in may change the field a formula names `field` on
/// `engram`: each property of the Kinesis, the Glia or
/// the Engram whose In Synapse switch is on (D66).
pub fn engram_takes(field: &str, engram: &Engram, plugged: PluggedNodes) -> bool {
    match field {
        field if KINESIS_PROPERTIES.contains(&field) || is_glia_property(field) => {
            plugged.in_synapse(field).unwrap_or(false)
        }
        property => engram.in_synapse(property),
    }
}

/// The formulas of a Synapse that are wrong, shown red where they were typed (D48, answer 2): a
/// row's that does not compile, or that reads a field one of the Engrams the row changes lacks
/// (`engram.Width` on a Star).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormulaErrors {
    /// The rows, by the field they drive.
    pub fields: HashSet<String>,
    /// What the line under the Multiplier box says.
    pub copies: Status,
}

/// Checks the formulas of `synapse` against its Kinesis, its plugins' items and the Engrams
/// reaching it, together and each alone.
pub fn formula_errors(
    synapse: &Synapse,
    engrams: &[&Engram],
    nodes: (PluggedNodes, &[PluginInput]),
) -> FormulaErrors {
    FormulaErrors {
        fields: formula_messages(synapse, engrams, nodes)
            .into_keys()
            .collect(),
        copies: Status::default(),
    }
}

/// What is wrong with each formula that [`formula_errors`] finds, by the field its row drives.
pub fn formula_messages(
    synapse: &Synapse,
    engrams: &[&Engram],
    (plugged, plugins): (PluggedNodes, &[PluginInput]),
) -> HashMap<String, String> {
    let mut messages = HashMap::new();
    let slots = filled_slots(&synapse.slots);
    let fields = engram_fields(engrams.iter().copied(), plugged);
    let (_, check) = build(synapse, &fields, plugins);
    for (part, error) in &check.area {
        messages.insert(part.name().to_owned(), error.to_string());
    }
    for ((field, _), error) in slots.iter().zip(&check.slots) {
        if let Some(error) = error {
            messages.insert((*field).to_owned(), error.to_string());
        }
    }
    for engram in engrams {
        let (_, alone) = build(synapse, &engram_fields([*engram], plugged), plugins);
        for ((field, _), error) in slots.iter().zip(&alone.slots) {
            if let Some(error) = error
                && engram_takes(field, engram, plugged)
            {
                let message = || format!("{error} (on {})", engram.name);
                messages.entry((*field).to_owned()).or_insert_with(message);
            }
        }
    }
    messages
}

/// What the line under the Multiplier box of `synapse` says, `reaching` being every Engram that
/// comes in and `straight` those plugged straight in.
fn copies_status(
    synapse: &Synapse,
    (reaching, straight): (&[&Engram], &[&Engram]),
    (plugged, plugins): (PluggedNodes, &[PluginInput]),
) -> Status {
    let plan = Plan::of(&synapse.copies, straight, plugged);
    let fields = engram_fields(reaching.iter().copied(), plugged);
    let (_, check) = build_with_copies(synapse, &fields, plugins, &plan);
    plan.status(&synapse.copies, straight, &check.copies)
}

/// The formula errors of each Synapse node shown, kept until the Synapse, its Engrams, its Kinesis
/// or its Glia change, so a graph is not compiled again every frame.
#[derive(Debug, Default)]
pub struct ErrorCache {
    checked: HashMap<NodeId, Checked>,
}

/// What a Synapse was last checked with, and what came of it.
#[derive(Debug)]
struct Checked {
    synapse: Synapse,
    engrams: Vec<Engram>,
    /// Those plugged straight in.
    straight: Vec<EngramId>,
    kinesis: Option<Kinesis>,
    glia: Option<Glia>,
    plugins: Vec<PluginInput>,
    errors: FormulaErrors,
}

impl ErrorCache {
    pub fn errors(
        &mut self,
        node: NodeId,
        synapse: &Synapse,
        (engrams, straight): (&[&Engram], &[&Engram]),
        (plugged, plugins): (PluggedNodes, &[PluginInput]),
    ) -> &FormulaErrors {
        let straight_ids = || straight.iter().map(|engram| engram.id());
        let stale = self.checked.get(&node).is_none_or(|with| {
            with.synapse != *synapse
                || with.kinesis.as_ref() != plugged.kinesis
                || with.glia.as_ref() != plugged.glia
                || with.plugins != plugins
                || with.engrams.len() != engrams.len()
                || with.engrams.iter().zip(engrams).any(|(a, b)| a != *b)
                || !with.straight.iter().copied().eq(straight_ids())
        });
        if stale {
            let nodes = (plugged, plugins);
            let errors = FormulaErrors {
                copies: copies_status(synapse, (engrams, straight), nodes),
                ..formula_errors(synapse, engrams, nodes)
            };
            let checked = Checked {
                straight: straight_ids().collect(),
                synapse: synapse.clone(),
                engrams: engrams.iter().map(|engram| (*engram).clone()).collect(),
                kinesis: plugged.kinesis.cloned(),
                glia: plugged.glia.cloned(),
                plugins: plugins.to_vec(),
                errors,
            };
            self.checked.insert(node, checked);
        }
        &self.checked[&node].errors
    }
}

/// The formulas of the Synapse's own size and place, which are worked out once and not for each Engram.
pub fn area_formulas(slots: &Slots) -> impl Iterator<Item = (AreaPart, &str)> {
    AreaPart::ALL.into_iter().filter_map(|part| {
        let formula = slots.formula(part.name())?;
        (!formula.trim().is_empty()).then_some((part, formula))
    })
}

/// The slots of the Engrams that hold a formula, each with the name of the field it drives.
pub fn filled_slots(slots: &Slots) -> Vec<(&str, &str)> {
    let common = [("Colour", &slots.color), ("Text", &slots.text)]
        .into_iter()
        .filter_map(|(name, formula)| Some((name, formula.as_deref()?)));
    let settings = slots
        .settings
        .iter()
        .map(|slot| (slot.name.as_str(), slot.formula.as_str()));
    common
        .chain(settings)
        .filter(|(name, formula)| !formula.trim().is_empty() && AreaPart::named(name).is_none())
        .collect()
}

/// Compiles a Synapse whose Object pins take Engrams with `fields`, and that reads the plugin items
/// `plugins` after its own inputs. A part that is refused is left out and its error reported; the
/// rest still runs. The Multiplier box is left out ([`build_with_copies`]).
pub fn build(
    synapse: &Synapse,
    fields: &[EngramField],
    plugins: &[PluginInput],
) -> (CompiledSynapse, SynapseCheck) {
    build_with_copies(synapse, fields, plugins, &Plan::default())
}

/// As [`build`], with the copies `plan` reads in the Multiplier box, a block for each of its own.
pub fn build_with_copies(
    synapse: &Synapse,
    fields: &[EngramField],
    plugins: &[PluginInput],
    plan: &Plan,
) -> (CompiledSynapse, SynapseCheck) {
    let mut builder = SynapseBuilder::new();
    let inputs = synapse
        .inputs()
        .iter()
        .map(|input| {
            let value_type = starcalc_type(input.value_type);
            InputCheck {
                name: builder.add_input(&input.name, value_type).err(),
                // WHY: a default is read before anything else, so it may name nothing.
                default: compile(
                    &input.default,
                    &Context::synapse(),
                    Expect::Type(value_type),
                )
                .err(),
            }
        })
        .collect();
    let plugins = plugins
        .iter()
        .map(|item| builder.add_input(&item.name, item.value_type).err())
        .collect();
    let locals = synapse
        .locals
        .iter()
        .map(|local| builder.add_local(&local.name, &local.expression).err())
        .collect();
    let area = area_formulas(&synapse.slots)
        .filter_map(|(part, formula)| Some((part, builder.add_area(part, formula).err()?)))
        .collect();
    for field in fields {
        let (owner, name) = (field.kind.owner(), field.kind.name());
        let options = match &field.kind {
            FieldKind::List(list) | FieldKind::Kinesis(list) | FieldKind::Glia(list) => {
                list_options(list)
            }
            FieldKind::Gradient(_, name) => list_options(name),
            _ => None,
        };
        match options {
            Some(options) => builder.add_list_field(owner, name, options),
            None => builder.add_field(owner, name, field.value_type),
        }
        .expect("properties are valid names, each listed once");
    }
    let slots = filled_slots(&synapse.slots)
        .into_iter()
        .map(|(field, formula)| builder.add_slot(field, formula).err())
        .collect();
    let check = SynapseCheck {
        inputs,
        plugins,
        locals,
        area,
        slots,
        copies: plan.compile(&mut builder),
    };
    (builder.build(), check)
}

/// `text` as a StarCalc name (D43, Alan's 13b answer 1A): one word with capitals, without the
/// characters StarCalc cannot read ("Left stick" becomes `LeftStick`, "Roll (L)" `RollL`), with
/// `_` before a leading digit ("2nd" becomes `_2nd`). Empty if nothing is left.
pub fn formula_name(text: &str) -> String {
    let name = capital_case(text);
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        return format!("_{name}");
    }
    name
}

/// A name for a new input or Variable called `text`: [`formula_name`], `In` if that is empty, as
/// [`numbered_name`] makes it (`_2` and on) if the Synapse already uses the name.
pub fn suggest_name(text: &str, synapse: &Synapse) -> String {
    suggest_name_from(1, text, synapse)
}

/// As [`suggest_name`], with `first` as the first number tried ([`numbered_name`]).
pub fn suggest_name_from(first: u32, text: &str, synapse: &Synapse) -> String {
    let base = formula_name(text);
    let base = if base.is_empty() {
        "In".to_owned()
    } else {
        base
    };
    (first..)
        .map(|number| numbered_name(&base, number))
        .find(|name| is_free(name, synapse))
        .expect("an unbounded range always yields a free name")
}

/// `base` as the `number`th name tried for an input or Variable (D43): `base` itself, then
/// `base_2`, `base_3`, so `Axis1` taken gives `Axis1_2`, never `Axis12`.
pub fn numbered_name(base: &str, number: u32) -> String {
    match number {
        1 => base.to_owned(),
        _ => format!("{base}_{number}"),
    }
}

fn is_free(name: &str, synapse: &Synapse) -> bool {
    let used = synapse
        .inputs()
        .iter()
        .map(|input| input.name.as_str())
        .chain(synapse.locals.iter().map(|local| local.name.as_str()));
    !used.into_iter().any(|used| used == name)
        && Context::synapse()
            .add_input(name, starcalc::ValueType::Number)
            .is_ok()
}

/// The ASCII letters and digits of `label`, each word starting upper case.
fn capital_case(label: &str) -> String {
    label
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| {
            let (first, rest) = word.split_at(1);
            first.to_ascii_uppercase() + rest
        })
        .collect()
}

/// The model stores the same four types StarCalc has.
pub fn starcalc_type(value_type: ValueType) -> starcalc::ValueType {
    match value_type {
        ValueType::Number => starcalc::ValueType::Number,
        ValueType::Boolean => starcalc::ValueType::Boolean,
        ValueType::Color => starcalc::ValueType::Color,
        ValueType::Text => starcalc::ValueType::Text,
    }
}

#[cfg(test)]
mod tests {
    use starvizion_model::{Local, Look, PRESETS, Preset, Rgba};

    use super::*;

    #[test]
    fn a_suggested_name_is_the_text_in_one_word_with_capitals() {
        let synapse = Synapse::new("Empty");
        for (label, variable) in [
            ("In 1", "In1"),
            ("Left Stick X", "LeftStickX"),
            ("lateral thrust", "LateralThrust"),
            ("X", "X"),
            ("2nd axis", "_2ndAxis"),
            ("Roll (L)", "RollL"),
            ("", "In"),
            ("Ä", "In"),
        ] {
            assert_eq!(suggest_name(label, &synapse), variable, "{label}");
        }
    }

    #[test]
    fn a_suggested_name_avoids_names_in_use() {
        let mut synapse = Synapse::new("Busy");
        synapse.add_input("X", ValueType::Number);
        synapse.locals.push(Local {
            name: "X_2".to_owned(),
            expression: "X".to_owned(),
        });
        assert_eq!(suggest_name("X", &synapse), "X_3");
        assert_eq!(suggest_name("Axis1", &synapse), "Axis1");
        synapse.add_input("Axis1", ValueType::Number);
        assert_eq!(suggest_name("Axis1", &synapse), "Axis1_2", "not Axis12");
        assert_eq!(suggest_name("Time", &synapse), "Time");
    }

    #[test]
    fn a_valid_synapse_has_no_errors() {
        let mut synapse = Synapse::new("Deadband");
        synapse.add_input("x", ValueType::Number);
        synapse.locals.push(Local {
            name: "outside".to_owned(),
            expression: "abs(x) > 0.05".to_owned(),
        });
        synapse.slots.color = Some("outside ? #FF0000 : #00FF00".to_owned());

        let (_, check) = build(&synapse, &engram_fields([], PluggedNodes::default()), &[]);

        assert_eq!(check.inputs, [InputCheck::default()]);
        assert_eq!(check.locals, [None]);
        assert_eq!(check.slots, [None]);
    }

    #[test]
    fn each_error_shows_under_its_own_field() {
        let mut synapse = Synapse::new("Broken");
        let x = synapse.add_input("In 1", ValueType::Number);
        synapse.input_mut(x).unwrap().default = "true".to_owned();
        synapse.add_input("y", ValueType::Number);
        synapse.locals.push(Local {
            name: "y".to_owned(),
            expression: "y * 2".to_owned(),
        });
        synapse.locals.push(Local {
            name: "half".to_owned(),
            expression: "y /".to_owned(),
        });
        synapse.slots.color = Some("half".to_owned());
        synapse.slots.text = Some("\"y\"".to_owned());

        let (_, check) = build(&synapse, &engram_fields([], PluggedNodes::default()), &[]);

        assert!(matches!(check.inputs[0].name, Some(NameError::NotAName(_))));
        assert!(check.inputs[0].default.is_some(), "a boolean default");
        assert_eq!(check.inputs[1], InputCheck::default());
        assert!(matches!(
            check.locals[0],
            Some(LocalError::Name(NameError::Duplicate(_)))
        ));
        assert!(matches!(check.locals[1], Some(LocalError::Compile(_))));
        assert!(check.slots[0].is_some(), "`half` did not compile");
        assert_eq!(check.slots[1], None);
    }

    #[test]
    fn slots_are_checked_against_the_engrams_that_reach_the_synapse() {
        let circle = Engram::new(
            "Circle",
            Preset::named("Circle").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        let mut synapse = Synapse::new("Slots");
        synapse.add_input("Axis1", ValueType::Number);
        synapse.slots.color = Some("Axis1 > 0 ? #FF0000 : #00FF00".to_owned());
        synapse.slots.text = Some("Axis2".to_owned());
        synapse.slots.set_setting("Width", "engram.Width * 2");
        synapse.slots.set_setting("Radius", "5");

        let fields = engram_fields([&circle], PluggedNodes::default());
        let (_, check) = build(&synapse, &fields, &[]);

        let names: Vec<&str> = filled_slots(&synapse.slots)
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(names, ["Colour", "Text", "Width", "Radius"]);
        assert_eq!(check.slots[0], None);
        assert!(matches!(check.slots[1], Some(SlotError::Compile(_))));
        assert_eq!(check.slots[2], None);
        assert!(matches!(check.slots[3], Some(SlotError::UnknownField(_))));
    }

    #[test]
    fn starcalc_accepts_the_settings_of_every_preset() {
        let engrams: Vec<Engram> = PRESETS
            .iter()
            .map(|preset| Engram::new(preset.name(), preset, Look::solid(Rgba::WHITE)))
            .collect();
        build(
            &Synapse::new("Any"),
            &engram_fields(
                &engrams,
                PluggedNodes {
                    kinesis: Some(&Kinesis::new("Move")),
                    glia: Some(&Glia::new("Look")),
                },
            ),
            &[],
        );
    }

    #[test]
    fn an_arrow_made_custom_keeps_shaft_on_or_off_beside_an_arrow() {
        let arrow = Engram::new(
            "Arrow",
            Preset::named("Arrow").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        let mut custom = arrow.clone();
        custom.make_custom("x = Shaft ? t : 0\ny = t");
        let fields = engram_fields([&arrow, &custom], PluggedNodes::default());
        let shaft = fields.iter().filter(|field| field.kind.name() == "Shaft");
        let types: Vec<_> = shaft.map(|field| field.value_type).collect();
        assert_eq!(types, [starcalc::ValueType::Boolean], "one row, on or off");
    }

    #[test]
    fn a_formula_reading_a_setting_one_engram_lacks_is_wrong_and_a_row_it_skips_is_not() {
        let engram = |preset| {
            Engram::new(
                preset,
                Preset::named(preset).unwrap(),
                Look::solid(Rgba::WHITE),
            )
        };
        let (mut bar, star) = (engram("Bar"), engram("Star"));
        bar.set_in_synapse("Width", true);
        let mut synapse = Synapse::new("Rows");
        synapse.slots.set_setting("Width", "120");
        let slots = &mut synapse.slots;
        slots.set_formula("PositionX", Some("engram.Width / 100"));
        slots.set_formula("PositionY", Some("1 +"));
        slots.set_formula("Rotation", Some("1 +"));
        let kinesis = Kinesis::new("Move");

        let errors = formula_errors(
            &synapse,
            &[&bar, &star],
            (PluggedNodes::kinesis(&kinesis), &[]),
        );

        assert!(!errors.fields.contains("Width"), "wiring a row never warns");
        assert!(
            errors.fields.contains("PositionX"),
            "the Star has no Width to read"
        );
        assert!(errors.fields.contains("PositionY"));
        let only_bars = formula_errors(&synapse, &[&bar], (PluggedNodes::kinesis(&kinesis), &[]));
        assert!(!only_bars.fields.contains("PositionX"));
        let without = formula_errors(&synapse, &[&bar], (PluggedNodes::default(), &[]));
        assert!(without.fields.contains("PositionX"), "no Kinesis to drive");
    }

    #[test]
    fn a_glias_opacity_is_a_field_only_with_a_glia_and_a_row_only_while_switched_on() {
        let circle = Engram::new(
            "Circle",
            Preset::named("Circle").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        let mut glia = Glia::new("Faint");
        let mut synapse = Synapse::new("Fade");
        synapse
            .slots
            .set_formula("Opacity", Some("glia.Opacity / 2"));

        let with = formula_errors(&synapse, &[&circle], (PluggedNodes::glia(&glia), &[]));
        assert!(with.fields.is_empty(), "{:?}", with.fields);
        let without = formula_errors(&synapse, &[&circle], (PluggedNodes::default(), &[]));
        assert!(without.fields.contains("Opacity"), "no Glia to read");

        assert!(!engram_takes("Opacity", &circle, PluggedNodes::glia(&glia)));
        glia.set_in_synapse("Opacity", true);
        assert!(engram_takes("Opacity", &circle, PluggedNodes::glia(&glia)));
        assert!(!engram_takes("Opacity", &circle, PluggedNodes::default()));
    }

    #[test]
    fn a_glias_shadow_colour_is_read_as_a_colour_and_its_offsets_as_numbers() {
        let circle = Engram::new(
            "Circle",
            Preset::named("Circle").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        let mut glia = Glia::new("Shade");
        for property in ["ShadowAlpha", "ShadowX", "ShadowColour"] {
            glia.set_in_synapse(property, true);
        }
        let plugged = PluggedNodes::glia(&glia);
        let fields = engram_fields([&circle], plugged);
        let type_of = |name: &str| {
            let field = fields.iter().find(|field| field.kind.name() == name);
            field.map(|field| field.value_type)
        };
        assert_eq!(type_of("ShadowColour"), Some(starcalc::ValueType::Color));
        assert_eq!(type_of("ShadowY"), Some(starcalc::ValueType::Number));
        let mut synapse = Synapse::new("Shade");
        let slots = &mut synapse.slots;
        slots.set_formula(
            "ShadowColour",
            Some("lerp(glia.ShadowColour, #FF0000FF, 0.5)"),
        );
        slots.set_formula("ShadowAlpha", Some("glia.ShadowAlpha / 2"));
        slots.set_formula("ShadowX", Some("glia.ShadowColour"));

        let errors = formula_errors(&synapse, &[&circle], (plugged, &[]));

        let mut wrong: Vec<&String> = errors.fields.iter().collect();
        wrong.sort();
        assert_eq!(wrong, ["ShadowX"], "a colour is not an offset");
        assert!(engram_takes("ShadowColour", &circle, plugged));
        assert!(
            !engram_takes("ShadowY", &circle, plugged),
            "its switch is off"
        );
    }

    #[test]
    fn a_list_rows_formula_names_its_options_and_a_mistyped_one_says_which_there_are() {
        let engram = |preset| {
            Engram::new(
                preset,
                Preset::named(preset).unwrap(),
                Look::solid(Rgba::WHITE),
            )
        };
        let (star, line, label) = (engram("Star"), engram("Line"), engram("Text box"));
        let lists = |engrams: &[&Engram]| -> Vec<String> {
            let fields = engram_fields(engrams.iter().copied(), PluggedNodes::default());
            let lists = fields
                .iter()
                .filter(|field| matches!(field.kind, FieldKind::List(_)));
            lists.map(|field| field.kind.name().to_owned()).collect()
        };
        assert_eq!(lists(&[&star]), ["OutlineAlign", "OutlineStyle"]);
        assert_eq!(
            lists(&[&line, &label]),
            [
                "OutlineAlign",
                "OutlineStyle",
                "EndCaps",
                "Direction",
                "LinesAlign",
                "LinesGrow"
            ]
        );
        let mut synapse = Synapse::new("Lists");
        synapse.add_input("Fire", ValueType::Boolean);
        synapse
            .slots
            .set_formula("OutlineStyle", Some("Fire ? Dashed : Solid"));
        synapse
            .slots
            .set_formula("EndCaps", Some("Fire ? Rund : Flat"));

        let (_, check) = build(
            &synapse,
            &engram_fields([&line], PluggedNodes::default()),
            &[],
        );

        assert_eq!(check.slots[0], None);
        let error = check.slots[1].as_ref().unwrap().to_string();
        assert!(
            error.ends_with("`Rund` is not an option of EndCaps; write Flat, Round or Square"),
            "{error}"
        );
    }

    #[test]
    fn a_formula_on_a_glias_blend_mode_names_its_modes_and_its_tint_takes_a_colour() {
        let circle = Engram::new(
            "Circle",
            Preset::named("Circle").unwrap(),
            Look::solid(Rgba::WHITE),
        );
        let glia = Glia::new("Look");
        let fields = engram_fields([&circle], PluggedNodes::glia(&glia));
        let mut synapse = Synapse::new("Mixes");
        synapse.add_input("Fire", ValueType::Boolean);
        for (field, formula, wrong) in [
            ("BlendMode", "Fire ? Add : Normal", None),
            ("BlendMode", "Fire ? Add : glia.BlendMode", None),
            (
                "BlendMode",
                "Fire ? Dodge : Normal",
                Some(
                    "`Dodge` is not an option of BlendMode; write Normal, Add, Screen or Multiply",
                ),
            ),
            ("TintColour", "Fire ? #FF0000FF : glia.TintColour", None),
        ] {
            synapse.slots.set_formula("BlendMode", None);
            synapse.slots.set_formula(field, Some(formula));
            let (_, check) = build(&synapse, &fields, &[]);
            let error = check.slots[0].as_ref().map(ToString::to_string);
            match wrong {
                None => assert_eq!(error, None, "{formula}"),
                Some(end) => assert!(error.unwrap().ends_with(end), "{formula}"),
            }
        }
    }

    #[test]
    fn the_cache_checks_again_only_when_the_synapse_changed() {
        let mut synapse = Synapse::new("Cached");
        synapse.locals.push(Local {
            name: "one".to_owned(),
            expression: "1".to_owned(),
        });
        let mut cache = CheckCache::default();
        assert_eq!(cache.check(&synapse, Vec::new(), Vec::new()).locals, [None]);

        synapse.locals[0].expression = "1 +".to_owned();

        assert!(cache.check(&synapse, Vec::new(), Vec::new()).locals[0].is_some());
    }
}
