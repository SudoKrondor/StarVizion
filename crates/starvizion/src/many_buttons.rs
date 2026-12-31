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
//! Nothing else is kept: which lines are StarVizion's is read back from the text (`button_blocks.rs`), and any other
//! line is the user's and stays. A block for each of several Engrams, and a place for each button, are made in
//! `each_button.rs`.
//!
//! Plain data, tested without a window.

use eframe::egui::Vec2;
use starvizion_model::{Engram, FIELD_ROTATION, Synapse, Units, WindowSize};
use starvizion_starcalc::MOST_COPIES;

use crate::arrangement::{APART, APART_AT_LEAST, Arrangement, Kind};
use crate::button_blocks::{AROUND, Block, Blocks, Placed, Turned, in_units};
use crate::multiplier;
use crate::synapse_area::Sizes;
use crate::synapse_check::suggest_name;
use crate::{engram_formulas, vizlet_picture};

/// Why the copies are not arranged on the node once each has its own place.
const EACH_HAS_ITS_PLACE: &str = "Each button has its own place or Engram. To arrange them, open this Synapse with \
                                  Edit, and pick them under BUTTONS there";
/// How many places around the middle are looked at for a new copy, each way.
const PLACES_AROUND: i32 = 20;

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

/// Whether the box of `synapse` picks a button for each copy, as StarVizion writes it.
pub fn is_picking(synapse: &Synapse) -> bool {
    !Blocks::read(&synapse.copies.text).blocks.is_empty()
}

/// Whether the Engram called `engram` in the box of `synapse` is drawn for any of the buttons.
pub fn has_buttons(synapse: &Synapse, engram: &str) -> bool {
    Blocks::read(&synapse.copies.text)
        .of_engram(engram)
        .is_some()
}

/// The Engram of `engrams`, those plugged straight in, that `synapse` draws for its buttons, the first one if there
/// are several.
pub fn copied<'a>(synapse: &Synapse, engrams: &[&'a Engram]) -> Option<&'a Engram> {
    let blocks = Blocks::read(&synapse.copies.text).blocks;
    let called = multiplier::box_names(engrams);
    let of_block = blocks.first().and_then(|block| {
        let at = called.iter().position(|name| *name == block.engram)?;
        engrams.get(at)
    });
    of_block
        .or(top_drawn(engrams).map(|top| &engrams[top]))
        .copied()
}

/// Which of `engrams` gets the buttons: the first that is drawn. A copy of a sound would be nothing to see (D105).
fn top_drawn(engrams: &[&Engram]) -> Option<usize> {
    engrams.iter().position(|engram| engram.is_drawn())
}

/// Whether an arrangement of all the buttons of `synapse` can be a formula, as [`arrange`] writes it: they have one
/// Engram, whose places are not the user's nor in Fit.
pub fn is_arranged_by_formula(synapse: &Synapse) -> bool {
    match &Blocks::read(&synapse.copies.text).blocks[..] {
        [block] => !matches!(block.placed, Placed::ByUser | Placed::Each(Units::Fit, _)),
        _ => false,
    }
}

/// Writes `blocks` in the box of `synapse`.
pub fn put(synapse: &mut Synapse, blocks: &Blocks) {
    synapse.copies.text = blocks.text(&suggest_name(AROUND, synapse));
}

/// Makes the box of `synapse` draw one copy for each of the buttons called `names`. Without a block for them it
/// gets one, for the first drawn one of `engrams`, which are those plugged straight in, in a ring that fits a Synapse of
/// these `sizes`.
///
/// # Errors
///
/// Why it cannot; nothing is changed.
pub fn write(
    synapse: &mut Synapse,
    names: &[&str],
    engrams: &[&Engram],
    sizes: impl Into<Sizes>,
) -> Result<(), String> {
    let sizes = sizes.into();
    let size = sizes.synapse;
    if names.len() > MOST_COPIES as usize {
        return Err(format!(
            "that makes {} buttons, and a Synapse draws at most {MOST_COPIES} copies",
            names.len()
        ));
    }
    let copies = &synapse.copies;
    let mut blocks = Blocks::read_in(&copies.text, sizes);
    if !blocks.blocks.is_empty() {
        add_new(&mut blocks, names, engrams, size);
        keep_only(&mut blocks, names);
        put(synapse, &blocks);
        return Ok(());
    }
    let Some(top) = top_drawn(engrams) else {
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
    if multiplier::has_block(&copies.text, &called[top], &called) {
        return Err(has_copies_of_its_own(&called[top]));
    }
    let buttons = names.iter().map(|&name| name.to_owned()).collect();
    let ring = Placed::Arranged(fitting(Kind::Ring, names.len(), engrams[top], size));
    (blocks.blocks).push(Block::new(&called[top], buttons, ring));
    put(synapse, &blocks);
    synapse.copies.on = true;
    Ok(())
}

/// Why the Engram called `name` gets no buttons.
pub fn has_copies_of_its_own(name: &str) -> String {
    format!("{name} has copies of its own in the Multiplier box: take its lines out there first")
}

/// Adds a copy for each button of `names` that has none, to the block of the top one of `engrams`, or else to the
/// first. Where each has its own place it goes where it is free, near the middle.
fn add_new(blocks: &mut Blocks, names: &[&str], engrams: &[&Engram], size: WindowSize) {
    let at = top_drawn(engrams);
    let top = at.map(|at| multiplier::box_names(engrams).swap_remove(at));
    let of_top = (blocks.blocks.iter()).position(|block| Some(&block.engram) == top.as_ref());
    let to = of_top.unwrap_or(0);
    let drawn = at.map_or(Vec2::ZERO, |at| size_of(engrams[at], size));
    let mut taken: Vec<[f64; 2]> = (blocks.blocks.iter())
        .filter_map(|block| block.places(size))
        .flatten()
        .collect();
    for name in names {
        if blocks.of_button(name).is_some() {
            continue;
        }
        let place = free_place(&taken, drawn);
        taken.push(place);
        let block = &mut blocks.blocks[to];
        let units = match block.placed {
            Placed::Each(units, _) => units,
            _ => Units::Pixels,
        };
        block.add((*name).to_owned(), in_units(place, units, size), 0.0);
    }
}

/// The place nearest the middle where a copy `drawn` as large is not on one of those at `taken`, in pixels.
fn free_place(taken: &[[f64; 2]], drawn: Vec2) -> [f64; 2] {
    let step = [drawn.x, drawn.y].map(|side| f64::from((side * APART).max(APART_AT_LEAST).ceil()));
    let is_free = |place: &[f64; 2]| {
        let is_on = |other: &[f64; 2]| {
            [0, 1]
                .into_iter()
                .all(|axis| (place[axis] - other[axis]).abs() < step[axis])
        };
        !taken.iter().any(is_on)
    };
    let around = |far: i32| {
        let all = (-far..=far).flat_map(move |down| (-far..=far).map(move |across| (across, down)));
        all.filter(move |(across, down)| across.abs().max(down.abs()) == far)
    };
    let places = (0..=PLACES_AROUND).flat_map(around);
    let mut places =
        places.map(|(across, down)| [f64::from(across) * step[0], f64::from(down) * step[1]]);
    // WHY: 100 copies block at most 400 of these 1681 places, so one is always free.
    places.find(is_free).unwrap_or_default()
}

/// Takes out the copies of the buttons that are not among `names`. A block that loses its last one goes, but for
/// lines of the user's in it.
fn keep_only(blocks: &mut Blocks, names: &[&str]) {
    for block in &mut blocks.blocks {
        let is_kept = |button: &String| names.contains(&button.as_str());
        if !block.buttons.iter().any(is_kept) {
            block.clear();
            continue;
        }
        for at in (0..block.buttons.len()).rev() {
            if !is_kept(&block.buttons[at]) {
                block.remove(at);
            }
        }
    }
}

/// Takes the copies of the buttons `synapse` lost out of its box, `names` being those it has.
pub fn follow_lost(synapse: &mut Synapse, names: &[&str]) {
    let mut blocks = Blocks::read(&synapse.copies.text);
    if blocks.blocks.is_empty() {
        return;
    }
    keep_only(&mut blocks, names);
    put(synapse, &blocks);
}

/// How the copies for the buttons of `synapse` are arranged; `None` if its box picks no buttons.
pub fn arranged(synapse: &Synapse) -> Option<Arranged> {
    let blocks = Blocks::read(&synapse.copies.text).blocks;
    let first = blocks.first()?;
    let (now, refused) = match &first.placed {
        _ if blocks.len() > 1 => (None, Some(EACH_HAS_ITS_PLACE)),
        Placed::Each(..) => (None, Some(EACH_HAS_ITS_PLACE)),
        Placed::ByUser => (
            None,
            Some(
                "The Multiplier box has an OffsetX or OffsetY of your own, which stays as it is. Take it out there to \
                 arrange the copies here",
            ),
        ),
        Placed::Arranged(arrangement) => (Some(*arrangement), None),
        Placed::Nowhere => (None, None),
    };
    let off = "Copies is switched off, so there is nothing to arrange";
    Some(Arranged {
        now,
        refused: if synapse.copies.on {
            refused
        } else {
            Some(off)
        },
        turns: turns(synapse, first),
    })
}

fn turns(synapse: &Synapse, block: &Block) -> Turns {
    match block.turned {
        Turned::ByUser => Turns::Refused(ROTATION_IN_THE_BOX),
        Turned::WithRing { .. } => Turns::Yes,
        Turned::Upright | Turned::Each(_) => match has_rotation(synapse) {
            true => Turns::Refused(ROTATION_ON_THE_ROW),
            false => Turns::No,
        },
    }
}

/// Why a copy cannot be turned, for a Rotation of the user's.
pub const ROTATION_IN_THE_BOX: &str =
    "The Multiplier box has a Rotation of your own, which stays as it is";
pub const ROTATION_ON_THE_ROW: &str =
    "Rotation has a Signal, a value or a formula already, which stays as it is";

/// Whether the user has something on the row Rotation of `synapse`.
pub fn has_rotation(synapse: &Synapse) -> bool {
    let slots = &synapse.slots;
    slots.formula(FIELD_ROTATION).is_some() || slots.row(FIELD_ROTATION).next().is_some()
}

/// `kind` for `count` copies of `engram`, so that they fit a Synapse of `size`.
pub fn fitting(kind: Kind, count: usize, engram: &Engram, size: WindowSize) -> Arrangement {
    kind.fitting(count, size_of(engram, size), size)
}

/// Arranges the copies for the buttons of `synapse`, all of one Engram. In a ring they turn with it as before; out
/// of one they are upright. Where the user placed them nothing is changed.
pub fn arrange(synapse: &mut Synapse, arrangement: Arrangement) {
    change_only_block(synapse, |block| {
        if block.placed == Placed::ByUser {
            return;
        }
        block.placed = Placed::Arranged(arrangement);
        let is_ring = arrangement.kind() == Kind::Ring;
        let stays = match block.turned {
            Turned::ByUser => true,
            Turned::WithRing { .. } => is_ring,
            Turned::Upright | Turned::Each(_) => false,
        };
        if !stays {
            block.turned = Turned::Upright;
        }
    });
}

/// Changes the block of `synapse` for its buttons with `change`, if it has just one.
fn change_only_block(synapse: &mut Synapse, change: impl FnOnce(&mut Block)) {
    let mut blocks = Blocks::read(&synapse.copies.text);
    let [block] = &mut blocks.blocks[..] else {
        return;
    };
    let before = block.clone();
    change(block);
    // WHY: written again, the lines of it would be in another order than the user may have them.
    if *block != before {
        put(synapse, &blocks);
    }
}

/// How large `engram` is drawn, across and down; nothing for one that is not seen.
pub fn size_of(engram: &Engram, size: WindowSize) -> Vec2 {
    let engram = engram_formulas::resolved(engram);
    vizlet_picture::size_of(&engram, size).unwrap_or(Vec2::ZERO)
}

/// Whether the copies of `engram` are to turn with the ring: one as wide as it is tall looks better upright (ours).
pub fn looks_turned(engram: &Engram, size: WindowSize) -> bool {
    let drawn = size_of(engram, size);
    (drawn.x - drawn.y).abs() >= 1.0
}

/// Whether `engram` lies on its side, and so points outwards a quarter earlier in a ring.
pub fn lies(engram: &Engram, size: WindowSize) -> bool {
    let drawn = size_of(engram, size);
    drawn.x > drawn.y
}

/// Turns the copies of `engram` in the box of `synapse` with their ring. The Synapse has a Kinesis with Rotation
/// In Synapse. A Rotation of the user's in the box stays.
pub fn turn(synapse: &mut Synapse, engram: &Engram, size: WindowSize) {
    let lies = lies(engram, size);
    turn_ring(synapse, Turned::WithRing { lies });
}

/// The copies in the box of `synapse` stay upright in their ring.
pub fn stop_turning(synapse: &mut Synapse) {
    turn_ring(synapse, Turned::Upright);
}

fn turn_ring(synapse: &mut Synapse, turned: Turned) {
    change_only_block(synapse, |block| {
        let is_ring = matches!(block.placed, Placed::Arranged(Arrangement::Ring { .. }));
        if is_ring && block.turned != Turned::ByUser {
            block.turned = turned;
        }
    });
}

/// Takes what StarVizion wrote for its buttons out of the box of `synapse`. A block with a line of the user's stays,
/// without the line `Pressed`.
pub fn clear(synapse: &mut Synapse) {
    let mut blocks = Blocks::read(&synapse.copies.text);
    if blocks.blocks.is_empty() {
        return;
    }
    for block in &mut blocks.blocks {
        block.clear();
    }
    put(synapse, &blocks);
    synapse.copies.on &= !synapse.copies.text.is_empty();
}

/// `synapse` drawing only the copy of the button called `name`, where the Engram is without an arrangement, and what
/// the Engrams of its other buttons are called in the box; `None` if it does not pick that button.
pub fn only_one(synapse: &Synapse, name: &str) -> Option<(Synapse, Vec<String>)> {
    let mut blocks = Blocks::read(&synapse.copies.text);
    let (of, _) = blocks.of_button(name)?;
    let mut others = Vec::new();
    for (at, block) in blocks.blocks.iter_mut().enumerate() {
        if at != of {
            others.push(block.engram.clone());
            block.buttons.clear();
            continue;
        }
        block.buttons = vec![name.to_owned()];
        if block.placed != Placed::ByUser {
            block.placed = Placed::Nowhere;
        }
        if block.turned != Turned::ByUser {
            block.turned = Turned::Upright;
        }
    }
    let mut one = synapse.clone();
    put(&mut one, &blocks);
    Some((one, others))
}

#[cfg(test)]
mod tests {
    use starvizion_model::{Look, Preset, Rgba};
    use starvizion_starcalc::PRESSED;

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
        follow_lost(&mut synapse, &["Pinkie"]);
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
            let (one, _) = only_one(&synapse, "Fire").unwrap();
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
        let (one, others) = only_one(&synapse, "Trigger").unwrap();
        assert!(others.is_empty());
        assert_eq!(
            one.copies.text,
            "Capsule * 1\n  Pressed = pick(copy, Trigger)\n  Width = 90"
        );
        assert_eq!(only_one(&Synapse::new("Keys"), "Fire"), None);
    }
}
