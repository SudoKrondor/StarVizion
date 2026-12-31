//! The blocks of the Multiplier box in which StarVizion picks a button for each copy (D100, D101): one for each
//! Engram that has buttons. They are read from the text, changed as plain data, and written back:
//!
//! ```text
//! Triangle * 2
//!   Pressed = pick(copy, Button3, Button4)
//!   OffsetX = pick(copy, -80, 42)
//!   OffsetY = pick(copy, 15, 60)
//!   Rotation = kinesis.Rotation + pick(copy, 0, 45)
//! ```
//!
//! Any other line, and any other block, is the user's and stays. What is done with the blocks is in
//! `many_buttons.rs` and `each_button.rs`.
//!
//! Plain data, tested without a window.

use std::ops::Range;

use starvizion_model::{FIELD_ROTATION, Units, WindowSize};
use starvizion_starcalc::{PRESSED, rename_names};

use crate::arrangement::Arrangement;
use crate::multiplier::{self, OFFSET_X, OFFSET_Y};
use crate::synapse_area::Sizes;

/// How far around the ring a copy is, from 0 to 1.
pub const AROUND: &str = "Around";
const AROUND_FORMULA: &str = "(copy - 1) / copies";
/// What the places across and down are multiplied by in Fit, where 1 is the edge of the Synapse.
const TO_THE_EDGE: [&str; 2] = ["SynapseWidth / 2 * ", "SynapseHeight / 2 * "];
/// The same in a box written before a Synapse had a size of its own (D108): there 1 is the Vizlet's edge.
const TO_THE_VIZLETS_EDGE: [&str; 2] = ["VizletWidth / 2 * ", "VizletHeight / 2 * "];
const FROM_THE_KINESIS: &str = "kinesis.Rotation + ";

/// The box, with its blocks for buttons apart.
pub struct Blocks {
    lines: Vec<String>,
    /// Top to bottom; new ones come last.
    pub blocks: Vec<Block>,
}

/// The copies of one Engram, each with its button.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// What the Engram goes by in the box.
    pub engram: String,
    /// The names of the buttons, in the order of the copies. With none the block goes.
    pub buttons: Vec<String>,
    pub placed: Placed,
    pub turned: Turned,
    /// Whether it still picks the buttons. Without that only what the user typed is left of it.
    pub picks: bool,
    /// Its places in Fit go to the Vizlet's edge, not the Synapse's.
    in_vizlet: bool,
    /// Its lines in the text; `None` for a new one.
    at: Option<Range<usize>>,
    /// The user's lines, above and below the one that picks.
    above: Vec<String>,
    below: Vec<String>,
    /// What its line that says how far around a copy is, is called.
    around: Option<String>,
}

/// Where the copies are.
#[derive(Debug, Clone, PartialEq)]
pub enum Placed {
    /// Where the Kinesis puts them all.
    Nowhere,
    Arranged(Arrangement),
    /// Each at a place of its own, across and down from there.
    Each(Units, Vec<[f64; 2]>),
    /// By lines of the user's.
    ByUser,
}

/// How the copies are turned.
#[derive(Debug, Clone, PartialEq)]
pub enum Turned {
    /// As the Kinesis has them.
    Upright,
    /// With their ring; `lies`: the Engram lies on its side, and so points outwards a quarter earlier.
    WithRing { lies: bool },
    /// Each by so many degrees more than the Kinesis has.
    Each(Vec<f64>),
    /// By a line of the user's.
    ByUser,
}

impl Blocks {
    pub fn read(text: &str) -> Blocks {
        let lines: Vec<String> = text.lines().map(str::to_owned).collect();
        let is_start = |line: &str| !line.trim().is_empty() && parts(line).is_none();
        let starts = (0..lines.len()).filter(|&at| is_start(&lines[at]));
        let starts: Vec<usize> = starts.collect();
        let ends = starts.iter().skip(1).copied().chain([lines.len()]);
        let blocks = starts.iter().zip(ends);
        let blocks = blocks
            .filter_map(|(&start, end)| Block::read(&lines, start..end))
            .collect();
        Blocks { lines, blocks }
    }

    /// As [`Blocks::read`], with every place in Fit in parts of the Synapse, where it is now.
    pub fn read_in(text: &str, sizes: Sizes) -> Blocks {
        let mut blocks = Blocks::read(text);
        for block in blocks.blocks.iter_mut().filter(|block| block.in_vizlet) {
            block.in_vizlet = false;
            if let Placed::Each(Units::Fit, places) = &mut block.placed
                && sizes.synapse != sizes.vizlet
            {
                for place in places {
                    let pixels = in_pixels(*place, Units::Fit, sizes.vizlet);
                    *place = in_units(pixels, Units::Fit, sizes.synapse);
                }
            }
        }
        blocks
    }

    /// The text of the box. `around` is a free name for the line that says how far around a copy is.
    pub fn text(&self, around: &str) -> String {
        let mut text: Vec<String> = Vec::new();
        let mut next = 0;
        for (block, at) in self.blocks.iter().filter_map(|b| Some((b, b.at.clone()?))) {
            text.extend_from_slice(&self.lines[next..at.start]);
            text.extend(block.written(around));
            next = at.end;
        }
        text.extend_from_slice(&self.lines[next..]);
        let mut text = text.join("\n").trim_end().to_owned();
        for block in self.blocks.iter().filter(|block| block.at.is_none()) {
            let block = block.written(around);
            if !block.is_empty() {
                text = multiplier::before_a_block(&text) + &block.join("\n");
            }
        }
        text
    }

    /// The block of the Engram called `engram`.
    pub fn of_engram(&self, engram: &str) -> Option<usize> {
        let mut blocks = self.blocks.iter();
        blocks.position(|block| block.engram == engram)
    }

    /// The block whose copies include that of the button called `name`, and which of them it is.
    pub fn of_button(&self, name: &str) -> Option<(usize, usize)> {
        let mut blocks = self.blocks.iter().enumerate();
        blocks.find_map(|(at, block)| Some((at, block.buttons.iter().position(|b| b == name)?)))
    }
}

impl Block {
    /// A new one, for the Engram called `engram`.
    pub fn new(engram: &str, buttons: Vec<String>, placed: Placed) -> Block {
        Block {
            engram: engram.to_owned(),
            buttons,
            placed,
            turned: Turned::Upright,
            picks: true,
            in_vizlet: false,
            at: None,
            above: Vec::new(),
            below: Vec::new(),
            around: None,
        }
    }

    /// The block on the lines `at`, if it picks buttons as [`Block::written`] writes it.
    fn read(lines: &[String], at: Range<usize>) -> Option<Block> {
        let inside = &lines[at.start + 1..at.end];
        let picks = inside.iter().position(|line| picked_in(line).is_some())?;
        let buttons = picked_in(&inside[picks])?;
        let buttons: Vec<String> = buttons.into_iter().map(str::to_owned).collect();
        let formulas = |name: &str| -> Vec<&str> {
            let all = inside.iter().filter_map(|line| parts(line));
            let all = all.filter(|(called, _)| *called == name);
            all.map(|(_, formula)| formula).collect()
        };
        let around = inside.iter().filter_map(|line| parts(line));
        let mut around = around.filter(|(_, formula)| *formula == AROUND_FORMULA);
        let around = around.next().map(|(name, _)| name);
        let placed = Placed::read(
            [&formulas(OFFSET_X), &formulas(OFFSET_Y)],
            around,
            buttons.len(),
        );
        let turned = Turned::read(&formulas(FIELD_ROTATION), around, buttons.len());
        let is_ours = |line: &String| match parts(line).map(|(name, _)| name) {
            Some(OFFSET_X | OFFSET_Y) => placed != Placed::ByUser,
            Some(FIELD_ROTATION) => turned != Turned::ByUser,
            Some(name) => around == Some(name),
            None => false,
        };
        let users = |lines: &[String]| -> Vec<String> {
            let users = lines.iter().filter(|line| !is_ours(line));
            users.cloned().collect()
        };
        let engram = &lines[at.start];
        let engram = engram.rsplit_once('*').map_or(&**engram, |(name, _)| name);
        Some(Block {
            engram: engram.trim().to_owned(),
            above: users(&inside[..picks]),
            below: users(&inside[picks + 1..]),
            around: around.map(str::to_owned),
            picks: true,
            in_vizlet: formulas(OFFSET_X)
                .iter()
                .any(|formula| formula.starts_with(TO_THE_VIZLETS_EDGE[0])),
            at: Some(at),
            placed,
            turned,
            buttons,
        })
    }

    /// Its lines; none without a button.
    fn written(&self, free_name: &str) -> Vec<String> {
        if self.buttons.is_empty() {
            return Vec::new();
        }
        let around = self.around.as_deref().unwrap_or(free_name);
        let line = |name: &str, formula: String| format!("  {name} = {formula}");
        let offsets = [OFFSET_X, OFFSET_Y]
            .into_iter()
            .zip(self.placed.offsets(around, self.in_vizlet));
        let offsets = offsets.filter_map(|(name, formula)| Some(line(name, formula?)));
        let mut placing: Vec<String> = offsets.collect();
        let turned = self.turned.formula(around);
        placing.extend(turned.map(|formula| line(FIELD_ROTATION, formula)));
        let mut all = self.above.iter().chain(&placing).chain(&self.below);
        if all.any(|line| reads(line, around)) {
            placing.insert(0, line(around, AROUND_FORMULA.to_owned()));
        }
        let mut lines = vec![format!("{} * {}", self.engram, self.buttons.len())];
        lines.extend_from_slice(&self.above);
        if self.picks {
            let buttons = self.buttons.join(", ");
            lines.push(line(PRESSED, format!("pick(copy, {buttons})")));
        }
        lines.extend(placing);
        lines.extend_from_slice(&self.below);
        lines
    }

    pub fn has_lines_of_the_users(&self) -> bool {
        let mut lines = self.above.iter().chain(&self.below);
        let by_user = self.placed == Placed::ByUser || self.turned == Turned::ByUser;
        by_user || lines.any(|line| !line.trim().is_empty())
    }

    /// Where its copies are, in pixels in a Synapse of `size`; `None` where the user placed them.
    pub fn places(&self, size: WindowSize) -> Option<Vec<[f64; 2]>> {
        match &self.placed {
            Placed::Nowhere => Some(vec![[0.0; 2]; self.buttons.len()]),
            Placed::Arranged(arrangement) => Some(arrangement.places(self.buttons.len())),
            Placed::Each(units, places) => {
                let places = places.iter();
                Some(places.map(|&at| in_pixels(at, *units, size)).collect())
            }
            Placed::ByUser => None,
        }
    }

    /// How far its copies are turned from the Kinesis's Rotation; `None` where the user turned them.
    pub fn angles(&self) -> Option<Vec<f64>> {
        let count = self.buttons.len();
        match &self.turned {
            Turned::Upright => Some(vec![0.0; count]),
            Turned::WithRing { lies } => {
                let angle = |copy| angle_around(copy, count, *lies);
                Some((0..count).map(angle).collect())
            }
            Turned::Each(angles) => Some(angles.clone()),
            Turned::ByUser => None,
        }
    }

    /// Gives each copy a place and an angle of its own, in `units`, where it is now. What the user typed stays.
    pub fn settle(&mut self, units: Units, size: WindowSize) {
        let is_in = matches!(self.placed, Placed::Each(now, _) if now == units);
        if let Some(places) = self.places(size).filter(|_| !is_in) {
            let places = places.into_iter().map(|at| in_units(at, units, size));
            self.placed = Placed::Each(units, places.collect());
            self.in_vizlet = false;
        }
        if let Some(angles) = self.angles() {
            self.turned = Turned::Each(angles);
        }
    }

    /// Adds a copy for the button called `name`; at `place` and turned by `angle` where each has its own.
    pub fn add(&mut self, name: String, place: [f64; 2], angle: f64) {
        self.buttons.push(name);
        if let Placed::Each(_, places) = &mut self.placed {
            places.push(place);
        }
        if let Turned::Each(angles) = &mut self.turned {
            angles.push(angle);
        }
    }

    /// Takes the copy at `at` out.
    pub fn remove(&mut self, at: usize) {
        self.buttons.remove(at);
        if let Placed::Each(_, places) = &mut self.placed {
            places.remove(at);
        }
        if let Turned::Each(angles) = &mut self.turned {
            angles.remove(at);
        }
    }

    /// Leaves only the user's lines of it, if there are any.
    pub fn clear(&mut self) {
        if self.has_lines_of_the_users() {
            self.picks = false;
        } else {
            self.buttons.clear();
        }
    }
}

impl Placed {
    fn read(offsets: [&[&str]; 2], around: Option<&str>, count: usize) -> Placed {
        if offsets.iter().any(|formulas| formulas.len() > 1) {
            return Placed::ByUser;
        }
        let offsets = offsets.map(|formulas| formulas.first().copied());
        if offsets == [None; 2] {
            return Placed::Nowhere;
        }
        if let Some(arrangement) = Arrangement::read(offsets, around) {
            return Placed::Arranged(arrangement);
        }
        let [Some(x), Some(y)] = offsets else {
            return Placed::ByUser;
        };
        let read = |units, edge: [&str; 2]| {
            let of = |formula: &str, to_the_edge: &str| {
                let list = match units {
                    Units::Fit => formula.strip_prefix(to_the_edge)?,
                    Units::Pixels => formula,
                };
                numbers_picked(list, count)
            };
            let (x, y) = (of(x, edge[0])?, of(y, edge[1])?);
            let places = x.into_iter().zip(y).map(|(x, y)| [x, y]);
            Some(Placed::Each(units, places.collect()))
        };
        read(Units::Pixels, TO_THE_EDGE)
            .or_else(|| read(Units::Fit, TO_THE_EDGE))
            .or_else(|| read(Units::Fit, TO_THE_VIZLETS_EDGE))
            .unwrap_or(Placed::ByUser)
    }

    /// The formulas of `OffsetX` and `OffsetY` that StarVizion writes for it.
    fn offsets(&self, around: &str, in_vizlet: bool) -> [Option<String>; 2] {
        match self {
            Placed::Nowhere | Placed::ByUser => [None, None],
            Placed::Arranged(arrangement) => arrangement.offsets(around),
            Placed::Each(units, places) => [0, 1].map(|axis| {
                let to_the_edge = match units {
                    Units::Fit if in_vizlet => TO_THE_VIZLETS_EDGE[axis],
                    Units::Fit => TO_THE_EDGE[axis],
                    Units::Pixels => "",
                };
                let list = picking_numbers(places.iter().map(|place| place[axis]));
                Some(format!("{to_the_edge}{list}"))
            }),
        }
    }
}

impl Turned {
    fn read(formulas: &[&str], around: Option<&str>, count: usize) -> Turned {
        let formula = match formulas {
            [] => return Turned::Upright,
            [formula] => *formula,
            _ => return Turned::ByUser,
        };
        let with_ring = [false, true].map(|lies| Turned::WithRing { lies });
        let mut with_ring = with_ring.into_iter();
        let with_ring = around.and_then(|around| {
            with_ring.find(|ring| ring.formula(around).as_deref() == Some(formula))
        });
        let each = || {
            let list = formula.strip_prefix(FROM_THE_KINESIS)?;
            Some(Turned::Each(numbers_picked(list, count)?))
        };
        with_ring.or_else(each).unwrap_or(Turned::ByUser)
    }

    /// The formula of `Rotation` that StarVizion writes for it.
    fn formula(&self, around: &str) -> Option<String> {
        match self {
            Turned::Upright | Turned::ByUser => None,
            Turned::WithRing { lies } => {
                let earlier = if *lies { " - 90" } else { "" };
                Some(format!("{FROM_THE_KINESIS}{around} * 360{earlier}"))
            }
            // WHY: a line for Rotation needs a Kinesis, which copies that are upright can do without.
            Turned::Each(angles) if angles.iter().all(|&angle| angle == 0.0) => None,
            Turned::Each(angles) => {
                let list = picking_numbers(angles.iter().copied());
                Some(format!("{FROM_THE_KINESIS}{list}"))
            }
        }
    }
}

/// How far the copy at `copy` of `count` is turned in a ring that turns them, from -180 to 180.
pub fn angle_around(copy: usize, count: usize, lies: bool) -> f64 {
    let angle = copy as f64 / count as f64 * 360.0 - if lies { 90.0 } else { 0.0 };
    rounded(if angle > 180.0 { angle - 360.0 } else { angle }, 100.0)
}

/// From the middle of a Synapse of `size` to its edge, across and down.
fn half(size: WindowSize) -> [f64; 2] {
    [size.width(), size.height()].map(|side| f64::from(side) / 2.0)
}

/// `place` in `units`, in pixels.
pub fn in_pixels(place: [f64; 2], units: Units, size: WindowSize) -> [f64; 2] {
    let half = half(size);
    match units {
        Units::Fit => [0, 1].map(|axis| place[axis] * half[axis]),
        Units::Pixels => place,
    }
}

/// `place`, which is in pixels, in `units`.
pub fn in_units(place: [f64; 2], units: Units, size: WindowSize) -> [f64; 2] {
    let half = half(size);
    // WHY: a hundredth of a pixel, or of a percent, is finer than anyone sees, and leaves the box readable.
    [0, 1].map(|axis| match units {
        Units::Fit => rounded(place[axis] / half[axis], 10_000.0),
        Units::Pixels => rounded(place[axis], 100.0),
    })
}

/// `number` to so many `parts` of 1.
fn rounded(number: f64, parts: f64) -> f64 {
    // WHY: adding 0 makes a -0 a 0.
    (number * parts).round() / parts + 0.0
}

/// The name and the formula of a line under an Engram.
fn parts(line: &str) -> Option<(&str, &str)> {
    let (name, formula) = line.split_once('=')?;
    let name = name.trim();
    let is_name = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    is_name.then_some((name, formula.trim()))
}

/// What `formula` picks from by the copy, if that is all it does.
fn picked(formula: &str) -> Option<Vec<&str>> {
    let list = formula.strip_prefix("pick(")?.strip_suffix(')')?;
    let mut names = list.split(',').map(str::trim);
    let is_ours = names.next() == Some("copy");
    is_ours.then(|| names.collect())
}

/// The buttons a line `Pressed` picks from.
fn picked_in(line: &str) -> Option<Vec<&str>> {
    let (_, formula) = parts(line).filter(|(name, _)| *name == PRESSED)?;
    picked(formula)
}

/// The `count` plain numbers `formula` picks from.
fn numbers_picked(formula: &str, count: usize) -> Option<Vec<f64>> {
    let numbers = picked(formula)?.into_iter().map(|number| {
        let number: f64 = number.parse().ok()?;
        number.is_finite().then_some(number)
    });
    let numbers: Vec<f64> = numbers.collect::<Option<_>>()?;
    (numbers.len() == count).then_some(numbers)
}

fn picking_numbers(numbers: impl Iterator<Item = f64>) -> String {
    let numbers: Vec<String> = numbers.map(|number| number.to_string()).collect();
    format!("pick(copy, {})", numbers.join(", "))
}

/// Whether the formula of `line` reads `name`.
fn reads(line: &str, name: &str) -> bool {
    let formula = parts(line).map(|(_, formula)| formula);
    // WHY: only whole names count, not one in quoted text, and that is what a rename looks for.
    formula.is_some_and(|formula| rename_names(formula, &[(name, "copy")]).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: &str = "Capsule * 2\n  \
        Pressed = pick(copy, Fire, Trigger)\n  \
        OffsetX = pick(copy, -80, 42.5)\n  \
        OffsetY = pick(copy, 15, 0)\n  \
        Rotation = kinesis.Rotation + pick(copy, 0, 45)\n\n\
        Dot * 4\n  Height = 2\n\n\
        Triangle * 1\n  \
        Pressed = pick(copy, Pinkie)\n  \
        OffsetX = VizletWidth / 2 * pick(copy, 0.5)\n  \
        OffsetY = VizletHeight / 2 * pick(copy, -1)";

    fn size() -> WindowSize {
        WindowSize::new(300.0, 200.0).unwrap()
    }

    #[test]
    fn a_block_for_each_engram_is_read_and_written_as_it_was() {
        let read = Blocks::read(TWO);
        let [capsule, triangle] = &read.blocks[..] else {
            panic!("{:?}", read.blocks);
        };
        assert_eq!(capsule.engram, "Capsule");
        assert_eq!(capsule.buttons, ["Fire", "Trigger"]);
        assert_eq!(capsule.angles().unwrap(), [0.0, 45.0]);
        assert_eq!(
            capsule.places(size()).unwrap(),
            [[-80.0, 15.0], [42.5, 0.0]]
        );
        assert_eq!(triangle.places(size()).unwrap(), [[75.0, -100.0]]);
        assert_eq!(read.of_button("Pinkie"), Some((1, 0)));
        assert_eq!(read.text(AROUND), TWO);
    }

    #[test]
    fn switching_the_units_and_back_leaves_every_copy_where_it_is() {
        let mut read = Blocks::read(TWO);
        for block in &mut read.blocks {
            block.settle(Units::Pixels, size());
        }
        let in_pixels = read.text(AROUND);
        assert!(in_pixels.ends_with("OffsetX = pick(copy, 75)\n  OffsetY = pick(copy, -100)"));
        for block in &mut read.blocks {
            block.settle(Units::Fit, size());
        }
        assert!(
            read.text(AROUND)
                .contains("OffsetX = SynapseWidth / 2 * pick(copy, -0.5333, 0.2833)")
        );
    }

    #[test]
    fn a_box_from_before_a_synapse_had_a_size_keeps_its_places_in_one_that_is_smaller() {
        let sizes = Sizes {
            vizlet: size(),
            synapse: WindowSize::new(150.0, 100.0).unwrap(),
        };
        assert_eq!(Blocks::read(TWO).text(AROUND), TWO, "as it was written");
        let read = Blocks::read_in(TWO, sizes);
        // Half-way to the right and at the top of the Vizlet, which are 75 and 100 pixels.
        assert_eq!(
            read.blocks[1].places(sizes.synapse).unwrap(),
            [[75.0, -100.0]]
        );
        let text = read.text(AROUND);
        assert!(text.contains("SynapseWidth / 2 * pick(copy, 1)"), "{text}");
        assert!(
            text.contains("SynapseHeight / 2 * pick(copy, -2)"),
            "{text}"
        );
        assert!(!text.contains("Vizlet"), "{text}");
    }

    #[test]
    fn a_block_without_a_button_goes_and_the_users_lines_do_not() {
        let mut read = Blocks::read(TWO);
        read.blocks[0].clear();
        read.blocks[1].clear();
        assert_eq!(read.text(AROUND), "Dot * 4\n  Height = 2");

        let mut read = Blocks::read(&format!("{TWO}\n  Width = 60"));
        read.blocks[1].clear();
        let text = read.text(AROUND);
        assert!(text.contains("Triangle * 1\n  OffsetX") && text.ends_with("Width = 60"));
    }

    #[test]
    fn places_and_angles_the_user_typed_are_not_ours() {
        let read = |from: &str, to: &str| Blocks::read(&TWO.replace(from, to)).blocks[0].clone();
        let placed = |from, to| read(from, to).placed;
        assert_eq!(placed("-80, 42.5", "-80, 40 + 2"), Placed::ByUser);
        assert_eq!(
            placed("-80, 42.5", "-80, 42.5, 7"),
            Placed::ByUser,
            "one too many"
        );
        assert_eq!(placed("OffsetX = ", "OffsetX = 3 + "), Placed::ByUser);
        assert_eq!(
            placed("OffsetX = ", "OffsetX = VizletWidth / 2 * "),
            Placed::ByUser
        );
        assert_eq!(
            placed("  OffsetY = pick(copy, 15, 0)\n", ""),
            Placed::ByUser
        );
        let turned = read("+ pick(copy, 0, 45)", "+ Axis1 * 20").turned;
        assert_eq!(turned, Turned::ByUser);
    }

    #[test]
    fn a_ring_that_turns_becomes_a_place_and_an_angle_for_each() {
        let ring = Placed::Arranged(Arrangement::Ring { radius: 100.0 });
        let buttons = ["A", "B", "C", "D"].map(str::to_owned).to_vec();
        let mut block = Block::new("Capsule", buttons, ring);
        block.turned = Turned::WithRing { lies: true };
        block.settle(Units::Pixels, size());
        let places = [[0.0, -100.0], [100.0, 0.0], [0.0, 100.0], [-100.0, 0.0]];
        assert_eq!(block.placed, Placed::Each(Units::Pixels, places.to_vec()));
        assert_eq!(block.turned, Turned::Each(vec![-90.0, 0.0, 90.0, 180.0]));
        assert!(!block.written(AROUND).join("").contains(AROUND));
    }
}
