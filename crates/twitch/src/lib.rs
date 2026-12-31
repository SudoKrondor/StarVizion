//! Twitch as a StarVizion data source: the chat, cheers, subscriptions, follows and raids of the streamer's own
//! channel, as fields a Vizlet can show.
//!
//! [`ChatFeed`] keeps what came in, as the items of the plugin's node, which [`description`] lists. Until
//! Refactor slice 32b connects it to Twitch, only made-up events come in. StarVizion only reads: it never posts
//! to the chat and changes nothing on the channel.

#![forbid(unsafe_code)]

mod description;
mod event;
mod feed;

pub use description::{ID, description};
pub use event::{Cheer, Event, Raid, Subscription, SubscriptionKind, Tier};
pub use feed::{ChatFeed, EventKind};
