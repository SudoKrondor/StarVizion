//! Many buttons on one WHEN PRESSED (D100): what StarVizion writes in the Multiplier box, so that the Synapse draws
//! one copy of its top Engram for each button. The line `Pressed` picks each copy's own button, which the effects
//! read by that name, and the lines under it put the copies in a ring, or in another [`Arrangement`]:
//!
//! ```text
//! Capsule * 24
//!   Pressed = pick(copy, Button1, Button2, ...)
//!   Around = (copy - 1) / copies
//!   OffsetX = 120 * sin(Around * 2 * pi)
//!   OffsetY = -120 * cos(Around * 2 * pi)
//!   Rotation = kinesis.Rotation + Around * 360 - 90
//! ```
//!
//! Nothing else is kept: which lines are StarVizion's is read back from the text, and any other line is the user's
//! and stays.
//!
//! Plain data, tested without a window.

use eframe::egui::Vec2;
use starvizion_model::{Engram, FIELD_ROTATION, Synapse, WindowSize};
use starvizion_starcalc::{MOST_COPIES, PRESSED, rename_names};

use crate::arrangement::{Arrangement, Kind};
use crate::multiplier::{self, OFFSET_X, OFFSET_Y};
use crate::synapse_check::suggest_name;
use crate::{engram_formulas, vizlet_picture};

/// How far around the ring a copy is, from 0 to 1.
const AROUND: &str = "Around";
const AROUND_FORMULA: &str = "(copy - 1) / copies";

/// How the copies for the buttons are arranged, for the group on the node.
#[derive(Debug, Clone, PartialEq)]
pub struct Arranged {
    /// `None` if the box says nothing of where they are, or the user typed it.
    pub now: Option<Arrangement>,
    /// Why it cannot be changed, if it cannot.
    pub refused: Option<&'static str>,
    pub turns: Turns,
}

/// Whether the copies turn with their ring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turns {
    Yes,
    No,
    /// Not by StarVizion, and why it leaves that as it is.
    Refused(&'static str),
}

/// The block with StarVizion's `Pressed` line, by the lines of the text.
struct Block<'a> {
    lines: Vec<&'a str>,
    /// The line with the Engram's name and how many.
    start: usize,
    pressed: usize,
    /// The first line after it.
    end: usize,
}

/// The name and the formula of a line under an Engram.
fn parts(line: &str) -> Option<(&str, &str)> {
    let (name, formula) = line.split_once('=')?;
    let name = name.trim();
    let is_name = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    is_name.then_some((name, formula.trim()))
}

/// The buttons a line `Pressed` picks from, if it is as [`picking`] writes it.
fn picked(line: &str) -> Option<Vec<&str>> {
    let (_, formula) = parts(line).filter(|(name, _)| *name == PRESSED)?;
    let list = formula.strip_prefix("pick(")?.strip_suffix(')')?;
    let mut names = list.split(',').map(str::trim);
    let is_ours = names.next() == Some("copy");
    is_ours.then(|| names.collect())
}

fn picking(names: &[&str]) -> String {
    format!("  {PRESSED} = pick(copy, {})", names.join(", "))
}

impl<'a> Block<'a> {
    fn find(text: &'a str) -> Option<Block<'a>> {
        let lines: Vec<&str> = text.lines().collect();
        let pressed = lines.iter().position(|line| picked(line).is_some())?;
        let is_start = |line: &str| !line.trim().is_empty() && parts(line).is_none();
        let start = lines[..pressed].iter().rposition(|line| is_start(line))?;
        let after = lines[pressed..].iter().position(|line| is_start(line));
        let end = after.map_or(lines.len(), |after| pressed + after);
        Some(Block {
            lines,
            start,
            pressed,
            end,
        })
    }

    /// What its line that says how far around a copy is, is called.
    fn around(&self) -> Option<&'a str> {
        let mut lines = self.lines[self.start..self.end].iter();
        lines
            .find_map(|line| Some(parts(line)?).filter(|(_, formula)| *formula == AROUND_FORMULA))
            .map(|(name, _)| name)
    }

    /// The formulas of its lines called `name`.
    fn formulas(&self, name: &str) -> impl Iterator<Item = &'a str> {
        let lines = self.lines[self.start..self.end].iter();
        let all = lines.filter_map(|line| parts(line));
        all.filter(move |(called, _)| *called == name)
            .map(|(_, formula)| formula)
    }

    /// Where it puts the copies: nowhere, in an arrangement, or, as an error, as the user typed it.
    fn placed(&self) -> Result<Option<Arrangement>, ()> {
        let mut offsets = [None; 2];
        for (offset, name) in offsets.iter_mut().zip([OFFSET_X, OFFSET_Y]) {
            let mut formulas = self.formulas(name);
            *offset = formulas.next();
            if formulas.next().is_some() {
                return Err(());
            }
        }
        if offsets == [None; 2] {
            return Ok(None);
        }
        let arrangement = Arrangement::read(offsets, self.around());
        arrangement.map(Some).ok_or(())
    }

    /// Whether `line` is one that StarVizion wrote to place or turn the copies.
    fn is_placing(&self, line: &str) -> bool {
        let Some((name, formula)) = parts(line) else {
            return false;
        };
        match name {
            OFFSET_X | OFFSET_Y => matches!(self.placed(), Ok(Some(_))),
            FIELD_ROTATION => self.is_turning(formula),
            _ => self.around() == Some(name),
        }
    }

    fn is_turning(&self, formula: &str) -> bool {
        self.around().is_some_and(|around| {
            [false, true]
                .into_iter()
                .any(|lies| formula == turning(around, lies))
        })
    }

    /// Its lines with the copies as `arrangement` has them, turned by the line `turned`. `around` is the name of the
    /// line that says how far around a copy is, which is left out if nothing reads it.
    fn arranged(
        &self,
        around: &str,
        arrangement: Arrangement,
        turned: Option<&str>,
    ) -> Vec<String> {
        let own = |lines: &[&str]| -> Vec<String> {
            let kept = lines.iter().filter(|line| !self.is_placing(line));
            kept.map(|&line| line.to_owned()).collect()
        };
        let before = own(&self.lines[self.start..=self.pressed]);
        let after = own(&self.lines[self.pressed + 1..self.end]);
        let offsets = [OFFSET_X, OFFSET_Y]
            .into_iter()
            .zip(arrangement.offsets(around));
        let mut placing: Vec<String> = offsets
            .filter_map(|(name, formula)| Some(format!("  {name} = {}", formula?)))
            .collect();
        placing.extend(turned.map(|formula| format!("  {FIELD_ROTATION} = {formula}")));
        let mut all = before.iter().chain(&placing).chain(&after);
        if all.any(|line| reads(line, around)) {
            placing.insert(0, format!("  {around} = {AROUND_FORMULA}"));
        }
        [before, placing, after].concat()
    }

    /// The text with `inside` in the place of its lines.
    fn replaced(&self, inside: &[String]) -> String {
        let own = |lines: &[&str]| {
            lines
                .iter()
                .map(|&line| line.to_owned())
                .collect::<Vec<_>>()
        };
        let all = [
            own(&self.lines[..self.start]),
            inside.to_vec(),
            own(&self.lines[self.end..]),
        ];
        all.concat().join("\n").trim_end().to_owned()
    }

    /// Its lines, for the buttons called `names`.
    fn for_buttons(&self, names: &[&str]) -> Vec<String> {
        let mut lines: Vec<String> = self.lines[self.start..self.end]
            .iter()
            .map(|&line| line.to_owned())
            .collect();
        if let Some((engram, _)) = lines[0].rsplit_once('*') {
            lines[0] = format!("{engram}* {}", names.len());
        }
        lines[self.pressed - self.start] = picking(names);
        lines
    }
}

/// Whether the formula of `line` reads `name`.
fn reads(line: &str, name: &str) -> bool {
    let formula = parts(line).map(|(_, formula)| formula);
    // WHY: only whole names count, not one in quoted text, and that is what a rename looks for.
    formula.is_some_and(|formula| rename_names(formula, &[(name, "copy")]).is_some())
}

/// The formula that turns a copy as far as it is around the ring; `lies`: the Engram lies on its side, and so
/// points outwards a quarter earlier.
fn turning(around: &str, lies: bool) -> String {
    let earlier = if lies { " - 90" } else { "" };
    format!("kinesis.Rotation + {around} * 360{earlier}")
}

/// Whether the box of `synapse` picks a button for each copy, as StarVizion writes it.
pub fn is_picking(synapse: &Synapse) -> bool {
    Block::find(&synapse.copies.text).is_some()
}

/// Makes the box of `synapse` draw one copy for each of the buttons called `names`. Without a block for them it
/// gets one, for the first of `engrams`, which are those plugged straight in, in a ring that fits a window of
/// `size`.
///
/// # Errors
///
/// Why it cannot; nothing is changed.
pub fn write(
    synapse: &mut Synapse,
    names: &[&str],
    engrams: &[&Engram],
    size: WindowSize,
) -> Result<(), String> {
    if names.len() > MOST_COPIES as usize {
        return Err(format!(
            "that makes {} buttons, and a Synapse draws at most {MOST_COPIES} copies",
            names.len()
        ));
    }
    if pick_from(synapse, names) {
        return Ok(());
    }
    let copies = &synapse.copies;
    let Some(engram) = engrams.first() else {
        return Err(
            "a drawing that comes from another Synapse cannot be drawn once for each button. Drop \
             the buttons on that Synapse"
                .to_owned(),
        );
    };
    if !copies.on && !copies.text.trim().is_empty() {
        return Err(
            "Multiplier is off and has lines in its box: switch it on or empty it first".to_owned(),
        );
    }
    let called = multiplier::box_names(engrams);
    if multiplier::has_block(&copies.text, &called[0], &called) {
        return Err(format!(
            "{} has copies of its own in the Multiplier box: take its lines out there first",
            called[0]
        ));
    }
    let block = [format!("{} * {}", called[0], names.len()), picking(names)];
    let mut text = multiplier::before_a_block(&copies.text);
    text.push_str(&block.join("\n"));
    synapse.copies.text = text;
    synapse.copies.on = true;
    arrange(synapse, fitting(Kind::Ring, names.len(), engram, size));
    Ok(())
}

/// How the copies for the buttons of `synapse` are arranged; `None` if its box picks no buttons.
pub fn arranged(synapse: &Synapse) -> Option<Arranged> {
    let block = Block::find(&synapse.copies.text)?;
    let placed = block.placed();
    let refused = if !synapse.copies.on {
        Some("Copies is switched off, so there is nothing to arrange")
    } else if placed.is_err() {
        Some(
            "The Multiplier box has an OffsetX or OffsetY of your own, which stays as it is. Take it out there to \
             arrange the copies here",
        )
    } else {
        None
    };
    Some(Arranged {
        now: placed.ok().flatten(),
        refused,
        turns: turns(synapse, &block),
    })
}

fn turns(synapse: &Synapse, block: &Block) -> Turns {
    let mut formulas = block.formulas(FIELD_ROTATION).peekable();
    if formulas.peek().is_some() {
        return if formulas.all(|formula| block.is_turning(formula)) {
            Turns::Yes
        } else {
            Turns::Refused("The Multiplier box has a Rotation of your own, which stays as it is")
        };
    }
    let slots = &synapse.slots;
    if slots.formula(FIELD_ROTATION).is_some() || slots.row(FIELD_ROTATION).next().is_some() {
        return Turns::Refused(
            "Rotation has a Signal, a value or a formula already, which stays as it is",
        );
    }
    Turns::No
}

/// `kind` for `count` copies of `engram`, so that they fit a window of `size`.
pub fn fitting(kind: Kind, count: usize, engram: &Engram, size: WindowSize) -> Arrangement {
    kind.fitting(count, size_of(engram, size), size)
}

/// Arranges the copies for the buttons of `synapse`. In a ring they turn with it as before; out of one they are
/// upright. Where the user placed them nothing is changed.
pub fn arrange(synapse: &mut Synapse, arrangement: Arrangement) {
    let is_ring = arrangement.kind() == Kind::Ring;
    rewrite(synapse, |block, around| {
        let turned = block
            .formulas(FIELD_ROTATION)
            .find(|formula| is_ring && block.is_turning(formula));
        let is_free = block.placed().is_ok();
        is_free.then(|| block.arranged(around, arrangement, turned))
    });
}

/// Writes the lines that `lines` gives for the block of `synapse` for its buttons in its place, if it has one. `lines`
/// also gets the name of the line that says how far around a copy is, or the one it is to have.
fn rewrite(synapse: &mut Synapse, lines: impl FnOnce(&Block, &str) -> Option<Vec<String>>) {
    let Some(block) = Block::find(&synapse.copies.text) else {
        return;
    };
    let around = (block.around()).map_or_else(|| suggest_name(AROUND, synapse), str::to_owned);
    if let Some(lines) = lines(&block, &around) {
        synapse.copies.text = block.replaced(&lines);
    }
}

/// Gives the block of `synapse` for its buttons one copy for each of those called `names`. Returns whether there is
/// such a block.
pub fn pick_from(synapse: &mut Synapse, names: &[&str]) -> bool {
    let Some(block) = Block::find(&synapse.copies.text) else {
        return false;
    };
    synapse.copies.text = block.replaced(&block.for_buttons(names));
    true
}

/// How large `engram` is drawn, across and down; nothing for one that is not seen.
fn size_of(engram: &Engram, size: WindowSize) -> Vec2 {
    let engram = engram_formulas::resolved(engram);
    vizlet_picture::size_of(&engram, size).unwrap_or(Vec2::ZERO)
}

/// Whether the copies of `engram` are to turn with the ring: one as wide as it is tall looks better upright (ours).
pub fn looks_turned(engram: &Engram, size: WindowSize) -> bool {
    let drawn = size_of(engram, size);
    (drawn.x - drawn.y).abs() >= 1.0
}

/// Turns the copies of `engram` in the box of `synapse` with their ring. The Synapse has a Kinesis with Rotation
/// In Synapse. A Rotation of the user's in the box stays.
pub fn turn(synapse: &mut Synapse, engram: &Engram, size: WindowSize) {
    let drawn = size_of(engram, size);
    rewrite(synapse, |block, around| {
        let ring = block.placed().ok()??;
        let mut now = block.formulas(FIELD_ROTATION);
        if now.any(|formula| !block.is_turning(formula)) {
            return None;
        }
        let turned = turning(around, drawn.x > drawn.y);
        Some(block.arranged(around, ring, Some(&turned)))
    });
}

/// The copies in the box of `synapse` stay upright in their ring.
pub fn stop_turning(synapse: &mut Synapse) {
    rewrite(synapse, |block, around| {
        Some(block.arranged(around, block.placed().ok()??, None))
    });
}

/// Takes what StarVizion wrote for its buttons out of the box of `synapse`. A block with a line of the user's stays,
/// without the line `Pressed`.
pub fn clear(synapse: &mut Synapse) {
    let Some(block) = Block::find(&synapse.copies.text) else {
        return;
    };
    let inside = block.start + 1..block.end;
    let is_ours = |at: usize| {
        let line = block.lines[at];
        at == block.pressed || line.trim().is_empty() || block.is_placing(line)
    };
    let left: Vec<String> = if inside.clone().all(is_ours) {
        Vec::new()
    } else {
        let stay = (block.start..block.end).filter(|&at| at != block.pressed);
        stay.map(|at| block.lines[at].to_owned()).collect()
    };
    let text = block.replaced(&left);
    synapse.copies.on &= !text.is_empty();
    synapse.copies.text = text;
}

/// `synapse` drawing only the copy of the button called `name`, where the Engram is without an arrangement; `None`
/// if its box picks no buttons.
pub fn only_one(synapse: &Synapse, name: &str) -> Option<Synapse> {
    let block = Block::find(&synapse.copies.text)?;
    let mut lines = block.for_buttons(&[name]);
    // WHY: a line of the user's may read how far around a copy is.
    let is_around = |line: &str| parts(line).map(|(name, _)| name) == block.around();
    lines.retain(|line| is_around(line) || !block.is_placing(line));
    let mut one = synapse.clone();
    one.copies.text = block.replaced(&lines);
    Some(one)
}

#[cfg(test)]
mod tests {
    use starvizion_model::{Look, Preset, Rgba};

    use super::*;

    fn engram(preset: &str) -> Engram {
        let look = Look::solid(Rgba::WHITE);
        Engram::new(preset, Preset::named(preset).unwrap(), look)
    }

    fn window() -> WindowSize {
        WindowSize::new(300.0, 300.0).unwrap()
    }

    fn written(preset: &str, names: &[&str]) -> Synapse {
        let mut synapse = Synapse::new("Keys");
        let engram = engram(preset);
        write(&mut synapse, names, &[&engram], window()).unwrap();
        if looks_turned(&engram, window()) {
            turn(&mut synapse, &engram, window());
        }
        synapse
    }

    #[test]
    fn the_box_picks_a_button_for_each_copy_and_puts_them_in_a_ring_that_fits() {
        let synapse = written("Capsule", &["Fire", "Trigger"]);
        assert!(synapse.copies.on && is_picking(&synapse));
        assert_eq!(
            synapse.copies.text,
            "Capsule * 2\n  \
             Pressed = pick(copy, Fire, Trigger)\n  \
             Around = (copy - 1) / copies\n  \
             OffsetX = 120 * sin(Around * 2 * pi)\n  \
             OffsetY = -120 * cos(Around * 2 * pi)\n  \
             Rotation = kinesis.Rotation + Around * 360 - 90"
        );
        let circle = written("Circle", &["Fire", "Trigger"]);
        assert!(!circle.copies.text.contains("Rotation"));
    }

    #[test]
    fn more_buttons_or_fewer_change_only_how_many_and_which() {
        let mut synapse = written("Capsule", &["Fire", "Trigger"]);
        let text = synapse.copies.text.replace("120", "80");
        synapse.copies.text = format!("{text}\n  Width = 60 + copy\n\nDot * 4\n  Height = 2");
        let before = synapse.copies.text.clone();
        write(&mut synapse, &["A", "B", "C"], &[], window()).unwrap();
        let expected = before
            .replace("Capsule * 2", "Capsule * 3")
            .replace("Fire, Trigger", "A, B, C");
        assert_eq!(synapse.copies.text, expected);
    }

    #[test]
    fn a_new_name_of_a_button_comes_into_the_box_which_stays_ours() {
        let mut synapse = written("Capsule", &["Fire", "Trigger"]);
        crate::pin_names::rename_in_formulas(&mut synapse, &[("Fire", "Pinkie")]);
        let picks = "Pressed = pick(copy, Pinkie, Trigger)";
        assert!(
            synapse.copies.text.contains(picks),
            "{}",
            synapse.copies.text
        );
        assert!(is_picking(&synapse));
        assert!(pick_from(&mut synapse, &["Pinkie"]));
        assert!(synapse.copies.text.starts_with("Capsule * 1\n"));
    }

    #[test]
    fn it_takes_out_all_it_wrote_and_no_line_of_the_users() {
        let mut synapse = written("Capsule", &["Fire", "Trigger"]);
        let ours = synapse.copies.text.replace("120", "80");
        synapse.copies.text = format!("Dot * 4\n  Height = 2\n\n{ours}");
        clear(&mut synapse);
        assert_eq!(synapse.copies.text, "Dot * 4\n  Height = 2");
        assert!(synapse.copies.on);

        synapse.copies.text = ours.clone();
        clear(&mut synapse);
        assert_eq!(synapse.copies, starvizion_model::Copies::default());

        synapse.copies.on = true;
        synapse.copies.text = format!("{ours}\n  Width = 60 + copy");
        clear(&mut synapse);
        assert!(!synapse.copies.text.contains(PRESSED));
        assert!(synapse.copies.text.starts_with("Capsule * 2\n  Around"));
        assert!(synapse.copies.text.ends_with("Width = 60 + copy"));
    }

    #[test]
    fn it_is_refused_where_the_box_is_the_users_or_nothing_can_be_copied() {
        let capsule = engram("Capsule");
        let mut synapse = Synapse::new("Keys");
        let names = ["Fire", "Trigger"];
        let mut refused = |on: bool, text: &str, engrams: &[&Engram]| {
            synapse.copies.on = on;
            synapse.copies.text = text.to_owned();
            let before = synapse.clone();
            let reason = write(&mut synapse, &names, engrams, window()).unwrap_err();
            assert_eq!(synapse, before);
            reason
        };
        assert!(refused(true, "Capsule * 4", &[&capsule]).contains("copies of its own"));
        assert!(refused(false, "Dot * 4", &[&capsule]).contains("switch it on"));
        assert!(refused(false, "", &[]).contains("another Synapse"));
        let many: Vec<String> = (0..101).map(|at| format!("B{at}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        let reason = write(&mut synapse, &many, &[&capsule], window()).unwrap_err();
        assert!(reason.contains("101 buttons"), "{reason}");
    }

    fn text_after(change: impl FnOnce(&mut Synapse)) -> String {
        let mut synapse = written("Capsule", &["Fire", "Trigger"]);
        change(&mut synapse);
        synapse.copies.text
    }

    const ROW: Arrangement = Arrangement::Row { spacing: 40.0 };

    #[test]
    fn another_arrangement_takes_the_place_of_the_ring_and_of_its_turning() {
        let text = text_after(|synapse| arrange(synapse, ROW));
        assert_eq!(
            text,
            "Capsule * 2\n  \
             Pressed = pick(copy, Fire, Trigger)\n  \
             OffsetX = 40 * (copy - (copies + 1) / 2)"
        );
        let mut synapse = written("Capsule", &["Fire", "Trigger"]);
        let before = synapse.clone();
        for kind in Kind::ALL {
            let arrangement = fitting(kind, 2, &engram("Capsule"), window());
            arrange(&mut synapse, arrangement);
            let arranged = arranged(&synapse).unwrap();
            assert_eq!((arranged.now, arranged.refused), (Some(arrangement), None));
        }
        arrange(&mut synapse, Arrangement::Ring { radius: 120.0 });
        assert_eq!(arranged(&synapse).unwrap().turns, Turns::No);
        turn(&mut synapse, &engram("Capsule"), window());
        assert_eq!(synapse, before);
    }

    #[test]
    fn a_new_radius_leaves_the_turning_and_the_switch_leaves_the_radius() {
        let wide = Arrangement::Ring { radius: 80.0 };
        let mut synapse = written("Capsule", &["Fire", "Trigger"]);
        let ring = synapse.copies.text.clone();
        arrange(&mut synapse, wide);
        assert_eq!(synapse.copies.text, ring.replace("120", "80"));
        stop_turning(&mut synapse);
        assert!(!synapse.copies.text.contains("Rotation"));
        let now = arranged(&synapse).unwrap();
        assert_eq!((now.now, now.turns), (Some(wide), Turns::No));
    }

    #[test]
    fn the_users_other_lines_and_blocks_stay_and_so_does_what_they_read() {
        let text = text_after(|synapse| {
            synapse.copies.text += "\n  Width = 60 + Around\n\nDot * 4\n  OffsetX = copy";
            arrange(synapse, ROW);
        });
        assert_eq!(
            text,
            "Capsule * 2\n  \
             Pressed = pick(copy, Fire, Trigger)\n  \
             Around = (copy - 1) / copies\n  \
             OffsetX = 40 * (copy - (copies + 1) / 2)\n  \
             Width = 60 + Around\n\nDot * 4\n  OffsetX = copy"
        );
    }

    #[test]
    fn where_the_user_placed_or_turned_the_copies_it_says_so_and_changes_nothing() {
        let mut synapse = written("Capsule", &["Fire", "Trigger"]);
        let ring = synapse.copies.text.clone();
        synapse.copies.text = ring.replace("OffsetX = 120", "OffsetX = 60");
        let before = synapse.clone();
        let now = arranged(&synapse).unwrap();
        assert!(now.now.is_none() && now.refused.unwrap().contains("of your own"));
        arrange(&mut synapse, ROW);
        stop_turning(&mut synapse);
        turn(&mut synapse, &engram("Capsule"), window());
        assert_eq!(synapse, before);

        synapse.copies.text = ring.replace("- 90", "+ Axis1 * 20");
        let now = arranged(&synapse).unwrap();
        assert!(now.refused.is_none() && matches!(now.turns, Turns::Refused(_)));
        arrange(&mut synapse, ROW);
        let turned = "Rotation = kinesis.Rotation + Around * 360 + Axis1 * 20";
        assert!(synapse.copies.text.contains(turned), "it stays");
        assert!(synapse.copies.text.contains("Around = "), "it is read");

        let mut synapse = written("Circle", &["Fire", "Trigger"]);
        assert_eq!(arranged(&synapse).unwrap().turns, Turns::No);
        (synapse.slots).set_formula(FIELD_ROTATION, Some("45"));
        assert!(matches!(
            arranged(&synapse).unwrap().turns,
            Turns::Refused(_)
        ));
        synapse.copies.on = false;
        assert!(arranged(&synapse).unwrap().refused.is_some());
        assert_eq!(arranged(&Synapse::new("Keys")), None);
    }

    #[test]
    fn it_takes_out_every_arrangement_and_one_copy_is_without() {
        for kind in Kind::ALL {
            let mut synapse = written("Capsule", &["Fire", "Trigger"]);
            arrange(&mut synapse, fitting(kind, 2, &engram("Capsule"), window()));
            let one = only_one(&synapse, "Fire").unwrap();
            assert!(!one.copies.text.contains("Offset"), "{kind:?}");
            clear(&mut synapse);
            assert_eq!(synapse.copies, starvizion_model::Copies::default());
        }
    }

    #[test]
    fn a_line_pressed_that_the_user_typed_is_not_ours() {
        let mut synapse = Synapse::new("Keys");
        synapse.copies.text = "Dot * 4\n  Pressed = copy == 2".to_owned();
        assert!(!is_picking(&synapse));
        let before = synapse.clone();
        clear(&mut synapse);
        assert_eq!(synapse, before);
    }

    #[test]
    fn one_copy_lies_as_the_engram_does_and_keeps_the_users_lines() {
        let mut synapse = written("Capsule", &["Fire", "Trigger"]);
        synapse.copies.text += "\n  Width = 90";
        let one = only_one(&synapse, "Trigger").unwrap();
        assert_eq!(
            one.copies.text,
            "Capsule * 1\n  Pressed = pick(copy, Trigger)\n  Around = (copy - 1) / copies\n  Width = 90"
        );
        assert_eq!(only_one(&Synapse::new("Keys"), "Fire"), None);
    }
}
