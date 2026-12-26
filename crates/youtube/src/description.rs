//! YouTube describing itself as a plugin (D71, D83): its groups and items, from which StarVizion
//! builds its node. Every field [`ChatFeed`](crate::ChatFeed) has is an item, under its own id.

use std::sync::LazyLock;

use starvizion_provider_api::{
    Behaviour, Description, Group, Icon, Item, NodeNumber, Unit, ValueType,
};

use crate::feed::{AGE_LIMIT, HISTORY_LINES, MOST_HISTORY_LINES, SHOWING_SECONDS};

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
    use ValueType::{Number, OnOff, Text};
    let seconds = NodeNumber::new(1, AGE_LIMIT as u16, SHOWING_SECONDS as u16, Unit::Seconds);
    let lines = NodeNumber::new(
        1,
        MOST_HISTORY_LINES as u16,
        HISTORY_LINES as u16,
        Unit::Lines,
    );
    let showing = |id: &str, what: &str| {
        let hint = format!(
            "On for a while after each {what}, like a held button. Set how many seconds here."
        );
        Item::new(id, "Showing", OnOff, Behaviour::Showing(seconds), &hint)
    };
    let age = |id: &str, what: &str| {
        let hint = format!("Seconds since the latest {what}, up to 10 minutes (600).");
        Item::new(id, "Age", Number, Age, &hint)
    };
    let count = |id: &str, what: &str| {
        let hint =
            format!("Rises by one with each {what}, so a new one can be told from the last.");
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
            "The latest chat lines, \"Author: message\", oldest first. Set how many here, up to 50.",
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
                "Who sent the latest Super Chat.",
            )
            .switched_on(),
        )
        .item(
            Item::new(
                "superchat.message",
                "Message",
                Text,
                Value,
                "What the latest Super Chat says.",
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
        .item(count("superchat.count", "Super Chat"))
        .item(age("superchat.age", "Super Chat"))
        .item(showing("superchat.showing", "Super Chat").switched_on());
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
        .item(age("membership.age", "membership"))
        .item(showing("membership.showing", "membership"));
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChatFeed;

    #[test]
    fn every_field_of_the_feed_is_an_item_and_nothing_else() {
        let feed = ChatFeed::default();
        let mut fields: Vec<&str> = feed.fields(0.0).iter().map(|field| field.name).collect();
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
