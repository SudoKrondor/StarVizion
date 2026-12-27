//! An Engram in the StarCalc area of its editor (Refactor 23b; plan 1.5a, D76): each of its
//! properties as a line, `Name = value`, a typed line put back into its property, and the text of
//! the whole area. For a custom shape that text is its formula, which is saved; for any other shape
//! it is the lines dropped in, which belong to the open tab, over the preset's formula or a Line's
//! two points.

use starvizion_model::{
    Engram, FIELD_COLOUR, FIELD_DASH_SPACING, FIELD_FILL, FIELD_FILL_ALPHA, FIELD_OUTLINE,
    FIELD_OUTLINE_ALPHA, FIELD_OUTLINE_COLOUR, FIELD_OUTLINE_ON, FIELD_TEXT, FIELD_VISIBLE,
    LIST_PROPERTIES, LOOK_PROPERTIES, Paint, Rgba, Setting, SettingValue, Shape, ValueType,
    list_options,
};
use starvizion_starcalc::{Arity, VizletSize, number_functions};

use crate::custom_shape;
use crate::engram_formulas;
use crate::engram_rows::{BUNDLED_FONT, LONGEST};
use crate::fonts::SystemFonts;
use crate::starcalc_area::{Group, Piece};

/// How many steps a preset made custom is drawn in.
// WHY: a corner is sharp only where a step falls on it (Refactor 22b). 840 is a multiple of the corners
// of every preset as it is made (3, 4, 5, 6, 7, 8, 10, 12 and 24), so none is cut off (Refactor 23b).
pub const STEPS_FROM_A_PRESET: f64 = 840.0;

/// The property a Text's font is set by, which has no In Synapse switch (Refactor 7b).
const FONT: &str = "Font";
/// The setting a Line's bend is, whose line its text always has.
const BEND: &str = "BendAmount";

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
    /// A Line's point: `Start = (x, y)`.
    Point,
}

/// What the area holds under the lines of the properties.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Body {
    /// A custom shape: its formula is the whole text.
    Custom,
    /// A preset's formula; editing it makes a custom shape.
    Formula(&'static str),
    /// A Line's two points.
    Points,
    /// A shape the app draws in its own way, such as Crosshair or Text: only property lines.
    Native,
}

/// The properties of `engram` the area writes, by the name formulas read them by: WHAT IT DRAWS
/// (its settings, its own lists, a Text's words and font, a Line's points), then LOOK.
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
    if matches!(engram.shape(), Shape::Line(_)) {
        let points = (0..engram.points().len()).map(|index| engram.point_name(index));
        draws.extend(points.map(|name| (name, Kind::Point)));
    }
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
pub fn written(engram: &Engram, name: &str) -> Option<String> {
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
    size: VizletSize,
    fonts: &SystemFonts,
) -> Result<(), String> {
    let kind = kind_of(engram, name).ok_or_else(|| format!("`{name}` is not on this Engram"))?;
    if written(engram, name).as_deref() == Some(typed) {
        return Ok(());
    }
    match kind {
        Kind::Number if engram.setting(name).is_some() => set_number(engram, (name, typed), size),
        Kind::Number => set_look_number(engram, name, typed),
        Kind::OnOff => set_on_off(engram, name, typed),
        Kind::Option => set_option(engram, name, typed),
        Kind::Colour => set_colour(engram, name, typed),
        Kind::Words => set_words(engram, name, typed, fonts),
        Kind::Point => set_point(engram, name, typed, size),
    }
}

/// A number, or a formula, which leaves the number it had to fall back on.
fn set_number(
    engram: &mut Engram,
    (name, typed): (&str, &str),
    size: VizletSize,
) -> Result<(), String> {
    if let Ok(number) = typed.parse::<f64>()
        && number.is_finite()
    {
        engram.set_number(name, number);
        return Ok(());
    }
    let shown = engram.number(name).map_or(0.0, |number| number.value);
    engram_formulas::set_formula(engram, (name, typed), shown, size);
    match engram_formulas::worked_out(engram, size).error(name) {
        Some(error) => Err(format!("`{name}`: {error}")),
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

fn set_point(engram: &mut Engram, name: &str, typed: &str, size: VizletSize) -> Result<(), String> {
    let wrong = || format!("write a point as `{name} = (x, y)`, each a number or a formula");
    let inside = typed
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
        .ok_or_else(wrong)?;
    let [x, y] = split_at_comma(inside).ok_or_else(wrong)?;
    if x.is_empty() || y.is_empty() {
        return Err(wrong());
    }
    set_number(engram, (&format!("{name}X"), x), size)?;
    set_number(engram, (&format!("{name}Y"), y), size)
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
    if matches!(engram.shape(), Shape::Line(_)) {
        return Body::Points;
    }
    match custom_shape::preset_formula(engram.shape()) {
        Some(formula) => Body::Formula(formula),
        None => Body::Native,
    }
}

/// The text of the area as `engram` is now. For a custom shape it is its formula. For another, a line
/// for each property in `pins`, then the preset's formula or a Line's points; a Line's always has
/// its bend.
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
            let points = (0..engram.points().len()).map(|index| engram.point_name(index));
            let lines =
                points.filter_map(|name| Some(format!("{name} = {}", written(engram, &name)?)));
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

/// The properties `pins` names that `engram` has, a Line's points left out, with a Line's bend first
/// if it is not among them.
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

/// Puts the text `typed` into `engram`: each line that names a property sets it, and `pins` become
/// those lines, for a shape that is not custom. A custom shape's formula becomes `typed`. A preset's
/// formula changed in it, and not only taken away, makes the Engram a custom shape made from that
/// preset, drawn by `typed`.
/// Returns the first thing wrong with a line that sets a property, or with what else a shape that
/// is not custom was given; the property keeps its value.
pub fn type_text(
    engram: &mut Engram,
    pins: &mut Vec<String>,
    typed: &str,
    (size, fonts): (VizletSize, &SystemFonts),
) -> Option<String> {
    let body = body(engram);
    let mut wrong = None;
    let mut named: Vec<&str> = Vec::new();
    let mut others: Vec<(usize, &str)> = Vec::new();
    for (index, line, halves) in said(typed) {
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
        if value.is_empty() || by_formula {
            continue;
        }
        if let Err(error) = set(engram, (name, value), size, fonts) {
            wrong.get_or_insert(format!("line {}: {error}", index + 1));
        }
    }
    *pins = named.iter().map(|name| (*name).to_owned()).collect();
    let other = match body {
        Body::Custom => {
            custom_shape::type_formula(engram, typed, size);
            None
        }
        // WHY: with no line of the formula left, there is nothing to draw a custom shape by; the
        // preset's drawing stays, and its formula is shown again (ours).
        Body::Formula(formula) => {
            let edited = !same_lines(others.iter().map(|(_, line)| *line), formula);
            if edited && !others.is_empty() {
                make_custom(engram, typed, size);
                pins.clear();
            }
            None
        }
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
    wrong.or(other)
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
fn make_custom(engram: &mut Engram, typed: &str, size: VizletSize) {
    engram.make_custom("");
    engram.set_number("Steps", STEPS_FROM_A_PRESET);
    custom_shape::type_formula(engram, typed, size);
}

/// What the text shows beside its lines and under them.
#[derive(Debug, Default, PartialEq)]
pub struct Check {
    /// Beside each line whose property has a formula, what that gives now: `= 40`.
    pub results: Vec<(usize, String)>,
    /// The first thing wrong, with its line.
    pub error: Option<String>,
}

/// What `text`, the area's as it is shown, gives in a Vizlet of this size.
pub fn check(engram: &Engram, text: &str, size: VizletSize) -> Check {
    let now = engram_formulas::worked_out(engram, size);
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
        && let Some(error) = custom_shape::error(&now.engram, size)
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

/// The pieces beside the text: every property, `t` where the shape has a formula, the Vizlet's size,
/// the functions an Engram may use, and the signs.
pub fn pieces(engram: &Engram, size: VizletSize) -> Vec<Group> {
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
    let vizlet = vec![
        named(
            "VizletWidth",
            &format!("VizletWidth: the window's width, now {}", size.width),
        ),
        named(
            "VizletHeight",
            &format!("VizletHeight: the window's height, now {}", size.height),
        ),
    ];
    vec![
        Group {
            title: draws_title,
            pieces: draws,
        },
        Group {
            title: look_title,
            pieces: look.into_iter().map(property).collect(),
        },
        Group {
            title: "VIZLET",
            pieces: vizlet,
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

    const SIZE: VizletSize = VizletSize {
        width: 300.0,
        height: 200.0,
    };

    fn engram(preset: &str) -> Engram {
        let preset = Preset::named(preset).unwrap();
        Engram::new("Any", preset, Look::solid(Rgba::WHITE))
    }

    fn typed(engram: &mut Engram, pins: &mut Vec<String>, text: &str) -> Option<String> {
        type_text(engram, pins, text, (SIZE, &SystemFonts::none()))
    }

    #[test]
    fn every_property_of_every_shape_is_a_piece_whose_line_sets_it_as_it_is() {
        for preset in PRESETS {
            let mut engram = engram(preset.name());
            let before = engram.clone();
            let groups = pieces(&engram, SIZE);
            let [(_, draws), (_, look)] = properties(&engram);
            for (name, _) in draws.iter().chain(&look) {
                let value = written(&engram, name).unwrap();
                let line = format!("{name} = {value}");
                let mut all = groups.iter().flat_map(|group| &group.pieces);
                let piece = all.find(|piece| piece.label == *name);
                assert_eq!(piece.and_then(|p| p.alone.as_deref()), Some(line.as_str()));
                let fonts = SystemFonts::none();
                set(&mut engram, (name, &value), SIZE, &fonts)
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
        let check = check(&ellipse, &text_typed, SIZE);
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
        let lines = "BendAmount = 20\n\nStart = (0, VizletHeight / 2)\nEnd = (40, 0)";
        assert_eq!(typed(&mut line, &mut pins, lines), None);
        assert_eq!(
            line.number("StartY").unwrap().formula,
            Some("VizletHeight / 2")
        );
        assert_eq!(line.setting("BendAmount"), Some(SettingValue::Number(20.0)));
        assert_eq!(text(&line, &pins), lines);
        assert_eq!(
            check(&line, lines, SIZE).results,
            [(2, "= (0, 100)".to_owned())]
        );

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
            check(&star, &edited, SIZE).error,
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
        assert_eq!(check(&flower, lines, SIZE).error, None);
        let drawn = custom_shape::CustomShape::of(&flower, SIZE).unwrap();
        let far = drawn
            .points()
            .iter()
            .map(|[x, y]| x.hypot(*y))
            .fold(0.0, f64::max);
        assert!((far - 39.0).abs() < 0.1, "{far}");

        let wrong = "x = cos(t * 2 * pi) * Missing\ny = t";
        assert_eq!(typed(&mut flower, &mut pins, wrong), None);
        let error = check(&flower, wrong, SIZE).error.unwrap();
        assert!(
            error.starts_with("line 1: ") && error.contains("Missing"),
            "{error}"
        );
    }
}
