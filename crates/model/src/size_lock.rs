//! The lock between the Width and the Height of an Engram, which keeps their proportion (Refactor 23f,
//! D87). What keeps to it is in the app, which can work formulas out; this is only what is saved.

use serde::{Deserialize, Serialize};

/// One of the two sizes a lock joins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Size {
    Width,
    Height,
}

/// A lock that is on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SizeLock {
    /// The Width and the Height whose proportion is kept, neither of them 0. `None` if one was 0 when
    /// it was locked: then there is none to keep, and each size changes alone.
    pub(crate) proportion: Option<[f64; 2]>,
    /// The size that follows the other's formula. Its own formula is that one in proportion, and never
    /// reads the other size, so a Synapse that drives one leaves the other alone.
    pub(crate) follower: Option<Size>,
}

impl Size {
    pub const BOTH: [Size; 2] = [Size::Width, Size::Height];

    /// The size whose setting is called `name`.
    pub fn named(name: &str) -> Option<Size> {
        Size::BOTH.into_iter().find(|size| size.name() == name)
    }

    /// Its setting, as formulas name it.
    pub fn name(self) -> &'static str {
        match self {
            Size::Width => "Width",
            Size::Height => "Height",
        }
    }

    pub fn other(self) -> Size {
        match self {
            Size::Width => Size::Height,
            Size::Height => Size::Width,
        }
    }
}

impl SizeLock {
    /// A lock on a Width and a Height of `sizes`.
    pub(crate) fn new(sizes: [f64; 2]) -> SizeLock {
        SizeLock {
            proportion: Some(sizes).filter(|sizes| is_proportion(*sizes)),
            follower: None,
        }
    }

    /// The size that follows the other's formula.
    pub fn follower(&self) -> Option<Size> {
        self.follower
    }

    /// The Width and the Height whose proportion is kept.
    pub fn proportion(&self) -> Option<[f64; 2]> {
        self.proportion
    }

    /// `size` and the other one, in the proportion that is kept.
    pub fn size_and_other(&self, size: Size) -> Option<(f64, f64)> {
        let [width, height] = self.proportion?;
        Some(match size {
            Size::Width => (width, height),
            Size::Height => (height, width),
        })
    }

    /// Whether it can be on an Engram: its proportion is one, and nothing follows without one.
    pub(crate) fn is_whole(&self) -> bool {
        match self.proportion {
            Some(sizes) => is_proportion(sizes),
            None => self.follower.is_none(),
        }
    }
}

fn is_proportion(sizes: [f64; 2]) -> bool {
    sizes.iter().all(|size| size.is_finite() && *size != 0.0)
}
