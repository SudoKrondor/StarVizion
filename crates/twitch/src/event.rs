//! What happens on a Twitch channel, as StarVizion shows it.

/// One event of the channel.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// An ordinary chat line.
    Chat {
        author: String,
        text: String,
    },
    Cheer(Cheer),
    Subscription(Subscription),
    /// Someone began to follow the channel.
    Follow {
        author: String,
    },
    Raid(Raid),
}

/// A chat line with bits.
#[derive(Debug, Clone, PartialEq)]
pub struct Cheer {
    pub author: String,
    /// What the viewer wrote; empty for bits alone.
    pub message: String,
    pub bits: u32,
}

/// A new subscription, one renewed, or some given to others.
#[derive(Debug, Clone, PartialEq)]
pub struct Subscription {
    /// Who subscribed, or who gave them.
    pub author: String,
    pub kind: SubscriptionKind,
    /// `None` when Twitch does not say.
    pub tier: Option<Tier>,
    /// How many months in all; 0 for gifts, and when Twitch does not say.
    pub months: u32,
    /// How many were given to others at once; 0 unless they are gifts.
    pub gifts: u32,
    /// What the subscriber wrote; empty if nothing.
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubscriptionKind {
    New,
    Renewed,
    /// Given to others in the chat. Fifty at once are one event, not fifty.
    Gifted,
}

impl SubscriptionKind {
    /// How the field shows it.
    pub fn label(self) -> &'static str {
        match self {
            SubscriptionKind::New => "new",
            SubscriptionKind::Renewed => "renewed",
            SubscriptionKind::Gifted => "gifted",
        }
    }
}

/// What a subscription costs, in Twitch's own words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    /// Part of the viewer's Amazon Prime.
    Prime,
    One,
    Two,
    Three,
}

impl Tier {
    /// How the field shows it.
    pub fn label(self) -> &'static str {
        match self {
            Tier::Prime => "Prime",
            Tier::One => "Tier 1",
            Tier::Two => "Tier 2",
            Tier::Three => "Tier 3",
        }
    }
}

/// Another channel sending its viewers over.
#[derive(Debug, Clone, PartialEq)]
pub struct Raid {
    /// The channel they come from.
    pub author: String,
    pub viewers: u32,
}
