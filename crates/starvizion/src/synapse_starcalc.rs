//! A Synapse as one text, in the StarCalc area of its editor (Refactor 25b; plan 1.6, D76): its
//! Variables, a line `Name = formula` for each property, and the Multiplier box, whose lines start
//! further in than the others. [`text`] writes it, [`read`] takes it apart, and [`apply`] puts it into
//! the Synapse, so the node, Selected Node and the text show the same formulas.
//!
//! Plain data, tested without a window.

use std::collections::HashSet;
use std::ops::Range;

use starvizion_model::{
    Engram, FIELD_CANVAS, FIELD_OUTER_GLOW_COLOUR, FIELD_OUTLINE_COLOUR, FIELD_TEXT, Graph,
    KINESIS_PROPERTIES, LOOK_PROPERTIES, Library, Local, NodeId, Synapse, ValueType,
    is_glia_property,
};
use starvizion_starcalc::{
    Color, LocalError, VIZLET_HEIGHT, VIZLET_WIDTH, Value, functions, shape_lines,
};

use crate::engram_formulas;
use crate::engram_starcalc::{plain, quoted, signs, written};
use crate::multiplier::{self, Plan};
use crate::plugins::{self, Plugins};
use crate::starcalc_area::{Group, Piece, first_gap};
use crate::synapse_check::{
    PluggedNodes, PluginInput, build_with_copies, engram_fields, engram_takes, formula_messages,
    numbered_name,
};
use crate::synapse_rows::{self, NodeOf, PropertyRow, area_rows, property_rows, set_row_formula};

/// How far in the lines under an Engram start.
const INDENT: &str = "  ";
/// What a line that names nothing is told.
const NOT_A_LINE: &str = "start the line with a name and `=`, such as `Width = 40`";

/// What is plugged into a Synapse.
pub struct On<'a> {
    /// Every Engram that comes in, also through another Synapse.
    pub reaching: Vec<&'a Engram>,
    /// Those plugged straight in, which can be copied.
    straight: Vec<&'a Engram>,
    /// Each of `reaching` that is plugged straight in, with its own formulas worked out.
    resolved: Vec<Option<Engram>>,
    plugged: PluggedNodes<'a>,
    plugins: Vec<PluginInput>,
}

impl<'a> On<'a> {
    pub fn new(graph: &Graph, node: NodeId, library: &'a Library, plugins: Plugins) -> On<'a> {
        let reaching = synapse_rows::engrams_reaching(graph, node, library);
        let straight = multiplier::straight_engrams(graph, node, library);
        let resolved = reaching.iter().map(|engram| {
            let is_straight = straight.iter().any(|met| met.id() == engram.id());
            is_straight.then(|| engram_formulas::resolved(engram))
        });
        On {
            resolved: resolved.collect(),
            reaching,
            straight,
            plugged: synapse_rows::plugged_on(graph, node, library),
            plugins: plugins::inputs_of(graph, node, plugins),
        }
    }

    pub fn rows(&self, synapse: &Synapse) -> Vec<PropertyRow> {
        let rows = property_rows(synapse, &self.reaching, self.plugged);
        area_rows(synapse).chain(rows).collect()
    }

    /// What the Engrams that can be copied go by.
    fn names(&self) -> Vec<String> {
        multiplier::box_names(&self.straight)
    }
}

/// The text, taken apart.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Read {
    pub lines: Vec<Line>,
    pub copies: Copied,
    /// The lines that say nothing the Synapse can keep, and why.
    refused: Vec<(usize, String)>,
}

/// A line with a name, and what goes on under it.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Which line of the text it starts on, from 0.
    pub index: usize,
    pub name: String,
    pub formula: String,
    pub sets: Sets,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sets {
    Variable,
    Property,
}

/// The lines for copies: what the Multiplier box holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Copied {
    pub text: String,
    /// Which line of the whole text each of its lines is.
    pub lines: Vec<usize>,
}

impl Copied {
    fn add(&mut self, index: usize, line: &str) {
        if !self.lines.is_empty() {
            self.text.push('\n');
        }
        self.text.push_str(line);
        self.lines.push(index);
    }
}

impl Read {
    /// Adds the line at `index`, `name = formula`, or why it can set nothing.
    fn add(
        &mut self,
        (index, name, formula): (usize, &str, &str),
        sets: Result<Sets, String>,
    ) -> Place {
        match sets {
            Ok(sets) => {
                self.lines.push(Line {
                    index,
                    name: name.to_owned(),
                    formula: formula.to_owned(),
                    sets,
                });
                Place::after(formula)
            }
            Err(why) => {
                self.refused.push((index, why));
                Place::Whole
            }
        }
    }

    /// Adds the line at `index` to the formula above it.
    fn go_on(&mut self, index: usize, line: &str) -> Place {
        match self.lines.last_mut() {
            Some(above) => above.formula = format!("{} {line}", above.formula),
            None => self.refused.push((index, NOT_A_LINE.to_owned())),
        }
        Place::after(line)
    }

    pub fn property(&self, field: &str) -> Option<&Line> {
        let mut lines = self.lines.iter();
        lines.find(|line| line.sets == Sets::Property && line.name == field)
    }

    pub fn variables(&self) -> impl Iterator<Item = &Line> {
        let lines = self.lines.iter();
        lines.filter(|line| line.sets == Sets::Variable)
    }
}

/// The text of `synapse`: its Variables, the rows with a formula and those named in `pins`, in the
/// order of the node, then its copies.
pub fn text(synapse: &Synapse, rows: &[PropertyRow], pins: &[String], on: &On) -> String {
    let mut lines: Vec<String> = Vec::new();
    for (index, local) in synapse.locals.iter().enumerate() {
        if is_writable(synapse, index) {
            lines.push(format!(
                "{} = {}",
                local.name,
                on_one_line(&local.expression)
            ));
        }
    }
    for row in rows {
        match &row.formula {
            Some(formula) => lines.push(format!("{} = {}", row.field, on_one_line(formula))),
            None if pins.contains(&row.field) => {
                lines.push(format!("{} = {}", row.field, own(row, on)));
            }
            None => {}
        }
    }
    let copies = tidy(&synapse.copies.text, &on.names());
    if !copies.is_empty() {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push(copies);
    }
    lines.join("\n")
}

/// Whether the Variable at `index` can be a line: Selected Node takes any words for a name, and one
/// name twice.
fn is_writable(synapse: &Synapse, index: usize) -> bool {
    let name = &synapse.locals[index].name;
    let is_first = synapse.locals[..index]
        .iter()
        .all(|above| above.name != *name);
    is_first && named_line(&format!("{name} = 0")).is_some_and(|(read, _)| read == name)
}

fn on_one_line(formula: &str) -> String {
    let lines = formula.lines().map(str::trim);
    lines
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The value of `row` as it is on its nodes, as a formula: what a line that is not changed says. An
/// Engram that comes through another Synapse, or several with different values, have it by name.
pub fn own(row: &PropertyRow, on: &On) -> String {
    if row.field == FIELD_CANVAS {
        // WHY: a Text canvas has no words of its own (D68).
        return String::new();
    }
    // WHY: a glow without a colour of its own has that of each Engram, which no one value says.
    let glows_as_drawn = row.field == FIELD_OUTER_GLOW_COLOUR
        && (on.plugged.glia).is_some_and(|glia| glia.outer_glow_colour.is_none());
    if let Some(on_node) = row.on_node.as_ref().filter(|_| !glows_as_drawn) {
        return on_node.value.formula();
    }
    let mut values: Vec<Option<String>> = Vec::new();
    let engrams = on.reaching.iter().zip(&on.resolved);
    for (_, resolved) in engrams.filter(|(engram, _)| engram_takes(&row.field, engram, on.plugged))
    {
        let value = resolved
            .as_ref()
            .and_then(|engram| value_of(engram, &row.field));
        if !values.contains(&value) {
            values.push(value);
        }
    }
    match &values[..] {
        [Some(value)] => value.clone(),
        _ => by_name(row),
    }
}

/// What the property `field` of `engram`, its formulas worked out, is now; `None` if no plain value
/// says it.
fn value_of(engram: &Engram, field: &str) -> Option<String> {
    if field == FIELD_OUTLINE_COLOUR && engram.look.outline_color.is_none() {
        return None;
    }
    if let Some(number) = engram.number(field) {
        return Some(number.value.to_string());
    }
    written(engram, field)
}

/// How a formula reads the value `row` has on its nodes: `engram.Width`, `kinesis.PositionX`.
fn by_name(row: &PropertyRow) -> String {
    let owner = match row.on_node.as_ref().map(|on_node| on_node.of) {
        Some(NodeOf::Kinesis) => "kinesis",
        Some(NodeOf::Glia) => "glia",
        // WHY: every formula but the four of the size and place reads it by its name alone.
        Some(NodeOf::Synapse) => return row.field.clone(),
        None => "engram",
    };
    format!("{owner}.{}", row.field)
}

/// The text of a Multiplier box with the lines under each Engram further in, line for line.
fn tidy(copies: &str, names: &[String]) -> String {
    let lines = copies.trim_end().lines().skip(blank_above(copies));
    let lines = lines.map(|line| match line.trim() {
        "" => String::new(),
        line if starts_copies(line, names) => line.to_owned(),
        line => format!("{INDENT}{line}"),
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// How many blank lines a Multiplier box starts with, which the text leaves out.
fn blank_above(copies: &str) -> usize {
    let lines = copies.lines();
    lines.take_while(|line| line.trim().is_empty()).count()
}

/// Whether `line` starts the copies of an Engram, or is meant to: a name, `*` and how many.
fn starts_copies(line: &str, names: &[String]) -> bool {
    let is_engram = |name: &String| {
        let rest = line.strip_prefix(name.as_str()).map(str::trim_start);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('*'))
    };
    let is_other = || {
        let starts = line.starts_with(|c: char| c.is_alphabetic());
        starts && line.contains('*') && named_line(line).is_none()
    };
    names.iter().any(is_engram) || is_other()
}

/// `line` as its name and what follows its `=`.
fn named_line(line: &str) -> Option<(&str, &str)> {
    let line = shape_lines(line).next()?.ok()?;
    Some((line.name, line.expression))
}

/// Takes `text` apart for `synapse`, whose rows are `rows`.
pub fn read(text: &str, synapse: &Synapse, rows: &[PropertyRow], on: &On) -> Read {
    let names = on.names();
    let mut read = Read::default();
    let mut place = Place::Whole;
    for (index, whole) in text.lines().enumerate() {
        let line = whole.trim();
        let is_further_in = whole.starts_with(char::is_whitespace);
        if place == Place::Copies && (line.is_empty() || is_further_in) {
            read.copies.add(index, whole);
            continue;
        }
        if line.is_empty() {
            continue;
        }
        let named = named_line(line);
        let goes_on =
            place == Place::Unfinished || (place == Place::Whole && goes_on_from_above(line));
        place = if named.is_none() && goes_on {
            read.go_on(index, line)
        } else if starts_copies(line, &names) {
            read.copies.add(index, whole);
            Place::Copies
        } else if let Some((name, formula)) = named {
            let sets = sets(name, &read, synapse, rows, on);
            read.add((index, name, formula), sets)
        } else {
            read.refused.push((index, NOT_A_LINE.to_owned()));
            Place::Whole
        };
    }
    read.copies.text.truncate(read.copies.text.trim_end().len());
    read
}

/// Where the next line of the text is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Among the lines for the whole Synapse.
    Whole,
    /// There too, under a line that ends in a sign and so goes on.
    Unfinished,
    /// Under an Engram, among the lines for its copies.
    Copies,
}

impl Place {
    fn after(formula: &str) -> Place {
        match ends_in_a_sign(formula) {
            true => Place::Unfinished,
            false => Place::Whole,
        }
    }
}

fn ends_in_a_sign(line: &str) -> bool {
    line.ends_with(|c: char| "+-*/%^(,?:<>=&|!".contains(c))
}

fn goes_on_from_above(line: &str) -> bool {
    line.starts_with(|c: char| "+-*/%^),?:<>=&|!".contains(c))
}

/// What a line called `name` sets, with `above` read already; why it can set nothing, if so.
fn sets(
    name: &str,
    above: &Read,
    synapse: &Synapse,
    rows: &[PropertyRow],
    on: &On,
) -> Result<Sets, String> {
    let is_row = rows.iter().any(|row| row.field == name);
    let is_variable = synapse.locals.iter().any(|local| local.name == name);
    let mut met = above.lines.iter().filter(|line| line.name == name);
    // WHY: an Engram can bring a property called as a Variable there was already. The Variable's line
    // comes first.
    match (met.next(), met.next()) {
        (None, _) if is_variable => return Ok(Sets::Variable),
        (None, _) if is_row => return Ok(Sets::Property),
        (Some(first), None) if is_row && is_variable && first.sets == Sets::Variable => {
            return Ok(Sets::Property);
        }
        (Some(_), _) => return Err(format!("{name} has a line above already")),
        _ => {}
    }
    if [multiplier::OFFSET_X, multiplier::OFFSET_Y].contains(&name) {
        return Err(format!(
            "{name} moves copies: put it under an Engram, such as `Circle * 4`, with a space in front"
        ));
    }
    match refusal(name, on) {
        Some(why) => Err(why),
        None => Ok(Sets::Variable),
    }
}

/// Why the property `name`, which has no row, cannot be set; `None` if it is no property.
fn refusal(name: &str, on: &On) -> Option<String> {
    let of_node = KINESIS_PROPERTIES.contains(&name) || is_glia_property(name);
    let of_any = LOOK_PROPERTIES.contains(&name) || [FIELD_TEXT, FIELD_CANVAS].contains(&name);
    let having = on
        .reaching
        .iter()
        .filter(|engram| engram.has_property(name));
    let having: Vec<&str> = having.map(|engram| engram.name.as_str()).collect();
    if !of_node && !of_any && having.is_empty() {
        return None;
    }
    if on.reaching.is_empty() {
        return Some(format!("plug an Engram in to set {name}"));
    }
    if of_node {
        return multiplier::node_refusal(name, on.plugged);
    }
    Some(match &having[..] {
        [] => format!("no Engram here has {name}"),
        having => format!("switch on In Synapse for {name} on {}", having.join(", ")),
    })
}

/// What is wrong with a Synapse's formulas.
#[derive(Debug, Default)]
struct Wrong {
    /// By the Variable's place in the Synapse, and whether it is its name.
    variables: Vec<Option<(String, bool)>>,
    fields: std::collections::HashMap<String, String>,
    /// By the line of the box.
    copies: Vec<(usize, String)>,
}

impl Wrong {
    fn of(synapse: &Synapse, on: &On) -> Wrong {
        let plan = Plan::of(&synapse.copies, &on.straight, on.plugged);
        let fields = engram_fields(on.reaching.iter().copied(), on.plugged);
        let (_, check) = build_with_copies(synapse, &fields, &on.plugins, &plan);
        let variable = |error: Option<LocalError>| {
            error.map(|error| (error.to_string(), matches!(error, LocalError::Name(_))))
        };
        let copies = check.copies.into_iter();
        Wrong {
            variables: check.locals.into_iter().map(variable).collect(),
            fields: formula_messages(synapse, &on.reaching, (on.plugged, &on.plugins)),
            copies: copies.map(|error| (error.index, error.message)).collect(),
        }
    }

    /// What is wrong, by name, to compare two Synapses.
    fn parts(&self, synapse: &Synapse) -> HashSet<String> {
        let variables = synapse.locals.iter().zip(&self.variables);
        let variables = variables.filter(|(_, wrong)| wrong.is_some());
        let mut parts: HashSet<String> = variables
            .map(|(local, _)| format!("variable {}", local.name))
            .collect();
        parts.extend(self.fields.keys().cloned());
        parts.extend((!self.copies.is_empty()).then(|| "copies".to_owned()));
        parts
    }
}

/// `synapse` with everything `read` says, also what is wrong. The Variables come in the order of
/// their lines, before those that cannot be a line.
fn as_typed(synapse: &Synapse, read: &Read, rows: &[PropertyRow], on: &On) -> Synapse {
    let mut typed = synapse.clone();
    typed.locals = read
        .variables()
        .map(|line| {
            let mut stored = synapse.locals.iter();
            let same = stored.find(|local| {
                local.name == line.name && on_one_line(&local.expression) == line.formula
            });
            same.cloned().unwrap_or_else(|| Local {
                name: line.name.clone(),
                expression: line.formula.clone(),
            })
        })
        .collect();
    let others = (0..synapse.locals.len()).filter(|&index| !is_writable(synapse, index));
    (typed.locals).extend(others.map(|index| synapse.locals[index].clone()));
    for row in rows {
        let stored = row.formula.as_deref();
        match read.property(&row.field).map(|line| line.formula.as_str()) {
            // WHY: a line that says what the node has, put in and not changed, follows the node.
            Some(formula) if stored.is_none() && formula == own(row, on) => {}
            Some(formula) if stored.is_some_and(|stored| on_one_line(stored) == formula) => {}
            Some("") | None => typed.slots.set_formula(&row.field, None),
            Some(formula) => typed.slots.set_formula(&row.field, Some(formula)),
        }
    }
    let names = on.names();
    if tidy(&synapse.copies.text, &names) != tidy(&read.copies.text, &names) {
        // WHY: the first copies typed are meant to be drawn; once switched off, they stay off.
        typed.copies.on |= synapse.copies.text.trim().is_empty();
        typed.copies.text.clone_from(&read.copies.text);
    }
    typed
}

/// `synapse` with what `read` says.
///
/// While the text is being typed in, a formula that is wrong is held back: the Synapse keeps the last
/// one that worked there, so the Vizlet does not jump. Once it is `done`, a wrong one goes in too, as
/// one typed on a row does.
pub fn apply(
    synapse: &Synapse,
    read: &Read,
    (rows, on): (&[PropertyRow], &On),
    done: bool,
) -> Synapse {
    let typed = as_typed(synapse, read, rows, on);
    let wrong = Wrong::of(&typed, on);
    let mut typed = match done {
        true => finished(synapse, typed, read, rows, &wrong),
        false => held_back(synapse, typed, read, rows, &wrong),
    };
    // WHY: a Variable that cannot be a line keeps its place among the others.
    if typed.locals == lines_first(synapse) {
        typed.locals.clone_from(&synapse.locals);
    }
    // WHY: what was held back may read a name that has just been changed.
    let is_worse = || {
        let before = Wrong::of(synapse, on).parts(synapse);
        !Wrong::of(&typed, on).parts(&typed).is_subset(&before)
    };
    if !done && is_worse() {
        return synapse.clone();
    }
    typed
}

/// The Variables of `synapse` that can be a line, then the others.
fn lines_first(synapse: &Synapse) -> Vec<Local> {
    let is_line = |index: &usize| is_writable(synapse, *index);
    let (lines, others): (Vec<_>, Vec<_>) = (0..synapse.locals.len()).partition(is_line);
    let all = lines.into_iter().chain(others);
    all.map(|index| synapse.locals[index].clone()).collect()
}

/// `typed` as it stays once the user is done: with what is wrong, but no new Variable whose name
/// cannot be one.
fn finished(
    synapse: &Synapse,
    mut typed: Synapse,
    read: &Read,
    rows: &[PropertyRow],
    wrong: &Wrong,
) -> Synapse {
    let mut variables = wrong.variables.iter();
    let kept = |local: &Local| synapse.locals.iter().any(|met| met.name == local.name);
    typed.locals.retain(|local| {
        let has_wrong_name = matches!(variables.next(), Some(Some((_, true))));
        !has_wrong_name || kept(local)
    });
    for row in rows {
        // WHY: as on its row, a formula emptied there is made again for the row's Signal.
        let is_emptied = |line: &Line| line.formula.is_empty();
        if read.property(&row.field).is_some_and(is_emptied) {
            set_row_formula(&mut typed, row, "");
        }
    }
    typed
}

/// `typed` with the stored formula in place of each one that is wrong.
fn held_back(
    synapse: &Synapse,
    mut typed: Synapse,
    read: &Read,
    rows: &[PropertyRow],
    wrong: &Wrong,
) -> Synapse {
    // WHY: only the first ones have a line; the others are as they were stored.
    let line_count = read.variables().count();
    let locals = typed.locals.drain(..).zip(&wrong.variables).enumerate();
    let held = locals.filter_map(|(index, (local, wrong))| {
        if index >= line_count || wrong.is_none() {
            return Some(local);
        }
        let mut stored = synapse.locals.iter();
        stored.find(|met| met.name == local.name).cloned()
    });
    typed.locals = held.collect();
    for row in rows {
        let line = read.property(&row.field);
        let is_empty = line.is_some_and(|line| line.formula.is_empty());
        if wrong.fields.contains_key(&row.field) || (is_empty && row.field != FIELD_CANVAS) {
            (typed.slots).set_formula(&row.field, row.formula.as_deref());
        }
    }
    if !wrong.copies.is_empty() {
        typed.copies = synapse.copies.clone();
    }
    typed
}

/// What is wrong with the lines of `text`, taken apart as `read`, each with its line from 0, top to
/// bottom.
pub fn errors(
    text: &str,
    synapse: &Synapse,
    read: &Read,
    (rows, on): (&[PropertyRow], &On),
) -> Vec<(usize, String)> {
    let typed = as_typed(synapse, read, rows, on);
    let wrong = Wrong::of(&typed, on);
    let says = |name: &str, formula: &str, error: Option<&String>| {
        if formula.is_empty() && name != FIELD_CANVAS {
            return Some(format!("{name} needs a formula after the `=`"));
        }
        error.map(|error| match first_gap(formula) {
            Some(gap) => format!("fill in {gap}"),
            None => format!("{name}: {error}"),
        })
    };
    let mut errors = read.refused.clone();
    for (line, wrong) in read.variables().zip(&wrong.variables) {
        let error = wrong.as_ref().map(|(error, _)| error);
        errors.extend(says(&line.name, &line.formula, error).map(|says| (line.index, says)));
    }
    for line in read.lines.iter().filter(|line| line.sets == Sets::Property) {
        let error = wrong.fields.get(&line.name);
        errors.extend(says(&line.name, &line.formula, error).map(|says| (line.index, says)));
    }
    let lines: Vec<&str> = text.lines().collect();
    // WHY: an unchanged box keeps its own text, line for line the same as the one read.
    for (at, error) in &wrong.copies {
        let at = at.checked_sub(blank_above(&typed.copies.text));
        let Some(&index) = at.and_then(|at| read.copies.lines.get(at)) else {
            continue;
        };
        let says = first_gap(lines[index]).map(|gap| format!("fill in {gap}"));
        errors.push((index, says.unwrap_or_else(|| error.clone())));
    }
    errors.sort_by_key(|(index, _)| *index);
    errors
}

/// Each line for copies in the text with its line in the Multiplier box of `synapse`; none unless the
/// text has the copies `synapse` has, so that what they gave is known.
pub fn lines_in_box(read: &Read, synapse: &Synapse, on: &On) -> Vec<(usize, usize)> {
    let names = on.names();
    if tidy(&synapse.copies.text, &names) != tidy(&read.copies.text, &names) {
        return Vec::new();
    }
    let in_box = blank_above(&synapse.copies.text)..;
    read.copies.lines.iter().copied().zip(in_box).collect()
}

/// Whether `line` is in `synapse` as it is typed, or says what its node has.
pub fn is_in(line: &Line, synapse: &Synapse) -> bool {
    let stored = match line.sets {
        Sets::Variable => {
            let mut locals = synapse.locals.iter();
            let local = locals.find(|local| local.name == line.name);
            return local.is_some_and(|local| on_one_line(&local.expression) == line.formula);
        }
        Sets::Property => synapse.slots.formula(&line.name),
    };
    stored.is_none_or(|stored| on_one_line(stored) == line.formula)
}

/// `text` with the line `index`, which sets `name`, saying `formula`.
pub fn with_formula(text: &str, (index, name): (usize, &str), formula: &str) -> String {
    let lines = text.split('\n').enumerate();
    let lines = lines.map(|(at, line)| match at == index {
        true => format!("{name} = {formula}"),
        false => line.to_owned(),
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// `text` with the line of `row` above the copies: its formula, or else its node's value.
pub fn with_row(text: &str, read: &Read, row: &PropertyRow, on: &On) -> String {
    let formula = (row.formula.as_deref()).map_or_else(|| own(row, on), on_one_line);
    let line = format!("{} = {formula}", row.field);
    let mut lines: Vec<&str> = text.lines().collect();
    let last = read.lines.iter().map(|line| line.index + 1).max();
    lines.insert(last.unwrap_or(0).min(lines.len()), &line);
    lines.join("\n")
}

/// Where the formula is on the line `index` of `text`, in characters: after its `=`, to its end.
pub fn formula_on(text: &str, index: usize) -> Range<usize> {
    let above = text.split('\n').take(index);
    let start: usize = above.map(|line| line.chars().count() + 1).sum();
    let line = text.split('\n').nth(index).unwrap_or_default();
    let end = start + line.chars().count();
    let equals = line.chars().position(|c| c == '=');
    let after = equals.map_or(end, |at| start + at + 1);
    let spaces = line.chars().skip(after - start);
    after + spaces.take_while(|c| *c == ' ').count()..end
}

/// `value` as a line would write it.
pub fn shown(value: Value) -> String {
    match value {
        Value::Number(number) => ((number * 100.0).round() / 100.0).to_string(),
        Value::Boolean(on) => on.to_string(),
        Value::Text(text) => quoted(text),
        Value::Color(Color { r, g, b, a }) => {
            crate::engram_starcalc::colour_written(starvizion_model::Rgba { r, g, b, a })
        }
    }
}

/// The pieces of the area for `synapse`, with the text taken apart as `read` and the cursor on its
/// line `line`.
pub fn pieces(
    synapse: &Synapse,
    read: &Read,
    (rows, on): (&[PropertyRow], &On),
    line: Option<usize>,
) -> Vec<Group> {
    let is_used = |name: &str| {
        read.lines.iter().any(|line| line.name == name)
            || synapse.locals.iter().any(|local| local.name == name)
    };
    let mut names = (1..).map(|number| numbered_name("Variable", number));
    let variable = names.find(|name| !is_used(name)).expect("one is free");
    let value = |name: &str, value_type, says: &str| Piece {
        label: name.to_owned(),
        hint: format!("{name}: {says}"),
        value_type: Some(value_type),
        inside: Some(name.to_owned()),
        alone: Some(format!("{variable} = {name}")),
    };
    let signals = synapse.inputs().iter();
    let signals = signals.map(|input| value(&input.name, input.value_type, "a Signal"));
    let items = on.plugins.iter().map(|item| {
        let value_type = synapse_rows::model_type(item.value_type);
        value(&item.name, value_type, "from the plugin")
    });
    let number = ValueType::Number;
    let vizlet = vec![
        value(VIZLET_WIDTH, number, "the Vizlet's width in pixels"),
        value(VIZLET_HEIGHT, number, "the Vizlet's height in pixels"),
        value("time", number, "seconds since the Vizlet opened"),
        value("deltaTime", number, "seconds since the last picture"),
    ];
    let of = |owner: Option<NodeOf>| {
        let rows = rows.iter();
        let rows = rows.filter(|row| row.on_node.as_ref().map(|on_node| on_node.of) == owner);
        rows.map(|row| property(row, on)).collect()
    };
    let variables = read.variables();
    let variables = variables.map(|line| Piece {
        label: line.name.clone(),
        hint: format!("{} = {}", line.name, line.formula),
        value_type: None,
        inside: Some(line.name.clone()),
        alone: None,
    });
    let group = |title, pieces| Group { title, pieces };
    vec![
        group("CHOICES", choices(read, rows, line)),
        group("SIGNALS", signals.collect()),
        group("PLUGINS", items.collect()),
        group("VARIABLES", variables.collect()),
        group("ENGRAM", of(None)),
        group("KINESIS", of(Some(NodeOf::Kinesis))),
        group("GLIA", of(Some(NodeOf::Glia))),
        group("COPIES", copies(&on.names())),
        group("VIZLET AND TIME", vizlet),
        group("SYNAPSE", of(Some(NodeOf::Synapse))),
        group("FUNCTIONS", calls(&variable)),
        group("SIGNS", signs()),
    ]
}

/// The options of the property that the line at `line` sets.
fn choices(read: &Read, rows: &[PropertyRow], line: Option<usize>) -> Vec<Piece> {
    let set = read.lines.iter().find(|set| Some(set.index) == line);
    let row = set.and_then(|set| rows.iter().find(|row| row.field == set.name));
    let list = row.and_then(|row| Some((row, row.list?)));
    let pieces = list.map(|(row, list)| {
        let options = list.options.iter();
        options.map(|option| plain(option, &format!("{option}: for {}", row.field), option))
    });
    pieces.into_iter().flatten().collect()
}

fn property(row: &PropertyRow, on: &On) -> Piece {
    let line = format!("{} = {}", row.field, own(row, on));
    let name = by_name(row);
    Piece {
        label: row.field.clone(),
        hint: match row.is_area() {
            true => format!("{line}\nInside a formula: {name}, in pixels, as it is drawn"),
            false => format!("{line}\nInside a formula: {name}"),
        },
        value_type: Some(row.value_type),
        inside: (row.field != FIELD_CANVAS).then_some(name),
        alone: Some(line),
    }
}

/// What copies are written with; nothing while there is no Engram to copy.
fn copies(names: &[String]) -> Vec<Piece> {
    if names.is_empty() {
        return Vec::new();
    }
    let only_a_line = |label: &str, hint: String, line: String| Piece {
        label: label.to_owned(),
        hint,
        value_type: None,
        inside: None,
        alone: Some(line),
    };
    let engrams = names.iter().map(|name| {
        let hint =
            format!("{name} * 4: draws it four times. The lines under it are for its copies");
        only_a_line(name, hint, format!("{name} * 4\n{INDENT}"))
    });
    let offsets = [
        (
            multiplier::OFFSET_X,
            "column, columns, SynapseWidth",
            "across",
        ),
        (multiplier::OFFSET_Y, "row, rows, SynapseHeight", "down"),
    ];
    let offsets = offsets.map(|(name, spread, way)| {
        let hint = format!("{name}: moves each copy {way}, in pixels");
        only_a_line(name, hint, format!("{INDENT}{name} = spread({spread})"))
    });
    let words = [
        ("copy", "which copy this is, from 1"),
        ("copies", "how many copies there are"),
        ("column", "which column this copy is in, from 1"),
        ("columns", "how many columns there are"),
        ("row", "which row this copy is in, from 1"),
        ("rows", "how many rows there are"),
    ];
    let words = words.map(|(word, says)| Piece {
        value_type: Some(ValueType::Number),
        ..plain(word, &format!("{word}: {says}"), word)
    });
    engrams.chain(offsets).chain(words).collect()
}

/// Every function with gaps for what it takes; on a line of its own it starts a Variable.
fn calls(variable: &str) -> Vec<Piece> {
    let starting = |piece: Piece| Piece {
        alone: (piece.inside.as_ref()).map(|inside| format!("{variable} = {inside}")),
        ..piece
    };
    let choose = plain(
        "if",
        "if: when the first is on, the second, else the third",
        "‹on/off› ? ‹then› : ‹else›",
    );
    let calls = functions().map(|(name, _)| {
        let gaps: Vec<String> = gaps(name).iter().map(|gap| format!("‹{gap}›")).collect();
        let call = format!("{name}({})", gaps.join(", "));
        let hint = help(name).map(|help| format!("{call}\n{help}"));
        plain(name, hint.as_ref().unwrap_or(&call), &call)
    });
    let constants = [("pi", "pi: 3.14159…"), ("e", "e: 2.71828…")];
    let constants = constants.map(|(name, hint)| plain(name, hint, name));
    let all = [choose].into_iter().chain(calls).chain(constants);
    all.map(starting).collect()
}

/// What the function `name` does, for those whose name and gaps do not say enough.
fn help(name: &str) -> Option<&'static str> {
    match name {
        "spin" => Some(
            "An angle that keeps turning while the value is not 0. The speed is in degrees a second \
             when the value is 1",
        ),
        "deadzone" => Some(
            "0 while a stick is within the size of its middle, such as 0.05. Full stick stays full",
        ),
        _ => None,
    }
}

/// What the function `name` takes, in words.
fn gaps(name: &str) -> &'static [&'static str] {
    match name {
        "sin" | "cos" | "tan" | "deg" => &["radians"],
        "rad" => &["degrees"],
        "atan2" => &["y", "x"],
        "length" => &["x", "y"],
        "min" | "max" => &["a", "b"],
        "clamp" => &["value", "min", "max"],
        "map" => &["value", "from min", "from max", "to min", "to max"],
        "lerp" => &["a", "b", "how far"],
        "smooth" => &["value", "speed"],
        "rising" => &["on/off"],
        "spin" => &["value", "speed"],
        "deadzone" => &["value", "size"],
        "format" => &["number", "decimals"],
        "rgba" => &["red", "green", "blue", "alpha"],
        "dark" => &["colour", "amount"],
        "spread" => &["which", "how many", "distance"],
        "pick" => &["which", "first", "second"],
        "walkx" | "walky" => &["how far", "x1", "y1", "x2", "y2"],
        _ => &["number"],
    }
}

#[cfg(test)]
mod tests {
    use starvizion_model::{
        Endpoint, GraphPosition, Kinesis, Look, NodeKind, PinType, Port, Preset, Rgba, RowInput,
    };
    use starvizion_starcalc::Arity;

    use super::*;

    struct Bench {
        graph: Graph,
        library: Library,
        node: NodeId,
    }

    /// A Synapse with a Kinesis, whose Position is switched on, and the Ellipses `engrams`, whose Width
    /// is, each with the width given.
    fn bench(engrams: &[(&str, f64)]) -> Bench {
        let (mut graph, mut library) = (Graph::default(), Library::default());
        let mut synapse = Synapse::new("Dot");
        let objects: Vec<_> = engrams.iter().map(|_| synapse.add_object()).collect();
        let kind = NodeKind::Synapse(synapse.id());
        library.insert_synapse(synapse);
        let at = GraphPosition::default();
        let node = graph.add_node(kind, at, &library).unwrap();
        let end = |node, port| Endpoint { node, port };
        for ((name, width), object) in engrams.iter().zip(objects) {
            let preset = Preset::named("Ellipse").unwrap();
            let mut engram = Engram::new(name, preset, Look::solid(Rgba::WHITE));
            engram.set_number("Width", *width);
            engram.set_in_synapse("Width", true);
            let kind = NodeKind::Engram(engram.id());
            library.insert_engram(engram);
            let from = graph.add_node(kind, at, &library).unwrap();
            let (from, to) = (end(from, Port::Fixed), end(node, Port::Pin(object)));
            graph.connect(from, to, &library).unwrap();
        }
        let kinesis = Kinesis::new("Move");
        let kind = NodeKind::Kinesis(kinesis.id());
        library.insert_kinesis(kinesis);
        let from = graph.add_node(kind, at, &library).unwrap();
        let (from, to) = (end(from, Port::Fixed), end(node, Port::Kinesis));
        assert_eq!(graph.output_type(from, &library), Ok(PinType::Kinesis));
        graph.connect(from, to, &library).unwrap();
        Bench {
            graph,
            library,
            node,
        }
    }

    impl Bench {
        fn synapse(&self) -> Synapse {
            let NodeKind::Synapse(id) = self.graph.node(self.node).unwrap().kind else {
                panic!("not a Synapse");
            };
            self.library.synapse(id).unwrap().clone()
        }

        fn on(&self) -> On<'_> {
            On::new(&self.graph, self.node, &self.library, Plugins::new(&[]))
        }

        fn typed(&self, synapse: &Synapse, text: &str, done: bool) -> Synapse {
            let on = self.on();
            let rows = on.rows(synapse);
            let read = read(text, synapse, &rows, &on);
            apply(synapse, &read, (&rows, &on), done)
        }

        fn errors(&self, text: &str) -> Vec<String> {
            let (on, synapse) = (self.on(), self.synapse());
            let rows = on.rows(&synapse);
            let read = read(text, &synapse, &rows, &on);
            let errors = errors(text, &synapse, &read, (&rows, &on)).into_iter();
            errors
                .map(|(line, says)| format!("{line} {says}"))
                .collect()
        }

        fn text(&self, synapse: &Synapse) -> String {
            let on = self.on();
            super::text(synapse, &on.rows(synapse), &[], &on)
        }
    }

    #[test]
    fn a_text_of_variables_properties_and_copies_goes_into_the_synapse_and_is_written_again() {
        let bench = bench(&[("New Dot", 20.0)]);
        let text = "Half = time / 2\nWidth = Half + 3\nPositionX = Half * 2\n\n\
                    New Dot * 4\n  Part = copy / copies\n  Width = Part * 10";
        let synapse = bench.typed(&bench.synapse(), text, false);
        assert_eq!(synapse.locals.len(), 1);
        assert_eq!(synapse.slots.formula("Width"), Some("Half + 3"));
        assert!(synapse.copies.on, "the first copies typed are drawn");
        let copies = "New Dot * 4\n  Part = copy / copies\n  Width = Part * 10";
        assert_eq!(synapse.copies.text, copies);
        assert_eq!(bench.text(&synapse), text);
        assert_eq!(bench.errors(text), [""; 0]);
        assert_eq!(bench.typed(&synapse, text, true), synapse, "nothing to do");
    }

    #[test]
    fn a_line_further_in_is_for_the_copies_and_one_that_is_not_for_everything() {
        let bench = bench(&[("Dot", 20.0)]);
        let text = "Dot * 2\n  Width = 5\nWidth = 7";
        let synapse = bench.typed(&bench.synapse(), text, false);
        assert_eq!(synapse.copies.text, "Dot * 2\n  Width = 5");
        assert_eq!(synapse.slots.formula("Width"), Some("7"));
        let mut off = synapse.clone();
        off.copies.on = false;
        let text = "Dot * 3\n  Width = 5\nWidth = 7";
        let off = bench.typed(&off, text, true);
        assert!(!off.copies.on, "switched off, they stay off");
        assert!(off.copies.text.starts_with("Dot * 3"));
    }

    #[test]
    fn while_typing_a_wrong_line_keeps_what_worked_and_goes_in_when_done() {
        let bench = bench(&[("Dot", 20.0)]);
        let good = "Half = time\nWidth = Half\nPositionX = 1";
        let synapse = bench.typed(&bench.synapse(), good, false);
        let half_typed = "Half = time\nWidth = Half +\nPositionX = 2";
        let held = bench.typed(&synapse, half_typed, false);
        assert_eq!(held.slots.formula("Width"), Some("Half"));
        assert_eq!(
            held.slots.formula("PositionX"),
            Some("2"),
            "the others go in"
        );
        let done = bench.typed(&held, half_typed, true);
        assert_eq!(done.slots.formula("Width"), Some("Half +"));

        let renamed = "Hal = time\nWidth = Half\nPositionX = 1";
        assert_eq!(
            bench.typed(&synapse, renamed, false),
            synapse,
            "Width would lose the Variable it reads"
        );
        let both = renamed.replace("Half", "Hal");
        let both = bench.typed(&synapse, &both, false);
        assert_eq!(both.locals[0].name, "Hal");
        assert_eq!(both.slots.formula("Width"), Some("Hal"));
    }

    #[test]
    fn a_line_not_changed_follows_its_node_and_one_taken_away_gives_the_value_back() {
        let one = bench(&[("Dot", 20.0)]);
        let synapse = one.synapse();
        let put_in = one.typed(&synapse, "Width = 20", true);
        assert_eq!(put_in.slots.formula("Width"), None);
        let changed = one.typed(&synapse, "Width = 21", true);
        assert_eq!(changed.slots.formula("Width"), Some("21"));
        let back = one.typed(&changed, "Width = 20", true);
        assert_eq!(back.slots.formula("Width"), Some("20"), "it was changed");
        assert_eq!(one.typed(&changed, "", false).slots.formula("Width"), None);

        let two = bench(&[("Dot", 20.0), ("Ring", 30.0)]);
        let on = two.on();
        let rows = on.rows(&two.synapse());
        let width = rows.iter().find(|row| row.field == "Width").unwrap();
        assert_eq!(own(width, &on), "engram.Width", "they have different ones");
    }

    #[test]
    fn a_wrong_line_says_what_to_do() {
        let bench = bench(&[("Dot", 20.0)]);
        let one = |text: &str| bench.errors(text).join("; ");
        assert_eq!(
            one("Height = 4"),
            "0 switch on In Synapse for Height on Dot"
        );
        assert_eq!(
            one("Rotation = 4"),
            "0 switch on In Synapse for Rotation on the Kinesis"
        );
        assert_eq!(one("Opacity = 1"), "0 plug a Glia in to set Opacity");
        assert_eq!(
            one("Width = 1\nWidth = 2"),
            "1 Width has a line above already"
        );
        assert_eq!(one("Width ="), "0 Width needs a formula after the `=`");
        assert_eq!(one("Width = smooth(time, ‹speed›)"), "0 fill in ‹speed›");
        assert_eq!(one("Dot * 2\n  Width = ‹a›"), "1 fill in ‹a›");
        assert!(one("hello").contains("start the line with a name"));
        assert!(one("OffsetX = 4").contains("put it under an Engram"));
        assert!(one("sin = 4").contains("name of a function"));
        assert!(one("Star * 4").contains("not an Engram plugged into"));
        assert!(one("Width = Nope").starts_with("0 Width: "));
        assert_eq!(
            one("Width = 1 +\n  2\n  * 3"),
            "",
            "a formula can go on below"
        );
    }

    #[test]
    fn spin_and_deadzone_are_offered_with_their_gaps_and_help() {
        let calls = calls("Value");
        for (name, line) in [
            ("spin", "Value = spin(‹value›, ‹speed›)"),
            ("deadzone", "Value = deadzone(‹value›, ‹size›)"),
        ] {
            let piece = calls.iter().find(|piece| piece.label == name).unwrap();
            assert_eq!(piece.alone.as_deref(), Some(line));
            assert!(piece.hint.contains('\n'), "{}", piece.hint);
        }
    }

    #[test]
    fn with_nothing_plugged_in_there_are_variables_and_pieces() {
        let bench = bench(&[]);
        let synapse = bench.typed(&bench.synapse(), "Half = time / 2", true);
        assert_eq!(synapse.locals.len(), 1);
        assert_eq!(bench.errors("Width = 4"), [""; 0], "any name is a Variable");
        assert_eq!(
            bench.errors("PositionX = 4"),
            ["0 plug an Engram in to set PositionX"]
        );
        let on = bench.on();
        let groups = pieces(&synapse, &Read::default(), (&[], &on), None);
        let filled = groups.iter().filter(|group| !group.pieces.is_empty());
        let filled: Vec<_> = filled.map(|group| group.title).collect();
        assert_eq!(filled, ["VIZLET AND TIME", "FUNCTIONS", "SIGNS"]);
    }

    #[test]
    fn a_variable_no_line_can_have_stays() {
        let bench = bench(&[]);
        let mut synapse = bench.synapse();
        for name in ["my step", "Half"] {
            synapse.locals.push(Local {
                name: name.to_owned(),
                expression: "1".to_owned(),
            });
        }
        assert_eq!(bench.text(&synapse), "Half = 1");
        let synapse = bench.typed(&synapse, "", true);
        let names: Vec<_> = synapse.locals.iter().map(|local| &local.name).collect();
        assert_eq!(names, ["my step"]);
    }

    #[test]
    fn variables_no_line_can_have_keep_their_place_and_formula_while_others_are_typed() {
        let bench = bench(&[]);
        let mut synapse = bench.synapse();
        for (name, expression) in [("Half", "1"), ("Half", "2"), ("Part", "3")] {
            synapse.locals.push(Local {
                name: name.to_owned(),
                expression: expression.to_owned(),
            });
        }
        let text = bench.text(&synapse);
        assert_eq!(text, "Half = 1\nPart = 3");
        for done in [false, true] {
            assert_eq!(bench.typed(&synapse, &text, done), synapse);
            let changed = bench.typed(&synapse, "Half = 1\nPart = 4", done);
            let kept = changed.locals.iter().map(|local| local.expression.as_str());
            assert_eq!(kept.collect::<Vec<_>>(), ["1", "4", "2"], "none is lost");
        }
    }

    #[test]
    fn a_signal_on_a_line_emptied_gives_its_formula_back_when_done() {
        let bench = bench(&[("Dot", 20.0)]);
        let mut synapse = bench.synapse();
        let input = synapse.add_input("Axis1", ValueType::Number);
        synapse.slots.rows.push(RowInput {
            field: "Width".to_owned(),
            input,
            inverted: false,
        });
        synapse.slots.set_formula("Width", Some("Axis1 * 2"));
        let typing = bench.typed(&synapse, "Width =", false);
        assert_eq!(typing.slots.formula("Width"), Some("Axis1 * 2"));
        let done = bench.typed(&synapse, "Width =", true);
        assert_eq!(done.slots.formula("Width"), Some("(Axis1 + 1) / 2 * 20"));
    }

    #[test]
    fn every_function_has_a_gap_for_each_thing_it_takes() {
        for (name, arity) in functions() {
            let count = gaps(name).len();
            let fits = match arity {
                Arity::Exactly(takes) => count == takes,
                Arity::AtLeast(least) => count >= least,
                Arity::AlongPoints => count == 5,
            };
            assert!(fits, "{name}: {count}");
        }
    }

    #[test]
    fn every_property_piece_writes_a_line_that_changes_nothing() {
        let bench = bench(&[("Dot", 20.5)]);
        let mut library = bench.library.clone();
        let NodeKind::Engram(id) = bench.graph.nodes()[1].kind else {
            panic!("not an Engram");
        };
        let mut engram = library.engram(id).unwrap().clone();
        for name in LOOK_PROPERTIES {
            engram.set_in_synapse(name, true);
        }
        library.insert_engram(engram);
        let bench = Bench { library, ..bench };
        let (on, synapse) = (bench.on(), bench.synapse());
        let rows = on.rows(&synapse);
        assert!(rows.len() > LOOK_PROPERTIES.len());
        for row in &rows {
            let line = property(row, &on).alone.unwrap();
            assert_eq!(bench.errors(&line), [""; 0], "{line}");
            assert_eq!(bench.typed(&synapse, &line, true), synapse, "{line}");
        }
    }
}
