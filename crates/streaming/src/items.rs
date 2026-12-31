//! The items every kind of event has, and the boxes of its made-up ones, in the same words for each platform.
//! `what` is the event in the middle of a sentence: "chat line", "Super Chat".

use starvizion_provider_api::{
    Behaviour, BoxKind, Form, InputBox, Item, NodeNumber, Unit, ValueType,
};

use crate::feed::{AGE_LIMIT, HISTORY_LINES, MOST_HISTORY_LINES, SHOWING_SECONDS};

/// The Showing of an event that is replaced by the next one, set on the node of `plugin`.
pub fn showing(plugin: &str, id: &str, what: &str) -> Item {
    let hint = format!(
        "On for a while after each {what}, like a held button. Set how many seconds in the \
         {plugin} node."
    );
    Item::new(id, "Showing", ValueType::OnOff, seconds(), &hint)
}

/// The Showing of an event that takes turns, set on the node of `plugin`.
pub fn queued(plugin: &str, id: &str, what: &str) -> Item {
    let hint = format!(
        "On while a {what} shows. Set how many seconds each one gets in the {plugin} node: the \
         next waits until then."
    );
    Item::new(id, "Showing", ValueType::OnOff, seconds(), &hint)
}

/// How many wait for their turn.
pub fn waiting(id: &str, what: &str) -> Item {
    let hint = format!("How many wait for the {what} on the screen to have had its time.");
    Item::new(id, "Waiting", ValueType::Number, Behaviour::Value, &hint)
}

pub fn age(id: &str, what: &str) -> Item {
    let hint = format!("Seconds since the {what} began to show, up to 10 minutes (600).");
    Item::new(id, "Age", ValueType::Number, Behaviour::Age, &hint)
}

pub fn count(id: &str, what: &str) -> Item {
    let hint = format!(
        "Rises by one with each {what} that shows, so a new one can be told from the last."
    );
    Item::new(id, "Count", ValueType::Number, Behaviour::Count, &hint)
}

/// The last few chat lines, how many set on the node.
pub fn history(id: &str, hint: &str) -> Item {
    // WHY: the casts are of constants that fit in a u16: 5 and 50 lines.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the constants are small whole numbers"
    )]
    let lines = NodeNumber::new(
        1,
        MOST_HISTORY_LINES as u16,
        HISTORY_LINES as u16,
        Unit::Lines,
    );
    let behaviour = Behaviour::History(lines);
    Item::new(id, "History", ValueType::Text, behaviour, hint)
}

/// A made-up event of the kind `id`, by an author.
pub fn by_author(id: &str, label: &str) -> Form {
    Form::new(id, label).input(InputBox::new(
        "author",
        "Author",
        BoxKind::line("StarVizion test", ""),
        "",
    ))
}

/// A made-up event of the kind `id` with an author and a message, as typed.
pub fn typed(id: &str, label: &str) -> Form {
    by_author(id, label).input(InputBox::new("message", "Message", BoxKind::lines(""), ""))
}

/// On for the seconds set on the node.
fn seconds() -> Behaviour {
    // WHY: the casts are of constants that fit in a u16: 600 and 5 seconds.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the constants are small whole numbers"
    )]
    let seconds = NodeNumber::new(1, AGE_LIMIT as u16, SHOWING_SECONDS as u16, Unit::Seconds);
    Behaviour::Showing(seconds)
}
