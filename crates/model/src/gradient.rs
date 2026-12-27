//! The gradient a [`Glia`](crate::Glia) lays over its drawings (D70, D88): a start, an end and any
//! number of stops between, in a line at an angle or from the middle out.

use serde::{Deserialize, Serialize};

use crate::Rgba;

/// A gradient over each drawing. At an amount of 0 there is none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gradient {
    /// From the drawing's own colour (0) to the whole gradient (1).
    pub amount: f64,
    pub kind: GradientKind,
    /// Which way a linear one goes, in degrees: 0 is right, 90 down. A radial one has no use for it.
    pub angle: f64,
    /// The colour at 0.
    pub start: Rgba,
    /// The colour at 1.
    pub end: Rgba,
    /// In the order they were added, so one moved past another stays the stop it was.
    pub(crate) middle: Vec<GradientStop>,
}

/// One colour of a gradient and where it is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GradientStop {
    /// 0.0 (the start) to 1.0 (the end).
    pub position: f64,
    pub color: Rgba,
}

/// The way a gradient goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GradientKind {
    /// Across the drawing, at an angle.
    #[default]
    Linear,
    /// From the drawing's centre to its farther side.
    Radial,
}

/// Which stop of a gradient is meant. A middle one by its place in the order they were added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StopAt {
    Start,
    Middle(usize),
    End,
}

/// How near the start and the end a middle stop may be, as in the mockup.
const NEAREST: f64 = 0.01;

impl Gradient {
    /// The mockup's red, amber, green and blue, left to right, at no amount (D88).
    pub fn new() -> Gradient {
        let stop = |position, color| GradientStop { position, color };
        Gradient {
            amount: 0.0,
            kind: GradientKind::Linear,
            angle: 0.0,
            start: Rgba::opaque(0xFF, 0x3B, 0x3B),
            end: Rgba::opaque(0x3D, 0x9B, 0xFF),
            middle: vec![
                stop(0.3, Rgba::opaque(0xFF, 0xB3, 0x1A)),
                stop(0.65, Rgba::opaque(0x3D, 0xD6, 0x8C)),
            ],
        }
    }

    /// Every stop: the start, the end, then the middle ones in the order they were added.
    pub fn stops(&self) -> impl Iterator<Item = (StopAt, GradientStop)> {
        let stop = |position, color| GradientStop { position, color };
        let ends = [
            (StopAt::Start, stop(0.0, self.start)),
            (StopAt::End, stop(1.0, self.end)),
        ];
        let middle = self.middle.iter().enumerate();
        let middle = middle.map(|(index, stop)| (StopAt::Middle(index), *stop));
        ends.into_iter().chain(middle)
    }

    /// Every stop from the start to the end, as it is drawn.
    pub fn in_order(&self) -> Vec<GradientStop> {
        let mut stops: Vec<GradientStop> = self.stops().map(|(_, stop)| stop).collect();
        stops.sort_by(|a, b| a.position.total_cmp(&b.position));
        stops
    }

    /// Adds a stop at `position` in the colour of the stop nearest to it.
    pub fn add_stop(&mut self, position: f64) {
        let position = between_the_ends(position);
        let away = |stop: &GradientStop| (stop.position - position).abs();
        let stops = self.stops().map(|(_, stop)| stop);
        let nearest = stops.min_by(|a, b| away(a).total_cmp(&away(b)));
        let color = nearest.map_or(self.start, |stop| stop.color);
        self.middle.push(GradientStop { position, color });
    }

    /// Moves a middle stop to `position`, no further than next to the ends. The start and the end stay.
    pub fn move_stop(&mut self, stop: StopAt, position: f64) {
        if let Some(stop) = self.middle_mut(stop) {
            stop.position = between_the_ends(position);
        }
    }

    /// Takes a middle stop away. The start and the end stay.
    pub fn remove_stop(&mut self, stop: StopAt) {
        if let StopAt::Middle(index) = stop
            && index < self.middle.len()
        {
            self.middle.remove(index);
        }
    }

    /// The colour of `stop`, to be changed; `None` for a middle one that is not there.
    pub fn colour_mut(&mut self, stop: StopAt) -> Option<&mut Rgba> {
        match stop {
            StopAt::Start => Some(&mut self.start),
            StopAt::End => Some(&mut self.end),
            middle => self.middle_mut(middle).map(|stop| &mut stop.color),
        }
    }

    fn middle_mut(&mut self, stop: StopAt) -> Option<&mut GradientStop> {
        match stop {
            StopAt::Middle(index) => self.middle.get_mut(index),
            StopAt::Start | StopAt::End => None,
        }
    }
}

impl Default for Gradient {
    fn default() -> Gradient {
        Gradient::new()
    }
}

fn between_the_ends(position: f64) -> f64 {
    position.clamp(NEAREST, 1.0 - NEAREST)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(gradient: &Gradient) -> Vec<f64> {
        let stops = gradient.in_order().into_iter();
        stops.map(|stop| stop.position).collect()
    }

    #[test]
    fn a_new_stop_has_the_nearest_ones_colour_and_any_number_fit() {
        let mut gradient = Gradient::new();
        gradient.add_stop(0.35);
        gradient.add_stop(0.95);
        gradient.add_stop(-3.0);
        assert_eq!(places(&gradient), [0.0, 0.01, 0.3, 0.35, 0.65, 0.95, 1.0]);
        let colour =
            |gradient: &mut Gradient, index| *gradient.colour_mut(StopAt::Middle(index)).unwrap();
        assert_eq!(colour(&mut gradient, 2), Rgba::opaque(0xFF, 0xB3, 0x1A));
        assert_eq!(colour(&mut gradient, 3), gradient.end);
        assert_eq!(colour(&mut gradient, 4), gradient.start);
        assert_eq!(gradient.colour_mut(StopAt::Middle(5)), None);
    }

    #[test]
    fn a_stop_moved_past_another_is_still_the_same_one_and_drawn_in_its_new_place() {
        let mut gradient = Gradient::new();
        let amber = gradient.middle[0].color;
        gradient.move_stop(StopAt::Middle(0), 0.8);
        assert_eq!(places(&gradient), [0.0, 0.65, 0.8, 1.0]);
        assert_eq!(gradient.in_order()[2].color, amber);
        assert_eq!(gradient.colour_mut(StopAt::Middle(0)), Some(&mut { amber }));
        gradient.move_stop(StopAt::Middle(0), 7.0);
        assert_eq!(places(&gradient), [0.0, 0.65, 0.99, 1.0]);
    }

    #[test]
    fn the_start_and_the_end_are_neither_moved_nor_removed() {
        let mut gradient = Gradient::new();
        for end in [StopAt::Start, StopAt::End] {
            gradient.move_stop(end, 0.5);
            gradient.remove_stop(end);
        }
        assert_eq!(gradient, Gradient::new());
        gradient.remove_stop(StopAt::Middle(0));
        gradient.remove_stop(StopAt::Middle(0));
        gradient.remove_stop(StopAt::Middle(0));
        assert_eq!(places(&gradient), [0.0, 1.0]);
    }
}
