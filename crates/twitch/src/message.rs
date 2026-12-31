//! How an [`Event`] is read from what Twitch sends. See <https://dev.twitch.tv/docs/eventsub/reference/chat>.

use serde::Deserialize;
use serde_json::Value;

use crate::event::{Cheer, Event, Raid, Subscription, SubscriptionKind, Tier};

/// The kinds of notification StarVizion asks for.
pub(crate) const CHAT_MESSAGE: &str = "channel.chat.message";
pub(crate) const CHAT_NOTIFICATION: &str = "channel.chat.notification";
pub(crate) const FOLLOW: &str = "channel.follow";

/// The longest text kept from one message, in characters, which is Twitch's own limit for a chat line.
const MAX_TEXT_CHARS: usize = 500;

/// Who someone is called when they gave without their name.
const ANONYMOUS: &str = "Anonymous";

/// How a chat line that is an action ("/me waves") is sent.
const ACTION: (&str, char) = ("\u{1}ACTION", '\u{1}');

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    text: String,
    #[serde(default)]
    fragments: Vec<Fragment>,
}

#[derive(Deserialize)]
struct Fragment {
    #[serde(rename = "type")]
    kind: String,
    text: String,
}

#[derive(Deserialize)]
struct ChatMessage {
    broadcaster_user_id: String,
    chatter_user_name: String,
    message: Message,
    cheer: Option<Bits>,
    /// Set while streaming together with others: the channel the line was written in.
    source_broadcaster_user_id: Option<String>,
}

#[derive(Deserialize)]
struct Bits {
    bits: u32,
}

/// The details are in the object that `notice_type` names. What other channels of a shared chat have is a
/// `notice_type` of its own, and is not read.
#[derive(Deserialize)]
struct Notification {
    chatter_user_name: Option<String>,
    #[serde(default)]
    chatter_is_anonymous: bool,
    message: Message,
    notice_type: String,
    sub: Option<Sub>,
    resub: Option<Resub>,
    sub_gift: Option<SubGift>,
    community_sub_gift: Option<CommunitySubGift>,
    prime_paid_upgrade: Option<PrimePaidUpgrade>,
    raid: Option<RaidDetails>,
}

#[derive(Deserialize)]
struct Sub {
    sub_tier: String,
    is_prime: bool,
}

#[derive(Deserialize)]
struct Resub {
    cumulative_months: u32,
    sub_tier: String,
    is_prime: bool,
}

#[derive(Deserialize)]
struct SubGift {
    sub_tier: String,
    /// The gift to many that it is one of.
    community_gift_id: Option<String>,
}

#[derive(Deserialize)]
struct CommunitySubGift {
    total: u32,
    sub_tier: String,
}

#[derive(Deserialize)]
struct PrimePaidUpgrade {
    sub_tier: String,
}

#[derive(Deserialize)]
struct RaidDetails {
    user_name: String,
    viewer_count: u32,
}

#[derive(Deserialize)]
struct Follow {
    user_name: String,
}

/// The event in a notification of `kind`; `None` for one that StarVizion does not show.
pub(crate) fn read(kind: &str, event: Value) -> Result<Option<Event>, serde_json::Error> {
    Ok(match kind {
        CHAT_MESSAGE => chat_message(serde_json::from_value(event)?),
        CHAT_NOTIFICATION => notification(serde_json::from_value(event)?),
        FOLLOW => {
            let follow: Follow = serde_json::from_value(event)?;
            let author = short(&follow.user_name);
            Some(Event::Follow { author })
        }
        _ => None,
    })
}

fn chat_message(message: ChatMessage) -> Option<Event> {
    let written_in = message.source_broadcaster_user_id;
    if written_in.is_some_and(|channel| channel != message.broadcaster_user_id) {
        return None;
    }
    let author = short(&message.chatter_user_name);
    Some(match message.cheer {
        Some(Bits { bits }) => Event::Cheer(Cheer {
            author,
            message: short(&without_cheers(&message.message)),
            bits,
        }),
        None => Event::Chat {
            author,
            text: short(without_action(&message.message.text)),
        },
    })
}

fn notification(notice: Notification) -> Option<Event> {
    let author = match notice.chatter_user_name {
        Some(name) if !notice.chatter_is_anonymous => short(&name),
        _ => ANONYMOUS.to_owned(),
    };
    let subscription = |kind, tier, (months, gifts)| {
        Event::Subscription(Subscription {
            author,
            kind,
            tier,
            months,
            gifts,
            message: short(&notice.message.text),
        })
    };
    use SubscriptionKind::{Gifted, New, Renewed};
    match notice.notice_type.as_str() {
        "sub" => {
            let sub = notice.sub?;
            Some(subscription(New, tier(&sub.sub_tier, sub.is_prime), (1, 0)))
        }
        "resub" => {
            let resub = notice.resub?;
            let tier = tier(&resub.sub_tier, resub.is_prime);
            Some(subscription(Renewed, tier, (resub.cumulative_months, 0)))
        }
        "sub_gift" => {
            let gift = notice.sub_gift?;
            // WHY: a gift to fifty is one event of its own, and then one of these for each of them (D111).
            let is_alone = gift.community_gift_id.is_none();
            is_alone.then(|| subscription(Gifted, tier(&gift.sub_tier, false), (0, 1)))
        }
        "community_sub_gift" => {
            let gifts = notice.community_sub_gift?;
            let tier = tier(&gifts.sub_tier, false);
            Some(subscription(Gifted, tier, (0, gifts.total)))
        }
        // WHY: they had it for free, and pay for it from now on. Twitch says neither for how long they had it, nor
        // for a gift which tier it is.
        "prime_paid_upgrade" => {
            let paid = notice.prime_paid_upgrade?;
            Some(subscription(New, tier(&paid.sub_tier, false), (0, 0)))
        }
        "gift_paid_upgrade" => Some(subscription(New, None, (0, 0))),
        "raid" => {
            let raid = notice.raid?;
            Some(Event::Raid(Raid {
                author: short(&raid.user_name),
                viewers: raid.viewer_count,
            }))
        }
        _ => None,
    }
}

fn tier(sub_tier: &str, is_prime: bool) -> Option<Tier> {
    match sub_tier {
        "1000" if is_prime => Some(Tier::Prime),
        "1000" => Some(Tier::One),
        "2000" => Some(Tier::Two),
        "3000" => Some(Tier::Three),
        _ => None,
    }
}

/// What was written beside the bits: Twitch sends "Cheer100 nice run" for 100 bits and "nice run".
fn without_cheers(message: &Message) -> String {
    let fragments = message.fragments.iter();
    let written = fragments.filter(|fragment| fragment.kind != "cheermote");
    let written: String = written.map(|fragment| fragment.text.as_str()).collect();
    written.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn without_action(text: &str) -> &str {
    let (begin, end) = ACTION;
    match text.strip_prefix(begin) {
        Some(action) => action.trim_end_matches(end).trim(),
        None => text,
    }
}

fn short(text: &str) -> String {
    text.chars().take(MAX_TEXT_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A chat line as Twitch sends it, with `changes` over it.
    fn chat(changes: Value) -> Option<Event> {
        let line = json!({
            "broadcaster_user_id": "1", "broadcaster_user_login": "krondor", "broadcaster_user_name": "Krondor",
            "chatter_user_id": "2", "chatter_user_login": "ann", "chatter_user_name": "Ann",
            "message_id": "m1", "message_type": "text", "color": "#00FF7F", "badges": [],
            "message": {"text": "hi there", "fragments": [{"type": "text", "text": "hi there"}]},
            "cheer": null, "reply": null, "source_broadcaster_user_id": null
        });
        read(CHAT_MESSAGE, with(line, changes)).unwrap()
    }

    /// A notice of `kind` as Twitch sends it: the details of all others are null.
    fn notice(kind: &str, details: Value, changes: Value) -> Option<Event> {
        let mut notice = json!({
            "broadcaster_user_id": "1", "chatter_user_id": "2", "chatter_user_name": "Ann",
            "chatter_is_anonymous": false, "system_message": "Ann did something",
            "message": {"text": "", "fragments": []}, "notice_type": kind,
            "sub": null, "resub": null, "sub_gift": null, "community_sub_gift": null,
            "gift_paid_upgrade": null, "prime_paid_upgrade": null, "raid": null
        });
        notice[kind] = details;
        read(CHAT_NOTIFICATION, with(notice, changes)).unwrap()
    }

    fn with(mut event: Value, changes: Value) -> Value {
        for (name, value) in changes.as_object().unwrap() {
            event[name] = value.clone();
        }
        event
    }

    fn text(text: &str) -> Event {
        Event::Chat {
            author: "Ann".to_owned(),
            text: text.to_owned(),
        }
    }

    #[test]
    fn a_chat_line_is_read_and_an_action_without_its_marks() {
        assert_eq!(chat(json!({})), Some(text("hi there")));
        let action = json!({"message": {"text": "\u{1}ACTION waves\u{1}", "fragments": []}});
        assert_eq!(chat(action), Some(text("waves")));
        let long = json!({"message": {"text": "é".repeat(600), "fragments": []}});
        assert_eq!(chat(long), Some(text(&"é".repeat(500))));
    }

    #[test]
    fn a_line_written_in_another_channel_of_a_shared_chat_is_left_out() {
        assert_eq!(chat(json!({"source_broadcaster_user_id": "9"})), None);
        let own = json!({"source_broadcaster_user_id": "1"});
        assert_eq!(chat(own), Some(text("hi there")));
        let theirs = json!({"viewer_count": 5, "user_name": "Bo"});
        assert_eq!(notice("shared_chat_raid", theirs, json!({})), None);
    }

    #[test]
    fn a_cheer_has_its_bits_and_what_was_written_beside_them() {
        let cheer = |fragments: Value| {
            let message = json!({"text": "Cheer100 nice Cheer50 run", "fragments": fragments});
            match chat(json!({"message": message, "cheer": {"bits": 150}})) {
                Some(Event::Cheer(cheer)) => (cheer.author, cheer.message, cheer.bits),
                other => panic!("{other:?}"),
            }
        };
        let bits = json!({"type": "cheermote", "text": "Cheer100"});
        let written = json!([bits, {"type": "text", "text": " nice "}, bits, {"type": "text", "text": " run"}]);
        assert_eq!(
            cheer(written),
            ("Ann".to_owned(), "nice run".to_owned(), 150)
        );
        assert_eq!(cheer(json!([bits])).1, "");
    }

    #[test]
    fn each_kind_of_subscription_is_read() {
        use SubscriptionKind::{Gifted, New, Renewed};
        let resub = json!({"cumulative_months": 12, "duration_months": 1, "sub_tier": "1000", "is_prime": true});
        let gift =
            json!({"sub_tier": "2000", "community_gift_id": null, "recipient_user_name": "Bo"});
        let gifts = json!({"id": "g", "total": 50, "sub_tier": "3000", "cumulative_total": null});
        let cases = [
            (
                "sub",
                json!({"sub_tier": "1000", "is_prime": false, "duration_months": 1}),
                New,
                Some(Tier::One),
                1,
                0,
            ),
            ("resub", resub, Renewed, Some(Tier::Prime), 12, 0),
            ("sub_gift", gift, Gifted, Some(Tier::Two), 0, 1),
            (
                "community_sub_gift",
                gifts,
                Gifted,
                Some(Tier::Three),
                0,
                50,
            ),
            (
                "prime_paid_upgrade",
                json!({"sub_tier": "1000"}),
                New,
                Some(Tier::One),
                0,
                0,
            ),
            (
                "gift_paid_upgrade",
                json!({"gifter_is_anonymous": true}),
                New,
                None,
                0,
                0,
            ),
        ];
        for (name, details, kind, tier, months, gifts) in cases {
            let written = json!({"message": {"text": "o7", "fragments": []}});
            let expected = Subscription {
                author: "Ann".to_owned(),
                kind,
                tier,
                months,
                gifts,
                message: "o7".to_owned(),
            };
            let read = notice(name, details, written);
            assert_eq!(read, Some(Event::Subscription(expected)), "{name}");
        }
    }

    #[test]
    fn a_gift_that_is_one_of_many_is_left_out_and_one_without_a_name_is_anonymous() {
        let one_of_many = json!({"sub_tier": "1000", "community_gift_id": "g"});
        assert_eq!(notice("sub_gift", one_of_many, json!({})), None);
        let nobody = json!({"chatter_user_name": null, "chatter_is_anonymous": true});
        let gifts = json!({"total": 5, "sub_tier": "1000"});
        let Some(Event::Subscription(gift)) = notice("community_sub_gift", gifts, nobody) else {
            panic!("not a subscription");
        };
        assert_eq!((gift.author.as_str(), gift.gifts), ("Anonymous", 5));
    }

    #[test]
    fn a_raid_and_a_follow_are_read_and_other_notices_are_not() {
        let raid = Raid {
            author: "Bo".to_owned(),
            viewers: 240,
        };
        let details = json!({"user_id": "3", "user_name": "Bo", "viewer_count": 240});
        assert_eq!(notice("raid", details, json!({})), Some(Event::Raid(raid)));
        assert_eq!(
            notice("announcement", json!({"color": "BLUE"}), json!({})),
            None
        );
        let follow = json!({"user_id": "4", "user_login": "cy", "user_name": "Cy", "followed_at": "2026-12-30T10:00:00Z"});
        let author = "Cy".to_owned();
        assert_eq!(
            read(FOLLOW, follow).unwrap(),
            Some(Event::Follow { author })
        );
        assert!(read(FOLLOW, json!({})).is_err());
    }
}
