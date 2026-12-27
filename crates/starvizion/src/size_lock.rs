//! What the lock between an Engram's Width and Height does (Refactor 23f, D87): a size typed changes the
//! other in proportion, and a formula on one is followed by the other. The boxes and the StarCalc text
//! both set an Engram's numbers through here. A Synapse does not: it changes only what its rows name.

use starvizion_model::{Engram, Size};

use crate::engram_formulas::{self, EngramFormulas};
use crate::engram_rows::LONGEST;

/// What the chain between the boxes of Width and Height shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chain {
    Unlocked,
    Locked,
    /// Locked while a size was 0: there is no proportion, so each size changes alone.
    LockedAtZero,
    /// Locked, and this size follows the other's formula.
    Follows(Size),
    /// Grey: each has a formula of its own.
    OwnFormulas,
    /// Grey: the formula on this size reads the other one.
    Reads(Size),
}

impl Chain {
    /// Whether a click locks or unlocks it.
    pub fn is_live(self) -> bool {
        !matches!(self, Chain::OwnFormulas | Chain::Reads(_))
    }

    pub fn is_locked(self) -> bool {
        matches!(
            self,
            Chain::Locked | Chain::LockedAtZero | Chain::Follows(_)
        )
    }

    /// What it says when hovered.
    pub fn tip(self) -> String {
        match self {
            Chain::Unlocked => "Unlocked: Width and Height change on their own. Click to lock \
                                their proportion."
                .to_owned(),
            Chain::Locked => {
                "Locked: Width and Height keep their proportion. Click to unlock.".to_owned()
            }
            Chain::LockedAtZero => "Locked while a size was 0, so there is no proportion to keep. \
                                    Unlock, and lock again once neither is 0."
                .to_owned(),
            Chain::Follows(size) => format!("Locked: {} Click to unlock.", follows(size)),
            Chain::OwnFormulas => {
                "Width and Height each have their own formula, so the lock can't \
                                   keep a proportion. Make one of them a number to use it."
                    .to_owned()
            }
            Chain::Reads(size) => format!(
                "{}'s formula reads {}, so the two already depend on each other. Make it a number \
                 to use the lock.",
                size.name(),
                size.other().name()
            ),
        }
    }
}

/// Says that `size` follows the other's formula.
pub fn follows(size: Size) -> String {
    let (name, other) = (size.name(), size.other().name());
    format!("{name} follows {other}'s formula.")
}

/// What the chain of `engram` shows; `None` for a shape without both a Width and a Height.
pub fn chain(engram: &Engram) -> Option<Chain> {
    engram.sizes()?;
    if let Some(size) = engram.follower() {
        return Some(Chain::Follows(size));
    }
    let on_formula = |size: &Size| has_formula(engram, *size);
    let mut with_formula = Size::BOTH.into_iter().filter(on_formula);
    match (with_formula.next(), with_formula.next()) {
        (Some(_), Some(_)) => return Some(Chain::OwnFormulas),
        (Some(size), None) if reads_other(engram, size) => return Some(Chain::Reads(size)),
        _ => {}
    }
    Some(match engram.size_lock() {
        None => Chain::Unlocked,
        Some(lock) if lock.proportion().is_none() => Chain::LockedAtZero,
        Some(_) => Chain::Locked,
    })
}

/// A click on the chain: locks the two in the proportion they have now, or unlocks them, which leaves
/// the size that followed a plain number. Nothing happens while the chain is grey.
pub fn click(engram: &mut Engram) {
    match chain(engram) {
        Some(chain) if !chain.is_live() => {}
        Some(chain) if chain.is_locked() => {
            stop_following(engram);
            engram.unlock_sizes();
        }
        Some(_) => {
            // WHY: a size with a formula keeps the number it had when that was typed, and the
            // proportion is that of the two as they are drawn.
            if let Some(now) = engram_formulas::resolved(engram).sizes() {
                engram.lock_sizes(now);
            }
            settle(engram);
        }
        None => {}
    }
}

/// Makes the number called `name` a plain `value`. A locked size changes the other in proportion,
/// unless that one has a formula of its own.
pub fn set_number(engram: &mut Engram, name: &str, value: f64) {
    let size = Size::named(name).filter(|_| engram.size_lock().is_some());
    let Some(size) = size else {
        engram.set_number(name, value);
        return settle(engram);
    };
    stop_following(engram);
    engram.set_number(name, value);
    let kept = engram
        .size_lock()
        .and_then(|lock| lock.size_and_other(size));
    if let Some((this, other)) = kept.filter(|_| !has_formula(engram, size.other())) {
        engram.set_number(size.other().name(), rounded(value * other / this));
    }
    settle(engram);
}

/// Gives the number called `name` a formula, and `shown`, the number there was, to fall back on. While
/// locked, the other size follows it.
pub fn set_formula(engram: &mut Engram, (name, formula): (&str, &str), shown: f64) {
    if Size::named(name).is_some() {
        stop_following(engram);
    }
    engram_formulas::set_formula(engram, (name, formula), shown);
    settle(engram);
}

/// Takes away the value called `name` the user added to a custom shape.
pub fn remove_value(engram: &mut Engram, name: &str) {
    if Size::named(name).is_some() {
        stop_following(engram);
    }
    engram.remove_value(name);
    settle(engram);
}

/// Makes the right size follow, once anything the formulas read has changed. A formula that cannot be
/// worked out is not followed, nor one that reads the other size, so the two never depend on each
/// other.
pub fn settle(engram: &mut Engram) {
    let Some(lock) = engram.size_lock().copied() else {
        return;
    };
    stop_following(engram);
    let Some(size) = to_follow(engram) else {
        return;
    };
    let Some((this, other)) = lock.size_and_other(size) else {
        return;
    };
    let Some(number) = engram.number(size.name()) else {
        return;
    };
    let resting = rounded(number.value * other / this);
    let formula = number.formula.unwrap_or_default();
    let in_proportion = if this == other {
        formula.to_owned()
    } else {
        format!("({formula}) * {other} / {this}")
    };
    let follower = size.other();
    engram.follow(follower, &in_proportion);
    engram.set_result(follower.name(), resting);
}

/// The size called `name` as it is drawn now.
pub fn size_now(engram: &Engram, name: &str) -> Option<f64> {
    let now = engram_formulas::resolved(engram).number(name)?.value;
    Some(rounded(now))
}

/// The most the size called `name` can be typed or dragged to, so the other one, in proportion, can
/// still be set too.
pub fn largest(engram: &Engram, name: &str) -> f64 {
    let kept = Size::named(name).and_then(|size| {
        let changes_too = engram.follower().is_some() || !has_formula(engram, size.other());
        engram
            .size_lock()
            .filter(|_| changes_too)?
            .size_and_other(size)
    });
    kept.map_or(LONGEST, |(this, other)| {
        (LONGEST * (this / other).abs()).min(LONGEST)
    })
}

/// The size whose formula the other can follow: the only one with a formula, if that can be worked out
/// and does not read the other.
fn to_follow(engram: &Engram) -> Option<Size> {
    let size = Size::BOTH
        .into_iter()
        .find(|size| has_formula(engram, *size))?;
    let formulas = EngramFormulas::new(engram);
    let can = !has_formula(engram, size.other())
        && !formulas.is_wrong(size.name())
        && !formulas.reads(engram, size.name(), size.other().name());
    can.then_some(size)
}

fn reads_other(engram: &Engram, size: Size) -> bool {
    EngramFormulas::new(engram).reads(engram, size.name(), size.other().name())
}

fn has_formula(engram: &Engram, size: Size) -> bool {
    let number = engram.number(size.name());
    number.is_some_and(|number| number.formula.is_some())
}

/// Makes the size that follows a plain number, at the size it is drawn now.
fn stop_following(engram: &mut Engram) {
    let Some(size) = engram.follower() else {
        return;
    };
    let now = size_now(engram, size.name());
    engram.stop_following();
    if let Some(now) = now {
        engram.set_number(size.name(), now);
    }
}

/// As fine as a number box holds a number.
fn rounded(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

#[cfg(test)]
mod tests {
    use starvizion_model::{Look, Preset, Rgba};

    use super::*;

    fn engram(preset: &str, sizes: [f64; 2]) -> Engram {
        let preset = Preset::named(preset).unwrap();
        let mut engram = Engram::new("Any", preset, Look::solid(Rgba::WHITE));
        engram.unlock_sizes();
        for (size, value) in Size::BOTH.into_iter().zip(sizes) {
            engram.set_number(size.name(), value);
        }
        engram
    }

    fn locked(preset: &str, sizes: [f64; 2]) -> Engram {
        let mut engram = engram(preset, sizes);
        click(&mut engram);
        assert_eq!(chain(&engram), Some(Chain::Locked));
        engram
    }

    /// The two sizes as they are drawn.
    fn drawn(engram: &Engram) -> [f64; 2] {
        engram_formulas::resolved(engram).sizes().unwrap()
    }

    fn formula(engram: &mut Engram, name: &str, formula: &str) {
        let shown = engram.number(name).unwrap().value;
        set_formula(engram, (name, formula), shown);
    }

    #[test]
    fn a_locked_size_changes_the_other_in_proportion_and_an_unlocked_one_does_not() {
        let mut circle = locked("Circle", [20.0, 20.0]);
        set_number(&mut circle, "Width", 50.0);
        assert_eq!(drawn(&circle), [50.0, 50.0]);
        let mut wide = locked("Rectangle", [40.0, 20.0]);
        set_number(&mut wide, "Width", 80.0);
        assert_eq!(drawn(&wide), [80.0, 40.0]);
        set_number(&mut wide, "Height", 10.0);
        assert_eq!(drawn(&wide), [20.0, 10.0]);
        click(&mut wide);
        set_number(&mut wide, "Width", 90.0);
        assert_eq!(drawn(&wide), [90.0, 10.0]);
    }

    #[test]
    fn the_proportion_lasts_through_0_and_through_rounding() {
        let mut wide = locked("Rectangle", [30.0, 10.0]);
        for width in [0.0, 1.0, 0.0001, 7.0, 0.0] {
            set_number(&mut wide, "Width", width);
        }
        assert_eq!(drawn(&wide), [0.0, 0.0]);
        set_number(&mut wide, "Width", 60.0);
        assert_eq!(drawn(&wide), [60.0, 20.0]);
    }

    #[test]
    fn locked_while_a_size_is_0_each_changes_alone_until_it_is_locked_again() {
        let mut flat = engram("Rectangle", [40.0, 0.0]);
        click(&mut flat);
        assert_eq!(chain(&flat), Some(Chain::LockedAtZero));
        set_number(&mut flat, "Height", 20.0);
        set_number(&mut flat, "Width", 80.0);
        assert_eq!(drawn(&flat), [80.0, 20.0]);
        click(&mut flat);
        click(&mut flat);
        set_number(&mut flat, "Width", 40.0);
        assert_eq!(drawn(&flat), [40.0, 10.0]);
    }

    #[test]
    fn the_other_size_follows_a_formula_in_either_box() {
        for (size, other) in [("Width", "Height"), ("Height", "Width")] {
            let mut circle = locked("Square", [20.0, 20.0]);
            formula(&mut circle, size, "CornerRadius * 5");
            assert_eq!(drawn(&circle), [30.0, 30.0]);
            let follower = Size::named(other).unwrap();
            assert_eq!(chain(&circle), Some(Chain::Follows(follower)));
            set_number(&mut circle, "CornerRadius", 10.0);
            assert_eq!(drawn(&circle), [50.0, 50.0]);
        }
        let mut wide = locked("Rectangle", [40.0, 20.0]);
        formula(&mut wide, "Width", "CornerRadius > 5 ? 100 : 10");
        assert_eq!(drawn(&wide), [100.0, 50.0]);
        formula(&mut wide, "Width", "CornerRadius + 4");
        assert_eq!(
            drawn(&wide),
            [10.0, 5.0],
            "the whole formula, in proportion"
        );
        set_number(&mut wide, "Width", 80.0);
        assert_eq!(drawn(&wide), [80.0, 40.0], "a number again");
        assert_eq!(chain(&wide), Some(Chain::Locked));
    }

    #[test]
    fn locked_with_a_formula_there_the_other_follows_from_the_size_that_gives() {
        let mut wide = engram("Rectangle", [10.0, 15.0]);
        formula(&mut wide, "Width", "CornerRadius * 5");
        click(&mut wide);
        assert_eq!(drawn(&wide), [30.0, 15.0]);
        set_number(&mut wide, "CornerRadius", 12.0);
        assert_eq!(drawn(&wide), [60.0, 30.0]);
        click(&mut wide);
        assert_eq!(chain(&wide), Some(Chain::Unlocked));
        let height = wide.number("Height").unwrap();
        assert_eq!((height.value, height.formula), (30.0, None));
        assert!(
            has_formula(&wide, Size::Width),
            "only the one that followed"
        );
    }

    #[test]
    fn a_formula_of_its_own_in_each_box_greys_the_chain() {
        let mut wide = engram("Rectangle", [40.0, 20.0]);
        formula(&mut wide, "Width", "CornerRadius * 5");
        formula(&mut wide, "Height", "CornerRadius * 2");
        let before = wide.clone();
        assert_eq!(chain(&wide), Some(Chain::OwnFormulas));
        click(&mut wide);
        assert_eq!(wide, before);
    }

    #[test]
    fn a_formula_that_reads_the_other_size_pauses_the_lock_and_never_makes_a_loop() {
        let mut circle = locked("Square", [20.0, 20.0]);
        formula(&mut circle, "Width", "Height * 2");
        assert_eq!(chain(&circle), Some(Chain::Reads(Size::Width)));
        assert_eq!(drawn(&circle), [40.0, 20.0]);
        set_number(&mut circle, "Height", 30.0);
        assert_eq!(drawn(&circle), [60.0, 30.0], "the formula goes on working");
        set_number(&mut circle, "Width", 30.0);
        assert_eq!(drawn(&circle), [30.0, 30.0], "and the lock comes back");
        assert_eq!(chain(&circle), Some(Chain::Locked));

        // Through another setting, given its formula last.
        formula(&mut circle, "Width", "CornerRadius * 5");
        assert_eq!(chain(&circle), Some(Chain::Follows(Size::Height)));
        formula(&mut circle, "CornerRadius", "Height / 10");
        assert_eq!(chain(&circle), Some(Chain::Reads(Size::Width)));
        assert_eq!(engram_formulas::problems(&circle), Vec::<String>::new());
    }

    #[test]
    fn a_wrong_formula_is_not_followed_and_is_one_problem() {
        let mut circle = locked("Square", [20.0, 20.0]);
        formula(&mut circle, "Width", "CornerRadius *");
        assert_eq!(chain(&circle), Some(Chain::Locked));
        assert_eq!(engram_formulas::problems(&circle).len(), 1);
        assert_eq!(drawn(&circle), [20.0, 20.0]);
        // One that only gives no number now is followed, and is still one problem.
        set_number(&mut circle, "CornerRadius", 0.0);
        formula(&mut circle, "Width", "10 / CornerRadius");
        assert_eq!(chain(&circle), Some(Chain::Follows(Size::Height)));
        assert_eq!(engram_formulas::problems(&circle).len(), 1);
        assert_eq!(drawn(&circle), [20.0, 20.0]);
    }

    #[test]
    fn neither_size_goes_past_the_longest_there_is() {
        let mut tall = locked("Rectangle", [20.0, 40.0]);
        assert_eq!(largest(&tall, "Width"), LONGEST / 2.0);
        assert_eq!(largest(&tall, "Height"), LONGEST);
        click(&mut tall);
        assert_eq!(largest(&tall, "Width"), LONGEST);
    }

    #[test]
    fn a_shape_without_both_sizes_has_no_chain() {
        for (preset, has) in [
            ("Ellipse", true),
            ("Triangle", true),
            ("Hexagon", true),
            ("Bracket corners", true),
            ("Trapezoid", false),
            ("Heart", false),
            ("Star", false),
            ("Text box", false),
            ("Custom formula", false),
        ] {
            let preset = Preset::named(preset).unwrap();
            let engram = Engram::new("Any", preset, Look::solid(Rgba::WHITE));
            assert_eq!(chain(&engram).is_some(), has, "{}", preset.name());
        }
    }
}
