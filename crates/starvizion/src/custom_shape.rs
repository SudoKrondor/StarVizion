//! The formulas behind shapes (Refactor 22b, D76): what a custom shape draws, how the lines of its
//! formula that set a setting and the setting's box stay the same value, and the formula of each
//! shape that has one, which is only shown.

use std::sync::Arc;

use starvizion_model::{Engram, SettingValue, Shape};
use starvizion_starcalc::{Outline, ShapeFailure, ShapeFormula, ShapeLine, Value, shape_lines};

use crate::engram_starcalc::{self, SizeLine};
use crate::{engram_formulas, size_lock};

/// The most steps an outline is drawn in.
// WHY: filling takes four times as long for twice the points. 1000 cost 1 to 2 ms on Krondor's computer and
// 2000 over 4 ms, more than half a frame at 144 Hz (Refactor 22b).
pub const MOST_STEPS: u32 = 1000;
/// The fewest: a triangle.
pub const FEWEST_STEPS: u32 = 3;

/// What a problem with a custom shape's formula starts with: the section it is typed in.
const SECTION: &str = "STARCALC";

/// A custom shape on its way to a window: its formula, compiled once, and where its outline goes with
/// the settings as they are now.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomShape {
    formula: Arc<ShapeFormula>,
    /// The points with the settings as stored, drawn where the formula has none for what a Signal
    /// gives. Empty if it has none then either.
    resting: Arc<Vec<[f64; 2]>>,
    outline: Outline,
    failure: Option<ShapeFailure>,
}

impl CustomShape {
    /// That of `engram`, whose own numbers are worked out; `None` for another shape, and for a formula
    /// that does not compile, which draws nothing.
    pub fn of(engram: &Engram) -> Option<CustomShape> {
        let formula = compiled(engram)?.ok()?;
        let mut shape = CustomShape {
            formula: Arc::new(formula),
            resting: Arc::default(),
            outline: Outline::default(),
            failure: None,
        };
        shape.trace(engram);
        shape.resting = Arc::new(shape.outline.points.clone());
        Some(shape)
    }

    /// Works the outline out again, with the settings `engram` has now.
    pub fn trace(&mut self, engram: &Engram) {
        let values: Vec<Value<'_>> = engram_formulas::setting_values(engram).collect();
        let on_the_way = (steps(engram), is_closed(engram));
        let traced = self.formula.trace(&values, on_the_way, &mut self.outline);
        self.failure = traced.err();
        if self.failure.is_some() {
            self.outline.points.clone_from(&self.resting);
        }
    }

    /// Where the outline goes, in logical pixels.
    pub fn points(&self) -> &[[f64; 2]] {
        &self.outline.points
    }

    /// Why the formula has no outline now, as Problems lists it.
    pub fn failure(&self) -> Option<String> {
        Some(format!("{SECTION}: {}", self.failure?))
    }
}

/// The formula of a custom shape, or the first thing wrong with it; `None` for another shape.
fn compiled(engram: &Engram) -> Option<Result<ShapeFormula, String>> {
    let source = drawing_lines(engram, engram.custom_formula()?);
    let settings = match engram_formulas::readable(engram) {
        Ok(settings) => settings,
        Err(error) => return Some(Err(error.to_string())),
    };
    Some(ShapeFormula::new(&source, &settings).map_err(|error| error.to_string()))
}

/// `formula` with each line that sets a property other than a setting, such as `Colour = #FF0000`,
/// left blank, so the lines keep their numbers. Those lines set the look, not the drawing
/// (Refactor 23b).
fn drawing_lines(engram: &Engram, formula: &str) -> String {
    let sets_look = |line: &str| {
        let name = line.split_once('=').map(|(name, _)| name.trim());
        name.is_some_and(|name| engram.has_property(name) && engram.setting(name).is_none())
    };
    let lines = formula
        .split('\n')
        .map(|line| if sets_look(line) { "" } else { line });
    lines.collect::<Vec<_>>().join("\n")
}

/// What is wrong with the formula of a custom shape. The numbers of `engram` are worked out.
pub fn error(engram: &Engram) -> Option<String> {
    if let Err(error) = compiled(engram)? {
        return Some(error);
    }
    let failure = CustomShape::of(engram)?.failure?;
    Some(failure.to_string())
}

/// The same as [`error`], as Problems lists it.
pub fn problem(engram: &Engram) -> Option<String> {
    Some(format!("{SECTION}: {}", error(engram)?))
}

fn steps(engram: &Engram) -> u32 {
    let Some(SettingValue::Number(steps)) = engram.setting("Steps") else {
        return FEWEST_STEPS;
    };
    let within = steps
        .round()
        .clamp(f64::from(FEWEST_STEPS), f64::from(MOST_STEPS));
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a whole number from FEWEST_STEPS to MOST_STEPS"
    )]
    let steps = within as u32;
    steps
}

/// Whether the outline of a custom shape goes back to its start, so it can be filled.
pub fn is_closed(engram: &Engram) -> bool {
    engram.setting("Closed") == Some(SettingValue::OnOff(true))
}

/// Changes the formula of a custom shape to `typed`. A line in it that names a setting, such as
/// `Size = 40`, sets that setting, to a number or to a formula, as typing in its box does. While Width
/// and Height are locked, only the line that was changed sets a size, and the other's line follows it; one
/// of a size that follows the other's formula goes back to what it is (D87).
pub fn type_formula(engram: &mut Engram, typed: &str) {
    let before = engram.clone();
    let mut refused = Vec::new();
    for line in shape_lines(typed).flatten() {
        let mut settings = engram.settings().iter();
        let Some(setting) = settings.find(|setting| setting.name() == line.name) else {
            continue;
        };
        // WHY: while a line is being typed there is nothing after its `=` yet.
        if line.expression.is_empty()
            || line.expression == engram_starcalc::setting_written(setting)
        {
            continue;
        }
        match engram_starcalc::size_line(&before, line.name, line.expression) {
            SizeLine::Untouched => {}
            SizeLine::Refused(_) => refused.push(line.name),
            SizeLine::Sets => set_from_line(engram, line),
        }
    }
    size_lock::settle(engram);
    let mut formula = engram_starcalc::with_sizes(engram, &before, typed);
    for name in refused {
        formula = with_line_of(engram, name, &formula);
    }
    engram.set_custom_formula(&formula);
}

/// `formula` with the lines that set the property called `name` saying what it is.
fn with_line_of(engram: &Engram, name: &str, formula: &str) -> String {
    let lines = formula.split('\n').map(|line| {
        let names = line
            .split_once('=')
            .is_some_and(|(on, _)| on.trim() == name);
        match engram_starcalc::written(engram, name).filter(|_| names) {
            Some(now) => format!("{name} = {now}"),
            None => line.to_owned(),
        }
    });
    lines.collect::<Vec<_>>().join("\n")
}

fn set_from_line(engram: &mut Engram, line: ShapeLine) {
    if let Some(number) = engram.number(line.name) {
        let shown = number.value;
        match line.expression.parse::<f64>() {
            Ok(number) if number.is_finite() => {
                size_lock::set_number(engram, line.name, number);
            }
            _ => size_lock::set_formula(engram, (line.name, line.expression), shown),
        }
        return;
    }
    let Some(on) = line.on_or_off() else {
        return;
    };
    let mut settings = engram.settings_mut().iter_mut();
    if let Some(setting) = settings.find(|setting| setting.name() == line.name)
        && let Err(error) = setting.set(SettingValue::OnOff(on))
    {
        tracing::warn!("{error}; the setting keeps its value");
    }
}

/// Writes every property that is not as in `before`, a setting or one of the look, into the line of
/// the formula that sets it, if there is one, so the text says what the property's box does.
pub fn follow_boxes(engram: &mut Engram, before: &Engram) {
    let Some(formula) = engram.custom_formula() else {
        return;
    };
    let set: Vec<(usize, String)> = formula
        .split('\n')
        .enumerate()
        .filter_map(|(index, line)| {
            let name = line.split_once('=')?.0.trim();
            let now = engram_starcalc::written(engram, name)?;
            let changed = engram_starcalc::written(before, name).as_ref() != Some(&now);
            changed.then(|| (index, format!("{name} = {now}")))
        })
        .collect();
    if set.is_empty() {
        return;
    }
    let mut lines: Vec<&str> = formula.split('\n').collect();
    for (index, line) in &set {
        lines[*index] = line;
    }
    let formula = lines.join("\n");
    engram.set_custom_formula(&formula);
}

/// Adds a value called `name` to a custom shape.
///
/// # Errors
///
/// What to say if `name` cannot be one.
pub fn add_value(engram: &mut Engram, name: &str) -> Result<(), String> {
    let formula = engram.custom_formula().unwrap_or_default();
    // WHY: that line would set the value from then on, and what it says would be lost.
    if shape_lines(formula).flatten().any(|line| line.name == name) {
        return Err(format!("the formula already has a line for `{name}`"));
    }
    let mut with = engram.clone();
    with.add_value(name).map_err(|error| error.to_string())?;
    // WHY: only StarCalc knows its own words, such as `sin` and `time`.
    engram_formulas::readable(&with).map_err(|error| error.to_string())?;
    *engram = with;
    Ok(())
}

/// The formula a shape is drawn by, in lines of StarCalc: as typed for a custom shape, and the same
/// shape as the built-in drawing for a preset. `None` for a shape without one.
pub fn formula(shape: &Shape) -> Option<&str> {
    match shape {
        Shape::Custom(custom) => Some(&custom.formula),
        _ => preset_formula(shape),
    }
}

/// The formula of a preset's shape, the same shape as its built-in drawing; `None` for a custom
/// shape and for a shape without one.
pub fn preset_formula(shape: &Shape) -> Option<&'static str> {
    Some(match shape {
        Shape::Ellipse => {
            "x = cos(t * 2 * pi) * Width / 2
y = sin(t * 2 * pi) * Height / 2"
        }
        Shape::Rectangle => {
            "w = Width / 2
h = Height / 2
x = walkx(t, -w, -h, w, -h, w, h, -w, h)
y = walky(t, -w, -h, w, -h, w, h, -w, h)"
        }
        Shape::Triangle => {
            "w = Width / 2
h = Height / 2
top = TopPointPosition * w
x = walkx(t, -w, h, w, h, top, -h)
y = walky(t, -w, h, w, h, top, -h)"
        }
        Shape::Polygon => {
            "i = floor(t * Sides)
u = t * Sides - i
a0 = rad(StartAngle + 360 * i / Sides)
a1 = rad(StartAngle + 360 * (i + 1) / Sides)
x = lerp(cos(a0), cos(a1), u) * Width / 2
y = lerp(sin(a0), sin(a1), u) * Height / 2"
        }
        Shape::Trapezoid => {
            "b = BottomWidth / 2
p = TopWidth / 2
h = Height / 2
x = walkx(t, -b, h, b, h, TopOffset + p, -h, TopOffset - p, -h)
y = walky(t, -b, h, b, h, TopOffset + p, -h, TopOffset - p, -h)"
        }
        Shape::Star => {
            "n = PointCount * 2
i = floor(t * n)
u = t * n - i
r0 = i % 2 == 0 ? OuterRadius : InnerRadius
r1 = i % 2 == 0 ? InnerRadius : OuterRadius
a0 = rad(StartAngle + 180 * i / PointCount)
a1 = rad(StartAngle + 180 * (i + 1) / PointCount)
x = lerp(cos(a0) * r0, cos(a1) * r1, u)
y = lerp(sin(a0) * r0, sin(a1) * r1, u)"
        }
        Shape::Arc => {
            "out = t < 0.5
a = rad(StartAngle + Sweep * (out ? t * 2 : 2 - t * 2))
r = out ? Radius : max(0, Radius - Thickness)
x = cos(a) * r
y = sin(a) * r"
        }
        Shape::Cross => {
            "a = ArmLength
h = ArmThickness / 2
px = walkx(t, -a, -h, -h, -h, -h, -a, h, -a, h, -h, a, -h, a, h, h, h, h, a, -h, a, -h, h, -a, h)
py = walky(t, -a, -h, -h, -h, -h, -a, h, -a, h, -h, a, -h, a, h, h, h, h, a, -h, a, -h, h, -a, h)
x = px * cos(rad(Angle)) - py * sin(rad(Angle))
y = px * sin(rad(Angle)) + py * cos(rad(Angle))"
        }
        Shape::Arrow => {
            "l = Length / 2
w = HeadWidth / 2
k = l - HeadLength
s = Shaft ? ShaftThickness / 2 : 0
b = Shaft ? -l : k
px = walkx(t, b, -s, k, -s, k, -w, l, 0, k, w, k, s, b, s)
py = walky(t, b, -s, k, -s, k, -w, l, 0, k, w, k, s, b, s)
x = px * cos(rad(Angle)) - py * sin(rad(Angle))
y = px * sin(rad(Angle)) + py * cos(rad(Angle))"
        }
        Shape::Heart => {
            "a = t * 2 * pi
c = 13 * cos(a) - 5 * cos(2 * a) - 2 * cos(3 * a) - cos(4 * a)
x = sin(a) ^ 3 * Size * WidthToHeightRatio / 2
y = -(c + 2.55) / 28.9 * Size"
        }
        Shape::Line(_)
        | Shape::Path(_)
        | Shape::Crosshair
        | Shape::TickMarks
        | Shape::BracketCorners
        | Shape::TextBox(_)
        | Shape::TextCanvas(_)
        | Shape::Grid(_)
        | Shape::Custom(_)
        | Shape::Audio(_) => return None,
    })
}

/// What to say with the formula of `shape`, or in place of one.
pub fn note(shape: &Shape) -> Option<&'static str> {
    Some(match shape {
        Shape::Rectangle | Shape::Polygon => "Rounded corners are not in this formula.",
        Shape::Line(_) | Shape::Path(_) => "Drawn through its points, so it has no formula.",
        Shape::Crosshair | Shape::TickMarks | Shape::BracketCorners => {
            "Drawn as separate lines, so it has no formula."
        }
        Shape::TextBox(_) | Shape::TextCanvas(_) => "Text has no formula.",
        Shape::Audio(_) => "A sound is heard, not drawn, so it has no formula.",
        Shape::Grid(_) => "Drawn as separate lines or dots, so it has no formula.",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use starvizion_model::{Look, Preset, Rgba};

    use super::*;

    fn flower() -> Engram {
        let preset = Preset::named("Custom formula").unwrap();
        Engram::new("Flower", preset, Look::solid(Rgba::WHITE))
    }

    fn formula_of(engram: &Engram) -> &str {
        engram.custom_formula().unwrap()
    }

    #[test]
    fn a_new_custom_shape_is_a_flower_without_anything_wrong() {
        let flower = flower();
        assert_eq!(problem(&flower), None);
        let drawn = CustomShape::of(&flower).unwrap();
        assert_eq!(drawn.points().len(), 240);
        let far = drawn.points().iter().map(|[x, y]| x.hypot(*y));
        assert!((far.fold(0.0, f64::max) - 50.0).abs() < 0.1);
    }

    #[test]
    fn a_line_sets_the_setting_it_names() {
        let mut flower = flower();
        let typed = "Size = 12.5\nClosed = false\nPetals = Size / 2.5\nx = t\ny = t";
        type_formula(&mut flower, typed);
        assert_eq!(flower.setting("Size"), Some(SettingValue::Number(12.5)));
        assert!(!is_closed(&flower));
        let petals = flower.number("Petals").unwrap();
        assert_eq!((petals.value, petals.formula), (5.0, Some("Size / 2.5")));
        assert_eq!(formula_of(&flower), typed);
        assert_eq!(error(&flower), None);

        // Half typed, and wrong for an on/off setting: what they set stays as it was.
        type_formula(&mut flower, "Size =\nClosed = 1\nx = t\ny = t");
        assert_eq!(flower.setting("Size"), Some(SettingValue::Number(12.5)));
        assert!(!is_closed(&flower));
        assert!(error(&flower).unwrap().contains("`Closed` is on or off"));
    }

    #[test]
    fn a_box_changes_the_line_that_sets_the_same_setting_and_no_other() {
        let mut flower = flower();
        let typed = "Size = 12\n\nr =  Size\nClosed = true\nx = r\ny = t";
        type_formula(&mut flower, typed);
        let before = flower.clone();
        flower.set_number("Size", 30.0);
        flower.set_number("Petals", 9.0);
        follow_boxes(&mut flower, &before);
        let expected = "Size = 30\n\nr =  Size\nClosed = true\nx = r\ny = t";
        assert_eq!(formula_of(&flower), expected);

        let before = flower.clone();
        engram_formulas::set_formula(&mut flower, ("Size", "Steps / 10"), 30.0);
        follow_boxes(&mut flower, &before);
        assert!(formula_of(&flower).starts_with("Size = Steps / 10\n"));
        assert_eq!(error(&flower), None);
    }

    #[test]
    fn a_value_is_added_by_a_name_that_means_nothing_yet() {
        let mut flower = flower();
        add_value(&mut flower, "Spike").unwrap();
        assert!(flower.is_added_value("Spike"));
        for (name, why) in [
            ("Spike", "already used"),
            ("r", "already has a line"),
            ("sin", "function"),
            ("time", "reserved"),
            ("my spike", "not a name"),
            ("Colour", "already used"),
        ] {
            let error = add_value(&mut flower, name).unwrap_err();
            assert!(error.contains(why), "{name}: {error}");
        }
    }

    #[test]
    fn a_value_taken_away_is_missed_by_the_formula() {
        let mut flower = flower();
        flower.remove_value("Wobble");
        let error = error(&flower).unwrap();
        assert!(error.starts_with("line 1: "), "{error}");
        assert!(error.contains("Wobble"), "{error}");
        assert!(CustomShape::of(&flower).is_none());
    }

    #[test]
    fn steps_stay_between_a_triangle_and_the_most() {
        let mut flower = flower();
        for (typed, drawn) in [(-5.0, 3), (12.4, 12), (1e9, 1000)] {
            flower.set_number("Steps", typed);
            let points = CustomShape::of(&flower).unwrap().points().len();
            assert_eq!(points, drawn);
        }
    }

    #[test]
    fn every_shape_has_a_formula_or_says_why_not() {
        for preset in starvizion_model::PRESETS {
            let engram = Engram::new("Any", preset, Look::solid(Rgba::WHITE));
            let shape = engram.shape();
            assert!(formula(shape).is_some() || note(shape).is_some());
        }
    }
}
