//! A Synapse's variables, defaults, locals and outputs checked the way StarCalc will run them, so
//! the Selected Node panel can show each error under its field as the user types
//! (`docs/ui-layout.md`, Expression Editing Design). Slots are stored, not checked, until Synapse
//! evaluation settles their syntax.
//!
//! Plain data, tested without a window. What is compiled here is thrown away: running Synapses is
//! live evaluation's job.

use starvizion_model::{Synapse, ValueType};
use starvizion_starcalc::{self as starcalc, CompileError, Context, Expect, NameError, compile};

/// What is wrong with each part of one Synapse, in the order the Synapse lists them; `None` where
/// nothing is.
#[derive(Debug, Default, PartialEq)]
pub struct SynapseCheck {
    pub inputs: Vec<InputCheck>,
    pub locals: Vec<LocalCheck>,
    pub outputs: Vec<Option<CompileError>>,
}

#[derive(Debug, Default, PartialEq)]
pub struct InputCheck {
    pub variable: Option<NameError>,
    pub default: Option<CompileError>,
}

#[derive(Debug, Default, PartialEq)]
pub struct LocalCheck {
    pub name: Option<NameError>,
    pub expression: Option<CompileError>,
}

/// The check of the Synapse last shown, kept until that Synapse changes, so nothing is compiled
/// on a frame where nothing was typed.
#[derive(Debug, Default)]
pub struct CheckCache {
    checked: Option<(Synapse, SynapseCheck)>,
}

impl CheckCache {
    pub fn check(&mut self, synapse: &Synapse) -> &SynapseCheck {
        let stale = self
            .checked
            .as_ref()
            .is_none_or(|(checked, _)| checked != synapse);
        if stale {
            self.checked = Some((synapse.clone(), check(synapse)));
        }
        &self.checked.as_ref().expect("filled just above").1
    }
}

/// Checks every input's variable and default, then each local in order (each sees the inputs and
/// the locals above it), then each output against all of them.
pub fn check(synapse: &Synapse) -> SynapseCheck {
    let mut context = Context::synapse();
    let inputs = synapse
        .inputs()
        .iter()
        .map(|input| {
            let value_type = starcalc_type(input.value_type);
            InputCheck {
                variable: context.add_input(&input.variable, value_type).err(),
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
    let locals = synapse
        .locals
        .iter()
        .map(|local| {
            let compiled = compile(&local.expression, &context, Expect::Any);
            match compiled {
                Ok(expression) => LocalCheck {
                    name: context
                        .add_local(&local.name, expression.result_type())
                        .err(),
                    expression: None,
                },
                // WHY: a local that does not compile is left out of the context, so the rows
                // below report it as unknown; its name is still checked on a copy.
                Err(error) => LocalCheck {
                    name: context
                        .clone()
                        .add_local(&local.name, starcalc::ValueType::Number)
                        .err(),
                    expression: Some(error),
                },
            }
        })
        .collect();
    let outputs = synapse
        .outputs()
        .iter()
        .map(|output| {
            let expect = Expect::Type(starcalc_type(output.value_type));
            compile(&output.expression, &context, expect).err()
        })
        .collect();
    SynapseCheck {
        inputs,
        locals,
        outputs,
    }
}

/// A variable for a new input or local labelled `label`: the label in camel case ("Left Stick X"
/// becomes `leftStickX`, "In 2" becomes `in2`), with a number added if the Synapse already uses
/// the name or StarCalc reserves it.
pub fn suggest_variable(label: &str, synapse: &Synapse) -> String {
    let base = camel_case(label);
    let base = if base.starts_with(|c: char| c.is_ascii_alphabetic()) {
        base
    } else {
        format!("in{base}")
    };
    (1..)
        .map(|n| {
            if n == 1 {
                base.clone()
            } else {
                format!("{base}{n}")
            }
        })
        .find(|name| is_free(name, synapse))
        .expect("an unbounded range always yields a free name")
}

fn is_free(name: &str, synapse: &Synapse) -> bool {
    let used = synapse
        .inputs()
        .iter()
        .map(|input| input.variable.as_str())
        .chain(synapse.locals.iter().map(|local| local.name.as_str()));
    !used.into_iter().any(|used| used == name)
        && Context::synapse()
            .add_input(name, starcalc::ValueType::Number)
            .is_ok()
}

/// The ASCII letters and digits of `label`, each word after the first starting upper case.
fn camel_case(label: &str) -> String {
    label
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .enumerate()
        .map(|(index, word)| {
            let (first, rest) = word.split_at(1);
            let first = if index == 0 {
                first.to_ascii_lowercase()
            } else {
                first.to_ascii_uppercase()
            };
            first + rest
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
    use starvizion_model::Local;

    use super::*;

    #[test]
    fn a_suggested_variable_is_the_label_in_camel_case() {
        let synapse = Synapse::new("Empty");
        for (label, variable) in [
            ("In 1", "in1"),
            ("Left Stick X", "leftStickX"),
            ("X", "x"),
            ("2nd axis", "in2ndAxis"),
            ("", "in"),
            ("Ä", "in"),
        ] {
            assert_eq!(suggest_variable(label, &synapse), variable, "{label}");
        }
    }

    #[test]
    fn a_suggested_variable_avoids_names_in_use_and_reserved_names() {
        let mut synapse = Synapse::new("Busy");
        synapse.add_input("X", "x", ValueType::Number);
        synapse.locals.push(Local {
            name: "x2".to_owned(),
            expression: "x".to_owned(),
        });
        assert_eq!(suggest_variable("X", &synapse), "x3");
        assert_eq!(suggest_variable("Time", &synapse), "time2");
        assert_eq!(suggest_variable("Sin", &synapse), "sin2");
    }

    #[test]
    fn a_valid_synapse_has_no_errors() {
        let mut synapse = Synapse::new("Deadband");
        synapse.add_input("Stick X", "x", ValueType::Number);
        synapse.locals.push(Local {
            name: "outside".to_owned(),
            expression: "abs(x) > 0.05".to_owned(),
        });
        synapse.add_output("Out", ValueType::Number, "outside ? x : 0");

        let check = check(&synapse);

        assert_eq!(check.inputs, [InputCheck::default()]);
        assert_eq!(check.locals, [LocalCheck::default()]);
        assert_eq!(check.outputs, [None]);
    }

    #[test]
    fn each_error_shows_under_its_own_field() {
        let mut synapse = Synapse::new("Broken");
        let x = synapse.add_input("In 1", "In 1", ValueType::Number);
        synapse.input_mut(x).unwrap().default = "true".to_owned();
        synapse.add_input("Y", "y", ValueType::Number);
        synapse.locals.push(Local {
            name: "y".to_owned(),
            expression: "y * 2".to_owned(),
        });
        synapse.locals.push(Local {
            name: "half".to_owned(),
            expression: "y /".to_owned(),
        });
        synapse.add_output("Out", ValueType::Number, "half");
        synapse.add_output("Ok", ValueType::Number, "y");

        let check = check(&synapse);

        assert!(matches!(
            check.inputs[0].variable,
            Some(NameError::NotAName(_))
        ));
        assert!(check.inputs[0].default.is_some(), "a boolean default");
        assert_eq!(check.inputs[1], InputCheck::default());
        assert!(matches!(
            check.locals[0].name,
            Some(NameError::Duplicate(_))
        ));
        assert!(check.locals[1].expression.is_some());
        assert!(check.outputs[0].is_some(), "`half` did not compile");
        assert_eq!(check.outputs[1], None);
    }

    #[test]
    fn the_cache_checks_again_only_when_the_synapse_changed() {
        let mut synapse = Synapse::new("Cached");
        synapse.add_output("Out", ValueType::Number, "1");
        let mut cache = CheckCache::default();
        assert_eq!(cache.check(&synapse).outputs, [None]);

        let out = synapse.outputs()[0].id();
        synapse.output_mut(out).unwrap().expression = "1 +".to_owned();

        assert!(cache.check(&synapse).outputs[0].is_some());
    }
}
