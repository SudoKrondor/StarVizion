//! StarCalc: compile a Synapse's expressions once, then evaluate them when what they read changes
//! (every frame while they tick, D22), against its inputs, its locals, `time` and, in its slots,
//! the Engrams on its Object pins.
//!
//! [`SynapseBuilder`] takes a Synapse's inputs, locals, outputs, Engram fields and slots in order
//! and builds a [`CompiledSynapse`], reporting each part that does not compile with a [`Span`]
//! marking the text the editor should flag. [`CompiledSynapse::evaluate`] runs it into a
//! [`SynapseState`] the caller keeps, without allocating; a failed output keeps its last good
//! value, so the caller always reads a plain [`Value`], and a slot gives one for each Engram or
//! leaves it its own. [`compile`] checks one expression against a [`Context`] on its own, for
//! an editor that shows errors as the user types.
//!
//! An Engram's own formulas read no Signals and no time: [`EngramFormula`] gives one of its numbers,
//! and [`ShapeFormula`] the outline of its custom shape.

#![forbid(unsafe_code)]

mod color;
mod compile;
mod context;
mod copies;
mod engram_formula;
mod error;
mod evaluate;
mod functions;
mod kept;
mod lexer;
mod parser;
mod rename;
mod shape_formula;
mod synapse;

pub use color::Color;
pub use compile::{CompiledExpr, Expect, compile};
pub use context::{
    AreaPart, Context, PRESSED, SYNAPSE_HEIGHT, SYNAPSE_WIDTH, SYNAPSE_X, SYNAPSE_Y, SynapseArea,
    VIZLET_HEIGHT, VIZLET_WIDTH, ValueType, VizletSize,
};
pub use copies::{
    CopiesError, CopiesErrorKind, CopyBlock, CopyCount, MOST_COPIES, copy_blocks, rename_copied,
    rename_in_copies,
};
pub use engram_formula::{EngramFormula, EngramSettings};
pub use error::{
    CompileError, CompileErrorKind, EvalError, LocalError, NameError, ParseErrorKind, SlotError,
    Span,
};
pub use evaluate::{EngramValue, Value};
pub use functions::{Arity, functions, number_functions};
pub use lexer::FieldOwner;
pub use rename::{rename_fields, rename_names};
pub use shape_formula::{
    Outline, ShapeError, ShapeErrorKind, ShapeFailure, ShapeFormula, ShapeLine, shape_lines,
};
pub use synapse::{Clock, CompiledSynapse, CopyOf, CopyTarget, Room, SynapseBuilder, SynapseState};
