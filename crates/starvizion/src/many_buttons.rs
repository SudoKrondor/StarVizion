//! Many buttons on one WHEN PRESSED (D100): what StarVizion writes in the Multiplier box, so that the Synapse draws
//! one copy of its top Engram for each button. The line `Pressed` picks each copy's own button, which the effects
//! read by that name, and the lines under it put the copies in a ring:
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
use starvizion_starcalc::{MOST_COPIES, PRESSED};

use crate::multiplier::{self, OFFSET_X, OFFSET_Y};
use crate::synapse_check::suggest_name;
use crate::{engram_formulas, vizlet_picture};

/// How far around the ring a copy is, from 0 to 1.
const AROUND: &str = "Around";
const AROUND_FORMULA: &str = "(copy - 1) / copies";
/// The smallest ring, as a part of the window's shorter side.
const SMALLEST_RING: f32 = 0.25;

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

    /// Whether `line` is one of those that make the ring, also with another radius.
    fn makes_the_ring(&self, line: &str) -> bool {
        let (Some((name, formula)), Some(around)) = (parts(line), self.around()) else {
            return false;
        };
        let is_radius_and = |rest: &str| {
            let radius = formula.strip_suffix(rest);
            radius.is_some_and(|radius| radius.trim().parse::<f64>().is_ok())
        };
        match name {
            OFFSET_X => is_radius_and(&format!("* sin({around} * 2 * pi)")),
            OFFSET_Y => is_radius_and(&format!("* cos({around} * 2 * pi)")),
            FIELD_ROTATION => {
                let turned = turning(around, false);
                formula == turned || formula == turning(around, true)
            }
            _ => name == around,
        }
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
    let around = suggest_name(AROUND, synapse);
    let radius = radius(engram, size);
    let block = [
        format!("{} * {}", called[0], names.len()),
        picking(names),
        format!("  {around} = {AROUND_FORMULA}"),
        format!("  {OFFSET_X} = {radius} * sin({around} * 2 * pi)"),
        format!("  {OFFSET_Y} = -{radius} * cos({around} * 2 * pi)"),
    ];
    let mut text = multiplier::before_a_block(&copies.text);
    text.push_str(&block.join("\n"));
    synapse.copies.text = text;
    synapse.copies.on = true;
    Ok(())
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

/// From the middle of the window to the middle of each copy, so that the ring just fits.
fn radius(engram: &Engram, size: WindowSize) -> f32 {
    let shorter = size.width().min(size.height());
    let fits = (shorter - size_of(engram, size).max_elem()) / 2.0;
    fits.max(shorter * SMALLEST_RING).floor()
}

/// Whether the copies of `engram` are to turn with the ring: one as wide as it is tall looks better upright (ours).
pub fn turns(engram: &Engram, size: WindowSize) -> bool {
    let drawn = size_of(engram, size);
    (drawn.x - drawn.y).abs() >= 1.0
}

/// Turns the copies of `engram` in the box of `synapse` with the ring. The Synapse has a Kinesis with Rotation
/// In Synapse.
pub fn turn(synapse: &mut Synapse, engram: &Engram, size: WindowSize) {
    let Some(block) = Block::find(&synapse.copies.text) else {
        return;
    };
    let Some(around) = block.around() else {
        return;
    };
    let drawn = size_of(engram, size);
    let mut lines: Vec<String> = (block.lines[block.start..block.end].iter())
        .map(|&line| line.to_owned())
        .collect();
    let turning = turning(around, drawn.x > drawn.y);
    lines.push(format!("  {FIELD_ROTATION} = {turning}"));
    synapse.copies.text = block.replaced(&lines);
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
        at == block.pressed || line.trim().is_empty() || block.makes_the_ring(line)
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

/// `synapse` drawing only the copy of the button called `name`, where the Engram is without a ring; `None` if its box
/// picks no buttons.
pub fn only_one(synapse: &Synapse, name: &str) -> Option<Synapse> {
    let block = Block::find(&synapse.copies.text)?;
    let mut lines = block.for_buttons(&[name]);
    // WHY: a line of the user's may read how far around a copy is.
    let is_around = |line: &str| parts(line).map(|(name, _)| name) == block.around();
    lines.retain(|line| is_around(line) || !block.makes_the_ring(line));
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
        if turns(&engram, window()) {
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
