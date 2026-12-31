//! A place, an angle and an Engram for each of many buttons (D101): what BUTTONS in a Synapse's editor shows of
//! them, and what it changes. All of it is in the Multiplier box, whose blocks for buttons are read and written by
//! `button_blocks.rs`: one block for each Engram that has buttons, and a list of places and angles in it.
//!
//! The first change gives every copy a place of its own, where it is at that moment, so nothing else moves.
//!
//! Plain data, tested without a window.

use starvizion_model::{Engram, Synapse, Units, WindowSize};

use crate::arrangement::{Arrangement, Kind};
use crate::button_blocks::{Block, Blocks, Placed, Turned, angle_around, in_pixels, in_units};
use crate::synapse_area::Sizes;
use crate::{many_buttons, multiplier};

/// Why nothing is changed while the copies are off.
const OFF: &str = "Copies is switched off, so there is one drawing for all the buttons";
const PLACED_BY_USER: &str = "The Multiplier box has an OffsetX or OffsetY of your own for this Engram, which stays \
                              as it is. Take it out there to place its buttons here";

/// The buttons of a Synapse that draws a copy for each.
#[derive(Debug, Clone, PartialEq)]
pub struct Buttons {
    /// In the order asked for.
    pub copies: Vec<ButtonCopy>,
    /// What their places are in, all of them.
    pub units: Units,
}

/// The copy of one button.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonCopy {
    /// The name of the button in formulas.
    pub button: String,
    /// What its Engram goes by in the box, which may have been taken out.
    pub engram: String,
    /// Which of the copies of that Engram it is, from 0.
    pub copy: usize,
    /// Across and down from where the Kinesis puts them all, or why it cannot be changed.
    pub place: Result<[f64; 2], &'static str>,
    /// How far it is turned from the Kinesis's Rotation, or why that cannot be changed.
    pub angle: Result<f64, &'static str>,
}

/// What can be changed for some of the buttons at once.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// The place across (0) or down (1), in the units they are in.
    Place(usize, f64),
    /// A place for each of them, in the order they are named, in pixels.
    Places(Vec<[f64; 2]>),
    Angle(f64),
    /// The Engram each is drawn with, by what it goes by in the box.
    Engram(String),
    /// Arranges them around this place, in pixels.
    Arrange(Arrangement, [f64; 2]),
}

/// The buttons called `names` of `synapse`, in these `sizes`; `None` if it draws no copy for each.
pub fn read(synapse: &Synapse, names: &[&str], sizes: impl Into<Sizes>) -> Option<Buttons> {
    let sizes = sizes.into();
    let size = sizes.synapse;
    let blocks = Blocks::read_in(&synapse.copies.text, sizes);
    if blocks.blocks.is_empty() {
        return None;
    }
    let units = units(&blocks);
    let turning = turning_refused(synapse);
    let off = (!synapse.copies.on).then_some(OFF);
    let of_block: Vec<_> = (blocks.blocks.iter())
        .map(|block| (block.places(size), block.angles()))
        .collect();
    let copies = names.iter().filter_map(|&name| {
        let (block, copy) = blocks.of_button(name)?;
        let (places, angles) = &of_block[block];
        let place = places.as_ref().ok_or(PLACED_BY_USER);
        let angle = angles.as_ref().ok_or(many_buttons::ROTATION_IN_THE_BOX);
        let angle = turning.map_or(angle, Err);
        Some(ButtonCopy {
            button: name.to_owned(),
            engram: blocks.blocks[block].engram.clone(),
            copy,
            place: off
                .map_or(place, Err)
                .map(|at| in_units(at[copy], units, size)),
            angle: off.map_or(angle, Err).map(|angles| angles[copy]),
        })
    });
    Some(Buttons {
        copies: copies.collect(),
        units,
    })
}

/// Why no copy of `synapse` can be turned, whatever its Engram.
fn turning_refused(synapse: &Synapse) -> Option<&'static str> {
    many_buttons::has_rotation(synapse).then_some(many_buttons::ROTATION_ON_THE_ROW)
}

fn units(blocks: &Blocks) -> Units {
    let mut each = blocks.blocks.iter().filter_map(|block| match block.placed {
        Placed::Each(units, _) => Some(units),
        _ => None,
    });
    each.next().unwrap_or(Units::Pixels)
}

/// The middle of the buttons called `names`, from the leftmost to the rightmost and from the top one to the bottom
/// one, in pixels.
pub fn middle(synapse: &Synapse, names: &[&str], sizes: Sizes) -> [f64; 2] {
    let size = sizes.synapse;
    let Some(buttons) = read(synapse, names, sizes) else {
        return [0.0; 2];
    };
    let places = buttons.copies.iter().filter_map(|copy| copy.place.ok());
    let places: Vec<[f64; 2]> = places
        .map(|at| in_pixels(at, buttons.units, size))
        .collect();
    [0, 1].map(|axis| {
        let along = places.iter().map(|place| place[axis]);
        let (least, most) = along.fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), at| {
            (least.min(at), most.max(at))
        });
        if least <= most {
            (least + most) / 2.0
        } else {
            0.0
        }
    })
}

/// `kind` for `count` of the buttons, with the largest of their `engrams`, so that they fit a Synapse of `size`.
pub fn fitting(kind: Kind, count: usize, engrams: &[&Engram], size: WindowSize) -> Arrangement {
    let drawn = engrams
        .iter()
        .map(|engram| many_buttons::size_of(engram, size));
    let largest = drawn.reduce(|one, other| one.max(other));
    kind.fitting(count, largest.unwrap_or_default(), size)
}

/// Puts the places of all the buttons of `synapse` in `units`, where they are in these `sizes`. In Fit they go
/// along when the Synapse is resized. The user's own offsets stay as they are.
pub fn set_units(synapse: &mut Synapse, units: Units, sizes: impl Into<Sizes>) {
    let sizes = sizes.into();
    let size = sizes.synapse;
    let mut blocks = Blocks::read_in(&synapse.copies.text, sizes);
    let before = blocks.blocks.clone();
    for block in &mut blocks.blocks {
        block.settle(units, size);
    }
    if synapse.copies.on && blocks.blocks != before {
        many_buttons::put(synapse, &blocks);
    }
}

/// Changes the buttons called `names` of `synapse`, whose Engrams plugged straight in are `engrams`, in these
/// `sizes`.
///
/// # Errors
///
/// Why it cannot; nothing is changed.
pub fn change(
    synapse: &mut Synapse,
    names: &[&str],
    change: &Change,
    (engrams, sizes): (&[&Engram], impl Into<Sizes>),
) -> Result<(), String> {
    let sizes = sizes.into();
    let size = sizes.synapse;
    if !synapse.copies.on {
        return Err(OFF.to_owned());
    }
    let mut blocks = Blocks::read_in(&synapse.copies.text, sizes);
    let units = units(&blocks);
    let mut copies = Vec::with_capacity(names.len());
    for name in names {
        copies.extend(blocks.of_button(name));
    }
    if copies.is_empty() {
        return Ok(());
    }
    // WHY: an Engram's block is made or left by it, and the others' copies must not be spread anew by that.
    for block in &mut blocks.blocks {
        block.settle(units, size);
    }
    // WHY: long, as every kind of change works on the same blocks, which are written once at the end.
    match change {
        &Change::Place(axis, value) => {
            for (block, copy) in copies {
                let places = places_of(&mut blocks.blocks[block])?;
                places[copy][axis] = value;
            }
        }
        Change::Places(places) => {
            for (name, &place) in names.iter().zip(places) {
                if let Some((block, copy)) = blocks.of_button(name) {
                    places_of(&mut blocks.blocks[block])?[copy] = in_units(place, units, size);
                }
            }
        }
        &Change::Angle(value) => {
            if let Some(reason) = turning_refused(synapse) {
                return Err(reason.to_owned());
            }
            for (block, copy) in copies {
                let angles = angles_of(&mut blocks.blocks[block]);
                angles.ok_or(many_buttons::ROTATION_IN_THE_BOX)?[copy] = value;
            }
        }
        Change::Engram(engram) => give(&mut blocks, &synapse.copies.text, names, engram, engrams)?,
        &Change::Arrange(arrangement, middle) => {
            let turns = turning_refused(synapse).is_none();
            arrange(
                &mut blocks,
                &copies,
                (arrangement, middle),
                turns,
                (engrams, size),
            )?;
        }
    }
    many_buttons::put(synapse, &blocks);
    Ok(())
}

/// Puts `copies`, each a block and a copy in it, in `arrangement` around `middle`, in pixels. If it `turns` them, they
/// are turned as the first ring turns them, and are upright in the others.
fn arrange(
    blocks: &mut Blocks,
    copies: &[(usize, usize)],
    (arrangement, middle): (Arrangement, [f64; 2]),
    turns: bool,
    (engrams, size): (&[&Engram], WindowSize),
) -> Result<(), String> {
    let called = multiplier::box_names(engrams);
    let units = units(blocks);
    let places = arrangement.places(copies.len());
    for (at, (&(block, copy), place)) in copies.iter().zip(places).enumerate() {
        let block = &mut blocks.blocks[block];
        let place = [place[0] + middle[0], place[1] + middle[1]];
        places_of(block)?[copy] = in_units(place, units, size);
        let engram = called.iter().position(|name| *name == block.engram);
        let engram = engram.map(|at| engrams[at]);
        let angle = match engram.filter(|engram| many_buttons::looks_turned(engram, size)) {
            Some(engram) if arrangement.kind() == Kind::Ring => {
                angle_around(at, copies.len(), many_buttons::lies(engram, size))
            }
            _ => 0.0,
        };
        if turns && let Some(angles) = angles_of(block) {
            angles[copy] = angle;
        }
    }
    Ok(())
}

/// The places of `block`, which is settled.
fn places_of(block: &mut Block) -> Result<&mut Vec<[f64; 2]>, String> {
    match &mut block.placed {
        Placed::Each(_, places) => Ok(places),
        _ => Err(PLACED_BY_USER.to_owned()),
    }
}

fn angles_of(block: &mut Block) -> Option<&mut Vec<f64>> {
    match &mut block.turned {
        Turned::Each(angles) => Some(angles),
        _ => None,
    }
}

/// Moves the copies of the buttons called `names` to the block of the Engram called `engram`, one of `engrams`, each
/// staying where it is. `text` is the box they are read from.
fn give(
    blocks: &mut Blocks,
    text: &str,
    names: &[&str],
    engram: &str,
    engrams: &[&Engram],
) -> Result<(), String> {
    let called = multiplier::box_names(engrams);
    if !called.iter().any(|name| name == engram) {
        return Err(format!(
            "{engram} is not plugged into this Synapse any more"
        ));
    }
    if multiplier::has_block(text, engram, &called) && blocks.of_engram(engram).is_none() {
        return Err(many_buttons::has_copies_of_its_own(engram));
    }
    let to = blocks.of_engram(engram).unwrap_or_else(|| {
        let nowhere = Placed::Each(units(blocks), Vec::new());
        let mut new = Block::new(engram, Vec::new(), nowhere);
        new.turned = Turned::Each(Vec::new());
        blocks.blocks.push(new);
        blocks.blocks.len() - 1
    });
    for name in names {
        let Some((from, copy)) = blocks.of_button(name).filter(|(from, _)| *from != to) else {
            continue;
        };
        let place = places_of(&mut blocks.blocks[from])?[copy];
        let angle = angles_of(&mut blocks.blocks[from]).map_or(0.0, |angles| angles[copy]);
        places_of(&mut blocks.blocks[to])?;
        blocks.blocks[from].remove(copy);
        blocks.blocks[to].add((*name).to_owned(), place, angle);
        let left = &blocks.blocks[from];
        if left.buttons.is_empty() && left.has_lines_of_the_users() {
            return Err(format!(
                "the Multiplier box has lines of your own for {}, which need a button there. Take them out first",
                left.engram
            ));
        }
    }
    Ok(())
}

/// Whether a copy of `synapse` for a button is turned, which takes a Kinesis with Rotation In Synapse.
pub fn needs_rotation(synapse: &Synapse) -> bool {
    let blocks = Blocks::read(&synapse.copies.text).blocks;
    blocks.iter().any(|block| match &block.turned {
        Turned::WithRing { .. } => true,
        Turned::Each(angles) => angles.iter().any(|&angle| angle != 0.0),
        Turned::Upright | Turned::ByUser => false,
    })
}

#[cfg(test)]
mod tests {
    use starvizion_model::{Look, Preset, Rgba};

    use super::*;

    const NAMES: [&str; 4] = ["A", "B", "C", "D"];

    fn engrams() -> [Engram; 2] {
        ["Capsule", "Triangle"].map(|preset| {
            let look = Look::solid(Rgba::WHITE);
            Engram::new(preset, Preset::named(preset).unwrap(), look)
        })
    }

    fn window() -> WindowSize {
        WindowSize::new(300.0, 300.0).unwrap()
    }

    /// Four buttons with a Capsule in a ring that turns, and a Triangle beside it.
    fn four() -> Synapse {
        let mut synapse = Synapse::new("Keys");
        let [capsule, triangle] = engrams();
        many_buttons::write(&mut synapse, &NAMES, &[&capsule, &triangle], window()).unwrap();
        many_buttons::turn(&mut synapse, &capsule, window());
        synapse
    }

    fn changed(synapse: &mut Synapse, names: &[&str], wanted: Change) -> Result<(), String> {
        let [capsule, triangle] = engrams();
        change(synapse, names, &wanted, (&[&capsule, &triangle], window()))
    }

    fn places(synapse: &Synapse) -> Vec<[f64; 2]> {
        let buttons = read(synapse, &NAMES, window()).unwrap();
        buttons
            .copies
            .iter()
            .map(|copy| copy.place.unwrap())
            .collect()
    }

    fn shapes(synapse: &Synapse) -> Vec<String> {
        let buttons = read(synapse, &NAMES, window()).unwrap();
        buttons.copies.into_iter().map(|copy| copy.engram).collect()
    }

    fn triangle() -> Change {
        Change::Engram("Triangle".to_owned())
    }

    #[test]
    fn one_button_moves_and_the_others_stay_in_what_was_a_ring() {
        let mut synapse = four();
        let ring = places(&synapse);
        assert_eq!(
            ring,
            [[0.0, -120.0], [120.0, 0.0], [0.0, 120.0], [-120.0, 0.0]]
        );
        changed(&mut synapse, &["B"], Change::Place(0, 33.5)).unwrap();
        assert_eq!(places(&synapse), [ring[0], [33.5, 0.0], ring[2], ring[3]]);
        let angles = read(&synapse, &NAMES, window()).unwrap().copies;
        let angles: Vec<f64> = angles.iter().map(|copy| copy.angle.unwrap()).collect();
        assert_eq!(angles, [-90.0, 0.0, 90.0, 180.0], "as the ring turned them");
        let arranged = many_buttons::arranged(&synapse).unwrap();
        assert!(arranged.now.is_none() && arranged.refused.unwrap().contains("BUTTONS"));
    }

    #[test]
    fn each_gets_the_place_given_for_it_in_pixels_whatever_the_units() {
        let mut synapse = four();
        let ring = places(&synapse);
        let moved = Change::Places(vec![[-30.0, 15.0], [60.0, 75.0]]);
        changed(&mut synapse, &["D", "B"], moved.clone()).unwrap();
        let expected = [ring[0], [60.0, 75.0], ring[2], [-30.0, 15.0]];
        assert_eq!(places(&synapse), expected);

        let mut synapse = four();
        set_units(&mut synapse, Units::Fit, window());
        changed(&mut synapse, &["D", "B"], moved).unwrap();
        assert_eq!(places(&synapse)[1], [0.4, 0.5]);
        set_units(&mut synapse, Units::Pixels, window());
        assert_eq!(places(&synapse), expected);
    }

    #[test]
    fn two_buttons_get_the_triangle_where_they_are_and_go_back() {
        let mut synapse = four();
        let ring = places(&synapse);
        changed(&mut synapse, &["B", "D"], triangle()).unwrap();
        assert_eq!(
            shapes(&synapse),
            ["Capsule", "Triangle", "Capsule", "Triangle"]
        );
        assert_eq!(places(&synapse), ring);
        assert_eq!(
            synapse.copies.text,
            "Capsule * 2\n  \
             Pressed = pick(copy, A, C)\n  \
             OffsetX = pick(copy, 0, 0)\n  \
             OffsetY = pick(copy, -120, 120)\n  \
             Rotation = kinesis.Rotation + pick(copy, -90, 90)\n\n\
             Triangle * 2\n  \
             Pressed = pick(copy, B, D)\n  \
             OffsetX = pick(copy, 120, -120)\n  \
             OffsetY = pick(copy, 0, 0)\n  \
             Rotation = kinesis.Rotation + pick(copy, 0, 180)"
        );
        changed(&mut synapse, &NAMES, triangle()).unwrap();
        assert!(
            !synapse.copies.text.contains("Capsule"),
            "it has no button left"
        );
        changed(&mut synapse, &NAMES, Change::Engram("Capsule".to_owned())).unwrap();
        assert_eq!(places(&synapse), ring);
    }

    #[test]
    fn a_button_added_or_taken_off_moves_no_other() {
        let mut synapse = four();
        changed(&mut synapse, &["B"], triangle()).unwrap();
        changed(&mut synapse, &["A"], Change::Place(1, 0.0)).unwrap();
        let before = places(&synapse);
        let [capsule, triangle] = engrams();
        let five = ["A", "B", "C", "D", "E"];
        many_buttons::write(&mut synapse, &five, &[&capsule, &triangle], window()).unwrap();
        assert_eq!(places(&synapse), before);
        let new = read(&synapse, &["E"], window()).unwrap().copies.remove(0);
        assert_eq!(new.engram, "Capsule", "the top one");
        let at = new.place.unwrap();
        assert!(at != [0.0; 2], "A is in the middle");
        assert!(at.iter().all(|side| side.abs() < 100.0), "{at:?}");

        many_buttons::follow_lost(&mut synapse, &["A", "C", "D"]);
        assert!(!synapse.copies.text.contains("Triangle"));
        let left = read(&synapse, &["A", "C", "D"], window()).unwrap().copies;
        let left: Vec<_> = left.iter().map(|copy| copy.place.unwrap()).collect();
        assert_eq!(left, [before[0], before[2], before[3]]);
    }

    #[test]
    fn only_the_picked_ones_are_arranged_around_where_they_are() {
        let mut synapse = four();
        let ring = places(&synapse);
        let picked = ["A", "B"];
        let middle = middle(&synapse, &picked, window().into());
        assert_eq!(middle, [60.0, -60.0]);
        let row = Arrangement::Row { spacing: 40.0 };
        changed(&mut synapse, &picked, Change::Arrange(row, middle)).unwrap();
        assert_eq!(
            places(&synapse),
            [[40.0, -60.0], [80.0, -60.0], ring[2], ring[3]]
        );
        let of = read(&synapse, &picked, window()).unwrap().copies;
        assert!(of.iter().all(|copy| copy.angle == Ok(0.0)), "upright");
        let round = Arrangement::Ring { radius: 10.0 };
        changed(&mut synapse, &picked, Change::Arrange(round, middle)).unwrap();
        let of = read(&synapse, &picked, window()).unwrap().copies;
        assert_eq!((of[0].angle, of[1].angle), (Ok(-90.0), Ok(90.0)));
    }

    #[test]
    fn in_fit_the_places_are_parts_of_the_window() {
        let mut synapse = four();
        set_units(&mut synapse, Units::Fit, window());
        let wide = WindowSize::new(600.0, 300.0).unwrap();
        let buttons = read(&synapse, &["B"], wide).unwrap();
        assert_eq!(
            (buttons.units, buttons.copies[0].place),
            (Units::Fit, Ok([0.8, 0.0]))
        );
        changed(&mut synapse, &["B"], Change::Place(0, 0.5)).unwrap();
        assert!(
            synapse
                .copies
                .text
                .contains("SynapseWidth / 2 * pick(copy, 0, 0.5, 0, -0.8)")
        );
        set_units(&mut synapse, Units::Pixels, window());
        assert_eq!(places(&synapse)[1], [75.0, 0.0]);
    }

    #[test]
    fn switched_off_the_units_stay_too() {
        let mut synapse = four();
        synapse.copies.on = false;
        let before = synapse.clone();
        set_units(&mut synapse, Units::Fit, window());
        assert_eq!(synapse, before);
    }

    #[test]
    fn what_the_user_typed_is_never_written_over() {
        let refused = |edit: &dyn Fn(&mut Synapse), names: &[&str], wanted: Change| {
            let mut synapse = four();
            edit(&mut synapse);
            let before = synapse.clone();
            let reason = changed(&mut synapse, names, wanted).unwrap_err();
            assert_eq!(synapse, before);
            reason
        };
        let own_place = |synapse: &mut Synapse| {
            synapse.copies.text = synapse.copies.text.replace("OffsetX = ", "OffsetX = 5 + ");
        };
        let place = Change::Place(0, 1.0);
        assert!(refused(&own_place, &["A"], place.clone()).contains("of your own"));
        assert!(refused(&own_place, &["A"], triangle()).contains("of your own"));
        let own_angle = |synapse: &mut Synapse| {
            synapse.copies.text = synapse.copies.text.replace("- 90", "- 45");
        };
        assert!(refused(&own_angle, &["A"], Change::Angle(1.0)).contains("Rotation"));
        let on_the_row = |synapse: &mut Synapse| {
            synapse.slots.set_formula("Rotation", Some("45"));
        };
        assert!(refused(&on_the_row, &["A"], Change::Angle(1.0)).contains("Rotation"));
        let own_line = |synapse: &mut Synapse| synapse.copies.text += "\n  Width = 60 + copy";
        assert!(refused(&own_line, &NAMES, triangle()).contains("need a button"));
        let own_copies = |synapse: &mut Synapse| synapse.copies.text += "\n\nTriangle * 3";
        assert!(refused(&own_copies, &["A"], triangle()).contains("copies of its own"));
        let off = |synapse: &mut Synapse| synapse.copies.on = false;
        assert!(refused(&off, &["A"], place).contains("switched off"));

        let mut synapse = four();
        own_line(&mut synapse);
        changed(&mut synapse, &["A"], triangle()).unwrap();
        assert!(synapse.copies.text.contains("  Width = 60 + copy"));
        own_place(&mut synapse);
        let buttons = read(&synapse, &NAMES, window()).unwrap();
        assert!(buttons.copies.iter().all(|copy| copy.place.is_err()));
    }

    #[test]
    fn in_a_synapse_smaller_than_its_vizlet_the_buttons_are_placed_in_that() {
        let sizes = Sizes {
            vizlet: window(),
            synapse: WindowSize::new(150.0, 150.0).unwrap(),
        };
        let mut synapse = Synapse::new("Keys");
        let [capsule, triangle] = engrams();
        let engrams = [&capsule, &triangle];
        many_buttons::write(&mut synapse, &NAMES, &engrams, sizes).unwrap();
        for copy in read(&synapse, &NAMES, sizes).unwrap().copies {
            let [x, y] = copy.place.unwrap();
            assert!(x.abs() <= 75.0 && y.abs() <= 75.0, "{x}, {y}");
        }
        let right = Change::Places(vec![[75.0, 0.0]]);
        change(&mut synapse, &["A"], &right, (&engrams, sizes)).unwrap();
        set_units(&mut synapse, Units::Fit, sizes);
        let text = &synapse.copies.text;
        assert!(text.contains("SynapseWidth / 2 * pick(copy, 1, "), "{text}");
    }
}
