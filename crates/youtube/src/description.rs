//! YouTube describing itself as a plugin (D71, D83): its groups and items, from which StarVizion
//! builds its node, and its connection, which StarVizion shows under its icon. Every field
//! [`ChatFeed`](crate::ChatFeed) has is an item, under its own id.

use std::sync::LazyLock;

use starvizion_provider_api::{
    Behaviour, BoxKind, Connection, Description, Group, Icon, InputBox, Item, Pick, TryButton,
    ValueType,
};
use starvizion_streaming::items::{self, age, count, typed, waiting};

use crate::feed::{TIER_COLOURS, TIER_PICKS};

/// The plugin's id, which saved Vizlets name.
pub const ID: &str = "youtube";

const NAME: &str = "YouTube";

/// What YouTube says about itself.
pub fn description() -> &'static Description {
    static DESCRIPTION: LazyLock<Description> = LazyLock::new(describe);
    &DESCRIPTION
}

fn describe() -> Description {
    use Behaviour::Value;
    use ValueType::{Colour, Number, OnOff, Text};
    let showing = |id: &str, what: &str| items::showing(NAME, id, what);
    let queued = |id: &str, what: &str| items::queued(NAME, id, what);
    let chat = Group::new("chat", "CHAT", true)
        .item(Item::new("chat.author", "Author", Text, Value, "Who wrote the latest chat line.").switched_on())
        .item(Item::new("chat.message", "Message", Text, Value, "The latest chat line.").switched_on())
        .item(items::history(
            "chat.history",
            "The latest chat lines, \"Author: message\", oldest first, without the Super Chats. Set how \
             many in the YouTube node, up to 50.",
        ))
        .item(count("chat.count", "chat line"))
        .item(age("chat.age", "chat line"))
        .item(showing("chat.showing", "chat line"));
    let super_chat = Group::new("superchat", "SUPER CHAT", true)
        .item(
            Item::new(
                "superchat.author",
                "Author",
                Text,
                Value,
                "Who sent the Super Chat on the screen, or the last one there.",
            )
            .switched_on(),
        )
        .item(
            Item::new(
                "superchat.message",
                "Message",
                Text,
                Value,
                "What it says; empty for a Super Sticker.",
            )
            .switched_on(),
        )
        .item(
            Item::new(
                "superchat.amount",
                "Amount",
                Text,
                Value,
                "What it was worth, as YouTube writes it: $5.00.",
            )
            .switched_on(),
        )
        .item(Item::new(
            "superchat.tier",
            "Tier",
            Number,
            Value,
            "YouTube's colour tier: 1 is the cheapest, and it rises with the amount.",
        ))
        .item(Item::new(
            "superchat.colour",
            "Colour",
            Colour,
            Value,
            "Its tier's colour, close to YouTube's: from blue for the cheapest up to red.",
        ))
        .item(count("superchat.count", "Super Chat"))
        .item(waiting("superchat.waiting", "Super Chat"))
        .item(age("superchat.age", "Super Chat"))
        .item(with_tiers(
            queued("superchat.showing", "Super Chat").switched_on(),
        ));
    let membership = Group::new("membership", "MEMBERSHIP", false)
        .item(Item::new(
            "membership.author",
            "Author",
            Text,
            Value,
            "Who joined, or reached a milestone.",
        ))
        .item(Item::new(
            "membership.kind",
            "Kind",
            Text,
            Value,
            "new member, milestone or gifting.",
        ))
        .item(Item::new(
            "membership.message",
            "Message",
            Text,
            Value,
            "What the member wrote.",
        ))
        .item(count("membership.count", "membership"))
        .item(waiting("membership.waiting", "membership"))
        .item(age("membership.age", "membership"))
        .item(queued("membership.showing", "membership"));
    let connection = Group::new("connection", "CONNECTION", false)
        .item(Item::new(
            "connected",
            "Connected",
            OnOff,
            Value,
            "On while StarVizion reads the chat.",
        ))
        .item(Item::new(
            "status",
            "Status",
            Text,
            Value,
            "off, looking up, connected, reconnecting or ended.",
        ));
    let icon = Icon::letters("YT", [0xD0, 0x1E, 0x1E]);
    Description::new(ID, NAME, env!("CARGO_PKG_VERSION"), icon)
        .group(chat)
        .group(super_chat)
        .group(membership)
        .group(connection)
        .connection(connection_needs())
}

/// `showing`, a Super Chat's, with a pick for each tier.
fn with_tiers(mut showing: Item) -> Item {
    let hint =
        " Only the tiers whose squares are on turn it on; each one has its turn all the same.";
    showing.hint.push_str(hint);
    let tiers = TIER_PICKS.iter().zip(TIER_COLOURS);
    tiers.fold(showing, |showing, (id, colour)| {
        showing.pick(Pick::new(id, &format!("Tier {id}"), colour))
    })
}

/// The key and the stream for going live; the Try buttons and the forms for trying a Vizlet
/// offline, with nothing sent to YouTube (Krondor, 2026-12-21: offline first).
fn connection_needs() -> Connection {
    let hint = "YouTube live chat. Build a Vizlet offline: drag the icon onto the graph, then try \
                it with the buttons. Nothing reaches YouTube or uses your API quota until you \
                Connect.";
    let key = InputBox::new(
        "api_key",
        "API key",
        BoxKind::Secret,
        "A YouTube Data API v3 key from the Google Cloud console. It is saved on this computer \
         only, in a file only you can read, and never shown in the log.",
    );
    let stream = InputBox::new(
        "stream",
        "Stream",
        BoxKind::line("", "Stream address or video id"),
        "Your live stream's address, from YouTube or YouTube Studio",
    );
    let tried = "Feeds the next made-up example into the items, to try a Vizlet with. Nothing is \
                 sent to YouTube.";
    Connection::new(hint)
        .input(key)
        .input(stream)
        .try_button(TryButton::new("chat", "Try chat line", tried))
        .try_button(TryButton::new("superchat", "Try Super Chat", tried))
        .try_button(TryButton::new("membership", "Try membership", tried))
        .form(typed("chat", "Chat line"))
        .form(
            typed("superchat", "Super Chat")
                .input(InputBox::new(
                    "amount",
                    "Amount",
                    BoxKind::line("$5.00", "$5.00"),
                    "",
                ))
                .input(InputBox::new(
                    "tier",
                    "Tier",
                    BoxKind::whole_number(1, 7, 2),
                    "YouTube's colour tier: 1 is the cheapest, rising with the amount",
                )),
        )
        .form(typed("membership", "Membership").input(InputBox::new(
            "kind",
            "Kind",
            BoxKind::choice(&[
                ("new_member", "New member"),
                ("milestone", "Milestone"),
                ("gifting", "Gifting"),
            ]),
            "",
        )))
}

#[cfg(test)]
mod tests {
    use starvizion_streaming::SHOWING_SECONDS;

    use super::*;
    use crate::ChatFeed;

    #[test]
    fn every_field_of_the_feed_is_an_item_and_nothing_else() {
        let feed = ChatFeed::default();
        let mut fields: Vec<&str> = feed
            .fields(0.0, SHOWING_SECONDS)
            .iter()
            .map(|field| field.name)
            .collect();
        let mut items: Vec<&str> = description().items().map(|item| item.id.as_str()).collect();
        fields.sort_unstable();
        items.sort_unstable();
        assert_eq!(fields, items);
        assert!(description().problems().is_empty());
    }

    #[test]
    fn showing_and_history_numbers_are_those_of_the_feed() {
        let showing = description()
            .item("chat.showing")
            .unwrap()
            .number()
            .unwrap();
        assert_eq!((showing.least, showing.most, showing.first), (1, 600, 5));
        let history = description()
            .item("chat.history")
            .unwrap()
            .number()
            .unwrap();
        assert_eq!((history.least, history.most, history.first), (1, 50, 5));
    }
}
