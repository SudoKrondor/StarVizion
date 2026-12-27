//! An Engram's numbers that are formulas on its own settings (D67, D76), worked out. What is drawn and what the nodes show both come from here, so they agree.

use starvizion_model::{Engram, SettingValue, Size};
use starvizion_starcalc::{EngramFormula, EngramSettings, EvalError, NameError, Value, ValueType};

use crate::custom_shape;

/// The settings of `engram` as its formulas read them.
///
/// # Errors
///
/// If one has a name that means something else in StarCalc: a value added to a custom shape before
/// StarCalc had a function of that name.
pub fn readable(engram: &Engram) -> Result<EngramSettings, NameError> {
    let types = engram.settings().iter().map(|setting| {
        let value_type = match setting.value() {
            SettingValue::Number(_) => ValueType::Number,
            SettingValue::OnOff(_) => ValueType::Boolean,
        };
        (setting.name(), value_type)
    });
    EngramSettings::new(types)
}

/// The values of the settings of `engram` now, in the order of [`readable`].
pub fn setting_values(engram: &Engram) -> impl Iterator<Item = Value<'static>> {
    let settings = engram.settings().iter();
    settings.map(|setting| match setting.value() {
        SettingValue::Number(number) => Value::Number(number),
        SettingValue::OnOff(on) => Value::Boolean(on),
    })
}

/// Gives the number called `name` a formula, and what it gives to fall back on; a wrong one leaves `shown`, the number there was.
pub fn set_formula(engram: &mut Engram, (name, formula): (&str, &str), shown: f64) {
    engram.set_number(name, shown);
    engram.set_formula(name, formula);
    if let Some(number) = resolved(engram).number(name) {
        engram.set_result(name, number.value);
    }
}

/// The formulas of one Engram, compiled once and worked out again whenever its settings change.
#[derive(Debug, Default)]
pub struct EngramFormulas {
    /// Those that can be worked out, each after the settings it reads.
    formulas: Vec<Compiled>,
    /// Those that cannot, by the number they are on, with why.
    wrong: Vec<(String, String)>,
    /// The settings' values while the formulas are worked out, kept so nothing is allocated.
    values: Vec<Value<'static>>,
    /// The size that follows the other's formula (D87). Whatever is wrong with that is said once, on the
    /// one it was typed on.
    follower: Option<Size>,
}

#[derive(Debug)]
struct Compiled {
    /// The number it is on: `Width`, `P5X`.
    name: String,
    /// Which of the settings that is; `None` for a coordinate, which no formula reads.
    setting: Option<usize>,
    formula: EngramFormula,
    /// Why it had no number when it was last worked out.
    failure: Option<EvalError>,
}

impl EngramFormulas {
    pub fn new(engram: &Engram) -> EngramFormulas {
        let sources = engram.formulas();
        if sources.is_empty() {
            return EngramFormulas::default();
        }
        let settings = engram.settings();
        let readable = match readable(engram) {
            Ok(readable) => readable,
            Err(error) => {
                let sources = sources.into_iter();
                return EngramFormulas {
                    wrong: sources.map(|(name, _)| (name, error.to_string())).collect(),
                    follower: engram.follower(),
                    ..EngramFormulas::default()
                };
            }
        };
        let (mut compiled, mut wrong) = (Vec::new(), Vec::new());
        for (name, source) in sources {
            match EngramFormula::new(source, &readable) {
                Ok(formula) => compiled.push(Compiled {
                    setting: settings.iter().position(|setting| setting.name() == name),
                    name,
                    formula,
                    failure: None,
                }),
                Err(error) => wrong.push((name, error.to_string())),
            }
        }
        let (formulas, circles) = in_order(compiled);
        wrong.extend(circles);
        EngramFormulas {
            formulas,
            wrong,
            values: Vec::new(),
            follower: engram.follower(),
        }
    }

    /// Whether the formula of the number called `name` cannot be worked out, whatever the settings are.
    pub fn is_wrong(&self, name: &str) -> bool {
        self.wrong.iter().any(|(on, _)| on == name)
    }

    /// Whether the formula on the setting called `name` of `engram`, whose formulas these are, reads the
    /// setting called `other`, itself or through others.
    pub fn reads(&self, engram: &Engram, name: &str, other: &str) -> bool {
        let mut settings = engram.settings().iter();
        let Some(other) = settings.position(|setting| setting.name() == other) else {
            return false;
        };
        // WHY: each comes after those it reads, so going back from `name` meets every one of them.
        let mut read = vec![name];
        for compiled in self.formulas.iter().rev() {
            if !read.contains(&compiled.name.as_str()) {
                continue;
            }
            if compiled.formula.reads(other) {
                return true;
            }
            let settings = engram.settings().iter().enumerate();
            let its = settings.filter(|(index, _)| compiled.formula.reads(*index));
            read.extend(its.map(|(_, setting)| setting.name()));
        }
        false
    }

    /// Works out the numbers of `engram` that still have their formula, from its settings as they
    /// are now: a Synapse that drives a number takes its formula off. One that gives nothing gets
    /// the number it has in `resting`. Returns whether any changed.
    pub fn work_out(&mut self, engram: &mut Engram, resting: &Engram) -> bool {
        if self.formulas.is_empty() {
            return false;
        }
        self.values.clear();
        self.values.extend(setting_values(engram));
        let mut changed = false;
        for compiled in &mut self.formulas {
            compiled.failure = None;
            let has_formula = |number: &starvizion_model::EngramNumber| number.formula.is_some();
            if engram.number(&compiled.name).filter(has_formula).is_none() {
                continue;
            }
            let result = compiled.formula.number(&self.values);
            compiled.failure = result.err();
            let number = result
                .ok()
                .or_else(|| Some(resting.number(&compiled.name)?.value));
            let Some(number) = number else {
                continue;
            };
            changed |= engram.set_result(&compiled.name, number);
            if let Some(setting) = compiled.setting {
                self.values[setting] = Value::Number(number);
            }
        }
        changed
    }

    /// What is wrong with the formulas, by the number each is on: those that cannot be worked out,
    /// then those that had no number the last time.
    pub fn errors(&self) -> impl Iterator<Item = (&str, String)> {
        let wrong = self.wrong.iter();
        let wrong = wrong.map(|(name, error)| (name.as_str(), error.clone()));
        wrong
            .filter(|(name, _)| !self.follows(name))
            .chain(self.failures())
    }

    /// The formulas that had no number the last time, by the number each is on.
    pub fn failures(&self) -> impl Iterator<Item = (&str, String)> {
        let formulas = self.formulas.iter();
        formulas
            .filter_map(|compiled| Some((compiled.name.as_str(), compiled.failure?.to_string())))
            .filter(|(name, _)| !self.follows(name))
    }

    fn follows(&self, name: &str) -> bool {
        self.follower.is_some_and(|size| size.name() == name)
    }
}

/// `formulas` with each after the settings it reads, and those that read each other in a circle,
/// with the circle.
fn in_order(mut formulas: Vec<Compiled>) -> (Vec<Compiled>, Vec<(String, String)>) {
    let circles: Vec<Option<String>> = (0..formulas.len())
        .map(|at| circle(&formulas, at))
        .collect();
    let mut wrong = Vec::new();
    let mut circles = circles.into_iter();
    formulas.retain(|compiled| match circles.next().flatten() {
        Some(circle) => {
            wrong.push((compiled.name.clone(), circle));
            false
        }
        None => true,
    });
    let mut ordered = Vec::with_capacity(formulas.len());
    while !formulas.is_empty() {
        let ready = (formulas.iter())
            .position(|compiled| !formulas.iter().any(|other| reads(compiled, other)))
            .expect("the circles were taken out, so one reads none of the others");
        ordered.push(formulas.remove(ready));
    }
    (ordered, wrong)
}

fn reads(formula: &Compiled, other: &Compiled) -> bool {
    let setting = other.setting;
    setting.is_some_and(|setting| formula.formula.reads(setting))
}

/// What to say if the formula at `start` reads its own result, itself or through others.
fn circle(formulas: &[Compiled], start: usize) -> Option<String> {
    if reads(&formulas[start], &formulas[start]) {
        return Some(format!("{} uses itself", formulas[start].name));
    }
    let mut from: Vec<Option<usize>> = vec![None; formulas.len()];
    let mut to_visit = vec![start];
    while let Some(at) = to_visit.pop() {
        for next in 0..formulas.len() {
            if from[next].is_some() || !reads(&formulas[at], &formulas[next]) {
                continue;
            }
            from[next] = Some(at);
            to_visit.push(next);
        }
    }
    let mut names = vec![formulas[start].name.as_str()];
    let mut at = from[start]?;
    while at != start {
        names.push(&formulas[at].name);
        at = from[at].expect("every one visited was reached from another");
    }
    names.push(&formulas[start].name);
    names.reverse();
    let path = names.join(" ➡ ");
    Some(format!("{path}: these settings use each other in a circle"))
}

/// An Engram with its formulas worked out, and what is wrong with them.
#[derive(Debug)]
pub struct WorkedOut {
    pub engram: Engram,
    formulas: EngramFormulas,
}

impl WorkedOut {
    /// What is wrong with the formula of the number called `name`.
    pub fn error(&self, name: &str) -> Option<String> {
        let mut errors = self.formulas.errors();
        errors.find(|(on, _)| *on == name).map(|(_, error)| error)
    }
}

/// `engram` as it is drawn: each number with a formula is what that gives. One
/// that gives nothing keeps the number it had when it was typed.
pub fn worked_out(engram: &Engram) -> WorkedOut {
    let mut formulas = EngramFormulas::new(engram);
    let mut worked_out = engram.clone();
    formulas.work_out(&mut worked_out, engram);
    WorkedOut {
        engram: worked_out,
        formulas,
    }
}

/// The Engram of [`worked_out`] alone.
pub fn resolved(engram: &Engram) -> Engram {
    worked_out(engram).engram
}

/// What is wrong with the formulas of `engram`, each with its number, and
/// with that of a custom shape.
pub fn problems(engram: &Engram) -> Vec<String> {
    let now = worked_out(engram);
    let problem = |(name, error): (&str, String)| format!("{name}: {error}");
    let on_numbers = now.formulas.errors().map(problem);
    on_numbers
        .chain(custom_shape::problem(&now.engram))
        .collect()
}

#[cfg(test)]
mod tests {
    use starvizion_model::{Look, PRESETS, Preset, Rgba};

    use super::*;

    fn engram(preset: &str, formulas: &[(&str, &str)]) -> Engram {
        let preset = Preset::named(preset).unwrap();
        let mut engram = Engram::new("Frame", preset, Look::solid(Rgba::WHITE));
        for (name, formula) in formulas {
            engram.set_formula(name, formula);
        }
        engram
    }

    fn number(engram: &Engram, name: &str) -> f64 {
        engram.number(name).unwrap().value
    }

    #[test]
    fn a_wrong_formula_leaves_the_number_it_had_and_is_a_problem() {
        let formulas = [("Width", "CornerRadius * 2"), ("Height", "VizletHeight")];
        let engram = engram("Rectangle", &formulas);

        let drawn = resolved(&engram);
        let corner = number(&engram, "CornerRadius");
        assert_eq!(number(&drawn, "Width"), corner * 2.0);
        assert_eq!(number(&drawn, "Height"), number(&engram, "Height"));
        let problems = problems(&engram);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].starts_with("Height: "), "{problems:?}");
        assert!(problems[0].contains("use a Synapse"), "{problems:?}");
    }

    #[test]
    fn a_setting_does_maths_on_others_whatever_their_order() {
        let formulas = [
            ("Width", "Height * 2"),
            ("Height", "CornerRadius + 1"),
            ("CornerRadius", "RoundedCorners ? 9 : 4"),
        ];
        let engram = engram("Rectangle", &formulas);
        let drawn = resolved(&engram);
        assert_eq!(number(&drawn, "Width"), 10.0);
        assert!(problems(&engram).is_empty());
    }

    #[test]
    fn settings_that_use_each_other_are_a_problem_each_and_what_reads_them_is_not() {
        let formulas = [
            ("OuterRadius", "InnerRadius * 2"),
            ("InnerRadius", "OuterRadius / 2"),
            ("StartAngle", "OuterRadius + 1"),
            ("PointCount", "PointCount + 1"),
        ];
        let engram = engram("Star", &formulas);
        assert_eq!(
            problems(&engram),
            [
                "PointCount: PointCount uses itself",
                "OuterRadius: OuterRadius ➡ InnerRadius ➡ OuterRadius: these settings use each \
                 other in a circle",
                "InnerRadius: InnerRadius ➡ OuterRadius ➡ InnerRadius: these settings use each \
                 other in a circle",
            ]
        );
        let drawn = resolved(&engram);
        let outer = number(&engram, "OuterRadius");
        assert_eq!(number(&drawn, "OuterRadius"), outer);
        assert_eq!(number(&drawn, "StartAngle"), outer + 1.0);
    }

    #[test]
    fn a_line_stands_or_lies_with_a_choice_on_a_setting() {
        let formulas = [
            ("EndX", "BendAmount > 0 ? 150 : 0"),
            ("EndY", "BendAmount > 0 ? 0 : 150"),
        ];
        let mut line = engram("Line", &formulas);
        let end = |line: &Engram| {
            let drawn = resolved(line);
            (number(&drawn, "EndX"), number(&drawn, "EndY"))
        };
        assert_eq!(end(&line), (0.0, 150.0));
        line.set_number("BendAmount", 20.0);
        assert_eq!(end(&line), (150.0, 0.0));
    }

    #[test]
    fn a_point_reads_settings_and_not_other_points() {
        let formulas = [("P1X", "-Thickness * 5"), ("P2X", "P1X + 1")];
        let path = engram("Path", &formulas);
        let drawn = resolved(&path);
        assert_eq!(number(&drawn, "P1X"), -10.0);
        let problems = problems(&path);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].starts_with("P2X: "), "{problems:?}");
    }

    #[test]
    fn every_number_of_every_preset_takes_a_formula() {
        for preset in PRESETS {
            let mut engram = Engram::new(preset.name(), preset, Look::solid(Rgba::WHITE));
            let settings = engram.settings().iter();
            let names: Vec<String> = settings.map(|setting| setting.name().to_owned()).collect();
            for name in names {
                engram.set_formula(&name, "3 * 10");
            }
            for point in 0..engram.points().len() {
                let name = engram.point_name(point);
                engram.set_formula(&format!("{name}X"), "3 * 10");
            }
            assert!(problems(&engram).is_empty(), "{}", preset.name());
            let drawn = resolved(&engram);
            for (name, _) in engram.formulas() {
                assert_eq!(number(&drawn, &name), 30.0, "{} {name}", preset.name());
            }
        }
    }
}
