//! A Synapse: StarCalc that, through its slots, moves and changes the Engrams wired into it with
//! Signals (`docs/signals-and-synapses.md`, Engrams and property rows; D26, D29, D33, D72).
//!
//! Everything StarCalc is stored as source text and is compiled by the app, never here.

use serde::{Deserialize, Serialize};

use crate::SynapseId;

/// One Synapse. It belongs to one Vizlet (D77).
///
/// Its pins are added through it, so each gets an id no other pin of this Synapse has had; wires
/// refer to that id, so renaming or reordering a pin never breaks a wire (D29).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Synapse {
    pub(crate) id: SynapseId,
    pub name: String,
    pub(crate) inputs: Vec<ValueInput>,
    /// Object pins, top first: with two Objects, the first is drawn on top.
    pub(crate) objects: Vec<PinId>,
    /// Called Variables on screen: named values in order, each able to read the ones above it
    /// (D29).
    pub locals: Vec<Local>,
    pub slots: Slots,
    pub(crate) next_pin: u32,
}

/// A pin's id, unique within its Synapse and never reused there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PinId(pub(crate) u32);

/// StarCalc's four value types, as a pin carries them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueType {
    Number,
    /// On or off.
    Boolean,
    Color,
    Text,
}

/// A named input that reads a value: a Signal or a data source's field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValueInput {
    pub(crate) id: PinId,
    /// Its one name (D43): shown on the pin and read by the Synapse's StarCalc, such as `Axis1`.
    /// A wired input is named by what feeds it (`crates/starvizion/src/pin_names.rs`).
    pub name: String,
    pub value_type: ValueType,
    /// What the input reads when nothing is wired into it: a StarCalc literal of its type, such as
    /// `0.5` or `#FF0000FF` (D28). A device's Signal that is not there reads 0 or off (D65).
    pub default: String,
}

/// A local: a name and the StarCalc that computes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Local {
    pub name: String,
    pub expression: String,
}

/// What a Synapse changes on the Engrams wired into it: one StarCalc formula per slot, `None`
/// (blank) keeping the Engram's own value (D33). An Engram's own property is changed only while
/// its In Synapse switch is on ([`crate::Engram::in_synapse`]).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Slots {
    /// Places the Engram's size anchor across, from the centre.
    pub x: Option<String>,
    pub x_units: Units,
    /// Places the Engram's size anchor down, from the centre.
    pub y: Option<String>,
    pub y_units: Units,
    /// Degrees, clockwise from right, around the Engram's rotation pivot.
    pub rotation: Option<String>,
    pub color: Option<String>,
    pub glow: Option<String>,
    pub opacity: Option<String>,
    /// A Text box's words, such as `Chat` from a text Signal.
    pub text: Option<String>,
    /// The Engram's other properties by name, such as `Width`, `FillAlpha` or `Canvas`. Only filled ones
    /// are kept.
    pub settings: Vec<SettingSlot>,
    /// The Signals and values plugged onto the rows of the Synapse properties box (D48). A row
    /// can have several, first the one that drives it while it has no formula of its own.
    pub rows: Vec<RowInput>,
}

/// A Signal or a value on a row of the Synapse properties box (D48).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowInput {
    /// The field the row drives, as formulas name it: `X`, `Colour`, `CornerRadius`.
    pub field: String,
    /// The value input the Signal or value is wired into.
    pub input: PinId,
    /// X and Y only: the row's formula runs the other way, `-Axis1`.
    pub inverted: bool,
}

/// The names formulas give the fields every Engram has (`docs/signals-and-synapses.md`); a
/// shape setting goes by its own name.
pub const FIELD_X: &str = "X";
pub const FIELD_Y: &str = "Y";
pub const FIELD_ROTATION: &str = "Rotation";
pub const FIELD_COLOUR: &str = "Colour";
pub const FIELD_GLOW: &str = "Glow";
pub const FIELD_OPACITY: &str = "Opacity";
/// A Text box's words.
pub const FIELD_TEXT: &str = "Text";
/// A Text canvas's words, which only a formula gives.
pub const FIELD_CANVAS: &str = "Canvas";
pub const FIELD_VISIBLE: &str = "Visible";
pub const FIELD_FILL: &str = "Fill";
pub const FIELD_FILL_ALPHA: &str = "FillAlpha";
/// Whether there is an outline.
pub const FIELD_OUTLINE_ON: &str = "OutlineOn";
/// The outline's thickness, as the mockup names it.
pub const FIELD_OUTLINE: &str = "Outline";
pub const FIELD_OUTLINE_COLOUR: &str = "OutlineColour";
pub const FIELD_OUTLINE_ALPHA: &str = "OutlineAlpha";

/// What 1 means in an X or Y slot (D33; "Fit", D48).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Units {
    /// 1 is the NeuroNode's edge, −1 the opposite edge, 0 the centre, each axis to its own edge.
    #[default]
    Fit,
    /// 1 is one logical pixel from the centre.
    Pixels,
}

/// A formula driving one shape setting by name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SettingSlot {
    /// The setting's name, one word with capitals: `OuterRadius`.
    pub name: String,
    pub formula: String,
}

impl Slots {
    /// The formula driving the setting called `name`, if one does.
    pub fn setting(&self, name: &str) -> Option<&str> {
        self.settings
            .iter()
            .find(|slot| slot.name == name)
            .map(|slot| slot.formula.as_str())
    }

    /// The formula of the slot driving the field called `field` (`X`, `Colour`, or a shape
    /// setting's name), if one does.
    pub fn formula(&self, field: &str) -> Option<&str> {
        match field {
            FIELD_X => self.x.as_deref(),
            FIELD_Y => self.y.as_deref(),
            FIELD_ROTATION => self.rotation.as_deref(),
            FIELD_COLOUR => self.color.as_deref(),
            FIELD_GLOW => self.glow.as_deref(),
            FIELD_OPACITY => self.opacity.as_deref(),
            FIELD_TEXT => self.text.as_deref(),
            setting => self.setting(setting),
        }
    }

    /// Fills the slot driving `field` with `formula`, or empties it for `None` or blank text.
    pub fn set_formula(&mut self, field: &str, formula: Option<&str>) {
        let formula = formula.filter(|formula| !formula.trim().is_empty());
        let slot = match field {
            FIELD_X => &mut self.x,
            FIELD_Y => &mut self.y,
            FIELD_ROTATION => &mut self.rotation,
            FIELD_COLOUR => &mut self.color,
            FIELD_GLOW => &mut self.glow,
            FIELD_OPACITY => &mut self.opacity,
            FIELD_TEXT => &mut self.text,
            setting => return self.set_setting(setting, formula.unwrap_or_default()),
        };
        *slot = formula.map(str::to_owned);
    }

    /// What is plugged onto the row driving `field`, the first dropped first.
    pub fn row(&self, field: &str) -> impl Iterator<Item = &RowInput> {
        self.rows.iter().filter(move |row| row.field == field)
    }

    /// Fills the setting slot called `name` with `formula`, or empties it when `formula` is
    /// blank.
    pub fn set_setting(&mut self, name: &str, formula: &str) {
        if formula.trim().is_empty() {
            self.settings.retain(|slot| slot.name != name);
            return;
        }
        match self.settings.iter_mut().find(|slot| slot.name == name) {
            Some(slot) => formula.clone_into(&mut slot.formula),
            None => self.settings.push(SettingSlot {
                name: name.to_owned(),
                formula: formula.to_owned(),
            }),
        }
    }
}

/// What one of a Synapse's pins is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SynapsePin {
    Input(ValueType),
    Object,
}

impl ValueInput {
    pub fn id(&self) -> PinId {
        self.id
    }
}

impl ValueType {
    /// An unset default: 0, off, white or empty text (D29).
    pub fn default_literal(self) -> &'static str {
        match self {
            ValueType::Number => "0",
            ValueType::Boolean => "false",
            ValueType::Color => "#FFFFFFFF",
            ValueType::Text => "\"\"",
        }
    }
}

impl Synapse {
    /// A new Synapse with no pins, locals or slots.
    pub fn new(name: &str) -> Synapse {
        Synapse {
            id: SynapseId::generate(),
            name: name.to_owned(),
            inputs: Vec::new(),
            objects: Vec::new(),
            locals: Vec::new(),
            slots: Slots::default(),
            next_pin: 0,
        }
    }

    pub fn id(&self) -> SynapseId {
        self.id
    }

    pub fn inputs(&self) -> &[ValueInput] {
        &self.inputs
    }

    pub fn objects(&self) -> &[PinId] {
        &self.objects
    }

    /// Whether the Synapse has a Draw output: it does exactly when it takes an Engram.
    pub fn draws(&self) -> bool {
        !self.objects.is_empty()
    }

    /// Adds a value input called `name`, the name its StarCalc reads, with its type's unset
    /// default.
    pub fn add_input(&mut self, name: &str, value_type: ValueType) -> PinId {
        let id = self.next_pin_id();
        self.inputs.push(ValueInput {
            id,
            name: name.to_owned(),
            value_type,
            default: value_type.default_literal().to_owned(),
        });
        id
    }

    /// Adds an Object pin below the ones already there.
    pub fn add_object(&mut self) -> PinId {
        let id = self.next_pin_id();
        self.objects.push(id);
        id
    }

    /// The value input with this id, to rename, retype or give a new default. Its id stays.
    pub fn input_mut(&mut self, id: PinId) -> Option<&mut ValueInput> {
        self.inputs.iter_mut().find(|input| input.id == id)
    }

    /// Removes the pin with this id, whichever kind it is. Returns whether the Synapse had it. The
    /// wires to it are the graph's to remove ([`crate::Graph::remove_pin_wires`]); its id is never
    /// given to another pin.
    pub fn remove_pin(&mut self, id: PinId) -> bool {
        let before = self.inputs.len() + self.objects.len();
        self.inputs.retain(|input| input.id != id);
        self.objects.retain(|&object| object != id);
        self.slots.rows.retain(|row| row.input != id);
        before != self.inputs.len() + self.objects.len()
    }

    /// What the pin with this id is, if this Synapse has it.
    pub fn pin(&self, id: PinId) -> Option<SynapsePin> {
        if let Some(input) = self.inputs.iter().find(|input| input.id == id) {
            return Some(SynapsePin::Input(input.value_type));
        }
        self.objects.contains(&id).then_some(SynapsePin::Object)
    }

    fn next_pin_id(&mut self) -> PinId {
        let id = PinId(self.next_pin);
        self.next_pin += 1;
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pin_gets_its_own_id_and_is_found_by_it() {
        let mut synapse = Synapse::new("XY Position");
        let x = synapse.add_input("x", ValueType::Number);
        let object = synapse.add_object();
        assert_eq!(synapse.pin(x), Some(SynapsePin::Input(ValueType::Number)));
        assert_eq!(synapse.pin(object), Some(SynapsePin::Object));
        assert_eq!(synapse.pin(PinId(99)), None);
    }

    #[test]
    fn a_new_input_reads_its_types_unset_default() {
        let mut synapse = Synapse::new("Defaults");
        for value_type in [
            ValueType::Number,
            ValueType::Boolean,
            ValueType::Color,
            ValueType::Text,
        ] {
            synapse.add_input("in", value_type);
        }
        let defaults: Vec<&str> = synapse
            .inputs()
            .iter()
            .map(|input| input.default.as_str())
            .collect();
        assert_eq!(defaults, ["0", "false", "#FFFFFFFF", "\"\""]);
    }

    #[test]
    fn a_removed_pin_is_gone_and_its_id_is_not_given_again() {
        let mut synapse = Synapse::new("XY Position");
        let x = synapse.add_input("x", ValueType::Number);
        let object = synapse.add_object();

        for pin in [x, object] {
            assert!(synapse.remove_pin(pin));
            assert_eq!(synapse.pin(pin), None);
            assert!(!synapse.remove_pin(pin));
        }
        let new = synapse.add_input("y", ValueType::Number);
        assert!(new.0 > object.0, "{new:?}");
        assert!(!synapse.draws());
    }

    #[test]
    fn a_pin_edited_in_place_keeps_its_id() {
        let mut synapse = Synapse::new("Edited");
        let x = synapse.add_input("x", ValueType::Number);
        let input = synapse.input_mut(x).unwrap();
        input.name = "Stick X".to_owned();
        input.value_type = ValueType::Boolean;
        assert_eq!(synapse.pin(x), Some(SynapsePin::Input(ValueType::Boolean)));
        assert_eq!(synapse.inputs()[0].name, "Stick X");
    }

    #[test]
    fn a_blank_setting_slot_is_emptied_and_a_filled_one_replaced() {
        let mut slots = Slots::default();
        slots.set_setting("Width", "1");
        slots.set_setting("Width", "2");
        assert_eq!(slots.setting("Width"), Some("2"));
        slots.set_setting("Width", "  ");
        assert_eq!(slots.setting("Width"), None);
        assert!(slots.settings.is_empty());
    }

    #[test]
    fn a_synapse_draws_only_when_it_takes_an_engram() {
        let mut synapse = Synapse::new("Breathe");
        synapse.add_input("Axis1", ValueType::Number);
        assert!(!synapse.draws());
        synapse.add_object();
        assert!(synapse.draws());
    }
}
