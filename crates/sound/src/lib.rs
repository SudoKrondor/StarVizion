//! Reads sound files and plays them, several at once (D105). It knows nothing of Vizlets, Engrams or
//! where files are kept: it is given the bytes of a file and told to play.
//!
//! Only a file that was read to its end without trouble becomes a [`Sound`], and only a [`Sound`] can be
//! played, so nothing empty or damaged ever reaches the speakers.

mod sound;
mod speaker;

pub use sound::{Sound, SoundError};
pub use speaker::{Playback, Speaker};
