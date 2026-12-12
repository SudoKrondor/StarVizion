//! StarCalc: compile a NeuroNode's or Synapse's expressions once, then evaluate them when what they
//! read changes (every frame while they read time, D22), against inputs, locals, window and time
//! variables and, for a Parametric primitive, the sweep parameter `t`.
//!
//! [`compile`] checks one expression against a [`Context`] (the inputs and locals it may read) and
//! returns a [`CompiledExpr`] with a known [`ValueType`], or a [`CompileError`] whose [`Span`]
//! marks the text the editor should flag. [`CompiledExpr::evaluate`] then turns a [`Frame`] of
//! variable values into a [`Value`] without allocating, or reports a runtime [`EvalError`]. What
//! the expression's `smooth()` and `rising()` calls remember between frames is a [`Memory`] the
//! caller keeps, made once by [`CompiledExpr::memory`].

#![forbid(unsafe_code)]

mod color;
mod compile;
mod context;
mod error;
mod evaluate;
mod functions;
mod lexer;
mod parser;

pub use color::Color;
pub use compile::{CompiledExpr, Expect, compile};
pub use context::{Context, ValueType};
pub use error::{CompileError, CompileErrorKind, EvalError, NameError, ParseErrorKind, Span};
pub use evaluate::{Frame, Memory, Value};
pub use functions::Arity;
