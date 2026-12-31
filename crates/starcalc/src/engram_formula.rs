//! A formula on one of an Engram's own numbers, such as `Radius * 2`. It reads the Engram's own
//! settings and nothing else (D67, D76, D86), so it gives the same number until one of those changes.

use crate::compile::{CompiledExpr, Expect, compile};
use crate::context::{Context, SynapseArea, ValueType};
use crate::error::{CompileError, EvalError, NameError};
use crate::evaluate::{Frame, Halt, Value};

/// The settings an Engram's formulas may read, in the order their values are given in.
#[derive(Debug, Clone)]
pub struct EngramSettings(pub(crate) Context);

#[derive(Debug, Clone)]
pub struct EngramFormula(CompiledExpr);

impl EngramSettings {
    /// # Errors
    ///
    /// If a name cannot be read in a formula, or is there twice.
    pub fn new<'a>(
        settings: impl IntoIterator<Item = (&'a str, ValueType)>,
    ) -> Result<EngramSettings, NameError> {
        let mut context = Context::engram();
        for (name, value_type) in settings {
            context.add_input(name, value_type)?;
        }
        Ok(EngramSettings(context))
    }
}

impl EngramFormula {
    /// # Errors
    ///
    /// If `source` does not compile, does not give a number, or reads anything but `settings`: an
    /// Engram has no Vizlet's size, no Signals, no time and nothing that remembers.
    pub fn new(source: &str, settings: &EngramSettings) -> Result<EngramFormula, CompileError> {
        let expect = Expect::Type(ValueType::Number);
        compile(source, &settings.0, expect).map(EngramFormula)
    }

    /// Whether it reads the setting at `index`, also in a branch that is not taken.
    pub fn reads(&self, index: usize) -> bool {
        self.0.reads_input(index)
    }

    /// The number it gives with the values the settings have now.
    ///
    /// # Errors
    ///
    /// If it has no number there, such as a division by zero.
    ///
    /// # Panics
    ///
    /// If `settings` are not those it was compiled with, in the same order.
    pub fn number(&self, settings: &[Value<'_>]) -> Result<f64, EvalError> {
        let frame = Frame {
            inputs: settings,
            locals: &[],
            engram: &[],
            // WHY: an Engram's formula that reads the size or time does not compile.
            width: 0.0,
            height: 0.0,
            area: SynapseArea::NONE,
            time: 0.0,
            delta_time: 0.0,
            sweep_parameter: None,
            copy: None,
            pressed: None,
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

    fn formula(source: &str) -> Result<EngramFormula, CompileError> {
        let settings = [
            ("Radius", ValueType::Number),
            ("Closed", ValueType::Boolean),
        ];
        EngramFormula::new(source, &EngramSettings::new(settings).unwrap())
    }

    const VALUES: [Value<'static>; 2] = [Value::Number(20.0), Value::Boolean(true)];

    #[test]
    fn it_does_maths_on_the_engrams_settings() {
        for (source, expected) in [
            ("Radius * 2", 40.0),
            ("Radius > 10 ? 90 : 0", 90.0),
            ("Closed ? Radius : 0", 20.0),
            ("min(Radius, 30) * pi", 20.0 * std::f64::consts::PI),
        ] {
            let compiled = formula(source).unwrap();
            assert_eq!(compiled.number(&VALUES), Ok(expected), "{source}");
        }
    }

    #[test]
    fn it_reads_nothing_else() {
        for (source, name) in [
            ("Axis1", "Axis1"),
            ("radius", "radius"),
            ("VizletWidth", "VizletWidth"),
            ("VizletHeight / 2", "VizletHeight"),
            ("time * 2", "time"),
            ("deltaTime", "deltaTime"),
            ("width", "width"),
            ("t", "t"),
            ("engram", "engram"),
            ("smooth(Radius, 1)", "smooth()"),
            ("rising(true) ? 1 : 0", "rising()"),
            ("spin(Radius, 180)", "spin()"),
        ] {
            let error = formula(source).unwrap_err();
            let expected = CompileErrorKind::NotInEngram(name.to_owned());
            assert_eq!(error.kind(), &expected, "{source}");
        }
        assert!(formula("engram.Width").is_err());
        assert!(formula("Radius > 1").is_err(), "no number");
    }

    #[test]
    fn it_says_to_use_a_synapse_for_what_moves_and_the_vizlets_size() {
        for source in [
            "VizletWidth",
            "time",
            "smooth(Radius, 1)",
            "rising(Closed) ? 1 : 0",
            "spin(Radius, 180)",
        ] {
            let message = formula(source).unwrap_err().to_string();
            assert!(message.contains("use a Synapse"), "{message}");
        }
    }

    #[test]
    fn it_knows_which_settings_it_reads() {
        let compiled = formula("2 > 0 ? 1 : max(1, -Radius)").unwrap();
        assert!(compiled.reads(0) && !compiled.reads(1));
    }

    #[test]
    fn settings_it_has_no_number_for_are_an_error() {
        let compiled = formula("1 / (Radius - 20)").unwrap();
        assert_eq!(compiled.number(&VALUES), Err(EvalError::DivisionByZero));
    }
}
