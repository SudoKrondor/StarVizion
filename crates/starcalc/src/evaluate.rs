//! Evaluates a compiled expression against a [`Frame`] of variable values and the [`Memory`] of its
//! `smooth()`, `rising()` and `spin()` calls, following the design doc's Language Rules (Runtime failures,
//! Functions and evaluation) and Helper Functions.
//!
//! Evaluation walks the compiled tree on the stack: it parses nothing, and it allocates nothing
//! once the text it builds fits the buffers its [`Memory`] keeps. Every number it produces is
//! checked, so nothing infinite or NaN gets past it.

use std::fmt::Write as _;

use crate::color::Color;
use crate::compile::Node;
use crate::context::{SynapseArea, ValueType, Variable};
use crate::copies::CopyNumber;
use crate::error::EvalError;
use crate::functions::Function;
use crate::kept::{Kept, KeptSlot};
use crate::parser::{BinaryOp, UnaryOp};

/// A value an expression reads or produces. Text borrows from the expression, the frame or, for
/// text the expression builds with `+` or `format()`, the expression's [`Memory`], so handing
/// values around never allocates.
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
}

/// Why an evaluation stopped without a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Halt {
    /// A runtime failure.
    Failed(EvalError),
    /// A line of a copy read one above it that its Engram has nothing for, or a slot read `Pressed` for
    /// an Engram without a button of its own: it keeps the Engram's own value too, and nothing failed.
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
    /// The Vizlet window's width: `VizletWidth`.
    pub(crate) width: f64,
    /// The Vizlet window's height: `VizletHeight`.
    pub(crate) height: f64,
    /// The Synapse's own size and place: `SynapseWidth` and the others.
    pub(crate) area: SynapseArea,
    /// Seconds since the Vizlet started: `time`.
    pub(crate) time: f64,
    /// Seconds since the previous frame: `deltaTime`.
    pub(crate) delta_time: f64,
    /// `t`, set while a custom shape's outline is followed and `None` otherwise.
    pub(crate) sweep_parameter: Option<f64>,
    /// Which copy a line of the Multiplier box is worked out for; `None` for anything else.
    pub(crate) copy: Option<CopyFrame<'a>>,
    /// What the line `Pressed` gave the copy a slot runs for; `None` if there is none.
    pub(crate) pressed: Option<&'a KeptSlot>,
}

/// What a line of the Multiplier box reads besides what a slot does.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CopyFrame<'a> {
    pub(crate) number: CopyNumber,
    /// What the lines above it gave this copy.
    pub(crate) lines: &'a [KeptSlot],
}

/// What one expression's `smooth()`, `rising()` and `spin()` calls remember between evaluations: a slot for
/// each call, fixed when the expression is compiled, so two calls never share one. It also keeps
/// the buffers the expression builds text in, reused from one evaluation to the next.
///
/// Made by [`CompiledExpr::memory`](crate::CompiledExpr::memory), owned by the caller and handed
/// to every evaluation of that expression. A fresh memory is each call's first frame.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Memory {
    /// Each `smooth()` call's last output, `None` before its first frame.
    smoothed: Vec<Option<f64>>,
    /// Whether each `rising()` call's value was on last time, `None` before its first frame.
    was_on: Vec<Option<bool>>,
    /// The angle each `spin()` call reached, in degrees and past 360, 0 before its first frame.
    angles: Vec<f64>,
    /// The text value of an expression whose result is text; the value borrows from it.
    text: String,
    /// Buffers for the two sides of a text `==` or `!=`, each taken out while in use, so a
    /// comparison nested inside one side takes its own.
    spare: Vec<String>,
}

impl Memory {
    pub(crate) fn new(smooth_calls: usize, rising_calls: usize, spin_calls: usize) -> Self {
        Self {
            smoothed: vec![None; smooth_calls],
            was_on: vec![None; rising_calls],
            angles: vec![0.0; spin_calls],
            text: String::new(),
            spare: Vec::new(),
        }
    }

    /// Whether this memory has a slot for each of these calls and no more.
    pub(crate) fn fits(&self, smooth_calls: usize, rising_calls: usize, spin_calls: usize) -> bool {
        self.smoothed.len() == smooth_calls
            && self.was_on.len() == rising_calls
            && self.angles.len() == spin_calls
    }
}

type Evaluated<'a> = Result<Value<'a>, Halt>;

/// Evaluates a compiled expression's tree, whose value has `result_type`. A text value borrows
/// from `memory`.
pub(crate) fn evaluate<'a>(
    node: &'a Node,
    result_type: ValueType,
    frame: &Frame<'a>,
    memory: &'a mut Memory,
) -> Evaluated<'a> {
    if result_type != ValueType::Text {
        return Evaluation { frame, memory }.value(node);
    }
    // WHY: text is written into the memory's buffer, which keeps its capacity, so building it
    // allocates only when it grows longer than any before it.
    let mut text = std::mem::take(&mut memory.text);
    text.clear();
    let written = Evaluation {
        frame,
        memory: &mut *memory,
    }
    .write(node, &mut text);
    memory.text = text;
    written?;
    Ok(Value::Text(&memory.text))
}

/// The copy a line of the Multiplier box is worked out for.
fn of_copy<'a>(frame: &Frame<'a>) -> CopyFrame<'a> {
    frame
        .copy
        .expect("only a line of the box reads a copy, and it is evaluated with one")
}

/// The most decimals `format()` takes.
const MOST_FORMAT_DECIMALS: u8 = 10;

/// The highest `smooth()` speed; a higher one counts as this.
const MAX_SMOOTH_SPEED: f64 = 10.0;

/// Seconds of time constant per unit of `smooth()` speed: speed 10 is a time constant of 1 second.
const SECONDS_PER_SMOOTH_SPEED: f64 = 0.1;

/// One evaluation: the frame it reads and the memory its `smooth()`, `rising()` and `spin()` calls change.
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
                let picked = self.pick(condition, if_true, if_false)?;
                self.value(picked)
            }
            Node::Call { function, args } => self.call(*function, args),
            Node::Smooth { slot, value, speed } => self.smooth(*slot, value, speed),
            Node::Rising { slot, value } => self.rising(*slot, value),
            Node::Spin { slot, value, speed } => self.spin(*slot, value, speed),
            Node::Pick { which, values } => {
                let picked = self.at_place(which, values)?;
                self.value(picked)
            }
        }
    }

    /// Appends the text `node` gives to `out`. Text is never evaluated on its own: joining,
    /// `format()` and a picked branch all write into the buffer they are given.
    fn write(&mut self, node: &'a Node, out: &mut String) -> Result<(), Halt> {
        match node {
            Node::Text(text) => out.push_str(text),
            Node::Variable(variable) => match self.read(*variable)? {
                Value::Text(text) => out.push_str(text),
                other => panic!("compiled as text, read {other:?}"),
            },
            Node::Binary {
                op: BinaryOp::Add,
                left,
                right,
                ..
            } => {
                self.write(left, out)?;
                self.write(right, out)?;
            }
            Node::Conditional {
                condition,
                if_true,
                if_false,
            } => {
                let picked = self.pick(condition, if_true, if_false)?;
                self.write(picked, out)?;
            }
            Node::Call {
                function: Function::Format,
                args,
            } => self.format(args, out)?,
            Node::Pick { which, values } => {
                let picked = self.at_place(which, values)?;
                self.write(picked, out)?;
            }
            other => panic!("compiled as text: {other:?}"),
        }
        Ok(())
    }

    /// The branch of `? :` that `condition` picks.
    fn pick(
        &mut self,
        condition: &'a Node,
        if_true: &'a Node,
        if_false: &'a Node,
    ) -> Result<&'a Node, Halt> {
        // WHY: only the branch picked is evaluated, so a `smooth()`, `rising()` or `spin()` in the
        // other one keeps its memory as it was (D39).
        Ok(if self.boolean(condition)? {
            if_true
        } else {
            if_false
        })
    }

    /// The one of `values` at the place `which` gives, from 1. As with `? :`, no other is evaluated.
    fn at_place(&mut self, which: &'a Node, values: &'a [Node]) -> Result<&'a Node, Halt> {
        let which = self.number(which)?;
        let mut places = (1_u32..).map(f64::from).zip(values);
        let at_place = places.find(|(place, _)| *place == which);
        let (_, picked) = at_place.ok_or(EvalError::NothingToPick)?;
        Ok(picked)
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
            Variable::Field(index) => match frame.engram.get(index) {
                Some(EngramValue::Value(value)) => *value,
                Some(EngramValue::Missing) => {
                    return Err(EvalError::MissingEngramSetting.into());
                }
                None => panic!("the frame has a value for every Engram field in the context"),
            },
            Variable::Copy(word) => Value::Number(of_copy(frame).number.word(word)),
            Variable::CopyLine(index) => of_copy(frame)
                .lines
                .get(index)
                .expect("the frame has a value for every line above")
                .read()?,
            Variable::Pressed => frame.pressed.ok_or(Halt::KeepEngramValue)?.read()?,
            Variable::Width => Value::Number(frame.width),
            Variable::Height => Value::Number(frame.height),
            Variable::Area(part) => Value::Number(part.of(&frame.area)),
            Variable::Time => Value::Number(frame.time),
            Variable::DeltaTime => Value::Number(frame.delta_time),
            Variable::SweepParameter => Value::Number(
                frame
                    .sweep_parameter
                    .expect("a custom shape's lines are evaluated with t set"),
            ),
        };
        // WHY: an input or a window's size can carry an infinite or NaN number, which must not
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
            BinaryOp::Equal | BinaryOp::NotEqual if operand_type == ValueType::Text => {
                self.texts_equal(left, right)? == (op == BinaryOp::Equal)
            }
            BinaryOp::Equal => self.value(left)? == self.value(right)?,
            BinaryOp::NotEqual => self.value(left)? != self.value(right)?,
            BinaryOp::Add if operand_type == ValueType::Text => {
                unreachable!("joined text is written, never evaluated on its own")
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
            Function::Format => unreachable!("`format()` is written, never evaluated on its own"),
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
            Function::Spread => {
                let [which, how_many, distance] = self.numbers(args)?;
                divide((which - (how_many + 1.0) / 2.0) * distance, how_many)?
            }
            Function::Deadzone => {
                let [value, size] = self.numbers(args)?;
                deadzone(value, size)
            }
            Function::WalkX => self.walk(args, 0)?,
            Function::WalkY => self.walk(args, 1)?,
            Function::Rgba | Function::LerpColor | Function::Dark | Function::Format => {
                unreachable!("`call` handles {function:?} itself")
            }
        };
        Ok(result)
    }

    /// `walkx` (`axis` 0) or `walky` (1) of `(t, x1, y1, x2, y2, ...)`: where one is after `t` of the
    /// way round the closed outline through the points, each side taking as long as another. `t`
    /// past 1 goes round again.
    fn walk(&mut self, args: &'a [Node], axis: usize) -> Result<f64, Halt> {
        let (along, points) = args.split_first().expect("compiled with its points");
        let sides = points.len() / 2;
        // WHY: a list of points is far shorter than where f64 loses whole numbers.
        #[expect(clippy::cast_precision_loss, reason = "a formula has few points")]
        let along = self.number(along)?.rem_euclid(1.0) * sides as f64;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "from 0 to the number of sides"
        )]
        let side = along.floor() as usize;
        let from = self.number(&points[side % sides * 2 + axis])?;
        let to = self.number(&points[(side + 1) % sides * 2 + axis])?;
        Ok(from + (to - from) * along.fract())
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

    /// `spin(value, speed)`: the angle it reached before, and what `value` × `speed` degrees a second
    /// add to it since the previous frame. It goes on past 360 and below 0 (D93).
    fn spin(&mut self, slot: usize, value: &'a Node, speed: &'a Node) -> Evaluated<'a> {
        let turned = self.number(value)? * self.number(speed)? * self.frame.delta_time;
        let angle = finite(self.memory.angles[slot] + turned)?;
        self.memory.angles[slot] = angle;
        Ok(Value::Number(angle))
    }

    /// Whether two texts are the same. Either may be built with `+` or `format()`, so both are
    /// written out, into spare buffers the memory keeps.
    fn texts_equal(&mut self, left: &'a Node, right: &'a Node) -> Result<bool, Halt> {
        let mut left_text = self.spare();
        let mut right_text = self.spare();
        let written = self
            .write(left, &mut left_text)
            .and_then(|()| self.write(right, &mut right_text));
        let equal = left_text == right_text;
        self.memory.spare.push(left_text);
        self.memory.spare.push(right_text);
        written.map(|()| equal)
    }

    /// An empty buffer from the memory's spares, or a new one, which allocates nothing until it
    /// is written to.
    fn spare(&mut self) -> String {
        let mut buffer = self.memory.spare.pop().unwrap_or_default();
        buffer.clear();
        buffer
    }

    /// `format(number, decimals)`: writes `number` with that many decimals, 0 to 10.
    fn format(&mut self, args: &'a [Node], out: &mut String) -> Result<(), Halt> {
        let [number, decimals] = self.numbers(args)?;
        let decimals = (0..=MOST_FORMAT_DECIMALS)
            .find(|&count| f64::from(count) == decimals)
            .ok_or(EvalError::FormatDecimals)?;
        write_number(out, number, decimals);
        Ok(())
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

/// Writes `number` with `decimals` decimals, US style (`.` for decimals, no thousands separator,
/// D10), halves rounded away from zero as `round()` does, and never `-0` (Krondor, 2026-12-21,
/// StarCalc slice 7).
fn write_number(out: &mut String, number: f64, decimals: u8) {
    let scale = 10_f64.powi(i32::from(decimals));
    // WHY: printing with a precision rounds the binary value half to even, so `0.15` would show
    // `0.1` and `2.5` would show `2`. Rounding the scaled number first gives what a pilot expects.
    // A number too large to scale has no decimals left to round.
    let scaled = (number * scale).round();
    let rounded = if scaled.is_finite() {
        scaled / scale
    } else {
        number
    };
    // WHY: a value at rest that wobbles around zero must not flicker between `-0.0` and `0.0`.
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };
    write!(out, "{rounded:.0$}", usize::from(decimals)).expect("writing to a String never fails");
}

/// `-1`, `0` or `1`. Unlike `f64::signum`, zero gives `0`.
fn sign(x: f64) -> f64 {
    if x == 0.0 { 0.0 } else { x.signum() }
}

/// `deadzone(value, size)`: 0 while `value` is within `size` of 0. Past that it grows evenly from 0, and
/// is 1 (or -1) where `value` is, so full stick stays full. A `size` below 0 counts as 0, and one of 1
/// or more leaves nothing of a stick's range: always 0.
fn deadzone(value: f64, size: f64) -> f64 {
    let size = size.max(0.0);
    let past = value.abs() - size;
    if past <= 0.0 || size >= 1.0 {
        return 0.0;
    }
    (past / (1.0 - size)).copysign(value)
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
        let mut context = Context::synapse();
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
            area: SynapseArea {
                width: 300.0,
                height: 200.0,
                x: -50.0,
                y: 20.0,
            },
            time: 2.0,
            delta_time: 0.25,
            sweep_parameter: None,
            copy: None,
            pressed: None,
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
        let mut memory = compiled.memory();
        let result = compiled.evaluate(frame, &mut memory);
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
            ("VizletWidth", 800.0),
            ("VizletHeight", 600.0),
            ("SynapseWidth", 300.0),
            ("SynapseHeight", 200.0),
            ("SynapseX", -50.0),
            ("SynapseY", 20.0),
            ("time", 2.0),
            ("deltaTime", 0.25),
        ] {
            assert_number(source, expected);
        }
    }

    #[test]
    fn walking_goes_round_the_points_and_starts_again() {
        let square = "0, 0, 10, 0, 10, 20, 0, 20";
        for (along, x, y) in [
            ("0", 0.0, 0.0),
            ("0.125", 5.0, 0.0),
            ("0.25", 10.0, 0.0),
            ("0.375", 10.0, 10.0),
            ("0.875", 0.0, 10.0),
            ("1", 0.0, 0.0),
            ("1.125", 5.0, 0.0),
            ("-0.125", 0.0, 10.0),
            ("-1e-300", 0.0, 0.0),
        ] {
            assert_number(&format!("walkx({along}, {square})"), x);
            assert_number(&format!("walky({along}, {square})"), y);
        }
        assert_number("walkx(0.5, 0, 0, a, 0)", 0.5);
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
        let endless = Frame {
            height: f64::INFINITY,
            ..frame()
        };
        assert_eq!(failure_in("VizletHeight", &endless), E::Infinite);
        let mut inputs = INPUTS;
        inputs[0] = Value::Number(f64::NAN);
        let broken = Frame {
            inputs: &inputs,
            ..frame()
        };
        assert_eq!(failure_in("a", &broken), E::NotANumber);
    }

    #[test]
    fn plus_joins_texts() {
        assert_value("label + \": \" + \"on\"", Value::Text("Speed: on"));
        assert_value("\"\" + label + \"\"", Value::Text("Speed"));
        assert_value("(fire ? label : \"Gear\") + \"!\"", Value::Text("Speed!"));
        assert_value("label", Value::Text("Speed"));
    }

    #[test]
    fn format_rounds_to_its_decimals() {
        for (source, expected) in [
            ("format(0.756, 1)", "0.8"),
            ("format(a, 0)", "1"),
            ("format(a, 3)", "0.500"),
            ("format(1234.5, 2)", "1234.50"),
            ("format(12, 10)", "12.0000000000"),
            ("format(-3.14159, 2)", "-3.14"),
            ("format(1e21, 0)", "1000000000000000000000"),
            ("format(1e300, 10)", &format!("{:.10}", 1e300)),
            ("\"Speed: \" + format(a * 100, 0) + \"%\"", "Speed: 50%"),
        ] {
            assert_value(source, Value::Text(expected));
        }
    }

    #[test]
    fn format_sends_halves_away_from_zero_like_round() {
        for (source, expected) in [
            ("format(2.5, 0)", "3"),
            ("format(-2.5, 0)", "-3"),
            ("format(0.15, 1)", "0.2"),
            ("format(0.125, 2)", "0.13"),
        ] {
            assert_value(source, Value::Text(expected));
        }
    }

    #[test]
    fn format_never_shows_minus_zero() {
        for (source, expected) in [
            ("format(-0.04, 1)", "0.0"),
            ("format(-0.4, 0)", "0"),
            ("format(0 * -1, 2)", "0.00"),
        ] {
            assert_value(source, Value::Text(expected));
        }
    }

    #[test]
    fn format_takes_a_whole_number_of_decimals_from_0_to_10() {
        for source in [
            "format(a, -1)",
            "format(a, 0.5)",
            "format(a, 11)",
            "\"x\" + format(a, 1.5)",
        ] {
            assert_eq!(failure(source), E::FormatDecimals, "{source}");
        }
    }

    #[test]
    fn texts_compare_whether_built_or_read() {
        for (source, expected) in [
            ("label == \"Speed\"", true),
            ("label + \"!\" == \"Speed!\"", true),
            ("\"0.5\" == format(a, 1)", true),
            ("format(a, 1) != format(a, 2)", true),
            (
                "(label + \"x\" == \"Speedx\" ? \"a\" : \"b\") + \"c\" == \"ac\"",
                true,
            ),
            ("label != \"Speed\"", false),
        ] {
            assert_value(source, Value::Boolean(expected));
        }
    }

    #[test]
    fn a_failure_inside_text_fails_the_text() {
        assert_eq!(failure("label + format(a / b, 1)"), E::DivisionByZero);
        assert_eq!(failure("format(a / b, 1) == label"), E::DivisionByZero);
    }

    #[test]
    fn built_text_reuses_its_buffer() {
        let compiled = compile("label + format(a, 2)", &context(), Expect::Any).unwrap();
        let mut memory = compiled.memory();
        let frame = frame();
        compiled.evaluate(&frame, &mut memory).unwrap();
        let capacity = memory.text.capacity();
        for _ in 0..3 {
            assert_eq!(
                compiled.evaluate(&frame, &mut memory),
                Ok(Value::Text("Speed0.50"))
            );
        }
        assert_eq!(memory.text.capacity(), capacity);
    }

    #[test]
    fn failures_display_as_editor_messages() {
        assert_eq!(failure("a / b").to_string(), "division by zero");
        assert_eq!(
            failure("format(a, 11)").to_string(),
            "`format()` takes a whole number of decimals from 0 to 10"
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

    /// `seconds` of frames at `rate` a second with `a` held, after a first one that takes no time.
    fn held(a: f64, rate: u32, seconds: u32) -> Vec<Step> {
        let frame = |delta_time| Step {
            a,
            fire: true,
            delta_time,
        };
        let frames = (0..rate * seconds).map(|_| frame(1.0 / f64::from(rate)));
        [frame(0.0)].into_iter().chain(frames).collect()
    }

    #[test]
    fn spin_turns_by_its_value_times_its_speed_each_second_at_any_frame_rate() {
        for rate in [60, 144] {
            for (a, expected) in [(1.0, 180.0), (0.5, 90.0), (-1.0, -180.0), (0.0, 0.0)] {
                let angles = numbers_over("spin(a, 180)", &held(a, rate, 1));
                assert_eq!(angles[0], 0.0, "it starts at 0");
                assert_close(*angles.last().unwrap(), expected);
            }
        }
    }

    #[test]
    fn spin_stays_where_it_is_at_0_and_goes_on_past_a_turn_both_ways() {
        let steps = [held(1.0, 60, 3), held(0.0, 60, 1), held(-1.0, 60, 6)].concat();
        let angles = numbers_over("spin(a, 180)", &steps);
        assert_close(angles[180], 540.0);
        assert_eq!(angles[180..=241], [angles[180]; 62]);
        assert_close(*angles.last().unwrap(), -540.0);
    }

    #[test]
    fn spin_turns_as_evenly_after_hours_as_at_the_start() {
        let mut steps = held(1.0, 144, 1);
        // WHY: a day in one step, in place of millions of frames.
        steps[0].delta_time = 86_400.0;
        let angles = numbers_over("spin(a, 180)", &steps);
        for pair in angles.windows(2) {
            assert!((pair[1] - pair[0] - 1.25).abs() < 1e-6, "{pair:?}");
        }
    }

    #[test]
    fn spin_in_a_branch_not_taken_stands_still() {
        let step = |fire| Step {
            a: 1.0,
            fire,
            delta_time: 0.5,
        };
        let steps = [true, false, false, true].map(step);
        let angles = numbers_over("fire ? spin(a, 180) : -1", &steps);
        assert_eq!(angles, [90.0, -1.0, -1.0, 180.0]);
    }

    #[test]
    fn spin_works_around_smooth_and_deadzone_and_each_call_has_its_own_angle() {
        let resting = held(0.04, 60, 1);
        let angles = numbers_over("spin(deadzone(a, 0.05), 180)", &resting);
        assert!(angles.iter().all(|&angle| angle == 0.0));
        let full = held(1.0, 60, 1);
        for source in [
            "spin(deadzone(a, 0.05), 180)",
            "spin(smooth(a, 3), 180)",
            "spin(a, 270) - spin(a, 90)",
        ] {
            assert_close(*numbers_over(source, &full).last().unwrap(), 180.0);
        }
    }

    #[test]
    fn deadzone_is_0_within_its_size_and_full_at_full_stick() {
        for (source, expected) in [
            ("deadzone(0.03, 0.05)", 0.0),
            ("deadzone(-0.05, 0.05)", 0.0),
            ("deadzone(0.6, 0.2)", 0.5),
            ("deadzone(-0.6, 0.2)", -0.5),
            ("deadzone(1, 0.05)", 1.0),
            ("deadzone(-1, 0.05)", -1.0),
            ("deadzone(0.3, 0)", 0.3),
            ("deadzone(0.3, -1)", 0.3),
            ("deadzone(1, 1)", 0.0),
            ("deadzone(5, 2)", 0.0),
        ] {
            assert_number(source, expected);
        }
        assert!(number("deadzone(0.050001, 0.05)") < 0.00001, "no step");
    }

    #[test]
    fn pick_gives_the_value_at_a_place_of_any_type_and_evaluates_no_other() {
        assert_number("pick(2, 10, 20, 30)", 20.0);
        assert_number("pick(1, 10, 1 / 0)", 10.0);
        assert_number("pick(2, #FF0000, #00FF00) == #00FF00 ? 1 : 0", 1.0);
        assert_number("pick(1, \"a\" + \"b\", \"c\") == \"ab\" ? 1 : 0", 1.0);
        for nowhere in ["0", "4", "-1", "1.5"] {
            let source = format!("pick({nowhere}, 10, 20, 30)");
            assert_eq!(failure(&source), EvalError::NothingToPick, "{source}");
        }
    }
}
