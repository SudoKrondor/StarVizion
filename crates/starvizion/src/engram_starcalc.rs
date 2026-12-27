//! An Engram in the StarCalc area of its editor (Refactor 23b; plan 1.5a, D76): each of its
//! properties as a line, `Name = value`, a typed line put back into its property, and the text of
//! the whole area. For a custom shape that text is its formula, which is saved; for any other shape
//! it is the lines dropped in, which belong to the open tab, over the preset's formula or the points
//! of a Line or a Path. A Path's point lines are its points, in their order (Refactor 23c), with a
//! line for each bend, `Bend3 = 10`, and for each break, `Break` (Refactor 23d).

use starvizion_model::{
    Engram, FIELD_COLOUR, FIELD_DASH_SPACING, FIELD_FILL, FIELD_FILL_ALPHA, FIELD_OUTLINE,
    FIELD_OUTLINE_ALPHA, FIELD_OUTLINE_COLOUR, FIELD_OUTLINE_ON, FIELD_TEXT, FIELD_VISIBLE, Join,
    LIST_PROPERTIES, LOOK_PROPERTIES, Paint, Point, Renumbered, Rgba, Setting, SettingValue, Shape,
    Size, ValueType, list_options, path_point,
};
use starvizion_starcalc::{Arity, number_functions};

use crate::custom_shape;
use crate::engram_formulas;
use crate::engram_rows::{BUNDLED_FONT, LONGEST};
use crate::fonts::SystemFonts;
use crate::size_lock;
use crate::starcalc_area::{Group, Piece};

/// How many steps a preset made custom is drawn in.
// WHY: a corner is sharp only where a step falls on it (Refactor 22b). 840 is a multiple of the corners
// of every preset as it is made (3, 4, 5, 6, 7, 8, 10, 12 and 24), so none is cut off (Refactor 23b).
pub const STEPS_FROM_A_PRESET: f64 = 840.0;

/// The property a Text's font is set by, which has no In Synapse switch (Refactor 7b).
const FONT: &str = "Font";
/// The setting a Line's bend is, whose line its text always has.
const BEND: &str = "BendAmount";
/// The line between two points of a Path that no stretch joins (ours, Refactor 23d).
const BREAK: &str = "Break";

/// What a property holds, which says how its line is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Number,
    OnOff,
    /// One of a list, written by its name: `Dashed`.
    Option,
    Colour,
    /// Words in quotes: a Text box's words and a Text's font.
    Words,
    /// A point of a Line or a Path: `Start = (x, y)`, `P5 = (x, y)`.
    Point,
}

/// What the area holds under the lines of the properties.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Body {
    /// A custom shape: its formula is the whole text.
    Custom,
    /// A preset's formula; editing it makes a custom shape.
    Formula(&'static str),
    /// The points of a Line or a Path.
    Points,
    /// A shape the app draws in its own way, such as Crosshair or Text: only property lines.
    Native,
}

/// The properties of `engram` the area writes, by the name formulas read them by: WHAT IT DRAWS
/// (its settings, its own lists, a Text's words and font, the points of a Line or a Path), then LOOK.
pub fn properties(engram: &Engram) -> [(&'static str, Vec<(String, Kind)>); 2] {
    let mut draws: Vec<(String, Kind)> = engram
        .settings()
        .iter()
        .map(|setting| (setting.name().to_owned(), setting_kind(setting)))
        .collect();
    let lists = LIST_PROPERTIES
        .iter()
        .filter(|name| !LOOK_PROPERTIES.contains(name));
    let own_lists = lists.filter(|name| engram.option(name).is_some());
    draws.extend(own_lists.map(|name| ((*name).to_owned(), Kind::Option)));
    if matches!(engram.shape(), Shape::TextBox(_)) {
        draws.push((FIELD_TEXT.to_owned(), Kind::Words));
    }
    if engram.shape().text().is_some() {
        draws.push((FONT.to_owned(), Kind::Words));
    }
    let points = (0..engram.points().len()).map(|index| engram.point_name(index));
    draws.extend(points.map(|name| (name, Kind::Point)));
    let look = LOOK_PROPERTIES.iter().filter_map(|name| {
        let kind = look_kind(name);
        // WHY: a gradient is not one colour, and is set in Selected Node until it moves to Glia (slice 17).
        let is_gradient = matches!(engram.look.color, Paint::Gradient(_));
        let shown = !(is_gradient && *name == FIELD_COLOUR);
        shown.then(|| ((*name).to_owned(), kind))
    });
    [("WHAT IT DRAWS", draws), ("LOOK", look.collect())]
}

/// What the property called `name` holds; `None` if the area does not write it.
fn kind_of(engram: &Engram, name: &str) -> Option<Kind> {
    let [(_, draws), (_, look)] = properties(engram);
    let mut all = draws.into_iter().chain(look);
    all.find(|(property, _)| property == name)
        .map(|(_, kind)| kind)
}

fn setting_kind(setting: &Setting) -> Kind {
    match setting.value() {
        SettingValue::Number(_) => Kind::Number,
        SettingValue::OnOff(_) => Kind::OnOff,
    }
}

fn look_kind(name: &str) -> Kind {
    match name {
        FIELD_VISIBLE | FIELD_FILL | FIELD_OUTLINE_ON => Kind::OnOff,
        FIELD_COLOUR | FIELD_OUTLINE_COLOUR => Kind::Colour,
        name if list_options(name).is_some() => Kind::Option,
        _ => Kind::Number,
    }
}

/// The value of the property called `name` as its line writes it, after `=`: a number or its
/// formula, `true` or `false`, an option's name, `#4FB3FF`, words in quotes or `(x, y)`. `None` for
/// a property it does not have.
///
/// A size that follows the other's formula while the two are locked is written as the number it is.
pub fn written(engram: &Engram, name: &str) -> Option<String> {
    if engram.follower().is_some_and(|size| size.name() == name) {
        return Some(size_lock::size_now(engram, name)?.to_string());
    }
    if let Some(setting) = engram.settings().iter().find(|s| s.name() == name) {
        return Some(setting_written(setting));
    }
    if let Some(option) = engram.option(name) {
        return Some(option.to_owned());
    }
    let look = &engram.look;
    Some(match name {
        FIELD_VISIBLE => look.shown.to_string(),
        FIELD_FILL => look.fill.to_string(),
        FIELD_OUTLINE_ON => look.outline.to_string(),
        FIELD_COLOUR => match &look.color {
            Paint::Solid(colour) => colour_written(*colour),
            Paint::Gradient(_) => return None,
        },
        FIELD_OUTLINE_COLOUR => look
            .outline_color
            .map_or_else(|| FIELD_COLOUR.to_owned(), colour_written),
        FIELD_FILL_ALPHA => look.fill_alpha.to_string(),
        FIELD_OUTLINE => look.outline_thickness.to_string(),
        FIELD_DASH_SPACING => look.dash_spacing.to_string(),
        FIELD_OUTLINE_ALPHA => look.outline_alpha.to_string(),
        FIELD_TEXT => match engram.shape() {
            Shape::TextBox(text) => quoted(&text.content),
            _ => return None,
        },
        FONT => quoted(
            engram
                .shape()
                .text()?
                .font_family
                .as_deref()
                .unwrap_or(BUNDLED_FONT),
        ),
        point => {
            let x = coordinate_written(engram, &format!("{point}X"))?;
            let y = coordinate_written(engram, &format!("{point}Y"))?;
            format!("({x}, {y})")
        }
    })
}

/// The value of `setting` as a line sets it: its formula, its number, or `true` or `false`.
pub fn setting_written(setting: &Setting) -> String {
    match (setting.formula(), setting.value()) {
        (Some(formula), _) => formula.to_owned(),
        (None, SettingValue::Number(number)) => number.to_string(),
        (None, SettingValue::OnOff(on)) => on.to_string(),
    }
}

fn coordinate_written(engram: &Engram, name: &str) -> Option<String> {
    let number = engram.number(name)?;
    Some(
        number
            .formula
            .map_or_else(|| number.value.to_string(), str::to_owned),
    )
}

/// `#4FB3FF`, with the alpha only where it is not whole.
fn colour_written(colour: Rgba) -> String {
    let all = colour.to_string();
    match colour.a {
        0xFF => all[..7].to_owned(),
        _ => all,
    }
}

fn quoted(words: &str) -> String {
    let escaped = words
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n");
    format!("\"{escaped}\"")
}

/// Puts `typed`, what follows `=` on the line of the property called `name`, into that property.
/// A number setting takes a number or a formula; the look's numbers only a number.
///
/// # Errors
///
/// What is wrong with `typed`, which then leaves the property as it was. A wrong formula on a
/// setting stays, as typing it in its box does, and is red there.
pub fn set(
    engram: &mut Engram,
    (name, typed): (&str, &str),
    fonts: &SystemFonts,
) -> Result<(), String> {
    let kind = kind_of(engram, name).ok_or_else(|| format!("`{name}` is not on this Engram"))?;
    if written(engram, name).as_deref() == Some(typed) {
        return Ok(());
    }
    match kind {
        Kind::Number if engram.setting(name).is_some() => set_number(engram, (name, typed)),
        Kind::Number => set_look_number(engram, name, typed),
        Kind::OnOff => set_on_off(engram, name, typed),
        Kind::Option => set_option(engram, name, typed),
        Kind::Colour => set_colour(engram, name, typed),
        Kind::Words => set_words(engram, name, typed, fonts),
        Kind::Point => set_point(engram, name, typed),
    }
}

/// A number, or a formula, which leaves the number it had to fall back on.
fn set_number(engram: &mut Engram, (name, typed): (&str, &str)) -> Result<(), String> {
    set_number_said_as(engram, (name, name, typed))
}

/// [`set_number`] for the number `name`, which the text calls `said_as`: a point's coordinate is
/// named there as it was when typing began.
fn set_number_said_as(
    engram: &mut Engram,
    (name, said_as, typed): (&str, &str, &str),
) -> Result<(), String> {
    if let Ok(number) = typed.parse::<f64>()
        && number.is_finite()
    {
        size_lock::set_number(engram, name, number);
        return Ok(());
    }
    let shown = engram.number(name).map_or(0.0, |number| number.value);
    size_lock::set_formula(engram, (name, typed), shown);
    match engram_formulas::worked_out(engram).error(name) {
        Some(error) => Err(format!("`{said_as}`: {error}")),
        None => Ok(()),
    }
}

fn set_look_number(engram: &mut Engram, name: &str, typed: &str) -> Result<(), String> {
    let number = typed
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
        .ok_or_else(|| {
            format!("`{name}` takes a number, and no formula: the look's numbers are plain")
        })?;
    let look = &mut engram.look;
    // WHY: as their boxes keep them.
    match name {
        FIELD_FILL_ALPHA => look.fill_alpha = number.clamp(0.0, 1.0),
        FIELD_OUTLINE_ALPHA => look.outline_alpha = number.clamp(0.0, 1.0),
        FIELD_OUTLINE => look.outline_thickness = number.clamp(0.0, LONGEST),
        FIELD_DASH_SPACING => look.dash_spacing = number.clamp(0.0, LONGEST),
        _ => unreachable!("the look's numbers are these four"),
    }
    Ok(())
}

fn set_on_off(engram: &mut Engram, name: &str, typed: &str) -> Result<(), String> {
    let on: bool = typed
        .parse()
        .map_err(|_| format!("`{name}` is on or off: write `true` or `false`"))?;
    let look = &mut engram.look;
    match name {
        FIELD_VISIBLE => look.shown = on,
        FIELD_FILL => look.fill = on,
        FIELD_OUTLINE_ON => look.outline = on,
        _ => {
            let mut settings = engram.settings_mut().iter_mut();
            let setting = settings
                .find(|setting| setting.name() == name)
                .expect("an on/off property that is not the look's is a setting");
            setting
                .set(SettingValue::OnOff(on))
                .expect("an on/off setting takes on or off");
        }
    }
    Ok(())
}

fn set_option(engram: &mut Engram, name: &str, typed: &str) -> Result<(), String> {
    let options = list_options(name).expect("a property picked from a list has options");
    if !options.contains(&typed) {
        return Err(format!("`{name}` is one of {}", options.join(", ")));
    }
    engram.set_option(name, typed);
    Ok(())
}

fn set_colour(engram: &mut Engram, name: &str, typed: &str) -> Result<(), String> {
    let is_outline = name == FIELD_OUTLINE_COLOUR;
    if is_outline && typed == FIELD_COLOUR {
        engram.look.outline_color = None;
        return Ok(());
    }
    let with_alpha = match typed.len() {
        7 => format!("{typed}FF"),
        _ => typed.to_owned(),
    };
    let Ok(colour) = Rgba::try_from(with_alpha) else {
        let or = if is_outline {
            ", or Colour for the fill's"
        } else {
            ""
        };
        return Err(format!("`{name}` is a colour such as #4FB3FF{or}"));
    };
    if is_outline {
        engram.look.outline_color = Some(colour);
    } else {
        engram.look.color = Paint::Solid(colour);
    }
    Ok(())
}

fn set_words(
    engram: &mut Engram,
    name: &str,
    typed: &str,
    fonts: &SystemFonts,
) -> Result<(), String> {
    let words =
        unquoted(typed).ok_or_else(|| format!("`{name}` is words in quotes, such as \"Speed\""))?;
    let text = engram.text_mut().expect("words and a font are a Text's");
    if name == FIELD_TEXT {
        text.content = words;
        return Ok(());
    }
    if words == BUNDLED_FONT {
        text.font_family = None;
        return Ok(());
    }
    // WHY: while the fonts are still being looked for, a family is taken as typed, as one saved before is.
    if fonts.has(&words) == Some(false) {
        return Err(format!("this computer has no font called \"{words}\""));
    }
    text.font_family = Some(words);
    Ok(())
}

/// The words between the quotes of `typed`, with `\"`, `\\` and `\n` read as StarCalc reads them.
fn unquoted(typed: &str) -> Option<String> {
    let inside = typed.strip_prefix('"')?.strip_suffix('"')?;
    let mut words = String::new();
    let mut letters = inside.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => match letters.next()? {
                'n' => words.push('\n'),
                other => words.push(other),
            },
            '"' => return None,
            letter => words.push(letter),
        }
    }
    Some(words)
}

fn set_point(engram: &mut Engram, name: &str, typed: &str) -> Result<(), String> {
    set_point_said_as(engram, (name, name, typed))
}

/// [`set_point`] for the point `name`, which the text calls `said_as`.
fn set_point_said_as(
    engram: &mut Engram,
    (name, said_as, typed): (&str, &str, &str),
) -> Result<(), String> {
    let [x, y] = point_halves(typed).ok_or_else(|| wrong_point(said_as))?;
    for (axis, typed) in [("X", x), ("Y", y)] {
        let coordinate = (
            &*format!("{name}{axis}"),
            &*format!("{said_as}{axis}"),
            typed,
        );
        set_number_said_as(engram, coordinate)?;
    }
    Ok(())
}

/// The message for a point that does not read as one.
fn wrong_point(name: &str) -> String {
    format!("write a point as `{name} = (x, y)`, each a number or a formula")
}

/// The `x` and the `y` of `typed`, `(x, y)`; `None` if it is not written so.
fn point_halves(typed: &str) -> Option<[&str; 2]> {
    let inside = typed.strip_prefix('(')?.strip_suffix(')')?;
    let [x, y] = split_at_comma(inside)?;
    (!x.is_empty() && !y.is_empty()).then_some([x, y])
}

/// `inside` split at its one comma outside brackets and quotes; `None` without exactly one.
fn split_at_comma(inside: &str) -> Option<[&str; 2]> {
    let (mut depth, mut in_words, mut at) = (0_i32, false, None);
    for (index, letter) in inside.char_indices() {
        match letter {
            '"' => in_words = !in_words,
            '(' if !in_words => depth += 1,
            ')' if !in_words => depth -= 1,
            ',' if !in_words && depth == 0 => {
                if at.is_some() {
                    return None;
                }
                at = Some(index);
            }
            _ => {}
        }
    }
    let at = at?;
    Some([inside[..at].trim(), inside[at + 1..].trim()])
}

fn body(engram: &Engram) -> Body {
    if engram.custom_formula().is_some() {
        return Body::Custom;
    }
    if matches!(engram.shape(), Shape::Line(_) | Shape::Path(_)) {
        return Body::Points;
    }
    match custom_shape::preset_formula(engram.shape()) {
        Some(formula) => Body::Formula(formula),
        None => Body::Native,
    }
}

/// The text of the area as `engram` is now. For a custom shape it is its formula. For another, a line
/// for each property in `pins`, then the preset's formula or the points; a Line's always has its
/// bend.
pub fn text(engram: &Engram, pins: &[String]) -> String {
    let body = body(engram);
    if body == Body::Custom {
        return engram.custom_formula().unwrap_or_default().to_owned();
    }
    let pinned = pinned(engram, pins);
    let head = pinned
        .iter()
        .filter_map(|name| Some(format!("{name} = {}", written(engram, name)?)));
    let head: Vec<String> = head.collect();
    let below = match body {
        Body::Formula(formula) => formula.to_owned(),
        Body::Points => {
            let lines = (0..engram.points().len()).flat_map(|index| point_lines(engram, index));
            lines.collect::<Vec<_>>().join("\n")
        }
        Body::Native | Body::Custom => String::new(),
    };
    match (head.is_empty(), below.is_empty()) {
        (_, true) => head.join("\n"),
        (true, false) => below,
        (false, false) => format!("{}\n\n{below}", head.join("\n")),
    }
}

/// The lines of the point at `index`: on a Path a break before it, the point, and the bend into it
/// if it has one.
fn point_lines(engram: &Engram, index: usize) -> impl Iterator<Item = String> {
    let name = engram.point_name(index);
    let point = written(engram, &name).map(|value| format!("{name} = {value}"));
    let join = engram.joins().get(index).copied().unwrap_or_default();
    let before = join.after_break.then(|| BREAK.to_owned());
    let bend = (join.bend != 0.0).then(|| bend_line(index, join.bend));
    before.into_iter().chain(point).chain(bend)
}

/// `Bend3 = 10`, the bend of the stretch into the point at `index`.
fn bend_line(index: usize, bend: f64) -> String {
    format!("{} = {bend}", bend_name(index))
}

fn bend_name(index: usize) -> String {
    format!("Bend{}", index + 1)
}

/// The point the bend called `name` goes into, counted from 0: `Bend3` is the third's.
fn bent_point(name: &str) -> Option<usize> {
    path_point(&format!("P{}", name.strip_prefix("Bend")?))
}

/// The properties `pins` names that `engram` has, the points left out, with a Line's bend first if it
/// is not among them.
fn pinned(engram: &Engram, pins: &[String]) -> Vec<String> {
    let mut pinned: Vec<String> = (pins.iter())
        .filter(|name| kind_of(engram, name).is_some_and(|kind| kind != Kind::Point))
        .cloned()
        .collect();
    let is_line = matches!(engram.shape(), Shape::Line(_));
    if is_line && !pinned.iter().any(|name| name == BEND) {
        pinned.insert(0, BEND.to_owned());
    }
    pinned
}

/// One line of the text that says something: its index and, for `Name = value`, the two halves.
fn said(text: &str) -> impl Iterator<Item = (usize, &str, Option<(&str, &str)>)> {
    let lines = text
        .lines()
        .enumerate()
        .map(|(index, line)| (index, line.trim()));
    lines
        .filter(|(_, line)| !line.is_empty())
        .map(|(index, line)| {
            let halves = line.split_once('=').and_then(|(name, value)| {
                let (name, value) = (name.trim(), value.trim());
                let is_name =
                    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
                (is_name && !value.starts_with('=')).then_some((name, value))
            });
            (index, line, halves)
        })
}

/// A Path's points as they were when typing in the text began, which its lines name, and which of
/// them each point is now (ours, Refactor 23c). It lasts as long as the typing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PointsTyped {
    before: Vec<Point>,
    /// For each point now, its place in `before`; `None` for one typed since.
    now: Vec<Option<usize>>,
}

impl PointsTyped {
    /// The points of `engram` as typing in its text begins.
    pub fn new(engram: &Engram) -> PointsTyped {
        let before = engram.points().to_vec();
        let now = (0..before.len()).map(Some).collect();
        PointsTyped { before, now }
    }
}

/// What putting a text into an Engram did.
#[derive(Debug, Default, PartialEq)]
pub struct Typed {
    /// The first thing wrong with a line that sets a property or a point, or with what else a shape
    /// that is not custom was given; the property keeps its value.
    pub wrong: Option<String>,
    /// What renumbering a Path's points did to their names, for the Synapses that name them.
    pub renumbered: Renumbered,
    /// The text with the line of a size that changed with the other one, if that is not what was typed.
    pub text: Option<String>,
}

/// A line of a Path's text that names a point, `P5 = (x, y)`, or the bend into it.
struct PointLine<'a> {
    /// Which line of the text it is, counted from 0.
    line: usize,
    name: &'a str,
    /// The point of [`PointsTyped`]'s `before` it names, which it may not have.
    point: usize,
    value: &'a str,
}

/// The lines of a Path's text that are its drawing, each kind in the order they are written.
#[derive(Default)]
struct PathLines<'a> {
    points: Vec<PointLine<'a>>,
    /// `Bend3 = 10`, each with the point it names.
    bends: Vec<PointLine<'a>>,
    /// Which lines of the text are a `Break`.
    breaks: Vec<usize>,
}

impl<'a> PathLines<'a> {
    /// Takes the line `line`, the one at `index`, if it is a point, a bend or a break.
    fn take(&mut self, index: usize, line: &str, halves: Option<(&'a str, &'a str)>) -> bool {
        let Some((name, value)) = halves else {
            if line == BREAK {
                self.breaks.push(index);
            }
            return line == BREAK;
        };
        let (lines, point) = match (path_point(name), bent_point(name)) {
            (Some(point), _) => (&mut self.points, point),
            (None, Some(point)) => (&mut self.bends, point),
            (None, None) => return false,
        };
        lines.push(PointLine {
            line: index,
            name,
            point,
            value,
        });
        true
    }
}

/// Puts the text `typed` into `engram`: each line that names a property sets it, and `pins` become
/// those lines, for a shape that is not custom. A custom shape's formula becomes `typed`. A preset's
/// formula changed in it, and not only taken away, makes the Engram a custom shape made from that
/// preset, drawn by `typed`. A Path's point lines are its points, in their order, each line the
/// point of `points` it names, with the bends and breaks written among them.
///
/// While Width and Height are locked, only the line that was changed sets a size, and the other's line
/// follows it (D87).
pub fn type_text(
    engram: &mut Engram,
    (pins, points): (&mut Vec<String>, &mut PointsTyped),
    typed: &str,
    fonts: &SystemFonts,
) -> Typed {
    let body = body(engram);
    let is_path = matches!(engram.shape(), Shape::Path(_));
    let before = engram.clone();
    let mut wrong = None;
    let mut named: Vec<&str> = Vec::new();
    let mut others: Vec<(usize, &str)> = Vec::new();
    let mut path_lines = PathLines::default();
    for (index, line, halves) in said(typed) {
        if is_path && path_lines.take(index, line, halves) {
            continue;
        }
        let Some((name, value)) = halves.filter(|(name, _)| kind_of(engram, name).is_some()) else {
            others.push((index, line));
            continue;
        };
        if named.contains(&name) {
            wrong.get_or_insert(format!("line {}: `{name}` is written twice", index + 1));
            continue;
        }
        named.push(name);
        // WHY: while a line is being typed there is nothing after its `=` yet. A custom shape's
        // formula sets its settings itself (Refactor 22b).
        let by_formula = body == Body::Custom && engram.setting(name).is_some();
        if value.is_empty() {
            continue;
        }
        match size_line(&before, name, value) {
            SizeLine::Untouched => continue,
            SizeLine::Refused(error) => {
                wrong.get_or_insert(format!("line {}: {error}", index + 1));
                continue;
            }
            SizeLine::Sets => {}
        }
        if by_formula {
            continue;
        }
        if let Err(error) = set(engram, (name, value), fonts) {
            wrong.get_or_insert(format!("line {}: {error}", index + 1));
        }
    }
    *pins = named.iter().map(|name| (*name).to_owned()).collect();
    size_lock::settle(engram);
    if body == Body::Custom {
        custom_shape::type_formula(engram, typed);
    }
    let text = with_sizes(engram, &before, typed);
    let other = match body {
        Body::Custom => None,
        // WHY: with no line of the formula left, there is nothing to draw a custom shape by; the
        // preset's drawing stays, and its formula is shown again (ours).
        Body::Formula(formula) => {
            let edited = !same_lines(others.iter().map(|(_, line)| *line), formula);
            if edited && !others.is_empty() {
                make_custom(engram, &text);
                pins.clear();
            }
            None
        }
        Body::Points if is_path => others.first().map(|(index, _)| {
            let next = path_lines.points.len();
            format!(
                "line {}: a Path is its points: write `{} = (x, y)`, a bend as `{} = 10`, or `{BREAK}` between two points",
                index + 1,
                engram.point_name(next),
                bend_name(next.max(1)),
            )
        }),
        Body::Points => others.first().map(|(index, _)| {
            format!(
                "line {}: a Line is its two points: write `End = (x, y)`",
                index + 1
            )
        }),
        Body::Native => others.first().map(|(index, _)| {
            format!(
                "line {}: {} is drawn by the app, so only lines that set a property go here",
                index + 1,
                engram.preset()
            )
        }),
    };
    let (wrong_point, renumbered) = match is_path {
        true => type_points(engram, points, &path_lines),
        false => (None, Renumbered::default()),
    };
    Typed {
        wrong: wrong.or(wrong_point).or(other),
        renumbered,
        text: (text != typed).then_some(text),
    }
}

/// What a line of the text that names a size does to an Engram whose Width and Height are locked.
pub enum SizeLine {
    /// It sets the size, as any line of a property does.
    Sets,
    /// It says what the size was before the text changed, so another line was changed.
    Untouched,
    /// It would change a size that follows the other's formula. Why it does not.
    Refused(String),
}

/// What the line `name = value` does, with the Engram as it was in `before`, when the text changed.
pub fn size_line(before: &Engram, name: &str, value: &str) -> SizeLine {
    let locked = Size::named(name).filter(|_| before.size_lock().is_some());
    let Some(size) = locked else {
        return SizeLine::Sets;
    };
    if says_as_it_is(before, name, value) {
        return SizeLine::Untouched;
    }
    if before.follower() == Some(size) {
        let follows = size_lock::follows(size);
        let unlock = "Unlock the two to type it here.";
        return SizeLine::Refused(format!("{follows} {unlock}"));
    }
    SizeLine::Sets
}

/// Whether `value` is what the property called `name` has, also if a number is typed another way, such
/// as `50.`.
fn says_as_it_is(engram: &Engram, name: &str, value: &str) -> bool {
    let Some(written) = written(engram, name) else {
        return false;
    };
    let number = |text: &str| text.parse::<f64>().ok();
    written == value || number(&written).is_some_and(|written| number(value) == Some(written))
}

/// `text` with each line of a size that said what it was in `before` saying what it is in `engram`: it
/// changed with the other size, not by being typed.
pub fn with_sizes(engram: &Engram, before: &Engram, text: &str) -> String {
    if before.size_lock().is_none() {
        return text.to_owned();
    }
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    for (index, _, halves) in said(text) {
        let Some((name, value)) = halves.filter(|(name, _)| Size::named(name).is_some()) else {
            continue;
        };
        let changed = says_as_it_is(before, name, value) && !says_as_it_is(engram, name, value);
        if let Some(now) = written(engram, name).filter(|_| changed) {
            lines[index] = format!("{name} = {now}");
        }
    }
    lines.join("\n")
}

/// Gives a Path the points of `lines`, in their order. A line keeps the point it names, the first
/// line that names it; any other line that reads as a point is a new one, which stays the same one
/// while typing goes on. A point whose line does not read stays as it is. With fewer than two points
/// nothing changes (ours, Refactor 23c). Its bends and breaks are those of `lines`.
fn type_points(
    engram: &mut Engram,
    typing: &mut PointsTyped,
    lines: &PathLines,
) -> (Option<String>, Renumbered) {
    let mut wrong = None;
    let mut taken = vec![false; typing.before.len()];
    let mut points: Vec<(Option<usize>, &PointLine)> = Vec::new();
    for line in &lines.points {
        let was = taken
            .get_mut(line.point)
            .filter(|taken| !**taken)
            .map(|taken| {
                *taken = true;
                line.point
            });
        // WHY: while a line is being typed there is nothing after its `=` yet.
        let reads = point_halves(line.value).is_some();
        if !reads && !line.value.is_empty() {
            let says = wrong_point(line.name);
            wrong.get_or_insert(format!("line {}: {says}", line.line + 1));
        }
        if reads || was.is_some() {
            points.push((was, line));
        }
    }
    if points.len() < 2 {
        let says = "a Path has two points or more: write one on each line, `P1 = (x, y)`";
        return (wrong.or(Some(says.to_owned())), Renumbered::default());
    }
    let now = |was: usize| typing.now.iter().position(|now| *now == Some(was));
    // WHY: a point typed since typing began is the one typed in the same place among those typed
    // since, from one key to the next.
    let mut typed_since = (typing.now.iter().enumerate())
        .filter(|(_, was)| was.is_none())
        .map(|(index, _)| index);
    let placed = points.iter().map(|(was, _)| {
        let from = match was {
            Some(was) => now(*was),
            None => typed_since.next(),
        };
        let point = match (from, was) {
            (Some(from), _) => engram.points()[from].clone(),
            (None, &Some(was)) => typing.before[was].clone(),
            (None, None) => Point::new(0.0, 0.0),
        };
        (from, point)
    });
    let placed: Vec<(Option<usize>, Point)> = placed.collect();
    let renumbered = engram.set_path_points(placed);
    typing.now = points.iter().map(|(was, _)| *was).collect();
    for (index, (_, line)) in points.iter().enumerate() {
        if line.value.is_empty() || point_halves(line.value).is_none() {
            continue;
        }
        let name = engram.point_name(index);
        if let Err(error) = set_point_said_as(engram, (&name, line.name, line.value)) {
            wrong.get_or_insert(format!("line {}: {error}", line.line + 1));
        }
    }
    let placed: Vec<&PointLine> = points.iter().map(|(_, line)| *line).collect();
    let wrong_join = type_joins(engram, &placed, lines);
    (wrong.or(wrong_join), renumbered)
}

/// Bends and breaks a Path as `lines` says, whose points are now those of the lines `placed`. A bend
/// with no line is straight, and one whose line does not read stays as it is. Returns the first thing
/// wrong with them (ours, Refactor 23d).
fn type_joins(engram: &mut Engram, placed: &[&PointLine], lines: &PathLines) -> Option<String> {
    let mut wrong: Vec<(usize, String)> = Vec::new();
    let mut bends: Vec<Option<f64>> = vec![Some(0.0); placed.len()];
    let mut named: Vec<usize> = Vec::new();
    for bend in &lines.bends {
        if named.contains(&bend.point) {
            wrong.push((bend.line, format!("`{}` is written twice", bend.name)));
            continue;
        }
        named.push(bend.point);
        let Some(into) = placed.iter().position(|line| line.point == bend.point) else {
            let point = bend.point + 1;
            let says = format!("there is no P{point}, so there is no {}", bend.name);
            wrong.push((bend.line, says));
            continue;
        };
        let number = bend.value.parse::<f64>().ok();
        bends[into] = number.filter(|number| number.is_finite());
        // WHY: while a line is being typed there is nothing after its `=` yet.
        if bends[into].is_none() && !bend.value.is_empty() {
            let says = format!("a bend is a number: write `{} = 10`", bend.name);
            wrong.push((bend.line, says));
        }
    }
    let between = |line: &usize| {
        let after = placed.iter().position(|point| point.line > *line);
        after.filter(|after| *after > 0)
    };
    let after_breaks: Vec<Option<usize>> = lines.breaks.iter().map(between).collect();
    for (line, after) in lines.breaks.iter().zip(&after_breaks) {
        if after.is_none() {
            wrong.push((*line, format!("a `{BREAK}` goes between two points")));
        }
    }
    for (index, bend) in bends.into_iter().enumerate() {
        let join = Join {
            bend: bend.unwrap_or(engram.joins()[index].bend),
            after_break: after_breaks.contains(&Some(index)),
        };
        engram.set_join(index, join);
    }
    let first = wrong.into_iter().min_by_key(|(line, _)| *line);
    first.map(|(line, says)| format!("line {}: {says}", line + 1))
}

/// Whether `lines` are those of `formula`, blank ones and spaces at their ends left out.
fn same_lines<'a>(lines: impl Iterator<Item = &'a str>, formula: &str) -> bool {
    let theirs = formula
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    lines.eq(theirs)
}

/// Makes `engram` a custom shape drawn by `typed`, from the preset it is now.
fn make_custom(engram: &mut Engram, typed: &str) {
    engram.make_custom("");
    engram.set_number("Steps", STEPS_FROM_A_PRESET);
    custom_shape::type_formula(engram, typed);
}

/// What the text shows beside its lines and under them.
#[derive(Debug, Default, PartialEq)]
pub struct Check {
    /// Beside each line whose property has a formula, what that gives now: `= 40`.
    pub results: Vec<(usize, String)>,
    /// The first thing wrong, with its line.
    pub error: Option<String>,
}

/// What `text`, the area's as it is shown, gives.
pub fn check(engram: &Engram, text: &str) -> Check {
    let now = engram_formulas::worked_out(engram);
    let mut check = Check::default();
    for (index, _, halves) in said(text) {
        let Some((name, _)) = halves else {
            continue;
        };
        let numbers = match kind_of(engram, name) {
            Some(Kind::Number) => vec![name.to_owned()],
            Some(Kind::Point) => vec![format!("{name}X"), format!("{name}Y")],
            _ => continue,
        };
        if engram.follower().is_some_and(|size| size.name() == name) {
            continue;
        }
        if !numbers
            .iter()
            .any(|number| engram.number(number).is_some_and(|n| n.formula.is_some()))
        {
            continue;
        }
        if let Some(error) = numbers.iter().find_map(|number| now.error(number)) {
            check
                .error
                .get_or_insert(format!("line {}: `{name}`: {error}", index + 1));
            continue;
        }
        let values: Vec<String> = numbers
            .iter()
            .filter_map(|number| Some(shown(now.engram.number(number)?.value)))
            .collect();
        let result = match values.as_slice() {
            [one] => format!("= {one}"),
            many => format!("= ({})", many.join(", ")),
        };
        check.results.push((index, result));
    }
    if body(engram) == Body::Custom
        && let Some(error) = custom_shape::error(&now.engram)
    {
        check.error.get_or_insert(error);
    }
    check
}

/// A number as the results show it: at most two decimals.
fn shown(number: f64) -> String {
    let rounded = (number * 100.0).round() / 100.0;
    rounded.to_string()
}

/// The pieces beside the text: every property, `t` where the shape has a formula, the functions an Engram may use, and the signs.
pub fn pieces(engram: &Engram) -> Vec<Group> {
    let [(draws_title, draws), (look_title, look)] = properties(engram);
    let property = |(name, kind): (String, Kind)| {
        let value = written(engram, &name).unwrap_or_default();
        let line = format!("{name} = {value}");
        Piece {
            label: name.clone(),
            hint: line.clone(),
            value_type: Some(value_type(kind)),
            inside: name,
            alone: Some(line),
        }
    };
    let mut draws: Vec<Piece> = draws.into_iter().map(property).collect();
    if matches!(body(engram), Body::Custom | Body::Formula(_)) {
        draws.push(named("t", "t: how far along the outline, from 0 to 1"));
    }
    vec![
        Group {
            title: draws_title,
            pieces: draws,
        },
        Group {
            title: "BENDS AND BREAKS",
            pieces: bends(engram),
        },
        Group {
            title: look_title,
            pieces: look.into_iter().map(property).collect(),
        },
        Group {
            title: "FUNCTIONS",
            pieces: functions(),
        },
        Group {
            title: "SIGNS",
            pieces: signs(),
        },
    ]
}

/// The bend of each stretch of a Path, and the break between two points; none for another shape.
fn bends(engram: &Engram) -> Vec<Piece> {
    let mut pieces = Vec::new();
    for part in engram.parts() {
        let (first, last) = (part.start, part.end - 1);
        for into in part {
            let (from, when) = match into == first {
                true => (last, " while Closed is on"),
                false => (into - 1, ""),
            };
            let line = bend_line(into, engram.joins()[into].bend);
            pieces.push(Piece {
                label: bend_name(into),
                hint: format!("{line}: from P{} to P{}{when}", from + 1, into + 1),
                value_type: Some(ValueType::Number),
                inside: bend_name(into),
                alone: Some(line),
            });
        }
    }
    if !pieces.is_empty() {
        let hint = "Break: on a line between two points, no stretch joins them";
        pieces.push(plain(BREAK, hint, BREAK));
    }
    pieces
}

fn value_type(kind: Kind) -> ValueType {
    match kind {
        Kind::Number | Kind::Point => ValueType::Number,
        Kind::OnOff => ValueType::Boolean,
        Kind::Colour => ValueType::Color,
        Kind::Option | Kind::Words => ValueType::Text,
    }
}

/// A number that is only ever written by its name.
fn named(name: &str, hint: &str) -> Piece {
    Piece {
        label: name.to_owned(),
        hint: hint.to_owned(),
        value_type: Some(ValueType::Number),
        inside: name.to_owned(),
        alone: None,
    }
}

fn functions() -> Vec<Piece> {
    let calls = number_functions().map(|(name, arity)| {
        let takes = match arity {
            Arity::AlongPoints => "t, then x and y of 2 or more points".to_owned(),
            other => other.to_string(),
        };
        plain(name, &format!("{name}: {takes}"), &format!("{name}("))
    });
    let constants = [("pi", "pi: 3.14159…"), ("e", "e: 2.71828…")];
    calls
        .chain(constants.map(|(name, hint)| plain(name, hint, name)))
        .collect()
}

fn signs() -> Vec<Piece> {
    const SIGNS: [(&str, &str, &str); 17] = [
        ("+", "add", " + "),
        ("-", "take away", " - "),
        ("*", "times", " * "),
        ("/", "divide", " / "),
        ("^", "to the power", " ^ "),
        ("%", "remainder", " % "),
        ("( )", "brackets", "()"),
        ("? :", "c ? a : b: a if c, else b", " ? : "),
        ("<", "less than", " < "),
        (">", "more than", " > "),
        ("<=", "less or equal", " <= "),
        (">=", "more or equal", " >= "),
        ("==", "equal", " == "),
        ("!=", "not equal", " != "),
        ("&&", "and", " && "),
        ("||", "or", " || "),
        ("!", "not", "!"),
    ];
    SIGNS
        .iter()
        .map(|(sign, says, inside)| plain(sign, &format!("{sign}: {says}"), inside))
        .collect()
}

fn plain(label: &str, hint: &str, inside: &str) -> Piece {
    Piece {
        label: label.to_owned(),
        hint: hint.to_owned(),
        value_type: None,
        inside: inside.to_owned(),
        alone: None,
    }
}

#[cfg(test)]
mod tests {
    use starvizion_model::{Look, OutlineStyle, PRESETS, Preset};

    use super::*;

    fn engram(preset: &str) -> Engram {
        let preset = Preset::named(preset).unwrap();
        Engram::new("Any", preset, Look::solid(Rgba::WHITE))
    }

    /// `text` typed as one go: typing starts with the Engram as it is.
    fn typed(engram: &mut Engram, pins: &mut Vec<String>, text: &str) -> Option<String> {
        let mut points = PointsTyped::new(engram);
        type_text(engram, (pins, &mut points), text, &SystemFonts::none()).wrong
    }

    #[test]
    fn every_property_of_every_shape_is_a_piece_whose_line_sets_it_as_it_is() {
        for preset in PRESETS {
            let mut engram = engram(preset.name());
            let before = engram.clone();
            let groups = pieces(&engram);
            let [(_, draws), (_, look)] = properties(&engram);
            for (name, _) in draws.iter().chain(&look) {
                let value = written(&engram, name).unwrap();
                let line = format!("{name} = {value}");
                let mut all = groups.iter().flat_map(|group| &group.pieces);
                let piece = all.find(|piece| piece.label == *name);
                assert_eq!(piece.and_then(|p| p.alone.as_deref()), Some(line.as_str()));
                let fonts = SystemFonts::none();
                set(&mut engram, (name, &value), &fonts)
                    .unwrap_or_else(|error| panic!("{}: {error}", preset.name()));
            }
            assert_eq!(engram, before, "{}", preset.name());
            let names: Vec<&str> = draws.iter().chain(&look).map(|(n, _)| n.as_str()).collect();
            for property in LOOK_PROPERTIES {
                assert!(names.contains(&property), "{}: {property}", preset.name());
            }
            for setting in engram.settings() {
                assert!(names.contains(&setting.name()), "{}", preset.name());
            }
        }
    }

    #[test]
    fn a_line_of_a_property_and_its_box_are_one_value_both_ways() {
        let mut ellipse = engram("Ellipse");
        let mut pins = Vec::new();
        let formula = custom_shape::preset_formula(ellipse.shape()).unwrap();
        let text_typed = format!("Width = Height * 2\nOutlineStyle = Dashed\n\n{formula}");
        assert_eq!(typed(&mut ellipse, &mut pins, &text_typed), None);
        assert_eq!(ellipse.number("Width").unwrap().formula, Some("Height * 2"));
        assert_eq!(ellipse.look.outline_style, OutlineStyle::Dashed);
        assert_eq!(
            ellipse.custom_formula(),
            None,
            "setting values keeps the preset"
        );
        assert_eq!(pins, ["Width", "OutlineStyle"]);
        assert_eq!(text(&ellipse, &pins), text_typed);
        let check = check(&ellipse, &text_typed);
        assert_eq!(check.results, [(0, "= 40".to_owned())]);

        ellipse.set_number("Width", 12.5);
        ellipse.look.outline_style = OutlineStyle::Dotted;
        let shown = text(&ellipse, &pins);
        assert!(
            shown.starts_with("Width = 12.5\nOutlineStyle = Dotted\n\n"),
            "{shown}"
        );
    }

    #[test]
    fn a_wrong_value_says_what_the_line_takes_and_leaves_the_property() {
        let mut star = engram("Star");
        let before = star.clone();
        let mut pins = Vec::new();
        for (line, says) in [
            (
                "OutlineStyle = Wavy",
                "line 1: `OutlineStyle` is one of Solid, Dashed, Dotted",
            ),
            (
                "Fill = yes",
                "line 1: `Fill` is on or off: write `true` or `false`",
            ),
            (
                "Colour = red",
                "line 1: `Colour` is a colour such as #4FB3FF",
            ),
            (
                "FillAlpha = Width / 2",
                "line 1: `FillAlpha` takes a number, and no formula",
            ),
            (
                "\nFill = false\nFill = true",
                "line 3: `Fill` is written twice",
            ),
        ] {
            let error = typed(&mut star, &mut pins, line).unwrap();
            assert!(error.starts_with(says), "{error}");
        }
        star.look.fill = before.look.fill;
        assert_eq!(star, before);

        let mut crosshair = engram("Crosshair");
        let error = typed(&mut crosshair, &mut pins, "CentreGap = 6\nx = 1").unwrap();
        assert!(
            error.starts_with("line 2: Crosshair is drawn by the app"),
            "{error}"
        );
        assert_eq!(
            crosshair.setting("CentreGap"),
            Some(SettingValue::Number(6.0))
        );
    }

    #[test]
    fn colours_words_and_fonts_are_typed_as_their_lines_write_them() {
        let mut text_box = engram("Text box");
        let mut pins = Vec::new();
        let lines = "Colour = #FF000080\nOutlineColour = #00FF00\nText = \"Speed \\\"now\\\"\"\nFont = \"Bundled font\"";
        assert_eq!(typed(&mut text_box, &mut pins, lines), None);
        assert_eq!(
            text_box.look.color,
            Paint::Solid(Rgba {
                r: 255,
                g: 0,
                b: 0,
                a: 0x80
            })
        );
        assert_eq!(text_box.look.outline_color, Some(Rgba::opaque(0, 255, 0)));
        assert_eq!(text_box.shape().text().unwrap().content, "Speed \"now\"");
        assert_eq!(text(&text_box, &pins), lines);

        let error = typed(
            &mut text_box,
            &mut pins,
            "OutlineColour = Colour\nFont = \"Nope\"",
        );
        assert!(
            error
                .unwrap()
                .starts_with("line 2: this computer has no font called \"Nope\"")
        );
        assert_eq!(text_box.look.outline_color, None);
    }

    #[test]
    fn a_lines_points_and_bend_are_typed_with_numbers_or_formulas() {
        let mut line = engram("Line");
        let mut pins = Vec::new();
        assert_eq!(
            text(&line, &pins),
            "BendAmount = 0\n\nStart = (-30, 0)\nEnd = (30, 0)"
        );
        let lines = "BendAmount = 20\n\nStart = (0, BendAmount * 5)\nEnd = (40, 0)";
        assert_eq!(typed(&mut line, &mut pins, lines), None);
        assert_eq!(
            line.number("StartY").unwrap().formula,
            Some("BendAmount * 5")
        );
        assert_eq!(line.setting("BendAmount"), Some(SettingValue::Number(20.0)));
        assert_eq!(text(&line, &pins), lines);
        assert_eq!(check(&line, lines).results, [(2, "= (0, 100)".to_owned())]);

        for (wrong, says) in [
            ("End = (1, 2, 3)", "line 1: write a point as `End = (x, y)`"),
            ("End = 4", "line 1: write a point as `End = (x, y)`"),
            ("P3 = (1, 2)", "line 1: a Line is its two points"),
        ] {
            let error = typed(&mut line, &mut pins, wrong).unwrap();
            assert!(error.starts_with(says), "{error}");
        }
        assert_eq!(line.number("EndX").unwrap().value, 40.0);
    }

    #[test]
    fn an_i_bar_is_made_exact_by_typing_its_points_with_a_clear_message_for_a_mistyped_one() {
        let mut path = engram("Path");
        let mut pins = Vec::new();
        assert_eq!(
            text(&path, &pins),
            "P1 = (-30, 10)\nP2 = (0, -10)\nP3 = (30, 10)"
        );
        let i_bar = "P1 = (0, 0)\nP2 = (0, Thickness * 50)\nP3 = (-10, 100)\nP4 = (10, 100)";
        assert_eq!(typed(&mut path, &mut pins, i_bar), None);
        assert_eq!(path.points().len(), 4);
        assert_eq!(path.number("P2Y").unwrap().formula, Some("Thickness * 50"));
        assert_eq!(path.number("P4X").unwrap().value, 10.0);
        assert_eq!(text(&path, &pins), i_bar);
        assert_eq!(check(&path, i_bar).results, [(1, "= (0, 100)".to_owned())]);

        let before = path.clone();
        for (wrong, says) in [
            (
                "P1 = (0, 0)\nP2 = (0, \nP3 = (-10, 100)\nP4 = (10, 100)",
                "line 2: write a point as `P2 = (x, y)`, each a number or a formula",
            ),
            (
                "P1 = (0, 0)\nP2 = 4",
                "line 2: write a point as `P2 = (x, y)`",
            ),
            ("P1 = (0, 0)", "a Path has two points or more"),
            (
                "P1 = (0, 0)\nP2 = (1, 1)\nup",
                "line 3: a Path is its points: write `P3 = (x, y)`",
            ),
            ("P1 = (0, Nothing)\nP2 = (1, 1)", "line 1: `P1Y`: "),
        ] {
            let mut path = before.clone();
            let error = typed(&mut path, &mut pins, wrong).unwrap();
            assert!(error.starts_with(says), "{wrong:?}: {error}");
        }
        let mut kept = before.clone();
        typed(
            &mut kept,
            &mut pins,
            "P1 = (0, 0)\nP2 = (0, \nP3 = (-10, 100)\nP4 = (10, 100)",
        );
        assert_eq!(
            kept, before,
            "a point whose line does not read stays as it is"
        );
    }

    #[test]
    fn a_path_with_breaks_and_a_bend_is_typed_and_reads_back() {
        let mut path = engram("Path");
        let mut pins = Vec::new();
        let gauge = "P1 = (0, -50)\nP2 = (0, 50)\nBend2 = 10\nBreak\nP3 = (-5, 0)\nP4 = (5, 0)\nBreak\nP5 = (-5, 25)\nP6 = (5, 25)\nBend6 = -2.5";
        assert_eq!(typed(&mut path, &mut pins, gauge), None);
        assert_eq!(path.parts(), [0..2, 2..4, 4..6]);
        let bends = |path: &Engram| -> Vec<f64> { path.joins().iter().map(|j| j.bend).collect() };
        assert_eq!(bends(&path), [0.0, 10.0, 0.0, 0.0, 0.0, -2.5]);
        assert_eq!(text(&path, &pins), gauge);

        let before = path.clone();
        for (wrong, says) in [
            (
                gauge.replace("= 10", "= Thickness"),
                "line 3: a bend is a number: write `Bend2 = 10`",
            ),
            (
                gauge.replace("Bend6", "Bend9"),
                "line 10: there is no P9, so there is no Bend9",
            ),
            (
                gauge.replace("Bend6", "Bend2"),
                "line 10: `Bend2` is written twice",
            ),
            (
                format!("{gauge}\nBreak"),
                "line 11: a `Break` goes between two points",
            ),
            (
                format!("Break\n{gauge}"),
                "line 1: a `Break` goes between two points",
            ),
        ] {
            let mut path = before.clone();
            let error = typed(&mut path, &mut pins, &wrong);
            assert_eq!(error.as_deref(), Some(says));
            assert_eq!(path.parts(), before.parts());
            assert_eq!(bends(&path)[1], 10.0, "{says}");
        }

        let joined = gauge.replace("\nBreak", "").replace("Bend2 = 10\n", "");
        assert_eq!(typed(&mut path, &mut pins, &joined), None);
        assert_eq!(
            path.parts().len(),
            1,
            "a line taken away joins and straightens"
        );
        assert_eq!(bends(&path)[1], 0.0);
    }

    #[test]
    fn a_bend_belongs_to_the_point_it_named_when_typing_began() {
        let mut path = engram("Path");
        let mut pins = Vec::new();
        let without_p2 = "P1 = (-30, 10)\nP3 = (30, 10)\nBend3 = 7";
        assert_eq!(typed(&mut path, &mut pins, without_p2), None);
        assert_eq!(
            text(&path, &pins),
            "P1 = (-30, 10)\nP2 = (30, 10)\nBend2 = 7"
        );
    }

    #[test]
    fn a_path_has_a_piece_for_each_bend_and_one_for_a_break() {
        let mut path = engram("Path");
        let mut pins = Vec::new();
        let lines = "P1 = (0, 0)\nP2 = (9, 0)\nBend2 = 4\nBreak\nP3 = (0, 9)\nP4 = (9, 9)";
        typed(&mut path, &mut pins, lines);
        let hints: Vec<String> = bends(&path).into_iter().map(|piece| piece.hint).collect();
        assert_eq!(
            hints[..4],
            [
                "Bend1 = 0: from P2 to P1 while Closed is on",
                "Bend2 = 4: from P1 to P2",
                "Bend3 = 0: from P4 to P3 while Closed is on",
                "Bend4 = 0: from P3 to P4",
            ]
        );
        assert_eq!(hints.len(), 5);
        assert!(bends(&engram("Line")).is_empty());
    }

    #[test]
    fn a_paths_line_keeps_its_point_by_the_name_it_had_when_typing_began() {
        let mut path = engram("Path");
        path.set_in_synapse("P3", true);
        let (mut pins, mut points) = (Vec::new(), PointsTyped::new(&path));
        let fonts = SystemFonts::none();
        let mut type_in =
            |path: &mut Engram, text: &str| type_text(path, (&mut pins, &mut points), text, &fonts);
        let names = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
            let owned = pairs
                .iter()
                .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()));
            owned.collect()
        };

        let done = type_in(&mut path, "P1 = (-30, 10)\nP3 = (30, 10)");
        assert_eq!(done.wrong, None);
        assert_eq!(done.renumbered.renamed, names(&[("P3", "P2")]));
        assert_eq!(done.renumbered.gone, ["P2"]);
        assert!(
            path.in_synapse("P2") && !path.in_synapse("P3"),
            "P3's switch went along"
        );

        let done = type_in(&mut path, "P1 = (-30, 10)\nP3 = (30, 11)");
        assert!(done.renumbered.is_empty(), "still named P3, it is P2 now");
        assert_eq!(path.number("P2Y").unwrap().value, 11.0);

        let done = type_in(&mut path, "P1 = (-30, 10)\nP3 = (30, 11)\nP3 = (5, 5)");
        assert!(
            done.renumbered.is_empty(),
            "a name used again is a new point, last"
        );
        assert_eq!(path.points().len(), 3);
        assert_eq!(path.number("P3X").unwrap().value, 5.0);

        let back = "P1 = (-30, 10)\nP2 = (0, -10)\nP3 = (30, 11)\nP3 = (5, 5)";
        let done = type_in(&mut path, back);
        assert_eq!(
            done.renumbered.renamed,
            names(&[("P2", "P3"), ("P3", "P4")])
        );
        assert!(path.in_synapse("P3"), "P3 has its own switch again");
        assert_eq!(path.points().len(), 4);
    }

    #[test]
    fn editing_a_presets_formula_makes_a_custom_shape_from_it() {
        let mut star = engram("Star");
        star.set_number("PointCount", 7.0);
        let mut pins = Vec::new();
        let formula = custom_shape::preset_formula(star.shape()).unwrap();
        let edited = format!(
            "Colour = #FFCC00\n\n{}",
            formula.replace("i % 2 == 0", "i % 2 == 1")
        );
        assert_eq!(typed(&mut star, &mut pins, &edited), None);
        assert_eq!(star.made_from(), Some("Star"));
        assert_eq!(star.custom_formula(), Some(edited.as_str()));
        assert_eq!(star.setting("PointCount"), Some(SettingValue::Number(7.0)));
        assert_eq!(
            star.setting("Steps"),
            Some(SettingValue::Number(STEPS_FROM_A_PRESET))
        );
        assert_eq!(star.look.color, Paint::Solid(Rgba::opaque(0xFF, 0xCC, 0)));
        assert!(pins.is_empty());
        assert_eq!(
            text(&star, &pins),
            edited,
            "the custom shape's text is its formula"
        );
        assert_eq!(
            check(&star, &edited).error,
            None,
            "the look line is not drawn"
        );

        star.look.color = Paint::Solid(Rgba::WHITE);
        let before = star.clone();
        star.look.color = Paint::Solid(Rgba::opaque(0, 0, 0xFF));
        custom_shape::follow_boxes(&mut star, &before);
        assert!(
            star.custom_formula()
                .unwrap()
                .starts_with("Colour = #0000FF\n")
        );
    }

    #[test]
    fn a_flower_is_made_as_a_custom_formula() {
        let mut flower = engram("Custom formula");
        let mut pins = Vec::new();
        let lines = "Size = 30\nPetals = 5\nr = Size * (1 + 0.3 * cos(t * Petals * 2 * pi))\nx = cos(t * 2 * pi) * r\ny = sin(t * 2 * pi) * r";
        assert_eq!(typed(&mut flower, &mut pins, lines), None);
        assert_eq!(flower.setting("Petals"), Some(SettingValue::Number(5.0)));
        assert_eq!(check(&flower, lines).error, None);
        let drawn = custom_shape::CustomShape::of(&flower).unwrap();
        let far = drawn
            .points()
            .iter()
            .map(|[x, y]| x.hypot(*y))
            .fold(0.0, f64::max);
        assert!((far - 39.0).abs() < 0.1, "{far}");

        let wrong = "x = cos(t * 2 * pi) * Missing\ny = t";
        assert_eq!(typed(&mut flower, &mut pins, wrong), None);
        let error = check(&flower, wrong).error.unwrap();
        assert!(
            error.starts_with("line 1: ") && error.contains("Missing"),
            "{error}"
        );
    }

    /// `circle` as after typing `now` in its text over what it shows, and the text then.
    fn over(engram: &mut Engram, now: &str) -> (String, Option<String>) {
        let mut points = PointsTyped::new(engram);
        let mut pins = Vec::new();
        let done = type_text(engram, (&mut pins, &mut points), now, &SystemFonts::none());
        (done.text.unwrap_or_else(|| now.to_owned()), done.wrong)
    }

    #[test]
    fn with_both_locked_sizes_in_the_text_the_line_that_is_not_typed_follows() {
        let mut circle = engram("Circle");
        let formula = custom_shape::preset_formula(circle.shape()).unwrap();
        let of =
            |width: &str, height: &str| format!("Width = {width}\nHeight = {height}\n\n{formula}");
        // Key by key, through 0 and through a number that is not written as it is typed.
        for (typed, width, height) in [
            (of("2", "20"), "2", "2"),
            (of("0", "2"), "0", "0"),
            (of("0.", "0"), "0.", "0"),
            (of("0.5", "0"), "0.5", "0.5"),
            (of("50.", "0.5"), "50.", "50"),
            (of("50.", "3"), "3", "3"),
            (of("CornerRadius +", "3"), "CornerRadius +", "3"),
            (of("5 * 6", "3"), "5 * 6", "30"),
        ] {
            let (shown, _) = over(&mut circle, &typed);
            assert_eq!(shown, of(width, height), "typed {typed}");
        }
        let (_, wrong) = over(&mut circle, &of("5 * 6", "40"));
        let wrong = wrong.unwrap();
        assert!(wrong.starts_with("line 2: Height follows Width"), "{wrong}");
        assert_eq!(circle.number("Width").unwrap().formula, Some("5 * 6"));
        let pins = ["Width".to_owned(), "Height".to_owned()];
        assert_eq!(text(&circle, &pins), of("5 * 6", "30"));
        assert_eq!(circle.custom_formula(), None, "still the preset");
    }

    #[test]
    fn a_custom_shape_made_from_a_circle_keeps_its_lock_in_its_formula_too() {
        let mut circle = engram("Circle");
        let formula = custom_shape::preset_formula(circle.shape()).unwrap();
        let of = |width: &str, height: &str| {
            format!("Width = {width}\nHeight = {height}\n{formula}\nr = 1")
        };
        over(&mut circle, &of("50", "20"));
        assert_eq!(circle.custom_formula(), Some(of("50", "50").as_str()));
        over(&mut circle, &of("50", "10"));
        assert_eq!(circle.custom_formula(), Some(of("10", "10").as_str()));
        over(&mut circle, &of("Steps / 84", "10"));
        assert_eq!(circle.follower(), Some(Size::Height));
        let (shown, wrong) = over(&mut circle, &of("Steps / 84", "30"));
        assert!(wrong.is_some());
        assert_eq!(shown, of("Steps / 84", "30"), "left as it is typed");
        let kept = of("Steps / 84", "10");
        assert_eq!(circle.custom_formula(), Some(kept.as_str()));
    }
}
