//! The Multiplier box of a Synapse (D73): which of the Engrams plugged straight into it are drawn
//! several times, and what differs from copy to copy. StarCalc takes the text apart and runs its
//! formulas; here each line gets its meaning on the Engram it is under.
//!
//! In the box an Engram goes by its name, numbered where two have the same one ("New Circle 2"), and
//! the box follows when that changes.
//!
//! Plain data, tested without a window.

use std::fmt;

use starvizion_model::{
    Copies, Engram, EngramId, FIELD_POSITION_X, FIELD_POSITION_Y, Graph, KINESIS_PROPERTIES,
    Library, NodeId, NodeKind, Port, Synapse, WholeVizlet, free_name, is_glia_property,
};
use starvizion_starcalc::{
    CopiesErrorKind, CopyCount, CopyTarget, PRESSED, SynapseBuilder, copy_blocks, rename_copied,
    rename_in_copies,
};

use crate::synapse_check::{PluggedNodes, engram_takes};

/// How far a copy is moved from where the Kinesis puts them all, in pixels.
pub const OFFSET_X: &str = "OffsetX";
pub const OFFSET_Y: &str = "OffsetY";
/// The function that spaces copies evenly.
pub const SPREAD: &str = "spread";
/// What an Engram without a name goes by.
const UNNAMED: &str = "Engram";
/// How many copies a block starts with.
const FIRST_COUNT: &str = "4";

/// What the box says, read for the Engrams plugged in.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    pub blocks: Vec<Block>,
    /// The lines that are left out, top to bottom.
    pub errors: Vec<LineError>,
}

/// The copies of one Engram.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub engram: EngramId,
    /// What it goes by in the box.
    pub name: String,
    pub count: CopyCount,
    pub lines: Vec<Line>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Its line in the text, from 0.
    pub index: usize,
    pub gives: Gives,
    formula: String,
}

/// What a line gives each copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gives {
    /// A property of the Engram, the Kinesis or the Glia.
    Property(String),
    OffsetX,
    OffsetY,
    /// Whether the copy's own button is pressed, which the rows read (D100).
    Pressed,
    /// A value for the lines below it.
    Value(String),
}

/// What is wrong with a line of the box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineError {
    /// The line, from 0.
    pub index: usize,
    pub message: String,
}

impl fmt::Display for LineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.index + 1, self.message)
    }
}

/// What the line under the box says, and whether it is an error.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub words: String,
    pub failed: bool,
}

impl Plan {
    /// Reads the box of a Synapse with `engrams` plugged straight in, the top one first. Nothing
    /// while the copies are off.
    pub fn of(copies: &Copies, engrams: &[&Engram], plugged: PluggedNodes) -> Plan {
        if !copies.on {
            return Plan::default();
        }
        let engrams = distinct(engrams);
        let names = box_names(&engrams);
        let (found, errors) = copy_blocks(&copies.text, &names);
        let mut errors: Vec<LineError> = errors
            .into_iter()
            .map(|error| LineError {
                index: error.index,
                message: error.kind.to_string(),
            })
            .collect();
        let mut blocks = Vec::new();
        for block in found {
            let (engram, name) = (engrams[block.engram], &names[block.engram]);
            let mut lines = Vec::new();
            for (at, line) in block.lines.iter().enumerate() {
                let below = &block.lines[at + 1..];
                let is_read = below.iter().any(|below| reads(below.expression, line.name));
                match gives(line.name, (engram, name), plugged, is_read) {
                    Ok(_) if line.expression.is_empty() => errors.push(LineError {
                        index: line.index,
                        message: format!("`{}` needs a formula after the `=`", line.name),
                    }),
                    Ok(gives) => lines.push(Line {
                        index: line.index,
                        gives,
                        formula: line.expression.to_owned(),
                    }),
                    Err(message) => errors.push(LineError {
                        index: line.index,
                        message,
                    }),
                }
            }
            blocks.push(Block {
                engram: engram.id(),
                name: name.clone(),
                count: block.count,
                lines,
            });
        }
        errors.sort_by_key(|error| error.index);
        Plan { blocks, errors }
    }

    /// Compiles the lines into `builder`, a block for each of its own. Returns every line that is
    /// wrong, those of the text too, top to bottom.
    pub fn compile(&self, builder: &mut SynapseBuilder) -> Vec<LineError> {
        let mut errors = self.errors.clone();
        for block in &self.blocks {
            builder.add_copies(block.count);
            for line in &block.lines {
                let target = match &line.gives {
                    Gives::Property(name) => CopyTarget::Field(name),
                    Gives::OffsetX => CopyTarget::Number(OFFSET_X),
                    Gives::OffsetY => CopyTarget::Number(OFFSET_Y),
                    Gives::Pressed => CopyTarget::Pressed,
                    Gives::Value(name) => CopyTarget::Value(name),
                };
                if let Err(error) = builder.add_copy_line(target, &line.formula) {
                    errors.push(LineError {
                        index: line.index,
                        message: error.to_string(),
                    });
                }
            }
        }
        errors.sort_by_key(|error| error.index);
        errors
    }

    /// The block of the Engram `engram`, by its place.
    pub fn block_of(&self, engram: EngramId) -> Option<usize> {
        self.blocks.iter().position(|block| block.engram == engram)
    }

    /// What the line under the box of `copies` says, `errors` being what [`Plan::compile`] found.
    pub fn status(&self, copies: &Copies, engrams: &[&Engram], errors: &[LineError]) -> Status {
        let fine = |words: String| Status {
            words,
            failed: false,
        };
        if !copies.on {
            let kept = !copies.text.trim().is_empty();
            let words = if kept { "off, the box is kept" } else { "" };
            return fine(words.to_owned());
        }
        if let [first, more @ ..] = errors {
            let words = match more.len() {
                0 => first.to_string(),
                more => format!("{first} (and {more} more)"),
            };
            return Status {
                words,
                failed: true,
            };
        }
        if self.blocks.is_empty() {
            return fine("empty: every Engram is drawn once".to_owned());
        }
        let copied = self.blocks.iter();
        let copied = copied.map(|block| format!("{} {}", block.count, block.name));
        let engrams = distinct(engrams);
        let once: Vec<String> = engrams
            .iter()
            .zip(box_names(&engrams))
            .filter(|(engram, _)| self.block_of(engram.id()).is_none())
            .map(|(_, name)| name)
            .collect();
        let mut words = format!("= {}", copied.collect::<Vec<_>>().join(", "));
        if !once.is_empty() {
            words.push_str(&format!("; {} once", once.join(", ")));
        }
        fine(words)
    }
}

/// What the line called `name` under `engram` gives; why it cannot be set there, if it cannot.
/// `is_read` says that a line below reads it.
fn gives(
    name: &str,
    (engram, engram_name): (&Engram, &str),
    plugged: PluggedNodes,
    is_read: bool,
) -> Result<Gives, String> {
    let property = || Gives::Property(name.to_owned());
    let instead = |offset: &str| {
        format!(
            "use {offset} here. It moves each copy, in pixels, from where Kinesis puts them all"
        )
    };
    match name {
        OFFSET_X => Ok(Gives::OffsetX),
        OFFSET_Y => Ok(Gives::OffsetY),
        PRESSED => Ok(Gives::Pressed),
        FIELD_POSITION_X => Err(instead(OFFSET_X)),
        FIELD_POSITION_Y => Err(instead(OFFSET_Y)),
        // WHY: a setting of the Kinesis no formula can change, so it has no field name.
        "LeaveSameWay" => Err("copies leave together".to_owned()),
        _ if KINESIS_PROPERTIES.contains(&name) || is_glia_property(name) => {
            match node_refusal(name, plugged) {
                Some(refusal) => Err(refusal),
                None => Ok(property()),
            }
        }
        _ if engram.has_property(name) => match engram_takes(name, engram, plugged) {
            true => Ok(property()),
            false => Err(format!("switch on In Synapse for {name} on {engram_name}")),
        },
        _ if is_read => Ok(Gives::Value(name.to_owned())),
        "X" => Err(instead(OFFSET_X)),
        "Y" => Err(instead(OFFSET_Y)),
        _ => Err(format!(
            "`{name}` is not a property of {engram_name}, and no line below uses it"
        )),
    }
}

/// Why `name`, a property of a Kinesis or a Glia, cannot be set on a Synapse with `plugged` plugged in;
/// `None` if it can.
pub fn node_refusal(name: &str, plugged: PluggedNodes) -> Option<String> {
    let (node, is_there) = match KINESIS_PROPERTIES.contains(&name) {
        true => ("Kinesis", plugged.kinesis.is_some()),
        false => ("Glia", plugged.glia.is_some()),
    };
    if !is_there {
        return Some(format!("plug a {node} in to set {name}"));
    }
    if node == "Glia" && plugged.glia.is_some_and(|glia| !glia.has(name)) {
        return Some(format!("the gradient on the Glia has no stop for {name}"));
    }
    let is_on = plugged.in_synapse(name) == Some(true);
    (!is_on).then(|| format!("switch on In Synapse for {name} on the {node}"))
}

/// Whether `formula` reads `name`.
fn reads(formula: &str, name: &str) -> bool {
    // WHY: a name renaming would rename is one the formula reads.
    starvizion_starcalc::rename_names(formula, &[(name, "_")]).is_some()
}

/// Whether a formula in the box `text` reads `name`.
pub fn box_reads(text: &str, name: &str) -> bool {
    rename_in_copies(text, &[], |formula| {
        starvizion_starcalc::rename_names(formula, &[(name, "_")])
    })
    .is_some()
}

/// `engrams` with one wired in twice only once.
fn distinct<'a>(engrams: &[&'a Engram]) -> Vec<&'a Engram> {
    let mut distinct: Vec<&Engram> = Vec::new();
    for engram in engrams {
        if distinct.iter().all(|met| met.id() != engram.id()) {
            distinct.push(engram);
        }
    }
    distinct
}

/// What each of `engrams` goes by in the box.
pub fn box_names(engrams: &[&Engram]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for engram in engrams {
        let base = match engram.name.trim() {
            "" => UNNAMED,
            name => name,
        };
        names.push(free_name(base, &names));
    }
    names
}

/// The Engrams wired straight into the Synapse at `synapse`, the top one first, each once.
pub fn straight_engrams<'a>(
    graph: &Graph,
    synapse: NodeId,
    library: &'a Library,
) -> Vec<&'a Engram> {
    let Some(NodeKind::Synapse(id)) = graph.node(synapse).map(|node| &node.kind) else {
        return Vec::new();
    };
    let Some(item) = library.synapse(*id) else {
        return Vec::new();
    };
    straight(graph, (synapse, item), |id| library.engram(id))
}

fn straight<'a>(
    graph: &Graph,
    (node, synapse): (NodeId, &Synapse),
    engram: impl Fn(EngramId) -> Option<&'a Engram>,
) -> Vec<&'a Engram> {
    let wired = |pin| {
        let mut wires = graph.wires().iter();
        let wire = wires.find(|wire| wire.to.node == node && wire.to.port == Port::Pin(pin))?;
        match graph.node(wire.from.node)?.kind {
            NodeKind::Engram(id) => engram(id),
            _ => None,
        }
    };
    let engrams: Vec<&Engram> = (synapse.objects().iter())
        .filter_map(|&pin| wired(pin))
        .collect();
    distinct(&engrams)
}

/// The Synapses of the Vizlet `now` whose box calls an Engram by what it went by in `before`, with
/// the new name there: an Engram was renamed, or one of the same name was plugged in or taken out.
/// A block whose Engram was taken out stays.
pub fn follow_names(before: &WholeVizlet, now: &WholeVizlet) -> Vec<Synapse> {
    let mut changed = Vec::new();
    for node in now.vizlet.graph.nodes() {
        let NodeKind::Synapse(id) = node.kind else {
            continue;
        };
        let Some(synapse) = now.synapses.iter().find(|synapse| synapse.id() == id) else {
            continue;
        };
        if synapse.copies.text.is_empty() {
            continue;
        }
        let (old, new) = (names_in(before, node.id, id), names_in(now, node.id, id));
        if let Some(text) = rename_copied(&synapse.copies.text, &renames(&old, &new)) {
            let mut synapse = synapse.clone();
            synapse.copies.text = text;
            changed.push(synapse);
        }
    }
    changed
}

type NamedEngram = (EngramId, String);

/// What the Engrams on the Synapse at `node` go by in its box.
fn names_in(
    whole: &WholeVizlet,
    node: NodeId,
    id: starvizion_model::SynapseId,
) -> Vec<NamedEngram> {
    let Some(synapse) = whole.synapses.iter().find(|synapse| synapse.id() == id) else {
        return Vec::new();
    };
    let engram = |id| whole.engrams.iter().find(|engram| engram.id() == id);
    let engrams = straight(&whole.vizlet.graph, (node, synapse), engram);
    let ids = engrams.iter().map(|engram| engram.id());
    ids.zip(box_names(&engrams)).collect()
}

/// The names that change, old one first. Where an Engram takes the name of one that was taken out,
/// that one's block gets the name left over, so the two do not become one Engram's.
fn renames(old: &[NamedEngram], new: &[NamedEngram]) -> Vec<(String, String)> {
    let mut renames: Vec<(String, String)> = Vec::new();
    for (id, name) in old {
        let now = new.iter().find(|(other, _)| other == id);
        if let Some((_, now)) = now.filter(|(_, now)| now != name) {
            renames.push((name.clone(), now.clone()));
        }
    }
    let is_gone = |id: &EngramId| new.iter().all(|(other, _)| other != id);
    for (_, name) in old.iter().filter(|(id, _)| is_gone(id)) {
        if renames.iter().all(|(_, to)| to != name) {
            continue;
        }
        let is_left = |left: &&String| renames.iter().all(|(_, to)| to != *left);
        let left = renames.iter().map(|(from, _)| from).find(is_left).cloned();
        if let Some(left) = left {
            renames.push((name.clone(), left));
        }
    }
    renames
}

/// Whether the Engram called `name`, one of `names`, has a block in the box `text`, also one that is wrong.
pub fn has_block(text: &str, name: &str, names: &[String]) -> bool {
    let (blocks, errors) = copy_blocks(text, names);
    let is_wrong = errors.iter().any(|error| match &error.kind {
        CopiesErrorKind::WithoutCount(engram)
        | CopiesErrorKind::NotACount(engram)
        | CopiesErrorKind::HowMany { engram, .. } => engram == name,
        _ => false,
    });
    is_wrong || blocks.iter().any(|block| names[block.engram] == name)
}

/// The box `text` up to where a block at its end starts.
pub fn before_a_block(text: &str) -> String {
    let mut before = text.trim_end().to_owned();
    if !before.is_empty() {
        before.push_str("\n\n");
    }
    before
}

/// The box `text` with a block for the Engram called `name` at its end, and the characters of its
/// count, to type another. Why not, if it has one.
pub fn with_block(
    text: &str,
    name: &str,
    names: &[String],
) -> Result<(String, std::ops::Range<usize>), String> {
    if has_block(text, name, names) {
        return Err(format!("{name} has a block already"));
    }
    let mut with = before_a_block(text);
    with.push_str(name);
    with.push_str(" * ");
    let start = with.chars().count();
    with.push_str(FIRST_COUNT);
    let end = with.chars().count();
    with.push_str("\n  ");
    Ok((with, start..end))
}

/// The box `text` with what the button of `word` writes at the character `at`, or at the end, and
/// where the cursor is after it. Why not, if there is no block to put it in.
pub fn with_word(
    text: &str,
    at: Option<usize>,
    word: &str,
) -> Result<(String, std::ops::Range<usize>), String> {
    if text.trim().is_empty() {
        return Err("drag an Engram in first".to_owned());
    }
    let mut letters: Vec<char> = text.chars().collect();
    let at = at.unwrap_or(letters.len()).min(letters.len());
    let word: Vec<char> = written(text, at, word).chars().collect();
    let after = at + word.len();
    letters.splice(at..at, word);
    Ok((letters.into_iter().collect(), after..after))
}

/// What the button of `word` writes at the character `at` of the box: `spread` with the words that
/// fit its line.
fn written(text: &str, at: usize, word: &str) -> String {
    if word != SPREAD {
        return word.to_owned();
    }
    let before: String = text.chars().take(at).collect();
    let line = before.rsplit('\n').next().unwrap_or_default();
    match line.trim_start().starts_with(OFFSET_Y) {
        true => "spread(row, rows, SynapseHeight)".to_owned(),
        false => "spread(column, columns, SynapseWidth)".to_owned(),
    }
}

/// The box `text` after Enter put the cursor at the character `at`: its new line starts two spaces
/// in, as the lines under an Engram do. `None` after an empty line, which ends a block.
pub fn indented(text: &str, at: usize) -> Option<(String, usize)> {
    let mut letters: Vec<char> = text.chars().collect();
    let before = letters.get(..at)?.strip_suffix(&['\n'])?;
    let line = before.rsplit(|c| *c == '\n').next()?;
    if line.iter().all(|c| c.is_whitespace()) || letters.get(at) == Some(&' ') {
        return None;
    }
    letters.splice(at..at, [' ', ' ']);
    Some((letters.into_iter().collect(), at + 2))
}

#[cfg(test)]
mod tests {
    use starvizion_model::{Glia, Kinesis, Look, Preset, Rgba};

    use super::*;

    fn circle(name: &str) -> Engram {
        let preset = Preset::named("Circle").unwrap();
        let mut circle = Engram::new(name, preset, Look::solid(Rgba::WHITE));
        circle.set_in_synapse("Width", true);
        circle
    }

    fn on(text: &str) -> Copies {
        Copies {
            on: true,
            text: text.to_owned(),
        }
    }

    fn errors(text: &str, plugged: PluggedNodes) -> Vec<String> {
        let circle = circle("Dot");
        let plan = Plan::of(&on(text), &[&circle], plugged);
        plan.errors.iter().map(LineError::to_string).collect()
    }

    #[test]
    fn a_line_is_a_property_an_offset_or_a_value_for_the_lines_below() {
        let text =
            "Dot * 4\n Part = copy / copies\n Width = 40 * Part\n OffsetX = 1\n Colour = #FF0000";
        let dot = circle("Dot");
        let plan = Plan::of(&on(text), &[&dot], PluggedNodes::default());
        assert_eq!(plan.errors, []);
        let gives: Vec<&Gives> = plan.blocks[0]
            .lines
            .iter()
            .map(|line| &line.gives)
            .collect();
        assert_eq!(
            gives,
            [
                &Gives::Value("Part".to_owned()),
                &Gives::Property("Width".to_owned()),
                &Gives::OffsetX,
                &Gives::Property("Colour".to_owned())
            ]
        );
    }

    #[test]
    fn a_line_that_cannot_be_set_says_what_to_do() {
        let none = PluggedNodes::default();
        let (mut kinesis, glia) = (Kinesis::new("Kinesis"), Glia::new("Glia"));
        kinesis.set_in_synapse("Rotation", false);
        let both = PluggedNodes {
            kinesis: Some(&kinesis),
            glia: Some(&glia),
        };
        let under = |line: &str| format!("Dot * 2\n  {line} = 1");
        for (line, plugged, expected) in [
            ("Height", none, "switch on In Synapse for Height on Dot"),
            ("Rotation", none, "plug a Kinesis in to set Rotation"),
            ("Opacity", none, "plug a Glia in to set Opacity"),
            (
                "Rotation",
                both,
                "switch on In Synapse for Rotation on the Kinesis",
            ),
            ("LeaveSameWay", both, "copies leave together"),
        ] {
            assert_eq!(
                errors(&under(line), plugged),
                [format!("line 2: {expected}")]
            );
        }
        for line in ["PositionX", "X"] {
            assert!(errors(&under(line), both)[0].starts_with("line 2: use OffsetX here"));
        }
        assert!(errors(&under("Widht"), none)[0].contains("no line below uses it"));
        assert!(errors("Dot * 2\n Width =", none)[0].contains("needs a formula"));
    }

    #[test]
    fn switched_off_nothing_is_copied_and_the_text_is_said_to_be_kept() {
        let copies = Copies {
            on: false,
            ..on("Dot * 4")
        };
        let plan = Plan::of(&copies, &[&circle("Dot")], PluggedNodes::default());
        assert_eq!(plan, Plan::default());
        assert_eq!(plan.status(&copies, &[], &[]).words, "off, the box is kept");
    }

    #[test]
    fn the_status_says_how_many_of_each_or_the_first_error() {
        let (ring, frame) = (circle("Ring"), circle("Frame"));
        let engrams = [&ring, &frame];
        let status = |text: &str| {
            let copies = on(text);
            let plan = Plan::of(&copies, &engrams, PluggedNodes::default());
            let errors = plan.compile(&mut SynapseBuilder::new());
            plan.status(&copies, &engrams, &errors)
        };
        assert_eq!(status("Ring * (5, 3)").words, "= 5 × 3 Ring; Frame once");
        assert_eq!(status("Ring * 4\nFrame * 2").words, "= 4 Ring, 2 Frame");
        assert_eq!(status(" ").words, "empty: every Engram is drawn once");
        let wrong = status("Ring * 101\nFrame * 0");
        assert!(wrong.failed);
        assert_eq!(
            wrong.words,
            "line 1: 101 copies of Ring: it can be 1 to 100 (and 1 more)"
        );
    }

    #[test]
    fn engrams_of_one_name_are_numbered_and_one_without_a_name_gets_one() {
        let engrams = [circle("Dot"), circle(" Dot "), circle("")];
        let engrams: Vec<&Engram> = engrams.iter().collect();
        assert_eq!(box_names(&engrams), ["Dot", "Dot 2", "Engram"]);
    }

    #[test]
    fn taking_out_one_of_two_of_a_name_leaves_each_its_block() {
        let (first, second) = (circle("Dot").id(), circle("Dot").id());
        let both = [(first, "Dot".to_owned()), (second, "Dot 2".to_owned())];
        let one = [(second, "Dot".to_owned())];
        let text = "Dot * 3\nDot 2 * 4";
        assert_eq!(
            rename_copied(text, &renames(&both, &one)).as_deref(),
            Some("Dot 2 * 3\nDot * 4")
        );
        assert_eq!(renames(&both, &both), []);
        assert_eq!(renames(&both, &both[..1]), [], "the last one's block waits");
    }

    #[test]
    fn a_dropped_engram_gets_a_block_of_its_own_once() {
        let names = ["Dot".to_owned(), "Ring".to_owned()];
        let (text, count) = with_block("", "Dot", &names).unwrap();
        assert_eq!((text.as_str(), count), ("Dot * 4\n  ", 6..7));
        let (text, _) = with_block(&text, "Ring", &names).unwrap();
        assert_eq!(text, "Dot * 4\n\nRing * 4\n  ");
        let refused = with_block(&text, "Dot", &names).unwrap_err();
        assert_eq!(refused, "Dot has a block already");
        assert!(with_block("Dot * 200", "Dot", &names).is_err());
    }

    #[test]
    fn spread_is_written_for_its_line() {
        let text = "Dot * 4\n  OffsetY = \n  OffsetX = ";
        assert!(written(text, 20, SPREAD).contains("rows"));
        assert!(written(text, text.len(), SPREAD).contains("columns"));
        assert_eq!(written(text, 20, "copy"), "copy");
    }

    #[test]
    fn a_new_line_under_an_engram_starts_two_spaces_in() {
        assert_eq!(
            indented("Dot * 4\n", 8),
            Some(("Dot * 4\n  ".to_owned(), 10))
        );
        assert_eq!(indented("Dot * 4\n\n", 9), None);
        assert_eq!(indented("Dot * 4", 7), None);
    }
}
