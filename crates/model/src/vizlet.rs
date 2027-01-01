//! A Vizlet: one window showing drawings on top of each other, with its window settings and the graph that
//! gives them (`docs/holoframes-and-persistence.md`, Vizlet Persistence; `docs/ui-layout.md`,
//! Vizlet Window Panel and Mode-Based Visibility).

use std::fmt;
use std::ops::RangeInclusive;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::{Graph, Rgba, VizletId};

/// One Vizlet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vizlet {
    pub(crate) id: VizletId,
    pub name: String,
    pub tags: Vec<String>,
    /// The attribution name from the global settings when the Vizlet was made; may be empty.
    pub author: String,
    /// When the Vizlet was made, in UTC to the second: stored as `2026-12-04T23:24:00Z` (D28).
    pub(crate) created: Timestamp,
    pub window: WindowSettings,
    pub visibility: ModeVisibility,
    pub graph: Graph,
}

/// The Vizlet's window (D18; `docs/ui-layout.md`, Vizlet Window Panel). Sizes and positions are
/// in egui points: screen pixels at 100% display scaling.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowSettings {
    pub size: WindowSize,
    pub position: WindowPosition,
    pub always_on_top: bool,
    /// The mouse passes through to the game.
    pub click_through: bool,
    /// The window cannot be moved.
    pub locked: bool,
    /// Shown as an overlay.
    pub overlay: bool,
    /// Shown as a capture window, for Desktop+ and OBS.
    pub capture_window: bool,
    pub capture_background: CaptureBackground,
    /// The window opens by itself when StarVizion starts, as well as when it was on at the last
    /// quit (D49).
    pub open_at_start: bool,
    /// A thin line around the window's edge, over everything in it (D90).
    pub outline: bool,
    pub transition: Transition,
}

/// How the Vizlet goes when it is hidden, and comes back when it is shown again (D113). Its sounds fade over the
/// same time.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub kind: TransitionKind,
    /// How long it takes each way, within [`Transition::SECONDS`]. Nothing with [`TransitionKind::None`], which
    /// keeps it for the next kind that is chosen.
    pub seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKind {
    /// It is gone at once.
    None,
    Fade,
    /// It slides out at the left side of its window, and comes in there again.
    Left,
    Right,
    Top,
    Bottom,
}

impl Transition {
    /// How long one can take.
    pub const SECONDS: RangeInclusive<f64> = 0.1..=5.0;
}

/// A new Vizlet's: a short fade.
impl Default for Transition {
    fn default() -> Transition {
        Transition {
            kind: TransitionKind::Fade,
            seconds: 0.3,
        }
    }
}

/// A window's size. Set in the editor only: Vizlet windows have no resize handles.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "StoredWindowSize")]
pub struct WindowSize {
    width: f32,
    height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct WindowPosition {
    pub x: f32,
    pub y: f32,
}

/// A capture window's background.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureBackground {
    /// For Desktop+, which keeps transparency.
    Transparent,
    /// For keying in OBS; black by default.
    Solid(Rgba),
}

/// When the Vizlet shows, by game mode. While it is in HoloFrames that show and hide by game mode, one of them has
/// to say "show" too (`docs/holoframes-and-persistence.md`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModeVisibility {
    #[default]
    Always,
    VisibleIn(Vec<GameModeId>),
    HiddenIn(Vec<GameModeId>),
}

/// A game mode, exactly as the provider that detects it names it. StarVizion itself knows no game
/// (D7, D29).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GameModeId(pub String);

impl Vizlet {
    /// A new Vizlet with an empty graph, made now by the computer's clock (D29).
    pub fn new(name: &str, author: &str, window: WindowSettings) -> Vizlet {
        let now = Timestamp::now();
        Vizlet {
            id: VizletId::generate(),
            name: name.to_owned(),
            tags: Vec::new(),
            author: author.to_owned(),
            created: Timestamp::from_second(now.as_second())
                .expect("a time already on the clock, cut to the second, is in range"),
            window,
            visibility: ModeVisibility::Always,
            graph: Graph::default(),
        }
    }

    pub fn id(&self) -> VizletId {
        self.id
    }

    pub fn created(&self) -> Timestamp {
        self.created
    }
}

impl WindowSize {
    /// The most a side is given in the editor, in points: far more than any desk of monitors.
    pub const LARGEST: f32 = 16_384.0;

    /// # Errors
    ///
    /// Both sides must be finite and greater than zero.
    pub fn new(width: f32, height: f32) -> Result<WindowSize, WindowSizeError> {
        let valid = |side: f32| side.is_finite() && side > 0.0;
        if !valid(width) || !valid(height) {
            return Err(WindowSizeError { width, height });
        }
        Ok(WindowSize { width, height })
    }

    pub fn width(&self) -> f32 {
        self.width
    }

    pub fn height(&self) -> f32 {
        self.height
    }
}

/// A window size as a file holds it, checked by [`WindowSize::new`] on load.
#[derive(Deserialize)]
struct StoredWindowSize {
    width: f32,
    height: f32,
}

impl TryFrom<StoredWindowSize> for WindowSize {
    type Error = WindowSizeError;

    fn try_from(stored: StoredWindowSize) -> Result<WindowSize, WindowSizeError> {
        WindowSize::new(stored.width, stored.height)
    }
}

/// A window size that is zero, negative or not a number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowSizeError {
    width: f32,
    height: f32,
}

impl fmt::Display for WindowSizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a Vizlet window cannot be {} × {}: both sides must be greater than zero",
            self.width, self.height
        )
    }
}

impl std::error::Error for WindowSizeError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn window() -> WindowSettings {
        WindowSettings {
            size: WindowSize::new(300.0, 100.0).unwrap(),
            position: WindowPosition::default(),
            always_on_top: true,
            click_through: false,
            locked: false,
            overlay: true,
            capture_window: false,
            capture_background: CaptureBackground::Solid(Rgba::BLACK),
            open_at_start: false,
            outline: false,
            transition: Transition::default(),
        }
    }

    #[test]
    fn the_created_date_is_a_whole_second_written_as_iso_8601_utc() {
        let created = Vizlet::new("Stick", "Krondor", window())
            .created()
            .to_string();
        assert_eq!(created.len(), "2026-12-04T23:24:00Z".len(), "{created}");
        assert!(created.ends_with('Z'), "{created}");
    }

    #[test]
    fn a_window_needs_both_sides_greater_than_zero() {
        assert!(WindowSize::new(300.0, 100.0).is_ok());
        for (width, height) in [(0.0, 100.0), (300.0, -1.0), (f32::NAN, 100.0)] {
            assert!(
                WindowSize::new(width, height).is_err(),
                "{width} × {height}"
            );
        }
    }
}
