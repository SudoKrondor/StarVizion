//! The formula of an Engram's custom shape: lines of `name = something`, of which `x` and `y` say where
//! the outline is as `t` goes from 0 to 1 (D76). It reads the Engram's own settings,
//! like any of its formulas, and the lines above.

use std::fmt;

use crate::compile::{CompiledExpr, Expect, compile};
use crate::context::{SynapseArea, ValueType};
use crate::engram_formula::EngramSettings;
use crate::error::{CompileError, CompileErrorKind, EvalError, NameError, Span};
use crate::evaluate::{Frame, Halt, Value};
use crate::kept::{Kept, OwnedValue};
use crate::lexer;

/// One line that says something: `name = expression`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShapeLine<'a> {
    /// Which line of the text it is, from 0.
    pub index: usize,
    pub name: &'a str,
    pub expression: &'a str,
}

/// The lines of a shape's formula, blank ones left out; `Err` has the index of one that is not
/// `name = something`.
pub fn shape_lines(source: &str) -> impl Iterator<Item = Result<ShapeLine<'_>, usize>> {
    let lines = source.lines().enumerate();
    lines
        .map(|(index, line)| (index, line.trim()))
        .filter(|(_, line)| !line.is_empty())
        .map(|(index, line)| line_of(index, line).ok_or(index))
}

/// `line`, the one at `index`, taken apart; `None` if it is not `name = something`.
pub(crate) fn line_of(index: usize, line: &str) -> Option<ShapeLine<'_>> {
    let (name, expression) = line.split_once('=')?;
    let name = name.trim_end();
    if !lexer::is_name(name) || expression.starts_with('=') {
        return None;
    }
    Some(ShapeLine {
        index,
        name,
        expression: expression.trim(),
    })
}

/// A custom shape's formula, compiled.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeFormula {
    /// Each with the line it is on. Those that set a setting of the Engram are not here: the setting
    /// has their value.
    lines: Vec<(usize, CompiledExpr)>,
    /// Which of them are `x` and `y`.
    point: [usize; 2],
}

/// Where the outline goes, and what is reused to work it out again without allocating.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outline {
    /// In logical pixels from the shape's own origin.
    pub points: Vec<[f64; 2]>,
    /// What the lines gave for the last point.
    values: Vec<Kept>,
}

/// What is wrong with a shape's formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeError {
    /// The line it is on, from 0; `None` if it is about the whole.
    pub line: Option<usize>,
    pub kind: ShapeErrorKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShapeErrorKind {
    /// Not `name = something`.
    NotALine,
    /// A name that is taken, or that cannot be one.
    Name(NameError),
    Compile(CompileError),
    /// An on/off setting given anything but `true` or `false`.
    NotOnOrOff(String),
    /// There is no line for `x` or `y`, named here.
    Missing(&'static str),
}

/// Why a shape has no outline now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShapeFailure {
    /// The line, from 0.
    pub line: usize,
    pub error: EvalError,
}

impl fmt::Display for ShapeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(line) = self.line {
            write!(f, "line {}: ", line + 1)?;
        }
        match &self.kind {
            ShapeErrorKind::NotALine => write!(f, "write it as `name = something`"),
            ShapeErrorKind::Name(error) => error.fmt(f),
            ShapeErrorKind::Compile(error) => error.fmt(f),
            ShapeErrorKind::NotOnOrOff(name) => {
                write!(f, "`{name}` is on or off: write `true` or `false`")
            }
            ShapeErrorKind::Missing(name) => write!(f, "a line for `{name}` is missing"),
        }
    }
}

impl std::error::Error for ShapeError {}

impl fmt::Display for ShapeFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line + 1, self.error)
    }
}

impl ShapeFormula {
    /// Compiles the lines of `source`. One that names one of `settings` sets it: it is only checked
    /// for being there once, and for `true` or `false` on an on/off one, as its number is an
    /// [`EngramFormula`](crate::EngramFormula) of the Engram.
    ///
    /// # Errors
    ///
    /// The first thing wrong.
    pub fn new(source: &str, settings: &EngramSettings) -> Result<ShapeFormula, ShapeError> {
        let mut context = settings.0.of_shape();
        let mut lines = Vec::new();
        let mut point = [None; 2];
        let mut set = Vec::new();
        for line in shape_lines(source) {
            let at = |index, kind| ShapeError {
                line: Some(index),
                kind,
            };
            let line = line.map_err(|index| at(index, ShapeErrorKind::NotALine))?;
            let wrong = |kind| at(line.index, kind);
            let wrong_name = |error| wrong(ShapeErrorKind::Name(error));
            if let Some((_, value_type)) = settings.0.find(line.name) {
                if set.contains(&line.name) {
                    return Err(wrong_name(NameError::Duplicate(line.name.to_owned())));
                }
                if value_type == ValueType::Boolean && line.on_or_off().is_none() {
                    return Err(wrong(ShapeErrorKind::NotOnOrOff(line.name.to_owned())));
                }
                set.push(line.name);
                continue;
            }
            let axis = ["x", "y"].iter().position(|axis| *axis == line.name);
            let compiled = compile(line.expression, &context, Expect::Any)
                .map_err(|error| wrong(ShapeErrorKind::Compile(error)))?;
            let value_type = compiled.result_type();
            let fits = value_type == ValueType::Number
                || (value_type == ValueType::Boolean && axis.is_none());
            if !fits {
                let kind = CompileErrorKind::ResultType {
                    expected: ValueType::Number,
                    found: value_type,
                };
                let whole = Span::new(0, line.expression.len());
                return Err(wrong(ShapeErrorKind::Compile(CompileError::new(
                    kind, whole,
                ))));
            }
            context
                .add_local(line.name, value_type)
                .map_err(wrong_name)?;
            if let Some(axis) = axis {
                point[axis] = Some(lines.len());
            }
            lines.push((line.index, compiled));
        }
        let missing = |name| ShapeError {
            line: None,
            kind: ShapeErrorKind::Missing(name),
        };
        Ok(ShapeFormula {
            lines,
            point: [point[0].ok_or(missing("x"))?, point[1].ok_or(missing("y"))?],
        })
    }

    /// Works the outline out into `outline`, with the values the settings have now, in `steps` steps of
    /// the same size. A `closed` one leaves out the point at the end of the last step, which is the first again; an
    /// open one has it.
    ///
    /// # Errors
    ///
    /// If a line has no value somewhere on the way, such as a division by zero. `outline` then has
    /// the points before that.
    ///
    /// # Panics
    ///
    /// If `settings` are not those it was compiled with, in the same order.
    pub fn trace(
        &self,
        settings: &[Value<'_>],
        (steps, closed): (u32, bool),
        outline: &mut Outline,
    ) -> Result<(), ShapeFailure> {
        let Outline { points, values } = outline;
        points.clear();
        values.clear();
        values.resize(self.lines.len(), Kept::new(OwnedValue::Number(0.0)));
        let count = if closed { steps } else { steps + 1 };
        for step in 0..count {
            let t = f64::from(step) / f64::from(steps);
            for (at, (line, compiled)) in self.lines.iter().enumerate() {
                let frame = Frame {
                    inputs: settings,
                    locals: &values[..at],
                    engram: &[],
                    // WHY: a line that reads the size or time does not compile.
                    width: 0.0,
                    height: 0.0,
                    area: SynapseArea::NONE,
                    time: 0.0,
                    delta_time: 0.0,
                    sweep_parameter: Some(t),
                    copy: None,
                    pressed: None,
                };
                let value = match compiled.evaluate(&frame, &mut compiled.memory()) {
                    Ok(Value::Number(number)) => OwnedValue::Number(number),
                    Ok(Value::Boolean(on)) => OwnedValue::Boolean(on),
                    Ok(other) => unreachable!("a line gives a number or on/off, not {other:?}"),
                    Err(Halt::Failed(error)) => return Err(ShapeFailure { line: *line, error }),
                    Err(Halt::KeepEngramValue) => unreachable!("only a slot reads `engram`"),
                };
                values[at].value = value;
            }
            points.push(self.point.map(|line| match values[line].value {
                OwnedValue::Number(number) => number,
                _ => unreachable!("x and y are compiled as numbers"),
            }));
        }
        Ok(())
    }
}

impl ShapeLine<'_> {
    /// What an on/off setting is set to by it: only `true` and `false` set one.
    pub fn on_or_off(&self) -> Option<bool> {
        self.expression.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CIRCLE: &str = "a = t * 2 * pi\nx = cos(a) * Size\n\ny = sin(a) * Size";

    fn settings() -> EngramSettings {
        let settings = [("Size", ValueType::Number), ("Closed", ValueType::Boolean)];
        EngramSettings::new(settings).unwrap()
    }

    fn points(source: &str, steps: (u32, bool)) -> Vec<[f64; 2]> {
        let formula = ShapeFormula::new(source, &settings()).unwrap();
        let mut outline = Outline::default();
        let values = [Value::Number(20.0), Value::Boolean(true)];
        formula.trace(&values, steps, &mut outline).unwrap();
        outline.points
    }

    fn message(source: &str) -> String {
        let error = ShapeFormula::new(source, &settings()).unwrap_err();
        error.to_string()
    }

    #[test]
    fn a_circle_has_all_its_points_on_the_circle() {
        let circle = points(CIRCLE, (90, true));
        assert_eq!(circle.len(), 90);
        assert_eq!(circle[0], [20.0, 0.0]);
        for [x, y] in circle {
            assert!((x.hypot(y) - 20.0).abs() < 1e-9);
        }
    }

    #[test]
    fn an_open_outline_has_both_ends_and_a_closed_one_the_first() {
        let line = "x = t\ny = Size";
        let ends =
            |points: Vec<[f64; 2]>| (points.len(), points[0][0], points[points.len() - 1][0]);
        assert_eq!(ends(points(line, (4, false))), (5, 0.0, 1.0));
        assert_eq!(ends(points(line, (4, true))), (4, 0.0, 0.75));
    }

    #[test]
    fn settings_are_the_same_in_every_step() {
        let same = points("x = Size\ny = Size * 5", (10, false));
        assert!(same.iter().all(|point| *point == [20.0, 100.0]));
    }

    #[test]
    fn a_line_reads_those_above_it_and_may_be_on_or_off() {
        let source = "left = t < 0.5\nx = left ? -1 : 1\ny = x * 2";
        assert_eq!(points(source, (2, true)), [[-1.0, -2.0], [1.0, 2.0]]);
    }

    #[test]
    fn lines_that_set_a_setting_are_not_part_of_the_outline() {
        let source = format!("Size = 3\nClosed = false\n{CIRCLE}");
        assert_eq!(
            points(&source, (1, true)),
            [[20.0, 0.0]],
            "the setting's value counts"
        );
    }

    #[test]
    fn what_is_wrong_says_on_which_line() {
        for (source, expected) in [
            ("x = 0", "a line for `y` is missing"),
            ("", "a line for `x` is missing"),
            ("x = 0\n\nhello", "line 3: write it as `name = something`"),
            ("x == 0", "line 1: write it as `name = something`"),
            ("x = 0\nx = 1", "line 2: `x` is already used"),
            ("Size = 1\nSize = 2", "line 2: `Size` is already used"),
            (
                "Closed = 1",
                "line 1: `Closed` is on or off: write `true` or `false`",
            ),
            ("sin = 1", "line 1: `sin` is the name of a function"),
            ("t = 1", "line 1: `t` is a reserved name"),
            ("x =", "line 1: the expression is empty"),
            (
                "x = t > 1",
                "line 1: this must give a number, found a boolean",
            ),
            (
                "a = #FF0000",
                "line 1: this must give a number, found a color",
            ),
        ] {
            assert_eq!(message(source), expected, "{source}");
        }
        assert!(
            message("x = y\ny = 0").starts_with("line 1: `y` is not a setting, a value you added")
        );
        for source in ["x = time", "x = VizletWidth"] {
            assert!(message(source).contains("use a Synapse"), "{source}");
        }
    }

    #[test]
    fn a_step_without_a_number_fails_with_its_line() {
        let formula = ShapeFormula::new("x = 0\ny = 1 / (t - 0.5)", &settings()).unwrap();
        let values = [Value::Number(20.0), Value::Boolean(true)];
        let mut outline = Outline::default();
        let failure = formula.trace(&values, (4, true), &mut outline);
        let expected = ShapeFailure {
            line: 1,
            error: EvalError::DivisionByZero,
        };
        assert_eq!(failure, Err(expected));
        assert_eq!(outline.points.len(), 2);
    }
}
