//! Twitch describing itself as a plugin (D71, D83): its groups and items, from which StarVizion builds its
//! node, and the made-up events to try a Vizlet with.

use std::sync::LazyLock;

use starvizion_provider_api::{
    Behaviour, BoxKind, Connection, Description, Group, Icon, InputBox, Item, TryButton, ValueType,
};
use starvizion_streaming::items::{self, age, by_author, count, typed, waiting};

/// The plugin's id, which saved Vizlets name.
pub const ID: &str = "twitch";

const NAME: &str = "Twitch";

/// What Twitch says about itself.
pub fn description() -> &'static Description {
    static DESCRIPTION: LazyLock<Description> = LazyLock::new(describe);
    &DESCRIPTION
}

fn describe() -> Description {
    let connection = Group::new("connection", "CONNECTION", false)
        .item(Item::new(
            "connected",
            "Connected",
            ValueType::OnOff,
            Behaviour::Value,
            "On while StarVizion reads the channel.",
        ))
        .item(text(
            "status",
            "Status",
            "off, signing in, connected, reconnecting or ended.",
        ));
    let icon = Icon::letters("TW", [0x91, 0x46, 0xFF]);
    Description::new(ID, NAME, env!("CARGO_PKG_VERSION"), icon)
        .group(chat())
        .group(cheer())
        .group(subscription())
        .group(follow())
        .group(raid())
        .group(connection)
        .connection(connection_needs())
}

fn chat() -> Group {
    Group::new("chat", "CHAT", true)
        .item(text("chat.author", "Author", "Who wrote the latest chat line.").switched_on())
        .item(text("chat.message", "Message", "The latest chat line.").switched_on())
        .item(items::history(
            "chat.history",
            "The latest chat lines, \"Author: message\", oldest first, without the cheers. Set how many in \
             the Twitch node, up to 50.",
        ))
        .item(count("chat.count", "chat line"))
        .item(age("chat.age", "chat line"))
        .item(items::showing(NAME, "chat.showing", "chat line"))
}

fn cheer() -> Group {
    let group = Group::new("cheer", "CHEER", false)
        .item(text("cheer.author", "Author", "Who cheered."))
        .item(text(
            "cheer.message",
            "Message",
            "What they wrote; empty for bits alone.",
        ))
        .item(number("cheer.bits", "Bits", "How many bits it was."));
    taking_turns(group, "cheer")
}

fn subscription() -> Group {
    let group = Group::new("subscription", "SUBSCRIPTION", false)
        .item(text(
            "subscription.author",
            "Author",
            "Who subscribed, or who gave subscriptions to others.",
        ))
        .item(text("subscription.kind", "Kind", "new, renewed or gifted."))
        .item(text(
            "subscription.tier",
            "Tier",
            "Tier 1, Tier 2, Tier 3 or Prime; empty when Twitch does not say.",
        ))
        .item(number(
            "subscription.months",
            "Months",
            "How many months they have subscribed in all; 0 for gifts, and when Twitch does not say.",
        ))
        .item(number(
            "subscription.gifts",
            "Gifts",
            "How many they gave to others at once; 0 unless they are gifts.",
        ))
        .item(text(
            "subscription.message",
            "Message",
            "What the subscriber wrote; empty if nothing.",
        ));
    taking_turns(group, "subscription")
}

fn follow() -> Group {
    let group = Group::new("follow", "FOLLOW", false).item(text(
        "follow.author",
        "Author",
        "Who began to follow.",
    ));
    taking_turns(group, "follow")
}

fn raid() -> Group {
    let group = Group::new("raid", "RAID", false)
        .item(text(
            "raid.author",
            "Author",
            "The channel that sent its viewers over.",
        ))
        .item(number(
            "raid.viewers",
            "Viewers",
            "How many viewers came along.",
        ));
    taking_turns(group, "raid")
}

/// `group` with what every kind of event that takes turns has, its ids starting with the group's.
fn taking_turns(group: Group, what: &str) -> Group {
    let id = |item: &str| format!("{}.{item}", group.id);
    let (count_id, waiting_id, age_id, showing_id) =
        (id("count"), id("waiting"), id("age"), id("showing"));
    group
        .item(count(&count_id, what))
        .item(waiting(&waiting_id, what))
        .item(age(&age_id, what))
        .item(items::queued(NAME, &showing_id, what))
}

fn text(id: &str, label: &str, hint: &str) -> Item {
    Item::new(id, label, ValueType::Text, Behaviour::Value, hint)
}

fn number(id: &str, label: &str, hint: &str) -> Item {
    Item::new(id, label, ValueType::Number, Behaviour::Value, hint)
}

/// Signing in to go live, and the Try buttons and forms.
fn connection_needs() -> Connection {
    let hint = "Twitch chat, bits, subscriptions, follows and raids. Build a Vizlet offline with the \
                Try buttons. Going live asks you to allow StarVizion on Twitch, once.";
    let tried = "Feeds the next made-up example into the items, to try a Vizlet with. Nothing is \
                 sent to Twitch.";
    Connection::new(hint)
        .signing_in()
        .try_button(TryButton::new("chat", "Try chat line", tried))
        .try_button(TryButton::new("cheer", "Try cheer", tried))
        .try_button(TryButton::new("subscription", "Try subscription", tried))
        .try_button(TryButton::new("follow", "Try follow", tried))
        .try_button(TryButton::new("raid", "Try raid", tried))
        .form(typed("chat", "Chat line"))
        .form(typed("cheer", "Cheer").input(how_many("bits", "Bits", (1, 50_000, 100), "")))
        .form(
            typed("subscription", "Subscription")
                .input(InputBox::new(
                    "kind",
                    "Kind",
                    BoxKind::choice(&[
                        ("new", "New"),
                        ("renewed", "Renewed"),
                        ("gifted", "Gifted"),
                    ]),
                    "",
                ))
                .input(InputBox::new(
                    "tier",
                    "Tier",
                    BoxKind::choice(&[("1", "1"), ("2", "2"), ("3", "3"), ("prime", "Prime")]),
                    "",
                ))
                .input(how_many(
                    "months",
                    "Months",
                    (1, 500, 1),
                    "How many months in all, for a new or a renewed one",
                ))
                .input(how_many(
                    "gifts",
                    "Gifts",
                    (1, 1000, 5),
                    "How many were given at once, for gifted ones",
                )),
        )
        .form(by_author("follow", "Follow"))
        .form(by_author("raid", "Raid").input(how_many("viewers", "Viewers", (1, 50_000, 50), "")))
}

/// A box for a whole number from `least` to `most` that starts at `first`.
fn how_many(id: &str, label: &str, (least, most, first): (u16, u16, u16), hint: &str) -> InputBox {
    InputBox::new(id, label, BoxKind::whole_number(least, most, first), hint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_has_no_problem_and_only_the_chat_is_open_and_on_at_first() {
        assert!(description().problems().is_empty());
        let open = description()
            .groups
            .iter()
            .filter(|group| group.starts_open);
        assert_eq!(
            open.map(|group| group.id.as_str()).collect::<Vec<_>>(),
            ["chat"]
        );
        let on = description().items().filter(|item| item.starts_on);
        let on: Vec<&str> = on.map(|item| item.id.as_str()).collect();
        assert_eq!(on, ["chat.author", "chat.message"]);
    }

    #[test]
    fn every_kind_of_event_can_be_a_trigger_be_tried_and_be_typed() {
        let connection = description().connection.as_ref().unwrap();
        let tries: Vec<&str> = connection
            .tries
            .iter()
            .map(|each| each.id.as_str())
            .collect();
        let forms: Vec<&str> = connection
            .forms
            .iter()
            .map(|each| each.id.as_str())
            .collect();
        let showing = description()
            .items()
            .filter_map(|item| match item.behaviour {
                Behaviour::Showing(_) => item.id.strip_suffix(".showing"),
                _ => None,
            });
        let showing: Vec<&str> = showing.collect();
        assert_eq!(showing, ["chat", "cheer", "subscription", "follow", "raid"]);
        assert_eq!((&tries, &forms), (&showing, &showing));
    }
}
