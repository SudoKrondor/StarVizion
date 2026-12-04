//! Evaluates a compiled expression against a [`Frame`] of variable values, following the design
//! doc's Language Rules (Runtime failures, Functions and evaluation) and Helper Functions.
//!
//! Evaluation walks the compiled tree on the stack: it allocates nothing and parses nothing. Every
//! number it produces is checked, so nothing infinite or NaN gets past it.

use crate::color::Color;
use crate::compile::Node;
use crate::context::{ValueType, Variable};
use crate::error::EvalError;
use crate::functions::Function;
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

/// The values one evaluation reads.
///
/// `inputs` and `locals` are in the order they were added to the [`Context`](crate::Context) the
/// expression was compiled against, each of the type given there. A frame that does not match its
/// expression's context is a bug in the caller, and evaluation panics on it.
#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    /// The value of each input.
    pub inputs: &'a [Value<'a>],
    /// The value of each local the expression may read: at least the locals above it.
    pub locals: &'a [Value<'a>],
    /// The Vizlet window's width, from which `centerX` and `aspectRatio` follow. Unused in a Synapse.
    pub width: f64,
    /// The Vizlet window's height, from which `centerY` and `aspectRatio` follow. Unused in a Synapse.
    pub height: f64,
    /// Seconds since the Vizlet started: `time`.
    pub time: f64,
    /// Seconds since the previous frame: `deltaTime`.
    pub delta_time: f64,
    /// `t`, set while a Parametric primitive's `x` or `y` is swept and `None` otherwise.
    pub sweep_parameter: Option<f64>,
}

type Evaluated<'a> = Result<Value<'a>, EvalError>;

/// Evaluates a compiled expression's tree.
pub(crate) fn evaluate<'a>(node: &'a Node, frame: &Frame<'a>) -> Evaluated<'a> {
    match node {
        Node::Number(value) => Ok(Value::Number(*value)),
        Node::Boolean(value) => Ok(Value::Boolean(*value)),
        Node::Color(color) => Ok(Value::Color(*color)),
        Node::Text(text) => Ok(Value::Text(text)),
        Node::Variable(variable) => read(*variable, frame),
        Node::Unary { op, operand } => unary(*op, operand, frame),
        Node::Binary {
            op,
            operand_type,
            left,
            right,
        } => binary(*op, *operand_type, left, right, frame),
        Node::Conditional {
            condition,
            if_true,
            if_false,
        } => {
            let picked = if boolean(condition, frame)? {
                if_true
            } else {
                if_false
            };
            evaluate(picked, frame)
        }
        Node::Call { function, args } => call(*function, args, frame),
    }
}

fn read<'a>(variable: Variable, frame: &Frame<'a>) -> Evaluated<'a> {
    let value = match variable {
        Variable::Input(index) => *frame
            .inputs
            .get(index)
            .expect("the frame has a value for every input in the context"),
        Variable::Local(index) => *frame
            .locals
            .get(index)
            .expect("the frame has a value for every local above the expression"),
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

fn unary<'a>(op: UnaryOp, operand: &'a Node, frame: &Frame<'a>) -> Evaluated<'a> {
    match op {
        UnaryOp::Negate => Ok(Value::Number(-number(operand, frame)?)),
        UnaryOp::Not => Ok(Value::Boolean(!boolean(operand, frame)?)),
    }
}

fn binary<'a>(
    op: BinaryOp,
    operand_type: ValueType,
    left: &'a Node,
    right: &'a Node,
    frame: &Frame<'a>,
) -> Evaluated<'a> {
    // WHY: `&&` and `||` evaluate `right` only when it decides the result (short-circuiting).
    let result = match op {
        BinaryOp::And => boolean(left, frame)? && boolean(right, frame)?,
        BinaryOp::Or => boolean(left, frame)? || boolean(right, frame)?,
        BinaryOp::Equal => evaluate(left, frame)? == evaluate(right, frame)?,
        BinaryOp::NotEqual => evaluate(left, frame)? != evaluate(right, frame)?,
        BinaryOp::Add if operand_type == ValueType::Text => {
            return Err(EvalError::NotYetSupported("joining text"));
        }
        _ => return arithmetic(op, number(left, frame)?, number(right, frame)?),
    };
    Ok(Value::Boolean(result))
}

/// The operators that take two numbers.
fn arithmetic<'a>(op: BinaryOp, left: f64, right: f64) -> Evaluated<'a> {
    let result = match op {
        BinaryOp::Power => left.powf(right),
        BinaryOp::Multiply => left * right,
        BinaryOp::Divide => divide(left, right)?,
        // WHY: Rust's `%` on floats keeps the sign of the left operand, as the C family does.
        BinaryOp::Remainder if right == 0.0 => return Err(EvalError::RemainderByZero),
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

fn call<'a>(function: Function, args: &'a [Node], frame: &Frame<'a>) -> Evaluated<'a> {
    match function {
        Function::Rgba => {
            let [r, g, b, a] = numbers(args, frame)?;
            Ok(Value::Color(Color::from_unit_channels(r, g, b, a)))
        }
        Function::LerpColor => {
            let [from, to, factor] = args else {
                unreachable!("lerp was compiled with 3 arguments")
            };
            let blended = color(from, frame)?.lerp(color(to, frame)?, number(factor, frame)?);
            Ok(Value::Color(blended))
        }
        Function::Smooth => Err(EvalError::NotYetSupported("`smooth()`")),
        Function::Format => Err(EvalError::NotYetSupported("`format()`")),
        _ => Ok(Value::Number(finite(math(function, args, frame)?)?)),
    }
}

/// The functions that take numbers and return a number. The caller checks the result is finite.
fn math(function: Function, args: &[Node], frame: &Frame<'_>) -> Result<f64, EvalError> {
    // WHY: one arm per function reads as the function table; splitting it would scatter that table.
    let one = || numbers::<1>(args, frame).map(|[x]| x);
    let result = match function {
        Function::Sin => one()?.sin(),
        Function::Cos => one()?.cos(),
        Function::Tan => one()?.tan(),
        Function::Abs => one()?.abs(),
        // WHY: `f64::round` sends halves away from zero, as the design doc asks.
        Function::Round => one()?.round(),
        Function::Floor => one()?.floor(),
        Function::Ceiling => one()?.ceil(),
        Function::Sqrt => one()?.sqrt(),
        Function::Ln => one()?.ln(),
        Function::Log10 => one()?.log10(),
        Function::Exp => one()?.exp(),
        Function::Sign => sign(one()?),
        Function::Deg => one()?.to_degrees(),
        Function::Rad => one()?.to_radians(),
        Function::Atan2 => {
            let [y, x] = numbers(args, frame)?;
            y.atan2(x)
        }
        Function::Min => fold(args, frame, f64::INFINITY, f64::min)?,
        Function::Max => fold(args, frame, f64::NEG_INFINITY, f64::max)?,
        Function::Clamp => {
            let [x, min, max] = numbers(args, frame)?;
            if min > max {
                return Err(EvalError::ClampRangeInverted);
            }
            x.clamp(min, max)
        }
        Function::Map => {
            let [value, in_min, in_max, out_min, out_max] = numbers(args, frame)?;
            out_min + divide(value - in_min, in_max - in_min)? * (out_max - out_min)
        }
        Function::LerpNumber => {
            let [from, to, factor] = numbers(args, frame)?;
            from + (to - from) * factor
        }
        Function::Rgba | Function::LerpColor | Function::Smooth | Function::Format => {
            unreachable!("`call` handles {function:?} itself")
        }
    };
    Ok(result)
}

/// `-1`, `0` or `1`. Unlike `f64::signum`, zero gives `0`.
fn sign(x: f64) -> f64 {
    if x == 0.0 { 0.0 } else { x.signum() }
}

/// `min` or `max` over any number of arguments.
fn fold(
    args: &[Node],
    frame: &Frame<'_>,
    start: f64,
    pick: fn(f64, f64) -> f64,
) -> Result<f64, EvalError> {
    args.iter()
        .try_fold(start, |picked, arg| Ok(pick(picked, number(arg, frame)?)))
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

/// Evaluates a fixed number of number arguments, on the stack.
fn numbers<const N: usize>(args: &[Node], frame: &Frame<'_>) -> Result<[f64; N], EvalError> {
    assert_eq!(args.len(), N, "the call was compiled with {N} arguments");
    let mut values = [0.0; N];
    for (value, arg) in values.iter_mut().zip(args) {
        *value = number(arg, frame)?;
    }
    Ok(values)
}

fn number(node: &Node, frame: &Frame<'_>) -> Result<f64, EvalError> {
    match evaluate(node, frame)? {
        Value::Number(number) => Ok(number),
        other => panic!("compiled as a number, evaluated to {other:?}"),
    }
}

fn boolean(node: &Node, frame: &Frame<'_>) -> Result<bool, EvalError> {
    match evaluate(node, frame)? {
        Value::Boolean(value) => Ok(value),
        other => panic!("compiled as a boolean, evaluated to {other:?}"),
    }
}

fn color(node: &Node, frame: &Frame<'_>) -> Result<Color, EvalError> {
    match evaluate(node, frame)? {
        Value::Color(color) => Ok(color),
        other => panic!("compiled as a color, evaluated to {other:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::{Expect, compile};
    use crate::context::Context;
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
    const LOCALS: [Value<'static>; 1] = [Value::Number(4.0)];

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
        check(compiled.evaluate(frame))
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
    fn smooth_format_and_joining_text_are_not_evaluated_yet() {
        assert_eq!(failure("smooth(a, 2)"), E::NotYetSupported("`smooth()`"));
        assert_eq!(failure("format(a, 1)"), E::NotYetSupported("`format()`"));
        assert_eq!(failure("label + \"!\""), E::NotYetSupported("joining text"));
    }

    #[test]
    fn failures_display_as_editor_messages() {
        assert_eq!(failure("a / b").to_string(), "division by zero");
        assert_eq!(
            failure("smooth(a, 2)").to_string(),
            "`smooth()` is not supported yet"
        );
    }
}
