//! An Engram's numbers that are formulas on the Vizlet's size (D67), worked out for one window.
//! What is drawn and what the nodes show both come from here, so they agree.

use starvizion_model::{Engram, Setting, SettingValue, WindowSize};
use starvizion_starcalc::{EngramFormula, VizletSize};

/// The Vizlet's size as formulas read it.
pub fn vizlet_size(size: WindowSize) -> VizletSize {
    VizletSize {
        width: f64::from(size.width()),
        height: f64::from(size.height()),
    }
}

/// What `formula` gives in a Vizlet of this size.
///
/// # Errors
///
/// What is wrong with it, for the user: it does not compile, or has no number at this size.
pub fn number(formula: &str, size: VizletSize) -> Result<f64, String> {
    let formula = EngramFormula::new(formula).map_err(|error| error.to_string())?;
    formula.number(size).map_err(|error| error.to_string())
}

/// `engram` with plain numbers in place of its formulas, as it is in a Vizlet of this size. One
/// that gives nothing leaves the number the setting had when it was typed.
pub fn at_size(engram: &Engram, size: VizletSize) -> Engram {
    let mut engram = engram.clone();
    for setting in engram.settings_mut() {
        let Some(formula) = setting.formula() else {
            continue;
        };
        let value = number(formula, size).map_or(setting.value(), SettingValue::Number);
        setting
            .set(value)
            .expect("only a number has a formula, and StarCalc gives finite ones");
    }
    engram
}

/// What is wrong with the formulas of `engram` in a Vizlet of this size, each with its setting.
pub fn problems(engram: &Engram, size: VizletSize) -> Vec<String> {
    let problem = |setting: &Setting| {
        let error = number(setting.formula()?, size).err()?;
        Some(format!("{}: {error}", setting.name()))
    };
    engram.settings().iter().filter_map(problem).collect()
}

#[cfg(test)]
mod tests {
    use starvizion_model::{Look, Preset, Rgba};

    use super::*;

    #[test]
    fn a_wrong_formula_leaves_the_number_it_had_and_is_a_problem() {
        let preset = Preset::named("Rectangle").unwrap();
        let mut engram = Engram::new("Frame", preset, Look::solid(Rgba::WHITE));
        let height = engram.setting("Height");
        for (setting, formula) in [("Width", "VizletWidth / 2"), ("Height", "VizletHeigth")] {
            let mut settings = engram.settings_mut().iter_mut();
            let setting = settings.find(|found| found.name() == setting).unwrap();
            setting.set_formula(formula).unwrap();
        }
        let size = vizlet_size(WindowSize::new(300.0, 200.0).unwrap());

        let drawn = at_size(&engram, size);
        assert_eq!(drawn.setting("Width"), Some(SettingValue::Number(150.0)));
        assert_eq!(drawn.setting("Height"), height);
        let problems = problems(&engram, size);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].starts_with("Height: "), "{problems:?}");
        assert!(problems[0].contains("VizletHeigth"), "{problems:?}");
    }
}
