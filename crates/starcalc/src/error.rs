//! Errors from compiling an expression, each pointing at the text that caused it, errors from
//! naming an input or local, and the runtime failures of evaluating an expression.

use std::fmt;

use crate::context::ValueType;
use crate::functions::Arity;
use crate::lexer::FieldOwner;

/// A byte range in an expression's source text: where the editor draws its error marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub(crate) fn new(start: usize, end: usize) -> Span {
        Span { start, end }
    }

    /// The span from the start of `self` to the end of `other`.
    pub(crate) fn to(self, other: Span) -> Span {
        Span::new(self.start, other.end)
    }
}

/// Why an expression could not be parsed, and where. Reaches callers as [`CompileErrorKind::Parse`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParseError {
    kind: ParseErrorKind,
    span: Span,
}

impl ParseError {
    pub(crate) fn new(kind: ParseErrorKind, span: Span) -> ParseError {
        ParseError { kind, span }
    }

    pub(crate) fn kind(&self) -> &ParseErrorKind {
        &self.kind
    }

    pub(crate) fn span(&self) -> Span {
        self.span
    }
}

/// The kinds of parse error. Each displays as a message the editor can show beside the field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseErrorKind {
    /// The expression has nothing in it but whitespace.
    EmptyExpression,
    /// A character that has no meaning in StarCalc.
    UnexpectedCharacter(char),
    /// Half of a two-character operator, such as `&` for `&&`.
    LoneOperator {
        found: char,
        suggestion: &'static str,
    },
    /// `//` or `/*`: StarCalc has no comments yet.
    CommentNotSupported,
    /// Digits that do not form a number, such as `1.`, `1e` or `2x`.
    MalformedNumber,
    /// A number too large to represent.
    NumberTooLarge,
    /// A `#` not followed by exactly 6 or 8 hex digits.
    InvalidColor,
    /// Text with no closing quote.
    UnterminatedText,
    /// A raw line break inside quoted text.
    LineBreakInText,
    /// A backslash escape other than `\"`, `\\` or `\n`.
    UnknownEscape(char),
    /// A token where something else was expected.
    UnexpectedToken {
        found: &'static str,
        expected: &'static str,
    },
    /// The expression ended where something else was expected.
    UnexpectedEnd { expected: &'static str },
    /// Nesting deeper than StarCalc allows, or a chain of too many operators.
    TooDeep,
    /// A `.` after a name other than `engram`, `kinesis` and `glia`, or after `engram.<name>`.
    DotAfterName,
    /// `engram.`, `kinesis.` or `glia.` with no name after it.
    MissingField(FieldOwner),
}

impl fmt::Display for ParseErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyExpression => write!(f, "the expression is empty"),
            Self::UnexpectedCharacter(c) => write!(f, "`{c}` is not part of StarCalc"),
            Self::LoneOperator { found, suggestion } => {
                write!(
                    f,
                    "`{found}` is not an operator; did you mean `{suggestion}`?"
                )
            }
            Self::CommentNotSupported => write!(f, "comments are not supported"),
            Self::MalformedNumber => write!(f, "this is not a valid number"),
            Self::NumberTooLarge => write!(f, "this number is too large"),
            Self::InvalidColor => {
                write!(
                    f,
                    "a color is `#` followed by 6 or 8 hex digits, like `#FF8800`"
                )
            }
            Self::UnterminatedText => write!(f, "text is missing its closing `\"`"),
            Self::LineBreakInText => {
                write!(f, "text cannot contain a line break; use `\\n` instead")
            }
            Self::UnknownEscape(c) => {
                write!(f, "`\\{c}` is not an escape; use `\\\"`, `\\\\` or `\\n`")
            }
            Self::UnexpectedToken { found, expected } => {
                write!(f, "expected {expected}, found {found}")
            }
            Self::UnexpectedEnd { expected } => {
                write!(f, "expected {expected}, found the end of the expression")
            }
            Self::TooDeep => write!(
                f,
                "the expression is nested too deeply or chains too many operators"
            ),
            Self::DotAfterName => {
                write!(
                    f,
                    "only `engram`, `kinesis` and `glia` take a `.`, as in `engram.Width`"
                )
            }
            Self::MissingField(owner) => write!(
                f,
                "`{}.` needs a name after it, like `{}`",
                owner.name(),
                owner.example()
            ),
        }
    }
}

/// Why an expression could not be compiled, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError {
    kind: CompileErrorKind,
    span: Span,
}

impl CompileError {
    pub(crate) fn new(kind: CompileErrorKind, span: Span) -> CompileError {
        CompileError { kind, span }
    }

    pub fn kind(&self) -> &CompileErrorKind {
        &self.kind
    }

    /// The text the editor should flag.
    pub fn span(&self) -> Span {
        self.span
    }
}

impl From<ParseError> for CompileError {
    fn from(error: ParseError) -> CompileError {
        CompileError::new(CompileErrorKind::Parse(error.kind().clone()), error.span())
    }
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.kind.fmt(f)
    }
}

impl std::error::Error for CompileError {}

/// The kinds of compile error. Each displays as a message the editor can show beside the field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileErrorKind {
    /// The text is not a well-formed expression.
    Parse(ParseErrorKind),
    /// A name that is not an input, a local, a constant or a time variable.
    UnknownName(String),
    /// A function's name used as a value, such as `sin` without `(x)`.
    FunctionWithoutCall(String),
    /// A call to a function StarCalc does not have.
    UnknownFunction(String),
    /// `t` or an old name of the window (`width`) used in a Synapse, which has neither.
    NotInSynapse(String),
    /// Something an Engram cannot read: a Signal, `time`, or a function that remembers.
    NotInEngram(String),
    /// A name in a custom shape's formula that is no setting, value or line above.
    UnknownInShape(String),
    /// `copy`, `columns` or another word for copies outside the Multiplier box (D73).
    OnlyInCopies(String),
    /// The Synapse's own size or place, or a Variable worked out from it, in a formula of that size and place.
    AreaReadsItself(String),
    /// `Pressed` in a Variable, which is worked out once and not for each copy.
    PressedOutsideRow,
    /// A name in the Multiplier box that is no input, Variable or line above.
    UnknownInCopies(String),
    /// A call with the wrong number of arguments.
    WrongArgumentCount {
        function: &'static str,
        expected: Arity,
        found: usize,
    },
    /// A function argument of the wrong type.
    ArgumentType {
        function: &'static str,
        expected: &'static str,
        found: ValueType,
    },
    /// The operand of `-` or `!` has the wrong type.
    OperandType {
        operator: &'static str,
        expected: &'static str,
        found: ValueType,
    },
    /// The operands of a binary operator have the wrong types.
    OperandTypes {
        operator: &'static str,
        expected: &'static str,
        left: ValueType,
        right: ValueType,
    },
    /// The condition of `? :` is not a boolean.
    ConditionNotBoolean(ValueType),
    /// The two branches of `? :` have different types.
    BranchesDiffer {
        if_true: ValueType,
        if_false: ValueType,
    },
    /// The expression produces a different type from the property or output it is written for.
    ResultType {
        expected: ValueType,
        found: ValueType,
    },
    /// `engram`, `kinesis` or `glia` on its own, without `.<name>`.
    WithoutField(FieldOwner),
    /// `engram.<name>`, `kinesis.<name>` or `glia.<name>` outside a Synapse slot: locals and outputs run once per
    /// Synapse, not once per Engram.
    OutsideSlot(FieldOwner),
    /// `engram.<name>` naming something no Engram on the Synapse has.
    UnknownEngramField(String),
    /// `kinesis.<name>` on a Synapse with no Kinesis plugged in.
    NoKinesis(String),
    /// `kinesis.<name>` naming something a Kinesis does not have, with what may have been meant.
    UnknownKinesisField { found: String, meant: Vec<String> },
    /// `glia.<name>` on a Synapse with no Glia plugged in.
    NoGlia(String),
    /// `glia.<name>` naming something a Glia does not have.
    UnknownGliaField(String),
    /// A field named with different capitals (`engram.colour` for `Colour`).
    FieldCase {
        owner: FieldOwner,
        found: String,
        field: String,
    },
    /// In the slot of a setting picked from a list, a name that is not one of its options, nor an
    /// input or a Variable.
    UnknownOption {
        found: String,
        field: String,
        options: Vec<String>,
    },
}

impl fmt::Display for CompileErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(kind) => kind.fmt(f),
            Self::UnknownName(name) => {
                write!(f, "`{name}` is not an input or a Variable")
            }
            Self::FunctionWithoutCall(name) => {
                write!(f, "`{name}` is a function; call it like `{name}(x)`")
            }
            Self::UnknownFunction(name) => write!(f, "there is no function `{name}`"),
            Self::NotInSynapse(name) => write!(f, "`{name}` is not available in a Synapse"),
            Self::NotInEngram(name) => write!(
                f,
                "an Engram cannot read `{name}`, only its own settings; for the Vizlet's size, a \
                 Signal, time, smooth(), rising() or spin(), use a Synapse"
            ),
            Self::UnknownInShape(name) => write!(
                f,
                "`{name}` is not a setting, a value you added or a line above this one"
            ),
            Self::OnlyInCopies(name) => write!(
                f,
                "`{name}` says which copy it is; it works only in the Multiplier box, under an \
                 Engram"
            ),
            Self::AreaReadsItself(name) => write!(
                f,
                "the Synapse's size and place cannot read `{name}`, which is worked out from them; \
                 read `VizletWidth` or `VizletHeight` instead"
            ),
            Self::PressedOutsideRow => write!(
                f,
                "`Pressed` is about one copy; it works on a property row and in the Multiplier box"
            ),
            Self::UnknownInCopies(name) => {
                write!(
                    f,
                    "`{name}` is not an input, a Variable or a line above this one"
                )
            }
            Self::WrongArgumentCount {
                function,
                expected,
                found,
            } => write!(f, "`{function}` takes {expected}, found {found}"),
            Self::ArgumentType {
                function,
                expected,
                found,
            } => write!(f, "`{function}` needs {expected} here, found {found}"),
            Self::OperandType {
                operator,
                expected,
                found,
            } => write!(f, "`{operator}` needs {expected}, found {found}"),
            Self::OperandTypes {
                operator,
                expected,
                left,
                right,
            } => write!(f, "`{operator}` needs {expected}, found {left} and {right}"),
            Self::ConditionNotBoolean(found) => {
                write!(
                    f,
                    "the condition before `?` must be a boolean, found {found}"
                )
            }
            Self::BranchesDiffer { if_true, if_false } => write!(
                f,
                "both sides of `:` must have the same type, found {if_true} and {if_false}"
            ),
            Self::ResultType { expected, found } => {
                write!(f, "this must give {expected}, found {found}")
            }
            Self::WithoutField(owner) => write!(
                f,
                "`{}` needs a name after it, like `{}`",
                owner.name(),
                owner.example()
            ),
            Self::OutsideSlot(owner) => write!(
                f,
                "`{}` is only available in a slot, which runs once for each Engram",
                owner.name()
            ),
            Self::UnknownEngramField(name) => {
                write!(f, "no Engram on this Synapse has `{name}`")
            }
            Self::NoKinesis(name) => {
                write!(f, "`kinesis.{name}` needs a Kinesis on this Synapse")
            }
            Self::NoGlia(name) => write!(f, "`glia.{name}` needs a Glia on this Synapse"),
            Self::UnknownGliaField(name) => write!(f, "a Glia has no `{name}`"),
            Self::UnknownOption {
                found,
                field,
                options,
            } => {
                write!(f, "`{found}` is not an option of {field}; write ")?;
                let last = options.len().saturating_sub(1);
                for (at, option) in options.iter().enumerate() {
                    let before = match at {
                        0 => "",
                        _ if at == last => " or ",
                        _ => ", ",
                    };
                    write!(f, "{before}{option}")?;
                }
                Ok(())
            }
            Self::UnknownKinesisField { found, meant } => {
                write!(f, "a Kinesis has no `{found}`")?;
                for (at, name) in meant.iter().enumerate() {
                    let before = if at == 0 { "; write" } else { " or" };
                    write!(f, "{before} `kinesis.{name}`")?;
                }
                Ok(())
            }
            Self::FieldCase {
                owner,
                found,
                field,
            } => {
                match owner {
                    FieldOwner::Engram => write!(f, "no Engram on this Synapse has `{found}`")?,
                    FieldOwner::Kinesis => write!(f, "a Kinesis has no `{found}`")?,
                    FieldOwner::Glia => write!(f, "a Glia has no `{found}`")?,
                }
                write!(f, "; did you mean `{}.{field}`?", owner.name())
            }
        }
    }
}

/// Why a name cannot be given to an input or a local.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameError {
    /// Not a StarCalc name: an ASCII letter or `_`, then letters, digits or `_`.
    NotAName(String),
    /// A reserved name, such as `width` or `t`.
    Reserved(String),
    /// The name of a function, such as `sin`.
    FunctionName(String),
    /// Already the name of another input or local.
    Duplicate(String),
}

impl fmt::Display for NameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAName(name) => write!(
                f,
                "`{name}` is not a valid name: start with a letter or `_`, then letters, digits or `_`"
            ),
            Self::Reserved(name) => write!(f, "`{name}` is a reserved name"),
            Self::FunctionName(name) => write!(f, "`{name}` is the name of a function"),
            Self::Duplicate(name) => write!(f, "`{name}` is already used"),
        }
    }
}

impl std::error::Error for NameError {}

/// Why evaluating an expression failed: the design doc's runtime failures. The caller falls back
/// to the last good value (Error Handling).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalError {
    /// `/` by zero, or `map()` from an empty range.
    DivisionByZero,
    /// `%` by zero.
    RemainderByZero,
    /// A result too large to represent, such as `ln(0)`.
    Infinite,
    /// A result that is not a number, such as `sqrt(-1)`.
    NotANumber,
    /// `clamp(x, min, max)` with `min` greater than `max`.
    ClampRangeInverted,
    /// A local the expression reads failed this time, so the expression fails too.
    LocalFailed,
    /// A slot read `engram.<name>` for an Engram whose shape has no setting of that name. The slot
    /// fails for that Engram only (Alan, 2026-12-11, D41).
    MissingEngramSetting,
    /// `format(number, decimals)` with decimals that are not a whole number from 0 to 10.
    FormatDecimals,
    /// The slot of a setting picked from a list gave a text that is not one of its options.
    NotAnOption,
    /// `pick(which, ...)` with a `which` that is no place among the values.
    NothingToPick,
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DivisionByZero => write!(f, "division by zero"),
            Self::RemainderByZero => write!(f, "`%` by zero"),
            Self::Infinite => write!(f, "the result is too large"),
            Self::NotANumber => write!(f, "the result is not a number"),
            Self::ClampRangeInverted => {
                write!(
                    f,
                    "`clamp` needs its minimum to be no greater than its maximum"
                )
            }
            Self::LocalFailed => write!(f, "a Variable it reads failed"),
            Self::MissingEngramSetting => write!(f, "this Engram has no setting it reads"),
            Self::FormatDecimals => write!(
                f,
                "`format()` takes a whole number of decimals from 0 to 10"
            ),
            Self::NotAnOption => write!(f, "it gave a text that is not one of the options"),
            Self::NothingToPick => write!(
                f,
                "`pick()` has nothing at that place; the first value after it is 1"
            ),
        }
    }
}

impl std::error::Error for EvalError {}

/// Why a Synapse local was left out: its name is refused or its expression does not compile.
/// Expressions below it that name it then fail to compile as an unknown name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalError {
    Name(NameError),
    Compile(CompileError),
}

impl fmt::Display for LocalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(error) => error.fmt(f),
            Self::Compile(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for LocalError {}

/// Why a Synapse slot was left out: nothing on the Synapse has what it drives, or its formula
/// does not compile. The slot then keeps each Engram's own value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotError {
    /// The slot drives a field that neither an Engram on the Synapse nor its Kinesis or Glia has.
    UnknownField(String),
    Compile(CompileError),
    /// A line of the Multiplier box whose name is taken or cannot be one.
    Name(NameError),
}

impl fmt::Display for SlotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownField(name) => write!(f, "nothing on this Synapse has `{name}`"),
            Self::Compile(error) => error.fmt(f),
            Self::Name(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for SlotError {}
