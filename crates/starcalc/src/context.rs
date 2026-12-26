//! What an expression may refer to: the inputs and locals of the NeuroNode or Synapse it belongs to,
//! and the variables and constants StarCalc provides (the design doc's Variable Contract).

use std::fmt;

use crate::error::NameError;
use crate::functions;
use crate::lexer;

/// StarCalc's four value types. Nothing converts between them implicitly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    Number,
    Boolean,
    Color,
    Text,
}

impl fmt::Display for ValueType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.with_article())
    }
}

impl ValueType {
    /// How the type is named in an error message: "a number", "text".
    pub(crate) fn with_article(self) -> &'static str {
        match self {
            Self::Number => "a number",
            Self::Boolean => "a boolean",
            Self::Color => "a color",
            Self::Text => "text",
        }
    }
}

/// What formulas call the Vizlet's size, in a Synapse and in an Engram (D66, D67).
pub const VIZLET_WIDTH: &str = "VizletWidth";
pub const VIZLET_HEIGHT: &str = "VizletHeight";

/// The size of the Vizlet's window in logical pixels: what `VizletWidth` and `VizletHeight` read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VizletSize {
    pub width: f64,
    pub height: f64,
}

/// Names no input or local may take, because StarCalc provides them.
const RESERVED_NAMES: [&str; 15] = [
    VIZLET_WIDTH,
    VIZLET_HEIGHT,
    "width",
    "height",
    "centerX",
    "centerY",
    "aspectRatio",
    "time",
    "deltaTime",
    "t",
    "pi",
    "e",
    "true",
    "false",
    lexer::ENGRAM,
];

/// The inputs and locals one NeuroNode or Synapse defines, in order, which its expressions are
/// compiled against, and for a Synapse the Engram fields its slots read as `engram.<name>`.
///
/// Locals are added one by one, each after its own expression compiles, so a local sees only the
/// locals above it.
#[derive(Debug, Clone)]
pub struct Context {
    owner: Owner,
    inputs: Vec<(String, ValueType)>,
    locals: Vec<(String, ValueType)>,
    engram_fields: Vec<(String, ValueType)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    NeuroNode,
    /// Of the window only `VizletWidth` and `VizletHeight`, and no `t`.
    Synapse,
    /// Nothing but `VizletWidth` and `VizletHeight` (D67).
    Engram,
}

/// A variable an expression reads, resolved to where its value will come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Variable {
    /// The input at this position in the context.
    Input(usize),
    /// The local at this position in the context.
    Local(usize),
    /// `engram.<name>`: the Engram field at this position in the context.
    EngramField(usize),
    Width,
    Height,
    CenterX,
    CenterY,
    AspectRatio,
    Time,
    DeltaTime,
    /// `t`, the Parametric sweep parameter.
    SweepParameter,
}

impl Context {
    /// A context for a NeuroNode's locals and properties, with window variables.
    pub fn neuronode() -> Context {
        Context::new(Owner::NeuroNode)
    }

    /// A context for a Synapse's locals and outputs. Of the window it has only the Vizlet's size.
    pub fn synapse() -> Context {
        Context::new(Owner::Synapse)
    }

    /// A context for an Engram's own values, which read the Vizlet's size and nothing else.
    pub(crate) fn engram() -> Context {
        Context::new(Owner::Engram)
    }

    fn new(owner: Owner) -> Context {
        Context {
            owner,
            inputs: Vec::new(),
            locals: Vec::new(),
            engram_fields: Vec::new(),
        }
    }

    /// Adds a named input: a NeuroNode's input pin or a Synapse's input.
    ///
    /// # Errors
    ///
    /// Returns a [`NameError`] if `name` is not a valid name, is reserved, is a function name or is
    /// already an input or local here.
    pub fn add_input(&mut self, name: &str, value_type: ValueType) -> Result<(), NameError> {
        self.check_new_name(name)?;
        self.inputs.push((name.to_owned(), value_type));
        Ok(())
    }

    /// Adds a local after the ones already added, with the type its expression compiled to.
    ///
    /// # Errors
    ///
    /// As [`Context::add_input`].
    pub fn add_local(&mut self, name: &str, value_type: ValueType) -> Result<(), NameError> {
        self.check_new_name(name)?;
        self.locals.push((name.to_owned(), value_type));
        Ok(())
    }

    /// Adds a value the Engrams on a Synapse's Object pins come in with, which its slots read as
    /// `engram.<name>`: a common slot's (`X`, `Colour`) or a shape setting's (`Width`), as one
    /// word with capitals (D33). It may share a name with a function or an input: `engram.Length`
    /// is not `length()`.
    ///
    /// # Errors
    ///
    /// Returns a [`NameError`] if `name` is not a valid name or is already an Engram field here.
    pub fn add_engram_field(&mut self, name: &str, value_type: ValueType) -> Result<(), NameError> {
        if !lexer::is_name(name) {
            return Err(NameError::NotAName(name.to_owned()));
        }
        if self.find_engram_field(name).is_some() {
            return Err(NameError::Duplicate(name.to_owned()));
        }
        self.engram_fields.push((name.to_owned(), value_type));
        Ok(())
    }

    /// Keeps the place of an Engram field whose name was refused, so the fields after it keep
    /// their positions. No slot can read or drive it.
    pub(crate) fn hold_engram_field_place(&mut self, value_type: ValueType) {
        // WHY: an empty name is never a StarCalc name, so `find_engram_field` never matches it.
        self.engram_fields.push((String::new(), value_type));
    }

    /// Keeps the place of an input whose name was refused, so the inputs after it keep their
    /// positions. No expression can read it.
    pub(crate) fn hold_input_place(&mut self, value_type: ValueType) {
        // WHY: an empty name is never a StarCalc name, so `find` never matches it.
        self.inputs.push((String::new(), value_type));
    }

    /// Keeps the place of a local that was left out (its name refused or its expression broken),
    /// so the locals after it keep their positions. No expression can read it.
    pub(crate) fn hold_local_place(&mut self) {
        // WHY: an empty name is never a StarCalc name, so `find` never matches it; the type is
        // never looked at.
        self.locals.push((String::new(), ValueType::Number));
    }

    pub(crate) fn input_count(&self) -> usize {
        self.inputs.len()
    }

    pub(crate) fn engram_field_count(&self) -> usize {
        self.engram_fields.len()
    }

    /// The Engram field with this name: its position and type.
    pub(crate) fn find_engram_field(&self, name: &str) -> Option<(usize, ValueType)> {
        self.engram_fields
            .iter()
            .position(|(existing, _)| existing == name)
            .map(|index| (index, self.engram_fields[index].1))
    }

    /// The first Engram field whose name matches this one but for capitals, for the error's
    /// "did you mean" hint.
    pub(crate) fn engram_field_ignoring_case(&self, name: &str) -> Option<&str> {
        self.engram_fields
            .iter()
            .map(|(existing, _)| existing.as_str())
            .find(|existing| !existing.is_empty() && existing.eq_ignore_ascii_case(name))
    }

    pub(crate) fn is_synapse(&self) -> bool {
        self.owner == Owner::Synapse
    }

    pub(crate) fn is_engram(&self) -> bool {
        self.owner == Owner::Engram
    }

    /// The input or local with this name, and its type.
    pub(crate) fn find(&self, name: &str) -> Option<(Variable, ValueType)> {
        let position = |list: &[(String, ValueType)]| {
            list.iter()
                .position(|(existing, _)| existing == name)
                .map(|index| (index, list[index].1))
        };
        if let Some((index, value_type)) = position(&self.inputs) {
            return Some((Variable::Input(index), value_type));
        }
        position(&self.locals).map(|(index, value_type)| (Variable::Local(index), value_type))
    }

    fn check_new_name(&self, name: &str) -> Result<(), NameError> {
        if !lexer::is_name(name) {
            return Err(NameError::NotAName(name.to_owned()));
        }
        if RESERVED_NAMES.contains(&name) {
            return Err(NameError::Reserved(name.to_owned()));
        }
        if functions::is_function_name(name) {
            return Err(NameError::FunctionName(name.to_owned()));
        }
        if self.find(name).is_some() {
            return Err(NameError::Duplicate(name.to_owned()));
        }
        Ok(())
    }
}

/// The Vizlet's width or height, if this is its name. Every context has them.
pub(crate) fn vizlet_variable(name: &str) -> Option<Variable> {
    match name {
        VIZLET_WIDTH => Some(Variable::Width),
        VIZLET_HEIGHT => Some(Variable::Height),
        _ => None,
    }
}

/// The window variable with this name, if it is one.
pub(crate) fn window_variable(name: &str) -> Option<Variable> {
    match name {
        "width" => Some(Variable::Width),
        "height" => Some(Variable::Height),
        "centerX" => Some(Variable::CenterX),
        "centerY" => Some(Variable::CenterY),
        "aspectRatio" => Some(Variable::AspectRatio),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reserved_name_is_refused_for_inputs_and_locals() {
        let mut context = Context::neuronode();
        for name in RESERVED_NAMES {
            let expected = Err(NameError::Reserved(name.to_owned()));
            assert_eq!(context.add_input(name, ValueType::Number), expected);
            assert_eq!(context.add_local(name, ValueType::Number), expected);
        }
    }

    #[test]
    fn function_names_are_refused() {
        let mut context = Context::synapse();
        for name in ["sin", "min", "lerp", "smooth", "format", "rgba", "map"] {
            let expected = Err(NameError::FunctionName(name.to_owned()));
            assert_eq!(context.add_input(name, ValueType::Number), expected);
        }
    }

    #[test]
    fn a_name_is_used_once_across_inputs_and_locals() {
        let mut context = Context::neuronode();
        context.add_input("wheel", ValueType::Number).unwrap();
        context.add_local("angle", ValueType::Number).unwrap();
        for name in ["wheel", "angle"] {
            let expected = Err(NameError::Duplicate(name.to_owned()));
            assert_eq!(context.add_input(name, ValueType::Boolean), expected);
            assert_eq!(context.add_local(name, ValueType::Boolean), expected);
        }
    }

    #[test]
    fn engram_fields_are_names_used_once_and_may_match_functions_and_inputs() {
        let mut context = Context::synapse();
        context.add_input("Width", ValueType::Number).unwrap();
        for name in ["Width", "Length", "X", "Fill"] {
            assert_eq!(context.add_engram_field(name, ValueType::Number), Ok(()));
        }
        assert_eq!(
            context.add_engram_field("Width", ValueType::Boolean),
            Err(NameError::Duplicate("Width".to_owned()))
        );
        assert_eq!(
            context.add_engram_field("Outer radius", ValueType::Number),
            Err(NameError::NotAName("Outer radius".to_owned()))
        );
        assert_eq!(
            context.find_engram_field("Fill"),
            Some((3, ValueType::Number))
        );
    }

    #[test]
    fn names_follow_the_lexical_rules_and_are_case_sensitive() {
        let mut context = Context::neuronode();
        for name in ["", "my axis", "2x", "a.b", "é"] {
            let expected = Err(NameError::NotAName(name.to_owned()));
            assert_eq!(context.add_input(name, ValueType::Number), expected);
        }
        for name in ["_x", "x2", "Width", "True", "Sin"] {
            assert_eq!(context.add_input(name, ValueType::Number), Ok(()), "{name}");
        }
    }
}
