//! A Synapse: StarCalc that shapes Signals and, through its slots, moves and changes the Engrams
//! wired into it (`docs/signals-and-synapses.md`, Synapses and Engrams and slots; D26, D29, D33).
//!
//! Everything StarCalc is stored as source text and is compiled by the app, never here.

use serde::{Deserialize, Serialize};

use crate::{Engram, SynapseId};

/// One Synapse, as stored in its own file. At most one Vizlet uses it: using it in another makes
/// a copy (D44).
///
/// Its pins are added through it, so each gets an id no other pin of this Synapse has had; wires
/// refer to that id, so renaming or reordering a pin never breaks a wire (D29).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Synapse {
    id: SynapseId,
    pub name: String,
    inputs: Vec<ValueInput>,
    /// Object pins, top first: with two Objects, the first is drawn on top.
    objects: Vec<PinId>,
    /// The Script view: named values in order, each able to read the ones above it (D29).
    pub locals: Vec<Local>,
    outputs: Vec<ValueOutput>,
    pub slots: Slots,
    next_pin: u32,
}

/// A pin's id, unique within its Synapse and never reused there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PinId(u32);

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

/// A named input that reads a value: a Signal or another Synapse's output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValueInput {
    id: PinId,
    /// The label on the node: any text.
    pub name: String,
    /// The name the Synapse's StarCalc reads the input by, such as `stickX`. Renaming the label
    /// never changes it, so formulas keep working. Files written before it existed read it as
    /// empty; see [`Synapse::repair`].
    #[serde(default)]
    pub variable: String,
    pub value_type: ValueType,
    /// What the input reads when nothing is wired into it, or a placeholder Signal feeds it: a
    /// StarCalc literal of the input's type, such as `0.5` or `#FF0000FF` (D28).
    pub default: String,
}

/// A local: a name and the StarCalc that computes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Local {
    pub name: String,
    pub expression: String,
}

/// A named, typed output and the StarCalc that computes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValueOutput {
    id: PinId,
    /// The label on the node: any text. Nothing reads an output by name; a wire carries it.
    pub name: String,
    pub value_type: ValueType,
    pub expression: String,
}

/// What a Synapse changes on each Engram wired into it: one StarCalc formula per slot, `None`
/// (blank) keeping the Engram's own value (D33). All Engrams on its Object pins get the same
/// changes.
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
    /// A Text Engram's words, such as `Chat` from a text Signal.
    pub text: Option<String>,
    /// Shape settings driven by name, such as `Width`: each reaches the Engrams whose shape has a
    /// setting of that name ([`Engram::has_setting`]). Only filled ones are kept.
    pub settings: Vec<SettingSlot>,
}

/// What 1 means in an X or Y slot (D33).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Units {
    /// 1 is the NeuroNode's edge, −1 the opposite edge, 0 the centre, each axis to its own edge.
    #[default]
    Normalised,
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
    /// The setting slots that reach `engram`: those naming a setting its shape has, and Fill.
    pub fn settings_for<'a>(&'a self, engram: &Engram) -> impl Iterator<Item = &'a SettingSlot> {
        self.settings
            .iter()
            .filter(|slot| engram.has_setting(&slot.name))
    }

    /// The formula driving the setting called `name`, if one does.
    pub fn setting(&self, name: &str) -> Option<&str> {
        self.settings
            .iter()
            .find(|slot| slot.name == name)
            .map(|slot| slot.formula.as_str())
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
    Output(ValueType),
}

impl ValueInput {
    pub fn id(&self) -> PinId {
        self.id
    }
}

impl ValueOutput {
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
            outputs: Vec::new(),
            slots: Slots::default(),
            next_pin: 0,
        }
    }

    pub fn id(&self) -> SynapseId {
        self.id
    }

    /// An independent copy, with an id of its own. Pin ids stay, so a graph's wires fit the copy.
    pub fn duplicate(&self) -> Synapse {
        Synapse {
            id: SynapseId::generate(),
            ..self.clone()
        }
    }

    pub fn inputs(&self) -> &[ValueInput] {
        &self.inputs
    }

    pub fn objects(&self) -> &[PinId] {
        &self.objects
    }

    pub fn outputs(&self) -> &[ValueOutput] {
        &self.outputs
    }

    /// Whether the Synapse has a Draw output: it does exactly when it takes an Engram.
    pub fn draws(&self) -> bool {
        !self.objects.is_empty()
    }

    /// Adds a value input labelled `name`, read in StarCalc as `variable`, with its type's unset
    /// default.
    pub fn add_input(&mut self, name: &str, variable: &str, value_type: ValueType) -> PinId {
        let id = self.next_pin_id();
        self.inputs.push(ValueInput {
            id,
            name: name.to_owned(),
            variable: variable.to_owned(),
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

    /// Adds a typed output computed by `expression`.
    pub fn add_output(&mut self, name: &str, value_type: ValueType, expression: &str) -> PinId {
        let id = self.next_pin_id();
        self.outputs.push(ValueOutput {
            id,
            name: name.to_owned(),
            value_type,
            expression: expression.to_owned(),
        });
        id
    }

    /// The value input with this id, to rename, retype or give a new default. Its id stays.
    pub fn input_mut(&mut self, id: PinId) -> Option<&mut ValueInput> {
        self.inputs.iter_mut().find(|input| input.id == id)
    }

    /// The value output with this id, to rename, retype or give a new expression. Its id stays.
    pub fn output_mut(&mut self, id: PinId) -> Option<&mut ValueOutput> {
        self.outputs.iter_mut().find(|output| output.id == id)
    }

    /// Removes the pin with this id, whichever kind it is. Returns whether the Synapse had it. The
    /// wires to it are the graph's to remove ([`crate::Graph::remove_pin_wires`]); its id is never
    /// given to another pin.
    pub fn remove_pin(&mut self, id: PinId) -> bool {
        let before = self.inputs.len() + self.objects.len() + self.outputs.len();
        self.inputs.retain(|input| input.id != id);
        self.objects.retain(|&object| object != id);
        self.outputs.retain(|output| output.id != id);
        before != self.inputs.len() + self.objects.len() + self.outputs.len()
    }

    /// What the pin with this id is, if this Synapse has it.
    pub fn pin(&self, id: PinId) -> Option<SynapsePin> {
        if let Some(input) = self.inputs.iter().find(|input| input.id == id) {
            return Some(SynapsePin::Input(input.value_type));
        }
        if self.objects.contains(&id) {
            return Some(SynapsePin::Object);
        }
        self.outputs
            .iter()
            .find(|output| output.id == id)
            .map(|output| SynapsePin::Output(output.value_type))
    }

    /// Makes a Synapse read from a file safe to use: see [`Synapse::repair_next_pin`], and an
    /// input stored without a variable (a file written before inputs had one) takes its label as
    /// its variable.
    pub(crate) fn repair(&mut self) {
        self.repair_next_pin();
        for input in &mut self.inputs {
            if input.variable.is_empty() {
                // WHY: a label that is not a valid StarCalc name shows as an error in the editor,
                // where the user renames the variable; the file still loads.
                input.variable = input.name.clone();
            }
        }
    }

    /// Moves the next pin id past every stored one, so a Synapse read from a hand-edited file
    /// never gives a new pin an id in use.
    fn repair_next_pin(&mut self) {
        let stored = self
            .inputs
            .iter()
            .map(|input| input.id)
            .chain(self.objects.iter().copied())
            .chain(self.outputs.iter().map(|output| output.id));
        if let Some(highest) = stored.map(|id| id.0).max() {
            self.next_pin = self.next_pin.max(highest.saturating_add(1));
        }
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
        let x = synapse.add_input("X", "x", ValueType::Number);
        let object = synapse.add_object();
        let out = synapse.add_output("Distance", ValueType::Number, "sqrt(x^2)");
        assert_eq!(synapse.pin(x), Some(SynapsePin::Input(ValueType::Number)));
        assert_eq!(synapse.pin(object), Some(SynapsePin::Object));
        assert_eq!(
            synapse.pin(out),
            Some(SynapsePin::Output(ValueType::Number))
        );
        assert_eq!(synapse.pin(PinId(99)), None);
    }

    #[test]
    fn repair_moves_the_next_pin_id_past_every_stored_one() {
        let mut synapse = Synapse::new("Edited by hand");
        synapse.add_input("X", "x", ValueType::Number);
        let object = synapse.add_object();
        synapse.next_pin = 0;
        synapse.repair();
        let new = synapse.add_input("Y", "y", ValueType::Number);
        assert!(new.0 > object.0, "{new:?}");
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
            synapse.add_input("In", "in", value_type);
        }
        let defaults: Vec<&str> = synapse
            .inputs()
            .iter()
            .map(|input| input.default.as_str())
            .collect();
        assert_eq!(defaults, ["0", "false", "#FFFFFFFF", "\"\""]);
    }

    #[test]
    fn repair_gives_an_input_stored_without_a_variable_its_label() {
        let mut synapse = Synapse::new("Old file");
        synapse.add_input("Stick X", "", ValueType::Number);
        synapse.add_input("Y", "stickY", ValueType::Number);
        synapse.repair();
        let variables: Vec<&str> = synapse
            .inputs()
            .iter()
            .map(|input| input.variable.as_str())
            .collect();
        assert_eq!(variables, ["Stick X", "stickY"]);
    }

    #[test]
    fn a_removed_pin_is_gone_and_its_id_is_not_given_again() {
        let mut synapse = Synapse::new("XY Position");
        let x = synapse.add_input("X", "x", ValueType::Number);
        let object = synapse.add_object();
        let out = synapse.add_output("Out", ValueType::Number, "x");

        for pin in [x, object, out] {
            assert!(synapse.remove_pin(pin));
            assert_eq!(synapse.pin(pin), None);
            assert!(!synapse.remove_pin(pin));
        }
        let new = synapse.add_input("Y", "y", ValueType::Number);
        assert!(new.0 > out.0, "{new:?}");
        assert!(!synapse.draws());
    }

    #[test]
    fn a_pin_edited_in_place_keeps_its_id() {
        let mut synapse = Synapse::new("Edited");
        let x = synapse.add_input("X", "x", ValueType::Number);
        let out = synapse.add_output("Out", ValueType::Number, "x");
        let input = synapse.input_mut(x).unwrap();
        input.name = "Stick X".to_owned();
        input.value_type = ValueType::Boolean;
        synapse.output_mut(out).unwrap().name = "Pressed".to_owned();
        assert_eq!(synapse.pin(x), Some(SynapsePin::Input(ValueType::Boolean)));
        assert_eq!(synapse.inputs()[0].name, "Stick X");
        assert_eq!(synapse.outputs()[0].name, "Pressed");
    }

    #[test]
    fn a_setting_slot_reaches_only_the_engrams_whose_shape_has_that_setting() {
        use crate::{FILL_SETTING, Look, Preset, Rgba};

        let mut slots = Slots::default();
        slots.set_setting("Width", "Throttle * 200");
        slots.set_setting("OuterRadius", "10 + Glow");
        slots.set_setting(FILL_SETTING, "Pressed");
        let engram = |preset| {
            Engram::new(
                "E",
                Preset::named(preset).unwrap(),
                Look::solid(Rgba::WHITE),
            )
        };
        let reaching = |engram: &Engram| -> Vec<&str> {
            slots
                .settings_for(engram)
                .map(|slot| slot.name.as_str())
                .collect()
        };

        assert_eq!(reaching(&engram("Bar")), ["Width", FILL_SETTING]);
        assert_eq!(reaching(&engram("Star")), ["OuterRadius", FILL_SETTING]);
        assert_eq!(reaching(&engram("Text")), [FILL_SETTING]);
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
        synapse.add_output("Glow", ValueType::Number, "sin(time)");
        assert!(!synapse.draws());
        synapse.add_object();
        assert!(synapse.draws());
    }
}
