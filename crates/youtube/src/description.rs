//! YouTube describing itself as a plugin (D71, D83): its groups and items, from which StarVizion
//! builds its node, and its connection, which StarVizion shows under its icon. Every field
//! [`ChatFeed`](crate::ChatFeed) has is an item, under its own id.

use std::sync::LazyLock;

use starvizion_provider_api::{
    Behaviour, BoxKind, Connection, Description, Form, Group, Icon, InputBox, Item, NodeNumber,
    Pick, TryButton, Unit, ValueType,
};

use crate::feed::{
    AGE_LIMIT, HISTORY_LINES, MOST_HISTORY_LINES, SHOWING_SECONDS, TIER_COLOURS, TIER_PICKS,
};

/// The plugin's id, which saved Vizlets name.
pub const ID: &str = "youtube";

/// What YouTube says about itself.
pub fn description() -> &'static Description {
    static DESCRIPTION: LazyLock<Description> = LazyLock::new(describe);
    &DESCRIPTION
}

// WHY: the casts below are of constants that fit in a u16: 600 seconds, 5 and 50 lines.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the constants are small whole numbers"
)]
fn describe() -> Description {
    use Behaviour::{Age, Count, Value};
    use ValueType::{Colour, Number, OnOff, Text};
    let seconds = NodeNumber::new(1, AGE_LIMIT as u16, SHOWING_SECONDS as u16, Unit::Seconds);
    let lines = NodeNumber::new(
        1,
        MOST_HISTORY_LINES as u16,
        HISTORY_LINES as u16,
        Unit::Lines,
    );
    let showing = |id: &str, what: &str| {
        let hint = format!(
            "On for a while after each {what}, like a held button. Set how many seconds in the \
             YouTube node."
        );
        Item::new(id, "Showing", OnOff, Behaviour::Showing(seconds), &hint)
    };
    let queued = |id: &str, what: &str| {
        let hint = format!(
            "On while a {what} shows. Set how many seconds each one gets in the YouTube node: the \
             next waits until then."
        );
        Item::new(id, "Showing", OnOff, Behaviour::Showing(seconds), &hint)
    };
    let waiting = |id: &str, what: &str| {
        let hint = format!("How many wait for the {what} on the screen to have had its time.");
        Item::new(id, "Waiting", Number, Value, &hint)
    };
    let age = |id: &str, what: &str| {
        let hint = format!("Seconds since the {what} began to show, up to 10 minutes (600).");
        Item::new(id, "Age", Number, Age, &hint)
    };
    let count = |id: &str, what: &str| {
        let hint = format!(
            "Rises by one with each {what} that shows, so a new one can be told from the last."
        );
        Item::new(id, "Count", Number, Count, &hint)
    };
    let chat = Group::new("chat", "CHAT", true)
        .item(Item::new("chat.author", "Author", Text, Value, "Who wrote the latest chat line.").switched_on())
        .item(Item::new("chat.message", "Message", Text, Value, "The latest chat line.").switched_on())
        .item(Item::new(
            "chat.history",
            "History",
            Text,
            Behaviour::History(lines),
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
    Description::new(ID, "YouTube", env!("CARGO_PKG_VERSION"), icon)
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

/// A made-up event of the kind `id` with an author and a message, as typed.
fn typed(id: &str, label: &str) -> Form {
    Form::new(id, label)
        .input(InputBox::new(
            "author",
            "Author",
            BoxKind::line("StarVizion test", ""),
            "",
        ))
        .input(InputBox::new("message", "Message", BoxKind::lines(""), ""))
}

#[cfg(test)]
mod tests {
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
