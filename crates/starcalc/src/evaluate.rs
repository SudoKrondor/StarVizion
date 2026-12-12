//! Evaluates a compiled expression against a [`Frame`] of variable values and the [`Memory`] of its
//! `smooth()` and `rising()` calls, following the design doc's Language Rules (Runtime failures,
//! Functions and evaluation) and Helper Functions.
//!
//! Evaluation walks the compiled tree on the stack: it allocates nothing and parses nothing. Every
//! number it produces is checked, so nothing infinite or NaN gets past it.

use crate::color::Color;
use crate::compile::Node;
use crate::context::{ValueType, Variable};
use crate::error::EvalError;
use crate::functions::Function;
use crate::kept::Kept;
use crate::parser::{BinaryOp, UnaryOp};

/// A value an expression reads or produces. Text borrows from the expression or the frame, so
/// handing values around never allocates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value<'a> {
    Number(f64),
    Boolean(bool),
    Color(Color),
    Text(&'a str),
}

/// What an Engram came in with for one field a Synapse slot may read as `engram.<name>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EngramValue<'a> {
    Value(Value<'a>),
    /// The Engram's shape has no setting of this name. A slot driving it leaves the Engram alone
    /// (D33); a slot reading it fails for this Engram (D41).
    Missing,
    /// The Engram's colour is a gradient, which StarCalc has no value for. A slot that reads it
    /// keeps the Engram's own value, gradient included, without failing (D41).
    Gradient,
}

/// Why an evaluation stopped without a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Halt {
    /// A runtime failure.
    Failed(EvalError),
    /// A slot read a gradient colour: the slot keeps the Engram's own value, and nothing failed.
    KeepEngramValue,
}

impl From<EvalError> for Halt {
    fn from(error: EvalError) -> Halt {
        Halt::Failed(error)
    }
}

/// The values one evaluation reads.
///
/// `inputs` and `locals` are in the order they were added to the [`Context`](crate::Context) the
/// expression was compiled against, each of the type given there. A frame that does not match its
/// expression's context is a bug in the caller, and evaluation panics on it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame<'a> {
    /// The value of each input.
    pub(crate) inputs: &'a [Value<'a>],
    /// Each local the expression may read, at least the locals above it, and whether it failed.
    pub(crate) locals: &'a [Kept],
    /// The fields of the Engram a slot runs for, in the context's order; empty outside a slot.
    pub(crate) engram: &'a [EngramValue<'a>],
    /// The Vizlet window's width, from which `centerX` and `aspectRatio` follow. Unused in a Synapse.
    pub(crate) width: f64,
    /// The Vizlet window's height, from which `centerY` and `aspectRatio` follow. Unused in a Synapse.
    pub(crate) height: f64,
    /// Seconds since the Vizlet started: `time`.
    pub(crate) time: f64,
    /// Seconds since the previous frame: `deltaTime`.
    pub(crate) delta_time: f64,
    /// `t`, set while a Parametric primitive's `x` or `y` is swept and `None` otherwise.
    pub(crate) sweep_parameter: Option<f64>,
}

/// What one expression's `smooth()` and `rising()` calls remember between evaluations: a slot for
/// each call, fixed when the expression is compiled, so two calls never share one.
///
/// Made by [`CompiledExpr::memory`](crate::CompiledExpr::memory), owned by the caller and handed
/// to every evaluation of that expression. A fresh memory is each call's first frame.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Memory {
    /// Each `smooth()` call's last output, `None` before its first frame.
    smoothed: Vec<Option<f64>>,
    /// Whether each `rising()` call's value was on last time, `None` before its first frame.
    was_on: Vec<Option<bool>>,
}

impl Memory {
    pub(crate) fn new(smooth_calls: usize, rising_calls: usize) -> Self {
        Self {
            smoothed: vec![None; smooth_calls],
            was_on: vec![None; rising_calls],
        }
    }

    /// Whether this memory has a slot for each of these calls and no more.
    pub(crate) fn fits(&self, smooth_calls: usize, rising_calls: usize) -> bool {
        self.smoothed.len() == smooth_calls && self.was_on.len() == rising_calls
    }
}

type Evaluated<'a> = Result<Value<'a>, Halt>;

/// Evaluates a compiled expression's tree.
pub(crate) fn evaluate<'a>(
    node: &'a Node,
    frame: &Frame<'a>,
    memory: &mut Memory,
) -> Evaluated<'a> {
    Evaluation { frame, memory }.value(node)
}

/// The highest `smooth()` speed; a higher one counts as this.
const MAX_SMOOTH_SPEED: f64 = 10.0;

/// Seconds of time constant per unit of `smooth()` speed: speed 10 is a time constant of 1 second.
const SECONDS_PER_SMOOTH_SPEED: f64 = 0.1;

/// One evaluation: the frame it reads and the memory its `smooth()` and `rising()` calls change.
struct Evaluation<'e, 'a> {
    frame: &'e Frame<'a>,
    memory: &'e mut Memory,
}

impl<'a> Evaluation<'_, 'a> {
    fn value(&mut self, node: &'a Node) -> Evaluated<'a> {
        match node {
            Node::Number(value) => Ok(Value::Number(*value)),
            Node::Boolean(value) => Ok(Value::Boolean(*value)),
            Node::Color(color) => Ok(Value::Color(*color)),
            Node::Text(text) => Ok(Value::Text(text)),
            Node::Variable(variable) => self.read(*variable),
            Node::Unary { op, operand } => self.unary(*op, operand),
            Node::Binary {
                op,
                operand_type,
                left,
                right,
            } => self.binary(*op, *operand_type, left, right),
            Node::Conditional {
                condition,
                if_true,
                if_false,
            } => {
                // WHY: only the branch picked is evaluated, so a `smooth()` or `rising()` in the
                // other one keeps its memory as it was (D39).
                let picked = if self.boolean(condition)? {
                    if_true
                } else {
                    if_false
                };
                self.value(picked)
            }
            Node::Call { function, args } => self.call(*function, args),
            Node::Smooth { slot, value, speed } => self.smooth(*slot, value, speed),
            Node::Rising { slot, value } => self.rising(*slot, value),
        }
    }

    fn read(&self, variable: Variable) -> Evaluated<'a> {
        let frame = self.frame;
        let value = match variable {
            Variable::Input(index) => *frame
                .inputs
                .get(index)
                .expect("the frame has a value for every input in the context"),
            Variable::Local(index) => frame
                .locals
                .get(index)
                .expect("the frame has a value for every local above the expression")
                .read()?,
            Variable::EngramField(index) => match frame.engram.get(index) {
                Some(EngramValue::Value(value)) => *value,
                Some(EngramValue::Missing) => {
                    return Err(EvalError::MissingEngramSetting.into());
                }
                Some(EngramValue::Gradient) => return Err(Halt::KeepEngramValue),
                None => panic!("the frame has a value for every Engram field in the context"),
            },
            Variable::Width => Value::Number(frame.width),
            Variable::Height => Value::Number(frame.height),
            Variable::CenterX => Value::Number(frame.width / 2.0),
            Variable::CenterY => Value::Number(frame.height / 2.0),
            Variable::AspectRatio => Value::Number(frame.width / frame.height),
            Variable::Time => Value::Number(frame.time),
            Variable::DeltaTime => Value::Number(frame.delta_time),
            Variable::SweepParameter => Value::Number(
                frame
                    .sweep_parameter
                    .expect("a Parametric x or y is evaluated with t set"),
            ),
        };
        // WHY: an input or a zero-height window can carry an infinite or NaN number, which must not
        // pass through an expression that only reads it.
        if let Value::Number(number) = value {
            finite(number)?;
        }
        Ok(value)
    }

    fn unary(&mut self, op: UnaryOp, operand: &'a Node) -> Evaluated<'a> {
        match op {
            UnaryOp::Negate => Ok(Value::Number(-self.number(operand)?)),
            UnaryOp::Not => Ok(Value::Boolean(!self.boolean(operand)?)),
        }
    }

    fn binary(
        &mut self,
        op: BinaryOp,
        operand_type: ValueType,
        left: &'a Node,
        right: &'a Node,
    ) -> Evaluated<'a> {
        // WHY: `&&` and `||` evaluate `right` only when it decides the result (short-circuiting).
        let result = match op {
            BinaryOp::And => self.boolean(left)? && self.boolean(right)?,
            BinaryOp::Or => self.boolean(left)? || self.boolean(right)?,
            BinaryOp::Equal => self.value(left)? == self.value(right)?,
            BinaryOp::NotEqual => self.value(left)? != self.value(right)?,
            BinaryOp::Add if operand_type == ValueType::Text => {
                return Err(EvalError::NotYetSupported("joining text").into());
            }
            _ => return arithmetic(op, self.number(left)?, self.number(right)?),
        };
        Ok(Value::Boolean(result))
    }

    fn call(&mut self, function: Function, args: &'a [Node]) -> Evaluated<'a> {
        match function {
            Function::Rgba => {
                let [r, g, b, a] = self.numbers(args)?;
                Ok(Value::Color(Color::from_unit_channels(r, g, b, a)))
            }
            Function::LerpColor => {
                let [from, to, factor] = args else {
                    unreachable!("lerp was compiled with 3 arguments")
                };
                let from = self.color(from)?;
                let blended = from.lerp(self.color(to)?, self.number(factor)?);
                Ok(Value::Color(blended))
            }
            Function::Dark => {
                let [colour, amount] = args else {
                    unreachable!("dark was compiled with 2 arguments")
                };
                let colour = self.color(colour)?;
                Ok(Value::Color(colour.darken(self.number(amount)?)))
            }
            Function::Format => Err(EvalError::NotYetSupported("`format()`").into()),
            _ => Ok(Value::Number(finite(self.math(function, args)?)?)),
        }
    }

    /// The functions that take numbers and return a number. The caller checks the result is finite.
    fn math(&mut self, function: Function, args: &'a [Node]) -> Result<f64, Halt> {
        // WHY: one arm per function reads as the function table; splitting it would scatter that table.
        let result = match function {
            Function::Sin => self.one(args)?.sin(),
            Function::Cos => self.one(args)?.cos(),
            Function::Tan => self.one(args)?.tan(),
            Function::Abs => self.one(args)?.abs(),
            // WHY: `f64::round` sends halves away from zero, as the design doc asks.
            Function::Round => self.one(args)?.round(),
            Function::Floor => self.one(args)?.floor(),
            Function::Ceiling => self.one(args)?.ceil(),
            Function::Sqrt => self.one(args)?.sqrt(),
            Function::Ln => self.one(args)?.ln(),
            Function::Log10 => self.one(args)?.log10(),
            Function::Exp => self.one(args)?.exp(),
            Function::Sign => sign(self.one(args)?),
            Function::Deg => self.one(args)?.to_degrees(),
            Function::Rad => self.one(args)?.to_radians(),
            Function::Atan2 => {
                let [y, x] = self.numbers(args)?;
                y.atan2(x)
            }
            Function::Length => {
                let [x, y] = self.numbers(args)?;
                x.hypot(y)
            }
            Function::Min => self.fold(args, f64::INFINITY, f64::min)?,
            Function::Max => self.fold(args, f64::NEG_INFINITY, f64::max)?,
            Function::Clamp => {
                let [x, min, max] = self.numbers(args)?;
                if min > max {
                    return Err(EvalError::ClampRangeInverted.into());
                }
                x.clamp(min, max)
            }
            Function::Map => {
                let [value, in_min, in_max, out_min, out_max] = self.numbers(args)?;
                out_min + divide(value - in_min, in_max - in_min)? * (out_max - out_min)
            }
            Function::LerpNumber => {
                let [from, to, factor] = self.numbers(args)?;
                from + (to - from) * factor
            }
            Function::Rgba | Function::LerpColor | Function::Dark | Function::Format => {
                unreachable!("`call` handles {function:?} itself")
            }
        };
        Ok(result)
    }

    /// `smooth(value, speed)`: moves its last output toward `value` by `1 - e^(-deltaTime / τ)` of
    /// the gap, with the time constant τ = `speed` × 0.1 seconds. Its first frame, and speed 0,
    /// return `value` unchanged.
    fn smooth(&mut self, slot: usize, value: &'a Node, speed: &'a Node) -> Evaluated<'a> {
        let input = self.number(value)?;
        // WHY: the design doc counts a speed outside 0 to 10 as its nearest end, never an error.
        let speed = self.number(speed)?.clamp(0.0, MAX_SMOOTH_SPEED);
        let output = match self.memory.smoothed[slot] {
            Some(last) if speed > 0.0 => {
                let time_constant = speed * SECONDS_PER_SMOOTH_SPEED;
                let share = 1.0 - (-self.frame.delta_time / time_constant).exp();
                finite(last + (input - last) * share)?
            }
            _ => input,
        };
        self.memory.smoothed[slot] = Some(output);
        Ok(Value::Number(output))
    }

    /// `rising(onoff)`: true when its value is on and was off last time. Its first frame is false,
    /// even when the value is already on (D39).
    fn rising(&mut self, slot: usize, value: &'a Node) -> Evaluated<'a> {
        let on = self.boolean(value)?;
        let was_off = self.memory.was_on[slot] == Some(false);
        self.memory.was_on[slot] = Some(on);
        Ok(Value::Boolean(on && was_off))
    }

    /// `min` or `max` over any number of arguments.
    fn fold(
        &mut self,
        args: &'a [Node],
        start: f64,
        pick: fn(f64, f64) -> f64,
    ) -> Result<f64, Halt> {
        args.iter()
            .try_fold(start, |picked, arg| Ok(pick(picked, self.number(arg)?)))
    }

    fn one(&mut self, args: &'a [Node]) -> Result<f64, Halt> {
        self.numbers::<1>(args).map(|[x]| x)
    }

    /// Evaluates a fixed number of number arguments, on the stack.
    fn numbers<const N: usize>(&mut self, args: &'a [Node]) -> Result<[f64; N], Halt> {
        assert_eq!(args.len(), N, "the call was compiled with {N} arguments");
        let mut values = [0.0; N];
        for (value, arg) in values.iter_mut().zip(args) {
            *value = self.number(arg)?;
        }
        Ok(values)
    }

    fn number(&mut self, node: &'a Node) -> Result<f64, Halt> {
        match self.value(node)? {
            Value::Number(number) => Ok(number),
            other => panic!("compiled as a number, evaluated to {other:?}"),
        }
    }

    fn boolean(&mut self, node: &'a Node) -> Result<bool, Halt> {
        match self.value(node)? {
            Value::Boolean(value) => Ok(value),
            other => panic!("compiled as a boolean, evaluated to {other:?}"),
        }
    }

    fn color(&mut self, node: &'a Node) -> Result<Color, Halt> {
        match self.value(node)? {
            Value::Color(color) => Ok(color),
            other => panic!("compiled as a color, evaluated to {other:?}"),
        }
    }
}

/// The operators that take two numbers.
fn arithmetic<'a>(op: BinaryOp, left: f64, right: f64) -> Evaluated<'a> {
    let result = match op {
        BinaryOp::Power => left.powf(right),
        BinaryOp::Multiply => left * right,
        BinaryOp::Divide => divide(left, right)?,
        // WHY: Rust's `%` on floats keeps the sign of the left operand, as the C family does.
        BinaryOp::Remainder if right == 0.0 => return Err(EvalError::RemainderByZero.into()),
        BinaryOp::Remainder => left % right,
        BinaryOp::Add => left + right,
        BinaryOp::Subtract => left - right,
        BinaryOp::Less => return Ok(Value::Boolean(left < right)),
        BinaryOp::LessOrEqual => return Ok(Value::Boolean(left <= right)),
        BinaryOp::Greater => return Ok(Value::Boolean(left > right)),
        BinaryOp::GreaterOrEqual => return Ok(Value::Boolean(left >= right)),
        BinaryOp::Equal | BinaryOp::NotEqual | BinaryOp::And | BinaryOp::Or => {
            unreachable!("`binary` handles {op:?} itself")
        }
    };
    Ok(Value::Number(finite(result)?))
}

/// `-1`, `0` or `1`. Unlike `f64::signum`, zero gives `0`.
fn sign(x: f64) -> f64 {
    if x == 0.0 { 0.0 } else { x.signum() }
}

fn divide(dividend: f64, divisor: f64) -> Result<f64, EvalError> {
    if divisor == 0.0 {
        return Err(EvalError::DivisionByZero);
    }
    Ok(dividend / divisor)
}

fn finite(number: f64) -> Result<f64, EvalError> {
    if number.is_nan() {
        return Err(EvalError::NotANumber);
    }
    if number.is_infinite() {
        return Err(EvalError::Infinite);
    }
    Ok(number)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::{Expect, compile};
    use crate::context::Context;
    use crate::kept::OwnedValue;
    use EvalError as E;

    const GREEN: Color = Color {
        r: 0,
        g: 0xFF,
        b: 0,
        a: 0xFF,
    };

    /// The inputs `a`, `b`, `fire`, `tint` and `label`, in that order.
    const INPUTS: [Value<'static>; 5] = [
        Value::Number(0.5),
        Value::Number(0.0),
        Value::Boolean(true),
        Value::Color(GREEN),
        Value::Text("Speed"),
    ];

    /// The local `twice`.
    static LOCALS: [Kept; 1] = [Kept::new(OwnedValue::Number(4.0))];

    fn context() -> Context {
        let mut context = Context::neuronode();
        context.add_input("a", ValueType::Number).unwrap();
        context.add_input("b", ValueType::Number).unwrap();
        context.add_input("fire", ValueType::Boolean).unwrap();
        context.add_input("tint", ValueType::Color).unwrap();
        context.add_input("label", ValueType::Text).unwrap();
        context.add_local("twice", ValueType::Number).unwrap();
        context
    }

    fn frame() -> Frame<'static> {
        Frame {
            inputs: &INPUTS,
            locals: &LOCALS,
            engram: &[],
            width: 800.0,
            height: 600.0,
            time: 2.0,
            delta_time: 0.25,
            sweep_parameter: None,
        }
    }

    /// Compiles `source` and hands the result of evaluating it against `frame` to `check`.
    fn outcome<R>(
        source: &str,
        expect: Expect,
        frame: &Frame<'_>,
        check: impl FnOnce(Result<Value<'_>, EvalError>) -> R,
    ) -> R {
        let compiled = compile(source, &context(), expect)
            .unwrap_or_else(|error| panic!("{source:?}: {error}"));
        let result = compiled.evaluate(frame, &mut compiled.memory());
        check(result.map_err(|halt| match halt {
            Halt::Failed(error) => error,
            Halt::KeepEngramValue => panic!("{source:?} reads no Engram"),
        }))
    }

    /// One frame of a run: the inputs `a` and `fire`, and `deltaTime`.
    #[derive(Clone, Copy)]
    struct Step {
        a: f64,
        fire: bool,
        delta_time: f64,
    }

    /// Evaluates `source` once per step with one memory throughout, reading each value with `read`.
    fn run<T>(source: &str, steps: &[Step], read: impl Fn(Value<'_>) -> T) -> Vec<T> {
        let compiled = compile(source, &context(), Expect::Any)
            .unwrap_or_else(|error| panic!("{source:?}: {error}"));
        let mut memory = compiled.memory();
        let evaluate_step = |step: &Step| {
            let mut inputs = INPUTS;
            inputs[0] = Value::Number(step.a);
            inputs[2] = Value::Boolean(step.fire);
            let frame = Frame {
                inputs: &inputs,
                delta_time: step.delta_time,
                ..frame()
            };
            let value = compiled.evaluate(&frame, &mut memory);
            read(value.unwrap_or_else(|halt| panic!("{source:?}: {halt:?}")))
        };
        steps.iter().map(evaluate_step).collect()
    }

    fn numbers_over(source: &str, steps: &[Step]) -> Vec<f64> {
        run(source, steps, |value| match value {
            Value::Number(number) => number,
            other => panic!("{source}: {other:?}"),
        })
    }

    fn booleans_over(source: &str, steps: &[Step]) -> Vec<bool> {
        run(source, steps, |value| match value {
            Value::Boolean(value) => value,
            other => panic!("{source}: {other:?}"),
        })
    }

    /// `a` jumps from 0 to 1 after a first frame, then holds for `frames` frames of `delta_time`.
    fn jump(frames: usize, delta_time: f64) -> Vec<Step> {
        let first = Step {
            a: 0.0,
            fire: true,
            delta_time: 0.0,
        };
        let held = Step {
            a: 1.0,
            delta_time,
            ..first
        };
        std::iter::once(first)
            .chain(std::iter::repeat_n(held, frames))
            .collect()
    }

    /// `fire` over frames of 1/144 s, with `a` at 1 when `a_positive`.
    fn presses(fire: &[(bool, bool)]) -> Vec<Step> {
        fire.iter()
            .map(|&(a_positive, fire)| Step {
                a: if a_positive { 1.0 } else { -1.0 },
                fire,
                delta_time: 1.0 / 144.0,
            })
            .collect()
    }

    fn assert_close(found: f64, expected: f64) {
        assert!((found - expected).abs() < 1e-12, "{found} != {expected}");
    }

    fn assert_value(source: &str, expected: Value<'_>) {
        outcome(source, Expect::Any, &frame(), |result| {
            assert_eq!(result, Ok(expected), "{source}");
        });
    }

    fn number(source: &str) -> f64 {
        outcome(source, Expect::Any, &frame(), |result| match result {
            Ok(Value::Number(number)) => number,
            other => panic!("{source}: {other:?}"),
        })
    }

    fn assert_number(source: &str, expected: f64) {
        let found = number(source);
        assert!((found - expected).abs() < 1e-12, "{source}: {found}");
    }

    fn failure_in(source: &str, frame: &Frame<'_>) -> EvalError {
        outcome(source, Expect::Any, frame, |result| result.unwrap_err())
    }

    fn failure(source: &str) -> EvalError {
        failure_in(source, &frame())
    }

    #[test]
    fn arithmetic_follows_the_precedence_table() {
        for (source, expected) in [
            ("1 + 2", 3.0),
            ("7 - 2 * 3", 1.0),
            ("7 / 2", 3.5),
            ("2 ^ 3 ^ 2", 512.0),
            ("-2 ^ 2", -4.0),
            ("-a", -0.5),
            ("twice * a", 2.0),
        ] {
            assert_eq!(number(source), expected, "{source}");
        }
    }

    #[test]
    fn remainder_keeps_the_sign_of_the_left_operand() {
        for (source, expected) in [("-7 % 3", -1.0), ("7 % -3", 1.0), ("7.5 % 2", 1.5)] {
            assert_eq!(number(source), expected, "{source}");
        }
    }

    #[test]
    fn comparisons_and_logic() {
        for (source, expected) in [
            ("1 < 2", true),
            ("2 < 2", false),
            ("2 <= 2", true),
            ("3 > 2", true),
            ("2 >= 3", false),
            ("!fire", false),
            ("fire && 1 > 2", false),
            ("fire || 1 > 2", true),
            ("!fire || !fire", false),
        ] {
            assert_value(source, Value::Boolean(expected));
        }
    }

    #[test]
    fn equality_compares_each_type_exactly() {
        for (source, expected) in [
            ("a == 0.5", true),
            ("0.1 + 0.2 == 0.3", false),
            ("fire == true", true),
            ("fire != true", false),
            ("tint == #00FF00", true),
            ("tint == #00FF0080", false),
            ("label == \"Speed\"", true),
            ("label != \"speed\"", true),
        ] {
            assert_value(source, Value::Boolean(expected));
        }
    }

    #[test]
    fn literals_text_and_conditionals() {
        assert_value("\"hi\"", Value::Text("hi"));
        assert_value("label", Value::Text("Speed"));
        assert_value("fire ? label : \"off\"", Value::Text("Speed"));
        assert_value("!fire ? #FF0000 : tint", Value::Color(GREEN));
    }

    #[test]
    fn short_circuiting_skips_what_is_not_needed() {
        assert_number("b != 0 ? a / b : 0", 0.0);
        assert_number("fire ? 1 : a / b", 1.0);
        assert_value("!fire && a / b > 0", Value::Boolean(false));
        assert_value("fire || a / b > 0", Value::Boolean(true));
    }

    #[test]
    fn functions_give_known_values() {
        use std::f64::consts::{E, FRAC_PI_2, PI};
        for (source, expected) in [
            ("sin(rad(30))", 0.5),
            ("cos(0)", 1.0),
            ("tan(pi / 4)", 1.0),
            ("abs(-3)", 3.0),
            ("round(2.5)", 3.0),
            ("round(-2.5)", -3.0),
            ("round(0.4)", 0.0),
            ("floor(-1.5)", -2.0),
            ("ceiling(-1.5)", -1.0),
            ("sqrt(9)", 3.0),
            ("ln(e)", 1.0),
            ("log10(1000)", 3.0),
            ("exp(0)", 1.0),
            ("exp(1)", E),
            ("sign(-4)", -1.0),
            ("sign(0)", 0.0),
            ("sign(0.1)", 1.0),
            ("deg(pi)", 180.0),
            ("rad(180)", PI),
            ("atan2(1, 0)", FRAC_PI_2),
            ("atan2(0, -1)", PI),
            ("length(3, 4)", 5.0),
            ("length(-3, 0)", 3.0),
            ("length(0, 0)", 0.0),
            ("min(3, 1, 2)", 1.0),
            ("max(3, 1, 5, 2)", 5.0),
            ("min(a, b)", 0.0),
            ("clamp(5, 0, 1)", 1.0),
            ("clamp(-5, 0, 1)", 0.0),
            ("clamp(a, 0, 1)", 0.5),
            ("clamp(2, 1, 1)", 1.0),
            ("map(a, -1, 1, 0, 100)", 75.0),
            ("map(a, 1, -1, 0, 100)", 25.0),
            ("lerp(0, 10, 0.25)", 2.5),
            ("lerp(0, 10, 1.5)", 15.0),
        ] {
            assert_number(source, expected);
        }
    }

    #[test]
    fn rgba_clamps_its_channels() {
        let color = |r, g, b, a| Value::Color(Color { r, g, b, a });
        assert_value("rgba(1, 0.5, 0, 1)", color(255, 128, 0, 255));
        assert_value("rgba(a, 2, -1, 0)", color(128, 255, 0, 0));
    }

    #[test]
    fn color_lerp_clamps_its_factor() {
        let grey = |level| {
            Value::Color(Color {
                r: level,
                g: level,
                b: level,
                a: level,
            })
        };
        assert_value("lerp(#00000000, #FFFFFFFF, 0.5)", grey(128));
        assert_value("lerp(#00000000, #FFFFFFFF, 2)", grey(255));
        assert_value("lerp(#00000000, #FFFFFFFF, -1)", grey(0));
        assert_value("lerp(#FFFFFFFF, #00000000, 0.25)", grey(191));
    }

    #[test]
    fn dark_blends_towards_black_and_keeps_alpha() {
        let color = |r, g, b| Value::Color(Color { r, g, b, a: 0x80 });
        for (amount, expected) in [
            ("0", color(0xFF, 0x80, 0x40)),
            ("0.5", color(0x80, 0x40, 0x20)),
            ("1", color(0, 0, 0)),
            ("-1", color(0xFF, 0x80, 0x40)),
            ("2", color(0, 0, 0)),
        ] {
            assert_value(&format!("dark(#FF804080, {amount})"), expected);
        }
    }

    #[test]
    fn a_failed_local_fails_only_what_reads_it() {
        let failed = [Kept {
            value: OwnedValue::Number(4.0),
            failure: Some(E::DivisionByZero),
        }];
        let frame = Frame {
            locals: &failed,
            ..frame()
        };
        assert_eq!(failure_in("twice * a", &frame), E::LocalFailed);
        outcome("fire ? 1 : twice", Expect::Any, &frame, |result| {
            assert_eq!(result, Ok(Value::Number(1.0)));
        });
    }

    #[test]
    fn window_and_time_variables_come_from_the_frame() {
        for (source, expected) in [
            ("width", 800.0),
            ("height", 600.0),
            ("centerX", 400.0),
            ("centerY", 300.0),
            ("aspectRatio", 800.0 / 600.0),
            ("time", 2.0),
            ("deltaTime", 0.25),
        ] {
            assert_number(source, expected);
        }
    }

    #[test]
    fn t_comes_from_the_frame_in_a_sweep() {
        let frame = Frame {
            sweep_parameter: Some(0.75),
            ..frame()
        };
        outcome("t * 2 + a", Expect::SweepPoint, &frame, |result| {
            assert_eq!(result, Ok(Value::Number(2.0)));
        });
    }

    #[test]
    fn runtime_failures_are_errors() {
        for (source, expected) in [
            ("a / b", E::DivisionByZero),
            ("0 / b", E::DivisionByZero),
            ("map(a, 1, 1, 0, 10)", E::DivisionByZero),
            ("a % b", E::RemainderByZero),
            ("ln(0)", E::Infinite),
            ("exp(1000)", E::Infinite),
            ("10 ^ 400", E::Infinite),
            ("b ^ -1", E::Infinite),
            ("1e308 * 10 > 0", E::Infinite),
            ("sqrt(-1)", E::NotANumber),
            ("ln(-1)", E::NotANumber),
            ("clamp(1, 2, 0)", E::ClampRangeInverted),
        ] {
            assert_eq!(failure(source), expected, "{source}");
        }
    }

    #[test]
    fn a_non_finite_variable_fails_whatever_reads_it() {
        let flat = Frame {
            height: 0.0,
            ..frame()
        };
        assert_eq!(failure_in("aspectRatio", &flat), E::Infinite);
        let empty = Frame { width: 0.0, ..flat };
        assert_eq!(failure_in("aspectRatio", &empty), E::NotANumber);
        let mut inputs = INPUTS;
        inputs[0] = Value::Number(f64::NAN);
        let broken = Frame {
            inputs: &inputs,
            ..frame()
        };
        assert_eq!(failure_in("a", &broken), E::NotANumber);
    }

    #[test]
    fn format_and_joining_text_are_not_evaluated_yet() {
        assert_eq!(failure("format(a, 1)"), E::NotYetSupported("`format()`"));
        assert_eq!(failure("label + \"!\""), E::NotYetSupported("joining text"));
    }

    #[test]
    fn failures_display_as_editor_messages() {
        assert_eq!(failure("a / b").to_string(), "division by zero");
        assert_eq!(
            failure("format(a, 2)").to_string(),
            "`format()` is not supported yet"
        );
    }

    #[test]
    fn smooth_returns_its_input_on_its_first_frame() {
        let first = Step {
            a: 0.8,
            fire: true,
            delta_time: 0.0,
        };
        assert_eq!(numbers_over("smooth(a, 10)", &[first]), [0.8]);
    }

    #[test]
    fn smooth_at_speed_zero_or_below_follows_its_input() {
        for source in ["smooth(a, 0)", "smooth(a, -3)"] {
            let steps = [0.0, 1.0, -0.5].map(|a| Step {
                a,
                fire: true,
                delta_time: 0.1,
            });
            assert_eq!(numbers_over(source, &steps), [0.0, 1.0, -0.5], "{source}");
        }
    }

    #[test]
    fn smooth_closes_its_share_of_the_gap_each_frame() {
        // Speed 5 is a time constant of 0.5 s, so a frame of 0.1 s closes 1 - e^-0.2 of the gap.
        let values = numbers_over("smooth(a, 5)", &jump(2, 0.1));
        assert_eq!(values[0], 0.0);
        assert_close(values[1], 1.0 - (-0.2_f64).exp());
        assert_close(values[2], 1.0 - (-0.4_f64).exp());
    }

    #[test]
    fn smooth_at_speed_ten_covers_63_percent_in_a_second_and_goes_no_slower() {
        let one_second = jump(10, 0.1);
        let at_ten = numbers_over("smooth(a, 10)", &one_second);
        assert_close(at_ten[10], 1.0 - (-1.0_f64).exp());
        assert_eq!(numbers_over("smooth(a, 25)", &one_second), at_ten);
    }

    #[test]
    fn smooth_feels_the_same_at_90_and_144_hz() {
        let at_90 = numbers_over("smooth(a, 3)", &jump(90, 1.0 / 90.0));
        let at_144 = numbers_over("smooth(a, 3)", &jump(144, 1.0 / 144.0));
        let after_a_second = 1.0 - (-1.0_f64 / 0.3).exp();
        assert_close(at_90[90], after_a_second);
        assert_close(at_144[144], after_a_second);
    }

    #[test]
    fn smooth_in_a_branch_not_taken_does_not_move() {
        let step = |a, fire| Step {
            a,
            fire,
            delta_time: 0.1,
        };
        let steps = [
            step(0.0, true),
            step(1.0, false),
            step(1.0, false),
            step(1.0, true),
        ];
        let values = numbers_over("fire ? smooth(a, 10) : -1", &steps);
        assert_eq!(values[..3], [0.0, -1.0, -1.0]);
        assert_close(values[3], 1.0 - (-0.1_f64).exp());
    }

    #[test]
    fn each_call_remembers_on_its_own() {
        // WHY: with a shared slot the second call would start from the first call's new output.
        let differences = numbers_over("smooth(a, 10) - smooth(a, 10)", &jump(3, 0.1));
        assert_eq!(differences, [0.0; 4]);
        let both = presses(&[(true, false), (true, true)]);
        // WHY: `==` evaluates both calls; `&&` would skip the second while the first is false.
        assert_eq!(
            booleans_over("rising(fire) == rising(fire)", &both),
            [true, true]
        );
    }

    #[test]
    fn rising_is_true_only_on_the_frame_its_value_turns_on() {
        let steps = presses(&[
            (true, false),
            (true, true),
            (true, true),
            (true, false),
            (true, true),
        ]);
        assert_eq!(
            booleans_over("rising(fire)", &steps),
            [false, true, false, false, true]
        );
    }

    #[test]
    fn rising_is_false_on_its_first_frame_even_when_already_on() {
        let steps = presses(&[(true, true), (true, true), (true, false), (true, true)]);
        assert_eq!(
            booleans_over("rising(fire)", &steps),
            [false, false, false, true]
        );
    }

    #[test]
    fn rising_in_a_branch_not_taken_keeps_its_memory() {
        let source = "a > 0 ? rising(fire) : false";
        let pressed_meanwhile =
            presses(&[(true, false), (false, true), (true, true), (true, true)]);
        assert_eq!(
            booleans_over(source, &pressed_meanwhile),
            [false, false, true, false]
        );
        let released_meanwhile =
            presses(&[(true, false), (false, true), (false, false), (true, false)]);
        assert_eq!(
            booleans_over(source, &released_meanwhile),
            [false, false, false, false]
        );
    }
}
