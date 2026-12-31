//! Twitch as a StarVizion data source: the chat, cheers, subscriptions, follows and raids of the streamer's own
//! channel, as fields a Vizlet can show.
//!
//! [`ChatConnection`] runs on a thread of its own and hands over [`ChatEvent`]s; [`ChatFeed`] keeps them as the items
//! of the plugin's node, which [`description`] lists. The streamer allows it once, in their browser (D111), and it
//! only reads: it never posts to the chat and changes nothing on the channel.

#![forbid(unsafe_code)]

mod api;
mod connection;
mod description;
mod event;
mod feed;
mod message;
mod stream;

pub use connection::{ChatConnection, ChatError, ChatEvent, ChatStatus, SignIn, revoke};
pub use description::{ID, description};
pub use event::{Cheer, Event, Raid, Subscription, SubscriptionKind, Tier};
pub use feed::{ChatFeed, EventKind};
