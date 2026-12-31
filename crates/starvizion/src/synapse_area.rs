//! The part of its Vizlet that a Synapse draws in (D108): how large it is and where, worked out from what is set on
//! the Synapse and what its formulas gave.
//!
//! It is always wholly inside the Vizlet (Krondor, 2026-12-30), so what is set may be more than what is drawn: it
//! counts again once the Vizlet is larger. Plain data, tested without a window.

use eframe::egui::{Rect, pos2};
use starvizion_model::{Anchor, Area, Length, Synapse, Units, WindowSize};
use starvizion_render::Cut;
use starvizion_starcalc::{SynapseArea, VizletSize};

use crate::placement::{Moved, pixels_per_unit};
use crate::synapse_rows;

/// The least a Synapse is each way, in logical pixels.
const SMALLEST: f64 = 1.0;

/// Where a Synapse draws in its Vizlet, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedArea {
    pub size: VizletSize,
    /// Where its middle is, from the Vizlet's to the right and down.
    pub centre: [f64; 2],
    /// How large that Vizlet is.
    pub vizlet: VizletSize,
}

impl PlacedArea {
    /// All of a Vizlet of `size`.
    pub fn whole(size: VizletSize) -> PlacedArea {
        PlacedArea {
            size,
            centre: [0.0, 0.0],
            vizlet: size,
        }
    }

    /// Whether it is all of the Vizlet.
    pub fn is_whole(&self) -> bool {
        self.size == self.vizlet
    }

    /// `area` in a Vizlet of size `vizlet`, with the `numbers` its formulas gave for its width, height, X and Y in
    /// place of its own. The size goes first; then it is moved in as far as it has to.
    pub fn of(area: &Area, numbers: [Option<f64>; 4], vizlet: VizletSize) -> PlacedArea {
        let [width, height, x, y] = numbers;
        let anchor = area.anchor;
        let (width, across) = along(
            (area.width, width),
            (area.x, x),
            f64::from(anchor.x),
            vizlet.width,
        );
        let (height, down) = along(
            (area.height, height),
            (area.y, y),
            f64::from(anchor.y),
            vizlet.height,
        );
        PlacedArea {
            size: VizletSize { width, height },
            centre: [across, down],
            vizlet,
        }
    }

    /// What formulas read of it, `anchor` being the point its X and Y are of.
    pub fn read(&self, anchor: Anchor) -> SynapseArea {
        let VizletSize { width, height } = self.size;
        SynapseArea {
            width,
            height,
            x: self.centre[0] + f64::from(anchor.x) * width / 2.0,
            y: self.centre[1] + f64::from(anchor.y) * height / 2.0,
        }
    }

    /// Its edges, measured from the middle of the Vizlet.
    pub fn cut(&self) -> Cut {
        let [x, y] = self.centre;
        let (across, down) = (self.size.width / 2.0, self.size.height / 2.0);
        let at = |x: f64, y: f64| pos2(x as f32, y as f32);
        Cut::rect(Rect::from_min_max(
            at(x - across, y - down),
            at(x + across, y + down),
        ))
    }

    /// Where it is in the Vizlet's window, in its points.
    pub fn in_window(&self) -> Rect {
        let middle = pos2(self.vizlet.width as f32, self.vizlet.height as f32) / 2.0;
        self.cut().bounds().translate(middle.to_vec2())
    }

    /// What it does to a picture around its middle: only puts it there.
    pub fn moves(&self) -> Moved {
        Moved {
            centre: self.centre,
            ..Moved::NOT
        }
    }
}

/// How large a Synapse is, and its Vizlet: what the copies for its buttons are placed in (D101).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizes {
    pub synapse: WindowSize,
    pub vizlet: WindowSize,
}

impl Sizes {
    /// Of `synapse` in a Vizlet of size `vizlet`: as it was `drawn` last, or by the numbers set on it.
    pub fn of(synapse: &Synapse, vizlet: WindowSize, drawn: Option<PlacedArea>) -> Sizes {
        let size = synapse_rows::vizlet_size(vizlet);
        // WHY: the preview may be of another size than the Vizlet's.
        let drawn = drawn.filter(|drawn| drawn.vizlet == size);
        let placed = drawn.unwrap_or_else(|| PlacedArea::of(&synapse.area, [None; 4], size));
        let VizletSize { width, height } = placed.size;
        Sizes {
            synapse: WindowSize::new(width as f32, height as f32).unwrap_or(vizlet),
            vizlet,
        }
    }
}

impl From<WindowSize> for Sizes {
    /// Of a Synapse that is all of its Vizlet.
    fn from(vizlet: WindowSize) -> Sizes {
        Sizes {
            synapse: vizlet,
            vizlet,
        }
    }
}

/// How long the Synapse is one way and where its middle is, in a Vizlet `whole` long that way. Each number comes with
/// what its formula gave; `anchor` is −1 to 1 along the Synapse.
fn along(
    size: (Length, Option<f64>),
    place: (Length, Option<f64>),
    anchor: f64,
    whole: f64,
) -> (f64, f64) {
    let number = |(length, driven): (Length, Option<f64>)| driven.unwrap_or(length.value);
    // WHY: 100 % of a size is the whole length, and of a place the half from the middle to the edge.
    let unit = match size.0.units {
        Units::Fit => whole,
        Units::Pixels => 1.0,
    };
    let long = (number(size) * unit).clamp(SMALLEST.min(whole), whole);
    let point = number(place) * pixels_per_unit(place.0.units, whole);
    let free = (whole - long) / 2.0;
    (long, (point - anchor * long / 2.0).clamp(-free, free))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIZLET: VizletSize = VizletSize {
        width: 600.0,
        height: 300.0,
    };
    const NO_FORMULA: [Option<f64>; 4] = [None; 4];

    fn pixels(value: f64) -> Length {
        Length {
            value,
            units: Units::Pixels,
        }
    }

    fn fit(value: f64) -> Length {
        Length {
            value,
            units: Units::Fit,
        }
    }

    /// 200 by 100 pixels.
    fn small(x: Length, y: Length, anchor: Anchor) -> Area {
        Area {
            width: pixels(200.0),
            height: pixels(100.0),
            x,
            y,
            anchor,
        }
    }

    fn anchors() -> impl Iterator<Item = Anchor> {
        (-1..=1).flat_map(|y| (-1..=1).map(move |x| Anchor { x, y }))
    }

    fn is_inside(placed: PlacedArea, vizlet: VizletSize) -> bool {
        let across = placed.centre[0].abs() + placed.size.width / 2.0;
        let down = placed.centre[1].abs() + placed.size.height / 2.0;
        across <= vizlet.width / 2.0 + 1e-9 && down <= vizlet.height / 2.0 + 1e-9
    }

    #[test]
    fn a_new_synapse_is_the_whole_vizlet() {
        let placed = PlacedArea::of(&Area::default(), NO_FORMULA, VIZLET);
        assert_eq!(placed, PlacedArea::whole(VIZLET));
        assert_eq!(placed.read(Anchor::default()), SynapseArea::whole(VIZLET));
    }

    #[test]
    fn minus_100_percent_with_the_anchor_at_the_top_left_is_the_top_left_corner() {
        let corner = small(fit(-1.0), fit(-1.0), Anchor { x: -1, y: -1 });
        let placed = PlacedArea::of(&corner, NO_FORMULA, VIZLET);
        let expected = Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 100.0));
        assert_eq!(placed.in_window(), expected);
        assert_eq!(placed.read(corner.anchor).x, -300.0);
    }

    #[test]
    fn whatever_is_set_it_is_wholly_inside_the_vizlet() {
        let numbers = [-1e9, -700.0, -1.0, 0.0, 0.3, 1.0, 450.0, 1e9];
        for anchor in anchors() {
            for x in numbers {
                for units in [pixels, fit] {
                    let mut area = small(units(x), units(-x), anchor);
                    assert!(is_inside(PlacedArea::of(&area, NO_FORMULA, VIZLET), VIZLET));
                    (area.width, area.height) = (units(x), units(x));
                    let placed = PlacedArea::of(&area, [None, None, Some(x), None], VIZLET);
                    assert!(is_inside(placed, VIZLET), "{area:?}");
                    assert!(placed.size.width >= 1.0 && placed.size.height >= 1.0);
                }
            }
        }
    }

    #[test]
    fn the_anchor_stays_in_place_as_the_size_changes_until_an_edge_is_reached() {
        for anchor in anchors() {
            let area = small(pixels(40.0), pixels(-20.0), anchor);
            for width in [10.0, 120.0, 260.0] {
                let placed = PlacedArea::of(&area, [Some(width), Some(60.0), None, None], VIZLET);
                let read = placed.read(anchor);
                assert_eq!((read.width, read.x, read.y), (width, 40.0, -20.0));
            }
            let placed = PlacedArea::of(&area, [Some(590.0), None, None, None], VIZLET);
            assert!(placed.centre[0].abs() <= 5.0, "moved in from the edge");
        }
    }

    #[test]
    fn a_smaller_vizlet_shrinks_it_and_a_larger_one_gives_the_size_set_back() {
        let area = small(pixels(200.0), pixels(0.0), Anchor::default());
        let low = VizletSize {
            width: 120.0,
            height: 60.0,
        };
        assert_eq!(
            PlacedArea::of(&area, NO_FORMULA, low),
            PlacedArea::whole(low)
        );
        let again = PlacedArea::of(&area, NO_FORMULA, VIZLET);
        assert_eq!((again.size.width, again.centre), (200.0, [200.0, 0.0]));
    }
}
