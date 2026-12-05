//! What a chat message is to StarVizion, and how one is read from what YouTube sends.

use jiff::{SignedDuration, Timestamp};

use crate::proto::LiveChatMessage;
use crate::proto::live_chat_message_snippet::DisplayedContent;
use crate::proto::live_chat_message_snippet::type_wrapper::Type;

/// One chat message StarVizion shows. Deleted messages, polls, bans and the rest are not read.
#[derive(Debug, Clone, PartialEq)]
pub enum ChatMessage {
    /// An ordinary chat line.
    Chat {
        author: String,
        text: String,
    },
    SuperChat(SuperChat),
    Membership(Membership),
}

/// A paid message: a Super Chat, or a Super Sticker, which has no comment.
#[derive(Debug, Clone, PartialEq)]
pub struct SuperChat {
    pub author: String,
    /// What the viewer wrote; empty for a Super Sticker or a Super Chat sent without a comment.
    pub comment: String,
    /// What was paid, as the viewer sees it: "$5.00", "€2.00".
    pub amount: String,
    /// YouTube's colour tier: 1 is the cheapest, and it rises with the amount. 0 if YouTube did
    /// not say.
    pub tier: u32,
}

/// A channel membership event, in YouTube's own wording.
#[derive(Debug, Clone, PartialEq)]
pub struct Membership {
    /// Who joined, reached a milestone or gifted.
    pub author: String,
    pub kind: MembershipKind,
    /// YouTube's text for it: the level joined, or the member's milestone comment, or how many
    /// memberships were gifted.
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MembershipKind {
    /// A viewer became a member, or moved up a level.
    NewMember,
    /// A member announced how many months they have been one.
    Milestone,
    /// A viewer bought memberships for others in the chat. The gifts each viewer receives are not
    /// read: one gift to fifty viewers would be fifty events.
    Gifting,
}

impl MembershipKind {
    /// How the field shows it.
    pub fn label(self) -> &'static str {
        match self {
            MembershipKind::NewMember => "new member",
            MembershipKind::Milestone => "milestone",
            MembershipKind::Gifting => "gifting",
        }
    }
}

/// The longest text kept from one message, in characters. YouTube allows 200 in a chat line; this
/// bounds whatever else arrives.
const MAX_TEXT_CHARS: usize = 500;

/// How far before connecting a message may have been posted and still be shown.
const RECENT: SignedDuration = SignedDuration::from_secs(10);

/// What one message from YouTube means here.
#[derive(Debug, PartialEq)]
pub(crate) enum Read {
    Message(ChatMessage),
    /// The live chat closed for good.
    ChatEnded,
    /// Not something StarVizion shows, or posted well before `connected_at`.
    Skipped,
}

/// Reads one message. `connected_at` is when the chat was first connected: on connecting, YouTube
/// may send the last few minutes of chat, which would show stale lines as new.
// WHY: one match over YouTube's message types; split up, the cases would be harder to compare.
pub(crate) fn read(item: &LiveChatMessage, connected_at: Timestamp) -> Read {
    let Some(snippet) = &item.snippet else {
        return Read::Skipped;
    };
    let kind = snippet.r#type();
    if kind == Type::ChatEndedEvent {
        return Read::ChatEnded;
    }
    if posted_before(snippet.published_at.as_deref(), connected_at - RECENT) {
        return Read::Skipped;
    }
    let author = author(item);
    let display = bounded(snippet.display_message.as_deref().unwrap_or(""));
    let message = match (kind, &snippet.displayed_content) {
        (Type::TextMessageEvent, _) => ChatMessage::Chat {
            author,
            text: display,
        },
        (Type::SuperChatEvent, Some(DisplayedContent::SuperChatDetails(details))) => {
            ChatMessage::SuperChat(SuperChat {
                author,
                comment: bounded(details.user_comment.as_deref().unwrap_or("")),
                amount: bounded(details.amount_display_string.as_deref().unwrap_or("")),
                tier: details.tier.unwrap_or(0),
            })
        }
        (Type::SuperStickerEvent, Some(DisplayedContent::SuperStickerDetails(details))) => {
            ChatMessage::SuperChat(SuperChat {
                author,
                comment: String::new(),
                amount: bounded(details.amount_display_string.as_deref().unwrap_or("")),
                tier: details.tier.unwrap_or(0),
            })
        }
        (Type::NewSponsorEvent, _) => membership(author, MembershipKind::NewMember, display),
        (Type::MemberMilestoneChatEvent, _) => {
            membership(author, MembershipKind::Milestone, display)
        }
        (Type::MembershipGiftingEvent, _) => membership(author, MembershipKind::Gifting, display),
        _ => return Read::Skipped,
    };
    Read::Message(message)
}

fn membership(author: String, kind: MembershipKind, message: String) -> ChatMessage {
    ChatMessage::Membership(Membership {
        author,
        kind,
        message,
    })
}

/// True only if `published_at` is a time before `cutoff`.
fn posted_before(published_at: Option<&str>, cutoff: Timestamp) -> bool {
    // WHY: a message whose time is missing or unreadable is shown, not dropped: showing a stale
    // line is a smaller fault than losing a Super Chat.
    published_at
        .and_then(|text| text.parse::<Timestamp>().ok())
        .is_some_and(|posted| posted < cutoff)
}

/// The display name without YouTube's leading `@` handle mark.
fn author(item: &LiveChatMessage) -> String {
    // WHY: the author's details come only because they are asked for; if YouTube ever leaves
    // them out, the message still shows, with an empty author.
    let name = item
        .author_details
        .as_ref()
        .and_then(|details| details.display_name.as_deref())
        .unwrap_or("");
    bounded(name.trim_start_matches('@'))
}

/// `text`, cut to [`MAX_TEXT_CHARS`] with an ellipsis if it is longer.
fn bounded(text: &str) -> String {
    match text.char_indices().nth(MAX_TEXT_CHARS) {
        None => text.to_owned(),
        Some((cut, _)) => format!("{}…", &text[..cut]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::{
        LiveChatMessageAuthorDetails, LiveChatMessageSnippet, LiveChatSuperChatDetails,
        LiveChatSuperStickerDetails,
    };

    const CONNECTED_AT: &str = "2026-12-04T20:00:00Z";

    fn connected_at() -> Timestamp {
        CONNECTED_AT.parse().unwrap()
    }

    fn message(kind: Type, display: &str, content: Option<DisplayedContent>) -> LiveChatMessage {
        LiveChatMessage {
            id: Some("message-1".to_owned()),
            snippet: Some(LiveChatMessageSnippet {
                r#type: Some(kind.into()),
                published_at: Some("2026-12-04T20:00:05.123+00:00".to_owned()),
                display_message: Some(display.to_owned()),
                displayed_content: content,
                ..Default::default()
            }),
            author_details: Some(LiveChatMessageAuthorDetails {
                display_name: Some("@Viewer".to_owned()),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn a_chat_line_keeps_its_author_without_the_handle_mark() {
        let item = message(Type::TextMessageEvent, "o7 commander", None);
        assert_eq!(
            read(&item, connected_at()),
            Read::Message(ChatMessage::Chat {
                author: "Viewer".to_owned(),
                text: "o7 commander".to_owned(),
            })
        );
    }

    #[test]
    fn a_super_chat_carries_its_comment_amount_and_tier() {
        let details = LiveChatSuperChatDetails {
            amount_micros: Some(5_000_000),
            currency: Some("USD".to_owned()),
            amount_display_string: Some("$5.00".to_owned()),
            user_comment: Some("Fly safe!".to_owned()),
            tier: Some(2),
        };
        let item = message(
            Type::SuperChatEvent,
            "$5.00 from Viewer: \"Fly safe!\"",
            Some(DisplayedContent::SuperChatDetails(details)),
        );
        assert_eq!(
            read(&item, connected_at()),
            Read::Message(ChatMessage::SuperChat(SuperChat {
                author: "Viewer".to_owned(),
                comment: "Fly safe!".to_owned(),
                amount: "$5.00".to_owned(),
                tier: 2,
            }))
        );
    }

    #[test]
    fn a_super_sticker_is_a_super_chat_without_a_comment() {
        let details = LiveChatSuperStickerDetails {
            amount_display_string: Some("€2.00".to_owned()),
            tier: Some(1),
            ..Default::default()
        };
        let item = message(
            Type::SuperStickerEvent,
            "Super Sticker",
            Some(DisplayedContent::SuperStickerDetails(details)),
        );
        assert_eq!(
            read(&item, connected_at()),
            Read::Message(ChatMessage::SuperChat(SuperChat {
                author: "Viewer".to_owned(),
                comment: String::new(),
                amount: "€2.00".to_owned(),
                tier: 1,
            }))
        );
    }

    #[test]
    fn membership_events_keep_youtubes_wording() {
        for (kind, expected) in [
            (Type::NewSponsorEvent, MembershipKind::NewMember),
            (Type::MemberMilestoneChatEvent, MembershipKind::Milestone),
            (Type::MembershipGiftingEvent, MembershipKind::Gifting),
        ] {
            let item = message(kind, "YouTube's text", None);
            assert_eq!(
                read(&item, connected_at()),
                Read::Message(ChatMessage::Membership(Membership {
                    author: "Viewer".to_owned(),
                    kind: expected,
                    message: "YouTube's text".to_owned(),
                })),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn deleted_messages_gift_receipts_and_polls_are_skipped() {
        for kind in [
            Type::Tombstone,
            Type::GiftMembershipReceivedEvent,
            Type::PollEvent,
            Type::UserBannedEvent,
        ] {
            assert_eq!(
                read(&message(kind, "", None), connected_at()),
                Read::Skipped,
                "{kind:?}"
            );
        }
    }

    #[test]
    fn the_chat_ending_is_reported() {
        let item = message(Type::ChatEndedEvent, "", None);
        assert_eq!(read(&item, connected_at()), Read::ChatEnded);
    }

    #[test]
    fn chat_from_before_connecting_is_skipped_and_from_just_before_is_kept() {
        let mut item = message(Type::TextMessageEvent, "old news", None);
        let snippet = item.snippet.as_mut().unwrap();
        snippet.published_at = Some("2026-12-04T19:58:00Z".to_owned());
        assert_eq!(read(&item, connected_at()), Read::Skipped);

        let snippet = item.snippet.as_mut().unwrap();
        snippet.published_at = Some("2026-12-04T19:59:55Z".to_owned());
        assert!(matches!(read(&item, connected_at()), Read::Message(_)));
    }

    #[test]
    fn a_message_without_a_readable_time_is_kept() {
        let mut item = message(Type::TextMessageEvent, "when?", None);
        item.snippet.as_mut().unwrap().published_at = Some("yesterday".to_owned());
        assert!(matches!(read(&item, connected_at()), Read::Message(_)));
    }

    #[test]
    fn long_text_is_cut_with_an_ellipsis() {
        let long = "é".repeat(MAX_TEXT_CHARS + 20);
        let cut = bounded(&long);
        assert_eq!(cut.chars().count(), MAX_TEXT_CHARS + 1);
        assert!(cut.ends_with('…'));
        assert_eq!(bounded("short"), "short");
    }
}
