//! What the streaming plugins built into StarVizion share, YouTube and Twitch: [`ChatLines`] keeps the chat,
//! [`Turns`] gives each paid or special event its time on the screen (D94), [`Seen`] keeps a message from showing twice, [`Feed`] is how the app reads both,
//! and [`items`] describes what every kind of event has, in the same words.
//!
//! Nothing here knows a platform. A plugin made by others does not use it: it describes itself with
//! `starvizion-provider-api` alone.

#![forbid(unsafe_code)]

mod chat_lines;
mod feed;
pub mod items;
mod seen;
mod turns;

pub use chat_lines::ChatLines;
pub use feed::{
    AGE_LIMIT, Feed, FieldValue, HISTORY_LINES, MOST_HISTORY_LINES, SHOWING_SECONDS, Shown,
};
pub use seen::Seen;
pub use turns::{Turn, Turns};
