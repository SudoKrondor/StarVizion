//! A formula on one of an Engram's own numbers, such as `VizletHeight / 2`. It reads the Vizlet's
//! size and nothing else (D67), so it gives the same number until the Vizlet is resized.

use crate::compile::{CompiledExpr, Expect, compile};
use crate::context::{Context, ValueType, VizletSize};
use crate::error::{CompileError, EvalError};
use crate::evaluate::{Frame, Halt, Value};

#[derive(Debug, Clone)]
pub struct EngramFormula(CompiledExpr);

impl EngramFormula {
    /// # Errors
    ///
    /// If `source` does not compile, does not give a number, or reads anything but the Vizlet's
    /// size: an Engram has no Signals, no time and nothing that remembers.
    pub fn new(source: &str) -> Result<EngramFormula, CompileError> {
        let expect = Expect::Type(ValueType::Number);
        compile(source, &Context::engram(), expect).map(EngramFormula)
    }

    /// The number it gives in a Vizlet of this size.
    ///
    /// # Errors
    ///
    /// If it has no number there, such as a division by zero.
    pub fn number(&self, size: VizletSize) -> Result<f64, EvalError> {
        let frame = Frame {
            inputs: &[],
            locals: &[],
            engram: &[],
            width: size.width,
            height: size.height,
            time: 0.0,
            delta_time: 0.0,
            sweep_parameter: None,
        };
        match self.0.evaluate(&frame, &mut self.0.memory()) {
            Ok(Value::Number(number)) => Ok(number),
            Ok(other) => unreachable!("compiled to give a number, not {other:?}"),
            Err(Halt::Failed(error)) => Err(error),
            Err(Halt::KeepEngramValue) => unreachable!("only a slot reads `engram`"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::CompileErrorKind;

    const SIZE: VizletSize = VizletSize {
        width: 300.0,
        height: 200.0,
    };

    #[test]
    fn it_does_maths_on_the_vizlets_size() {
        for (source, expected) in [
            ("VizletWidth", 300.0),
            ("VizletHeight / 2", 100.0),
            ("VizletWidth > VizletHeight ? 90 : 0", 90.0),
            (
                "min(VizletWidth, VizletHeight) * pi",
                200.0 * std::f64::consts::PI,
            ),
        ] {
            let formula = EngramFormula::new(source).unwrap();
            assert_eq!(formula.number(SIZE), Ok(expected), "{source}");
        }
    }

    #[test]
    fn it_reads_nothing_else() {
        for (source, name) in [
            ("Axis1", "Axis1"),
            ("time * 2", "time"),
            ("deltaTime", "deltaTime"),
            ("width", "width"),
            ("t", "t"),
            ("engram", "engram"),
            ("smooth(VizletWidth, 1)", "smooth()"),
            ("rising(true) ? 1 : 0", "rising()"),
        ] {
            let error = EngramFormula::new(source).unwrap_err();
            let expected = CompileErrorKind::NotInEngram(name.to_owned());
            assert_eq!(error.kind(), &expected, "{source}");
        }
        assert!(EngramFormula::new("engram.Width").is_err());
        assert!(EngramFormula::new("VizletWidth > 1").is_err(), "no number");
    }

    #[test]
    fn a_size_it_has_no_number_for_is_an_error() {
        let formula = EngramFormula::new("1 / (VizletWidth - 300)").unwrap();
        assert_eq!(formula.number(SIZE), Err(EvalError::DivisionByZero));
    }
}
