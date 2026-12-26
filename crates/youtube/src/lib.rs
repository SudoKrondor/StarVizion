//! YouTube live chat as a StarVizion data source (D31): the latest chat line, Super Chat and
//! membership event of the pilot's own live stream, as text and number fields a Vizlet can show.
//!
//! [`ChatConnection::start`] reads the chat on a thread of its own, never the render thread. It
//! finds the stream's live chat with one REST call (`videos.list`), then keeps one gRPC stream
//! open (`liveChatMessages.streamList`), which YouTube pushes messages down as they are posted. A
//! dropped stream is reopened from where it left off, so nothing is shown twice.
//!
//! [`ChatFeed`] keeps what the connection reported, as the fields Input sources shows. Nothing
//! above this crate knows that gRPC or tokio do the reading. StarVizion only reads the chat: it
//! never posts to it.

#![forbid(unsafe_code)]

mod connection;
mod description;
mod feed;
mod message;
mod stream;
mod video_id;

pub use connection::{ChatConnection, ChatError, ChatEvent, ChatStatus, EndReason, Settings};
pub use description::{ID, description};
pub use feed::{
    AGE_LIMIT, ChatFeed, EventKind, Field, FieldValue, HISTORY_LINES, MOST_HISTORY_LINES,
    SHOWING_SECONDS,
};
pub use message::{ChatMessage, Membership, MembershipKind, SuperChat};
pub use video_id::video_id;

/// The client generated from `proto/stream_list.proto`.
// WHY: generated code: the proto has wrapper types for its enums that nothing constructs. `allow`, not `expect`,
// because Rust 1.95 (our MSRV, which CI uses) does not warn about them here, so an `expect` would be unfulfilled.
#[allow(dead_code)]
mod proto {
    tonic::include_proto!("youtube.api.v3");
}
