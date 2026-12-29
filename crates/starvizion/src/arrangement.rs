//! How the copies for many buttons are arranged on the Vizlet (D100): in a ring, a row, a column or a grid. Each is
//! the lines `OffsetX` and `OffsetY` of the Multiplier box, made and read back here; which lines those are among the
//! others of the box is in `many_buttons.rs`.
//!
//! Plain data, tested without a window.

use std::ops::RangeInclusive;

use eframe::egui::Vec2;
use starvizion_model::WindowSize;
use starvizion_starcalc::MOST_COPIES;

use crate::number_box::Numbers;

/// The smallest ring, as a part of the window's shorter side.
const SMALLEST_RING: f32 = 0.25;
/// From one copy to the next where there is room: so many times its size, and at least so many pixels.
pub const APART: f32 = 1.25;
pub const APART_AT_LEAST: f32 = 12.0;
/// The farthest a box takes, in pixels.
const FARTHEST: f64 = 10_000.0;

/// The copies in a line, around its middle.
const IN_LINE: &str = "(copy - (copies + 1) / 2)";

/// Where the copies are, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Arrangement {
    Ring {
        radius: f64,
    },
    Row {
        spacing: f64,
    },
    Column {
        spacing: f64,
    },
    Grid {
        columns: u16,
        across: f64,
        down: f64,
    },
}

/// One of them, without its numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Ring,
    Row,
    Column,
    Grid,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Ring, Kind::Row, Kind::Column, Kind::Grid];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Ring => "Ring",
            Kind::Row => "Row",
            Kind::Column => "Column",
            Kind::Grid => "Grid",
        }
    }

    /// This one for `count` copies, each drawn as large as `drawn`, so that they fit a window of `size` if they can.
    pub fn fitting(self, count: usize, drawn: Vec2, size: WindowSize) -> Arrangement {
        let window = Vec2::new(size.width(), size.height());
        match self {
            Kind::Ring => {
                let shorter = window.min_elem();
                let fits = (shorter - drawn.max_elem()) / 2.0;
                let radius = fits.max(shorter * SMALLEST_RING).floor();
                Arrangement::Ring {
                    radius: radius.into(),
                }
            }
            Kind::Row => Arrangement::Row {
                spacing: apart(count, drawn.x, window.x),
            },
            Kind::Column => Arrangement::Column {
                spacing: apart(count, drawn.y, window.y),
            },
            Kind::Grid => {
                let columns = columns_that_fit(count, drawn, window);
                Arrangement::Grid {
                    // WHY: there are at most MOST_COPIES copies, so at most as many columns.
                    columns: u16::try_from(columns).unwrap_or(u16::MAX),
                    across: apart(columns, drawn.x, window.x),
                    down: apart(count.div_ceil(columns), drawn.y, window.y),
                }
            }
        }
    }
}

/// From the middle of one of `count` copies in a line to the next, each `drawn` long, in a window `window` long.
fn apart(count: usize, drawn: f32, window: f32) -> f64 {
    let wanted = (drawn * APART).max(APART_AT_LEAST);
    let gaps = count.saturating_sub(1).max(1) as f32;
    let fits = (window - drawn) / gaps;
    wanted.min(fits).max(1.0).floor().into()
}

/// The number of columns that leaves `count` copies the most room.
fn columns_that_fit(count: usize, drawn: Vec2, window: Vec2) -> usize {
    let drawn = drawn.max(Vec2::splat(1.0));
    let room = |columns: usize| {
        let rows = count.div_ceil(columns);
        (window.x / columns as f32 / drawn.x).min(window.y / rows as f32 / drawn.y)
    };
    let columns = 1..=count.max(1);
    // WHY: of several with as much room `min_by` takes the first, the one with the fewest columns.
    let best = columns.min_by(|&one, &other| room(other).total_cmp(&room(one)));
    best.unwrap_or(1)
}

impl Arrangement {
    pub fn kind(self) -> Kind {
        match self {
            Arrangement::Ring { .. } => Kind::Ring,
            Arrangement::Row { .. } => Kind::Row,
            Arrangement::Column { .. } => Kind::Column,
            Arrangement::Grid { .. } => Kind::Grid,
        }
    }

    /// The formulas of `OffsetX` and `OffsetY`, `around` being the name of the line that says how far around a copy is.
    pub fn offsets(self, around: &str) -> [Option<String>; 2] {
        let times = |number: f64, rest: String| Some(format!("{number} * {rest}"));
        match self {
            Arrangement::Ring { radius } => [
                times(radius, across_the_ring(around)),
                // WHY: with the minus written out, 0 gives "-0", which reads back as 0.
                Some(format!("-{radius} * {}", down_the_ring(around))),
            ],
            Arrangement::Row { spacing } => [times(spacing, IN_LINE.to_owned()), None],
            Arrangement::Column { spacing } => [None, times(spacing, IN_LINE.to_owned())],
            Arrangement::Grid {
                columns,
                across,
                down,
            } => [
                times(across, across_the_grid(columns)),
                times(down, down_the_grid(columns)),
            ],
        }
    }

    /// Where its formulas put each of `count` copies, across and down.
    pub fn places(self, count: usize) -> Vec<[f64; 2]> {
        let in_line = |copy: usize, count: usize| copy as f64 - (count as f64 - 1.0) / 2.0;
        let place = |copy: usize| match self {
            Arrangement::Ring { radius } => {
                let angle = copy as f64 / count as f64 * std::f64::consts::TAU;
                [radius * angle.sin(), -radius * angle.cos()]
            }
            Arrangement::Row { spacing } => [spacing * in_line(copy, count), 0.0],
            Arrangement::Column { spacing } => [0.0, spacing * in_line(copy, count)],
            Arrangement::Grid {
                columns,
                across,
                down,
            } => {
                let columns = usize::from(columns);
                let rows = count.div_ceil(columns);
                [
                    across * in_line(copy % columns, columns),
                    down * in_line(copy / columns, rows),
                ]
            }
        };
        (0..count).map(place).collect()
    }

    /// What the formulas `offsets` give, if they are as [`Arrangement::offsets`] makes them, also with other numbers.
    pub fn read(offsets: [Option<&str>; 2], around: Option<&str>) -> Option<Arrangement> {
        let (x, y) = match offsets.map(|formula| formula.map(scaled)) {
            [None, None] => return None,
            [Some(x), None] => {
                let (spacing, rest) = x?;
                return (rest == IN_LINE).then_some(Arrangement::Row { spacing });
            }
            [None, Some(y)] => {
                let (spacing, rest) = y?;
                return (rest == IN_LINE).then_some(Arrangement::Column { spacing });
            }
            [Some(x), Some(y)] => (x?, y?),
        };
        let is_ring = around.is_some_and(|around| {
            let is_round = x.0 >= 0.0 && x.0 == -y.0;
            is_round && x.1 == across_the_ring(around) && y.1 == down_the_ring(around)
        });
        if is_ring {
            return Some(Arrangement::Ring { radius: x.0 });
        }
        let columns = x.1.strip_prefix("((copy - 1) % ")?.split_once(' ')?.0;
        let columns: u16 = columns.parse().ok().filter(|&columns| columns > 0)?;
        let is_grid = x.1 == across_the_grid(columns) && y.1 == down_the_grid(columns);
        is_grid.then_some(Arrangement::Grid {
            columns,
            across: x.0,
            down: y.0,
        })
    }

    /// Its numbers, to change: each with its name, what its box takes and whether it is in pixels.
    pub fn numbers(&mut self) -> Vec<Setting<'_>> {
        fn pixels<'a>(name: &'static str, value: &'a mut f64) -> Setting<'a> {
            Setting {
                name,
                value: Value::Pixels(value),
            }
        }
        match self {
            Arrangement::Ring { radius } => vec![pixels("Radius", radius)],
            Arrangement::Row { spacing } | Arrangement::Column { spacing } => {
                vec![pixels("Spacing", spacing)]
            }
            Arrangement::Grid {
                columns,
                across,
                down,
            } => vec![
                Setting {
                    name: "Columns",
                    value: Value::Count(columns),
                },
                pixels("Spacing across", across),
                pixels("Spacing down", down),
            ],
        }
    }
}

/// One number of an [`Arrangement`].
pub struct Setting<'a> {
    pub name: &'static str,
    value: Value<'a>,
}

enum Value<'a> {
    Pixels(&'a mut f64),
    Count(&'a mut u16),
}

impl Setting<'_> {
    pub fn get(&self) -> f64 {
        match &self.value {
            Value::Pixels(value) => **value,
            Value::Count(value) => f64::from(**value),
        }
    }

    /// `value` is one that [`Setting::takes`].
    pub fn set(&mut self, value: f64) {
        match &mut self.value {
            Value::Pixels(old) => **old = value,
            // WHY: its box takes only whole numbers from 1 to MOST_COPIES.
            Value::Count(old) => **old = value as u16,
        }
    }

    pub fn is_in_pixels(&self) -> bool {
        matches!(self.value, Value::Pixels(_))
    }

    pub fn takes(&self) -> Numbers {
        let range: RangeInclusive<f64> = match self.value {
            Value::Pixels(_) => 0.0..=FARTHEST,
            Value::Count(_) => 1.0..=f64::from(MOST_COPIES),
        };
        Numbers {
            whole: !self.is_in_pixels(),
            ..Numbers::within(range)
        }
    }
}

fn across_the_ring(around: &str) -> String {
    format!("sin({around} * 2 * pi)")
}

fn down_the_ring(around: &str) -> String {
    format!("cos({around} * 2 * pi)")
}

fn across_the_grid(columns: u16) -> String {
    let middle = f64::from(columns - 1) / 2.0;
    format!("((copy - 1) % {columns} - {middle})")
}

fn down_the_grid(columns: u16) -> String {
    format!("(floor((copy - 1) / {columns}) - (ceiling(copies / {columns}) - 1) / 2)")
}

/// The number a formula starts with, and what it is multiplied by.
fn scaled(formula: &str) -> Option<(f64, &str)> {
    let (number, rest) = formula.split_once('*')?;
    let number: f64 = number.trim().parse().ok()?;
    number.is_finite().then_some((number, rest.trim()))
}

#[cfg(test)]
mod tests {
    use eframe::egui::vec2;

    use super::*;

    fn window(width: f32, height: f32) -> WindowSize {
        WindowSize::new(width, height).unwrap()
    }

    fn read(arrangement: Arrangement) -> Option<Arrangement> {
        let [x, y] = arrangement.offsets("Around");
        Arrangement::read([x.as_deref(), y.as_deref()], Some("Around"))
    }

    #[test]
    fn each_is_read_back_from_its_formulas_with_its_numbers() {
        for arrangement in [
            Arrangement::Ring { radius: 120.0 },
            Arrangement::Ring { radius: 0.0 },
            Arrangement::Row { spacing: 12.5 },
            Arrangement::Column { spacing: 40.0 },
            Arrangement::Grid {
                columns: 6,
                across: 40.0,
                down: 20.25,
            },
            Arrangement::Grid {
                columns: 1,
                across: 0.0,
                down: 3.0,
            },
        ] {
            assert_eq!(read(arrangement), Some(arrangement));
        }
    }

    #[test]
    fn formulas_of_the_users_are_not_read_as_one() {
        let ring = |x, y| Arrangement::read([Some(x), Some(y)], Some("Around"));
        let (x, y) = ("80 * sin(Around * 2 * pi)", "-80 * cos(Around * 2 * pi)");
        assert_eq!(ring(x, y), Some(Arrangement::Ring { radius: 80.0 }));
        assert_eq!(ring(x, "-60 * cos(Around * 2 * pi)"), None, "an oval");
        assert_eq!(ring("80 * sin(Part * 2 * pi)", y), None);
        assert_eq!(ring("40 * ((copy - 1) % 6 - 2)", y), None);
        assert_eq!(ring("40 * ((copy - 1) % 0 - 2.5)", y), None);
        let row = |x| Arrangement::read([Some(x), None], None);
        assert_eq!(row("Axis1 * 40"), None);
        assert_eq!(row("40 * copy"), None);
        assert_eq!(Arrangement::read([None, None], None), None);
    }

    #[test]
    fn it_starts_so_that_the_copies_fit_the_window() {
        let (capsule, size) = (vec2(60.0, 20.0), window(300.0, 300.0));
        let fitting = |kind: Kind, count| kind.fitting(count, capsule, size);
        let ring = Arrangement::Ring { radius: 120.0 };
        assert_eq!(fitting(Kind::Ring, 24), ring);
        let row = |spacing| Arrangement::Row { spacing };
        assert_eq!(fitting(Kind::Row, 3), row(75.0), "a little apart");
        assert_eq!(fitting(Kind::Row, 24), row(10.0), "as far as they fit");
        let column = Arrangement::Column { spacing: 12.0 };
        assert_eq!(fitting(Kind::Column, 24), column);
        let grid = Arrangement::Grid {
            columns: 3,
            across: 75.0,
            down: 25.0,
        };
        assert_eq!(fitting(Kind::Grid, 24), grid);
    }

    #[test]
    fn one_copy_and_an_engram_without_a_height_get_room_too() {
        let line = vec2(60.0, 0.0);
        for kind in Kind::ALL {
            for count in [1, 2, 100] {
                let mut arrangement = kind.fitting(count, line, window(300.0, 200.0));
                assert_eq!(read(arrangement), Some(arrangement));
                for number in arrangement.numbers() {
                    assert!(number.get() >= 1.0, "{kind:?} of {count}: {}", number.name);
                }
            }
        }
    }
}
