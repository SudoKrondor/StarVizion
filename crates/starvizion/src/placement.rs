//! Where a drawing is put, how it is turned and how big it is: what one Kinesis says of one Engram,
//! and what a chain of them adds up to (D69).
//!
//! The Kinesis on the Synapse an Engram is wired into places that Engram, by its own pivot. One on
//! a later Synapse moves the whole picture that comes in, around the Vizlet's centre, so two
//! Engrams there turn together as one.

use starvizion_model::{
    FIELD_PIVOT_X, FIELD_PIVOT_Y, FIELD_POSITION_X, FIELD_POSITION_Y, FIELD_ROTATION,
    FIELD_SCALE_X, FIELD_SCALE_Y, KINESIS_PROPERTIES, Kinesis, Units,
};
use starvizion_starcalc::VizletSize;

/// The largest scale, and the furthest pivot, that is drawn: far past what a window can show, so
/// a runaway formula never reaches numbers that cannot be drawn.
const FURTHEST: f64 = 10_000.0;

/// A Kinesis's seven numbers, with the values a Synapse's rows gave them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Logical pixels right of the window's centre. May lie past the edge: only drawing stops it
    /// there.
    pub x: f64,
    /// Logical pixels below the window's centre.
    pub y: f64,
    /// Degrees, clockwise.
    pub rotation: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    /// −1 to 1 is the box of what is placed, 0 its centre.
    pub pivot_x: f64,
    pub pivot_y: f64,
}

/// A turned, resized, mirrored, slanted and moved picture: where each point of it goes, measured
/// in logical pixels from the window's centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moved {
    /// What a step of 1 to the right becomes.
    pub x_axis: [f64; 2],
    /// What a step of 1 down becomes.
    pub y_axis: [f64; 2],
    /// Where the centre goes.
    pub centre: [f64; 2],
}

/// Where a drawing is once it was in a Synapse smaller than its Vizlet (D108). Its words were wrapped and its
/// position was stopped in the room there, and all of that room moves as one from then on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Laid {
    /// How large the room is.
    pub room: VizletSize,
    /// Where its pivot is, from the middle of the room, without a copy's offset.
    pub at: [f64; 2],
    /// Where the room goes: from its middle to the middle of the Vizlet.
    pub moved: Moved,
}

/// What 1 in Position X (or Y) is, in logical pixels: with Fit, half the window's `length` that
/// way.
pub fn pixels_per_unit(units: Units, length: f64) -> f64 {
    match units {
        Units::Fit => length / 2.0,
        Units::Pixels => 1.0,
    }
}

impl Placement {
    /// In the centre, as it is.
    pub const CENTRED: Placement = Placement {
        x: 0.0,
        y: 0.0,
        rotation: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
        pivot_x: 0.0,
        pivot_y: 0.0,
    };

    /// As `kinesis` says in a window of `size`, with the value `driven` gives a property in place
    /// of the Kinesis's own number.
    pub fn of(kinesis: &Kinesis, size: VizletSize, driven: impl Fn(&str) -> Option<f64>) -> Self {
        let mut placement = Placement::CENTRED;
        for name in KINESIS_PROPERTIES {
            let own = kinesis.value(name).unwrap_or_default();
            placement.set(name, driven(name).unwrap_or(own));
        }
        placement.x *= pixels_per_unit(kinesis.x_units, size.width);
        placement.y *= pixels_per_unit(kinesis.y_units, size.height);
        placement
    }

    fn set(&mut self, name: &str, value: f64) {
        let place = match name {
            FIELD_POSITION_X => &mut self.x,
            FIELD_POSITION_Y => &mut self.y,
            FIELD_ROTATION => &mut self.rotation,
            FIELD_SCALE_X => &mut self.scale_x,
            FIELD_SCALE_Y => &mut self.scale_y,
            FIELD_PIVOT_X => &mut self.pivot_x,
            FIELD_PIVOT_Y => &mut self.pivot_y,
            _ => return,
        };
        *place = match name {
            FIELD_POSITION_X | FIELD_POSITION_Y | FIELD_ROTATION => value,
            _ => value.clamp(-FURTHEST, FURTHEST),
        };
    }

    /// Its turn and scale, with the centre left where it is.
    pub fn turn_and_scale(&self) -> Moved {
        // WHY: within one turn, so an ever-growing angle keeps its precision, and a whole turn is
        // exactly none.
        let (sin, cos) = self.rotation.rem_euclid(360.0).to_radians().sin_cos();
        Moved {
            x_axis: [cos * self.scale_x, sin * self.scale_x],
            y_axis: [-sin * self.scale_y, cos * self.scale_y],
            centre: [0.0, 0.0],
        }
    }

    /// What it does to a whole picture in a window of `size`. The pivot is a point of the window,
    /// and says only what the picture turns and resizes around: at position 0 it stays where it
    /// is.
    pub fn of_picture(&self, size: VizletSize) -> Moved {
        let pivot = [
            self.pivot_x * size.width / 2.0,
            self.pivot_y * size.height / 2.0,
        ];
        let turned = self.turn_and_scale();
        let [x, y] = turned.point(pivot);
        Moved {
            centre: [self.x + pivot[0] - x, self.y + pivot[1] - y],
            ..turned
        }
    }
}

impl Moved {
    /// Every point where it was.
    pub const NOT: Moved = Moved {
        x_axis: [1.0, 0.0],
        y_axis: [0.0, 1.0],
        centre: [0.0, 0.0],
    };

    /// Where the point `[x, y]` goes.
    pub fn point(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let at = |i: usize| self.x_axis[i] * x + self.y_axis[i] * y + self.centre[i];
        [at(0), at(1)]
    }

    /// This after `first`: what both do together.
    pub fn after(&self, first: &Moved) -> Moved {
        let turned = self.in_place();
        Moved {
            x_axis: turned.point(first.x_axis),
            y_axis: turned.point(first.y_axis),
            centre: self.point(first.centre),
        }
    }

    /// The same turn and size, with the middle where it was.
    pub fn in_place(&self) -> Moved {
        Moved {
            centre: [0.0, 0.0],
            ..*self
        }
    }

    /// Whether it only moves: nothing is turned, resized or slanted.
    pub fn keeps_shapes(&self) -> bool {
        (self.x_axis, self.y_axis) == (Moved::NOT.x_axis, Moved::NOT.y_axis)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: VizletSize = VizletSize {
        width: 300.0,
        height: 200.0,
    };

    fn assert_at(found: [f64; 2], expected: [f64; 2]) {
        let near = |i: usize| (found[i] - expected[i]).abs() < 1e-9;
        assert!(near(0) && near(1), "{found:?}, not {expected:?}");
    }

    #[test]
    fn a_driven_value_takes_the_place_of_the_kinesis_number_in_its_units() {
        let mut kinesis = Kinesis::new("Move");
        kinesis.position_x = 0.5;
        kinesis.y_units = Units::Pixels;
        kinesis.scale_x = 1e9;
        let driven = |name: &str| (name == "PositionY").then_some(7.0);
        let placement = Placement::of(&kinesis, WINDOW, driven);
        assert_eq!((placement.x, placement.y), (75.0, 7.0));
        assert_eq!((placement.scale_x, placement.scale_y), (FURTHEST, 1.0));
    }

    #[test]
    fn a_whole_turn_is_no_turn() {
        let turned = Placement {
            rotation: -720.0,
            ..Placement::CENTRED
        };
        assert!(turned.turn_and_scale().keeps_shapes());
        assert_eq!(Placement::CENTRED.of_picture(WINDOW), Moved::NOT);
    }

    #[test]
    fn a_picture_turns_around_its_pivot_in_the_window_and_then_moves() {
        let placement = Placement {
            x: 10.0,
            rotation: 90.0,
            scale_x: 2.0,
            pivot_x: 1.0,
            ..Placement::CENTRED
        };
        let moved = placement.of_picture(WINDOW);
        // The pivot, the right edge's middle, only moves.
        assert_at(moved.point([150.0, 0.0]), [160.0, 0.0]);
        // 10 left of it: twice as far, and a quarter turn takes left to up.
        assert_at(moved.point([140.0, 0.0]), [160.0, -20.0]);
    }

    #[test]
    fn two_after_each_other_do_what_each_does_in_turn() {
        let one = Placement {
            x: 5.0,
            rotation: 30.0,
            scale_y: 3.0,
            ..Placement::CENTRED
        };
        let other = Placement {
            y: -8.0,
            rotation: -70.0,
            pivot_y: 0.5,
            ..Placement::CENTRED
        };
        let (first, then) = (one.of_picture(WINDOW), other.of_picture(WINDOW));
        let point = [12.0, -34.0];
        let together = then.after(&first).point(point);
        assert_at(together, then.point(first.point(point)));
    }
}
