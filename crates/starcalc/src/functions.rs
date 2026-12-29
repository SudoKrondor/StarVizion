//! StarCalc's built-in functions: their names, how many arguments each takes and what each returns,
//! from the design doc's Functions and evaluation, Helper Functions, Color Values and Text Values.

use std::fmt;

use crate::context::ValueType;

/// A built-in function, resolved from its name when an expression is compiled. `lerp` resolves to
/// one of two functions, by the type of its first two arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Function {
    Sin,
    Cos,
    Tan,
    Abs,
    Round,
    Floor,
    Ceiling,
    Sqrt,
    Ln,
    Log10,
    Exp,
    Sign,
    Deg,
    Rad,
    Atan2,
    Length,
    Min,
    Max,
    Clamp,
    Map,
    LerpNumber,
    LerpColor,
    Format,
    Rgba,
    Dark,
    WalkX,
    WalkY,
    Spread,
    Deadzone,
}

/// How many arguments a function takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arity {
    Exactly(usize),
    AtLeast(usize),
    /// How far along, then an X and a Y for each of two or more points.
    AlongPoints,
}

impl Arity {
    fn accepts(self, count: usize) -> bool {
        match self {
            Self::Exactly(n) => count == n,
            Self::AtLeast(n) => count >= n,
            Self::AlongPoints => count >= 5 && !count.is_multiple_of(2),
        }
    }
}

impl fmt::Display for Arity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Exactly(1) => write!(f, "1 argument"),
            Self::Exactly(n) => write!(f, "{n} arguments"),
            Self::AtLeast(n) => write!(f, "{n} or more arguments"),
            Self::AlongPoints => write!(f, "`t`, then an X and a Y for each of 2 or more points"),
        }
    }
}

/// What a function's arguments must be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Signature {
    /// Every argument is a number; the function returns `result`.
    Numbers {
        function: Function,
        result: ValueType,
    },
    /// `lerp(a, b, factor)`: `a` and `b` are two numbers or two colors, `factor` a number.
    Lerp,
    /// `smooth(value, speed)`: two numbers, returning a number. It remembers its last output.
    Smooth,
    /// `rising(onoff)`: a boolean, returning a boolean. It remembers its value last time.
    Rising,
    /// `spin(value, speed)`: two numbers, returning a number. It remembers the angle it reached.
    Spin,
    /// `dark(colour, amount)`: a color and a number, returning a color.
    Dark,
    /// `pick(which, first, second, ...)`: a number, then values of one type, returning one of them.
    Pick,
}

/// A built-in function as an expression names it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Builtin {
    pub(crate) name: &'static str,
    pub(crate) arity: Arity,
    pub(crate) signature: Signature,
}

impl Builtin {
    pub(crate) fn accepts(&self, count: usize) -> bool {
        self.arity.accepts(count)
    }
}

/// The built-in function with this name, if there is one.
pub(crate) fn find(name: &str) -> Option<&'static Builtin> {
    BUILTINS.iter().find(|builtin| builtin.name == name)
}

/// The functions an Engram's formulas may call, by name, with how many arguments each takes: those
/// that give a number from numbers and remember nothing (D76). `lerp` and `pick` are among them, for
/// numbers.
pub fn number_functions() -> impl Iterator<Item = (&'static str, Arity)> {
    BUILTINS
        .iter()
        .filter(|builtin| {
            matches!(
                builtin.signature,
                Signature::Numbers {
                    result: ValueType::Number,
                    ..
                } | Signature::Lerp
                    | Signature::Pick
            )
        })
        .map(|builtin| (builtin.name, builtin.arity))
}

/// Every built-in function, by name, with how many arguments it takes: what a Synapse's formulas may
/// call.
pub fn functions() -> impl Iterator<Item = (&'static str, Arity)> {
    BUILTINS.iter().map(|builtin| (builtin.name, builtin.arity))
}

/// Whether `name` is the name of a built-in function, so no input or local may take it.
pub(crate) fn is_function_name(name: &str) -> bool {
    find(name).is_some()
}

const fn numbers(name: &'static str, arity: Arity, function: Function) -> Builtin {
    returning(name, arity, function, ValueType::Number)
}

const fn returning(
    name: &'static str,
    arity: Arity,
    function: Function,
    result: ValueType,
) -> Builtin {
    Builtin {
        name,
        arity,
        signature: Signature::Numbers { function, result },
    }
}

const ONE: Arity = Arity::Exactly(1);

const BUILTINS: &[Builtin] = &[
    numbers("sin", ONE, Function::Sin),
    numbers("cos", ONE, Function::Cos),
    numbers("tan", ONE, Function::Tan),
    numbers("abs", ONE, Function::Abs),
    numbers("round", ONE, Function::Round),
    numbers("floor", ONE, Function::Floor),
    numbers("ceiling", ONE, Function::Ceiling),
    numbers("sqrt", ONE, Function::Sqrt),
    numbers("ln", ONE, Function::Ln),
    numbers("log10", ONE, Function::Log10),
    numbers("exp", ONE, Function::Exp),
    numbers("sign", ONE, Function::Sign),
    numbers("deg", ONE, Function::Deg),
    numbers("rad", ONE, Function::Rad),
    numbers("atan2", Arity::Exactly(2), Function::Atan2),
    numbers("length", Arity::Exactly(2), Function::Length),
    numbers("min", Arity::AtLeast(2), Function::Min),
    numbers("max", Arity::AtLeast(2), Function::Max),
    numbers("clamp", Arity::Exactly(3), Function::Clamp),
    numbers("map", Arity::Exactly(5), Function::Map),
    numbers("walkx", Arity::AlongPoints, Function::WalkX),
    numbers("walky", Arity::AlongPoints, Function::WalkY),
    numbers("spread", Arity::Exactly(3), Function::Spread),
    numbers("deadzone", Arity::Exactly(2), Function::Deadzone),
    Builtin {
        name: "smooth",
        arity: Arity::Exactly(2),
        signature: Signature::Smooth,
    },
    Builtin {
        name: "rising",
        arity: ONE,
        signature: Signature::Rising,
    },
    Builtin {
        name: "spin",
        arity: Arity::Exactly(2),
        signature: Signature::Spin,
    },
    returning(
        "format",
        Arity::Exactly(2),
        Function::Format,
        ValueType::Text,
    ),
    returning("rgba", Arity::Exactly(4), Function::Rgba, ValueType::Color),
    Builtin {
        name: "lerp",
        arity: Arity::Exactly(3),
        signature: Signature::Lerp,
    },
    Builtin {
        name: "dark",
        arity: Arity::Exactly(2),
        signature: Signature::Dark,
    },
    Builtin {
        name: "pick",
        arity: Arity::AtLeast(2),
        signature: Signature::Pick,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_engram_is_offered_the_functions_that_give_numbers_and_remember_nothing() {
        let names: Vec<&str> = number_functions().map(|(name, _)| name).collect();
        for offered in [
            "sin", "atan2", "walkx", "lerp", "clamp", "spread", "deadzone", "pick",
        ] {
            assert!(names.contains(&offered), "{offered}");
        }
        for left_out in ["smooth", "rising", "spin", "format", "rgba", "dark"] {
            assert!(!names.contains(&left_out), "{left_out}");
        }
    }

    #[test]
    fn a_synapse_is_offered_every_function() {
        let names: Vec<&str> = functions().map(|(name, _)| name).collect();
        assert_eq!(names.len(), BUILTINS.len());
        assert!(names.contains(&"smooth"));
    }
}
