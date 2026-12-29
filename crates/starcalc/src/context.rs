//! What an expression may refer to: the inputs and locals of the Synapse or Engram it belongs to,
//! and the variables and constants StarCalc provides (the design doc's Variable Contract).

use std::fmt;

use crate::copies::CopyWord;
use crate::error::NameError;
use crate::functions;
use crate::lexer::{self, FieldOwner};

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
/// Whether a copy's own button is pressed: a line of the Multiplier box, which the slots read too
/// (D100).
pub const PRESSED: &str = "Pressed";

/// The size of the Vizlet's window in logical pixels: what `VizletWidth` and `VizletHeight` read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VizletSize {
    pub width: f64,
    pub height: f64,
}

/// Names no input or local may take, because StarCalc provides them.
const RESERVED_NAMES: [&str; 24] = [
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
    "copy",
    "copies",
    "column",
    "columns",
    "row",
    "rows",
    PRESSED,
    FieldOwner::Engram.name(),
    FieldOwner::Kinesis.name(),
    FieldOwner::Glia.name(),
];

/// The names of the window that only a Vizlet's formulas before Synapses could read. No formula reads
/// them now, but they stay reserved, so a Synapse that uses one is told so.
const WINDOW_NAMES: [&str; 5] = ["width", "height", "centerX", "centerY", "aspectRatio"];

/// The inputs and locals one Synapse or Engram defines, in order, which its expressions are
/// compiled against, and for a Synapse the fields its slots read as `engram.<name>` and
/// `kinesis.<name>`.
///
/// Locals are added one by one, each after its own expression compiles, so a local sees only the
/// locals above it.
#[derive(Debug, Clone)]
pub struct Context {
    owner: Owner,
    inputs: Vec<(String, ValueType)>,
    locals: Vec<(String, ValueType)>,
    fields: Vec<Field>,
    /// For the lines under an Engram of the Multiplier box: what the lines above are called and
    /// give (D73). `None` for anything else.
    copy_lines: Option<Vec<(String, ValueType)>>,
}

/// A value a Synapse's slots read as `engram.<name>` or `kinesis.<name>`, and may drive.
#[derive(Debug, Clone)]
struct Field {
    owner: FieldOwner,
    name: String,
    value_type: ValueType,
    /// A setting picked from a list: its options, which only its own slot names bare (D66).
    options: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    /// Of the window only `VizletWidth` and `VizletHeight`, and no `t`.
    Synapse,
    /// Only the Engram's own settings, which are its inputs (D67, D86).
    Engram,
    /// The lines of an Engram's custom shape: what an Engram reads, `t`, and the lines above, which
    /// are its locals (D76).
    Shape,
}

/// A variable an expression reads, resolved to where its value will come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Variable {
    /// The input at this position in the context.
    Input(usize),
    /// The local at this position in the context.
    Local(usize),
    /// `engram.<name>` or `kinesis.<name>`: the field at this position in the context.
    Field(usize),
    /// Which copy a line of the Multiplier box is worked out for.
    Copy(CopyWord),
    /// The line at this position under its Engram in the Multiplier box.
    CopyLine(usize),
    /// What the line [`PRESSED`] of the Multiplier box gives the copy a slot runs for.
    Pressed,
    Width,
    Height,
    Time,
    DeltaTime,
    /// `t`, how far along a custom shape's outline a point is.
    SweepParameter,
}

impl Context {
    /// A context for a Synapse's locals and outputs. Of the window it has only the Vizlet's size.
    pub fn synapse() -> Context {
        Context::new(Owner::Synapse)
    }

    /// A context for an Engram's own values, which read the settings added as inputs, and
    /// nothing else.
    pub(crate) fn engram() -> Context {
        Context::new(Owner::Engram)
    }

    /// The same context for the lines of the Engram's custom shape, which read `t` too.
    pub(crate) fn of_shape(&self) -> Context {
        Context {
            owner: Owner::Shape,
            ..self.clone()
        }
    }

    /// The same context for the lines under an Engram of the Synapse's Multiplier box.
    pub(crate) fn of_copies(&self) -> Context {
        Context {
            copy_lines: Some(Vec::new()),
            ..self.clone()
        }
    }

    fn new(owner: Owner) -> Context {
        Context {
            owner,
            inputs: Vec::new(),
            locals: Vec::new(),
            fields: Vec::new(),
            copy_lines: None,
        }
    }

    /// Adds a named input: a Synapse's input or an Engram's setting.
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

    /// Adds a value a Synapse's slots read as `engram.<name>` or `kinesis.<name>`: a common slot's
    /// (`Colour`), a shape setting's (`Width`) or a Kinesis's (`PositionX`), as one
    /// word with capitals (D33, D69). It may share a name with a function or an input: `engram.Length`
    /// is not `length()`.
    ///
    /// # Errors
    ///
    /// Returns a [`NameError`] if `name` is not a valid name or is already a field here,
    /// of either.
    pub fn add_field(
        &mut self,
        owner: FieldOwner,
        name: &str,
        value_type: ValueType,
    ) -> Result<(), NameError> {
        self.push_field(owner, name, value_type, None)
    }

    /// Adds a setting picked from a list, such as `OutlineStyle`, as [`Context::add_field`] adds
    /// one of text. Its value is one of `options`, which a slot driving it may write without
    /// quotation marks (`Fire ? Dashed : Solid`, D66). Read anywhere else, it is text.
    ///
    /// # Errors
    ///
    /// As [`Context::add_field`].
    pub fn add_list_field(
        &mut self,
        owner: FieldOwner,
        name: &str,
        options: &[&str],
    ) -> Result<(), NameError> {
        let options = options.iter().map(|&option| option.to_owned()).collect();
        self.push_field(owner, name, ValueType::Text, Some(options))
    }

    fn push_field(
        &mut self,
        owner: FieldOwner,
        name: &str,
        value_type: ValueType,
        options: Option<Vec<String>>,
    ) -> Result<(), NameError> {
        if !lexer::is_name(name) {
            return Err(NameError::NotAName(name.to_owned()));
        }
        // WHY: across both owners, as a slot drives a field by its bare name.
        if self.find_driven_field(name).is_some() {
            return Err(NameError::Duplicate(name.to_owned()));
        }
        self.fields.push(Field {
            owner,
            name: name.to_owned(),
            value_type,
            options,
        });
        Ok(())
    }

    /// The options of the field at `index`, if it is a setting picked from a list.
    pub(crate) fn field_options(&self, index: usize) -> Option<&[String]> {
        self.fields.get(index)?.options.as_deref()
    }

    /// Whether it is for the lines of a Multiplier box.
    pub(crate) fn is_copies(&self) -> bool {
        self.copy_lines.is_some()
    }

    /// Adds a line of the Multiplier box, which those below may read. One left out has an empty
    /// name, which no line reads.
    pub(crate) fn add_copy_line(&mut self, name: &str, value_type: ValueType) {
        let lines = self.copy_lines.as_mut().expect("only a box has lines");
        lines.push((name.to_owned(), value_type));
    }

    /// The line of the Multiplier box called `name`, and its type.
    pub(crate) fn find_copy_line(&self, name: &str) -> Option<(Variable, ValueType)> {
        let lines = self.copy_lines.as_ref()?;
        let index = lines.iter().position(|(line, _)| line == name)?;
        Some((Variable::CopyLine(index), lines[index].1))
    }

    /// Keeps the place of a field whose name was refused, so the fields after it keep their
    /// positions. No slot can read or drive it.
    pub(crate) fn hold_field_place(&mut self, owner: FieldOwner, value_type: ValueType) {
        // WHY: an empty name is never a StarCalc name, so nothing that looks for one matches it.
        self.fields.push(Field {
            owner,
            name: String::new(),
            value_type,
            options: None,
        });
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

    pub(crate) fn field_count(&self) -> usize {
        self.fields.len()
    }

    /// The field `owner` has by this name: its position and type.
    pub(crate) fn find_field(&self, owner: FieldOwner, name: &str) -> Option<(usize, ValueType)> {
        self.field_where(|field| field.owner == owner && field.name == name)
    }

    /// The field a slot called `name` drives, whichever has it.
    pub(crate) fn find_driven_field(&self, name: &str) -> Option<(usize, ValueType)> {
        self.field_where(|field| field.name == name)
    }

    fn field_where(&self, is_it: impl Fn(&Field) -> bool) -> Option<(usize, ValueType)> {
        let index = self.fields.iter().position(is_it)?;
        Some((index, self.fields[index].value_type))
    }

    /// The names of `owner`'s fields, for an error's "did you mean" hint.
    pub(crate) fn field_names(&self, owner: FieldOwner) -> impl Iterator<Item = &str> {
        self.fields
            .iter()
            .filter(move |field| field.owner == owner && !field.name.is_empty())
            .map(|field| field.name.as_str())
    }

    pub(crate) fn is_synapse(&self) -> bool {
        self.owner == Owner::Synapse
    }

    /// Whether it is an Engram's, its custom shape's included.
    pub(crate) fn is_engram(&self) -> bool {
        matches!(self.owner, Owner::Engram | Owner::Shape)
    }

    /// Whether `t` can be read.
    pub(crate) fn is_shape(&self) -> bool {
        self.owner == Owner::Shape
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

    pub(crate) fn check_new_name(&self, name: &str) -> Result<(), NameError> {
        if !lexer::is_name(name) {
            return Err(NameError::NotAName(name.to_owned()));
        }
        if is_reserved(name) {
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

/// The Vizlet's width or height, if this is its name. Only a Synapse reads them (D86).
pub(crate) fn vizlet_variable(name: &str) -> Option<Variable> {
    match name {
        VIZLET_WIDTH => Some(Variable::Width),
        VIZLET_HEIGHT => Some(Variable::Height),
        _ => None,
    }
}

/// Whether `name` is one of StarCalc's own words, so no input or local has it.
pub(crate) fn is_reserved(name: &str) -> bool {
    RESERVED_NAMES.contains(&name)
}

/// Whether a Synapse is told that `name` is not for it: the window's old names, and `t`.
pub(crate) fn is_never_in_synapse(name: &str) -> bool {
    WINDOW_NAMES.contains(&name) || name == "t"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reserved_name_is_refused_for_inputs_and_locals() {
        let mut context = Context::synapse();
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
        let mut context = Context::synapse();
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
        for name in ["Width", "Length", "Opacity", "Fill"] {
            assert_eq!(
                context.add_field(FieldOwner::Engram, name, ValueType::Number),
                Ok(())
            );
        }
        assert_eq!(
            context.add_field(FieldOwner::Engram, "Width", ValueType::Boolean),
            Err(NameError::Duplicate("Width".to_owned()))
        );
        assert_eq!(
            context.add_field(FieldOwner::Engram, "Outer radius", ValueType::Number),
            Err(NameError::NotAName("Outer radius".to_owned()))
        );
        assert_eq!(
            context.find_field(FieldOwner::Engram, "Fill"),
            Some((3, ValueType::Number))
        );
    }

    #[test]
    fn names_follow_the_lexical_rules_and_are_case_sensitive() {
        let mut context = Context::synapse();
        for name in ["", "my axis", "2x", "a.b", "é"] {
            let expected = Err(NameError::NotAName(name.to_owned()));
            assert_eq!(context.add_input(name, ValueType::Number), expected);
        }
        for name in ["_x", "x2", "Width", "True", "Sin"] {
            assert_eq!(context.add_input(name, ValueType::Number), Ok(()), "{name}");
        }
    }
}
