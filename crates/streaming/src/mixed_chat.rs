//! The chat lines of every platform as one chat, in the order they came (D111). It is a plugin of its own, which
//! has nothing to connect: the platforms' own plugins do that, and their lines are handed on to it.

use std::sync::LazyLock;

use starvizion_provider_api::{
    Behaviour, BoxKind, Connection, Description, Group, Icon, InputBox, Item, TryButton, ValueType,
};

use crate::chat_lines::{ChatLine, ChatLines};
use crate::feed::{Feed, FieldValue, HISTORY_LINES, Shown};
use crate::items::{self, age, count, typed};

/// Where a chat line was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    YouTube,
    Twitch,
}

impl Platform {
    pub const ALL: [Platform; 2] = [Platform::YouTube, Platform::Twitch];

    /// Its own name.
    pub fn label(self) -> &'static str {
        match self {
            Platform::YouTube => "YouTube",
            Platform::Twitch => "Twitch",
        }
    }

    /// Its id among the choices of the form, which never changes.
    pub fn id(self) -> &'static str {
        match self {
            Platform::YouTube => "youtube",
            Platform::Twitch => "twitch",
        }
    }

    /// What stands before its lines in the history: the letters of its icon.
    fn mark(self) -> &'static str {
        match self {
            Platform::YouTube => "YT ",
            Platform::Twitch => "TW ",
        }
    }
}

/// The chat of every platform, kept as fields.
#[derive(Debug, Default)]
pub struct MixedChat {
    lines: ChatLines,
    /// Where the latest line was written; `None` before the first.
    platform: Option<Platform>,
}

/// The one kind of event it has: a chat line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnyChatLine;

impl MixedChat {
    /// Takes `line`, which was written on `platform` and arrived at `now`.
    pub fn add(&mut self, platform: Platform, line: ChatLine, now: f64) {
        let ChatLine { author, message } = line;
        self.lines.add_marked(platform.mark(), author, message, now);
        self.platform = Some(platform);
    }
}

impl Feed for MixedChat {
    type Kind = AnyChatLine;

    fn description() -> &'static Description {
        static DESCRIPTION: LazyLock<Description> = LazyLock::new(describe);
        &DESCRIPTION
    }

    fn kind_of(name: &str) -> Option<AnyChatLine> {
        name.starts_with("chat.").then_some(AnyChatLine)
    }

    fn field(&self, name: &str, now: f64, seconds: f64) -> Option<FieldValue<'_>> {
        Some(match name {
            "chat.author" => FieldValue::Text(self.lines.author()),
            "chat.message" => FieldValue::Text(self.lines.message()),
            "chat.platform" => FieldValue::text(self.platform.map(Platform::label)),
            "chat.history" => FieldValue::Text(self.history(HISTORY_LINES)),
            "chat.count" => FieldValue::number(Some(self.lines.count())),
            "chat.age" => FieldValue::Number(self.age(AnyChatLine, now, seconds)),
            "chat.showing" => FieldValue::Boolean(self.showing(AnyChatLine, now, seconds)),
            _ => return None,
        })
    }

    fn history(&self, lines: usize) -> &str {
        self.lines.history(lines)
    }

    fn shown(&self, _: AnyChatLine, _: f64, _: f64) -> Option<Shown> {
        self.lines.shown()
    }
}

fn describe() -> Description {
    const NAME: &str = "Streaming";
    let text = |id: &str, label: &str, hint: &str| {
        Item::new(id, label, ValueType::Text, Behaviour::Value, hint)
    };
    let chat = Group::new("chat", "CHAT", true)
        .item(text("chat.author", "Author", "Who wrote the latest chat line.").switched_on())
        .item(text("chat.message", "Message", "The latest chat line.").switched_on())
        .item(text(
            "chat.platform",
            "Platform",
            "Where the latest chat line was written: YouTube or Twitch.",
        ))
        .item(items::history(
            "chat.history",
            "The latest chat lines of YouTube and Twitch in the order they came, \"YT Author: message\" or \
             \"TW Author: message\", oldest first. Set how many in the Streaming node, up to 50.",
        ))
        .item(count("chat.count", "chat line"))
        .item(age("chat.age", "chat line"))
        .item(items::showing(NAME, "chat.showing", "chat line"));
    let hint = "Your YouTube and Twitch chat as one. Go live with the YouTube and the Twitch icon: \
                their chat lines come here too.";
    let tried = "Feeds the next made-up example into the items, to try a Vizlet with. Nothing is sent \
                 to YouTube or Twitch.";
    let platforms = Platform::ALL.map(|platform| (platform.id(), platform.label()));
    let platform = InputBox::new("platform", "Platform", BoxKind::choice(&platforms), "");
    let connection = Connection::new(hint)
        .try_button(TryButton::new("chat", "Try chat line", tried))
        .form(typed("chat", "Chat line").input(platform));
    let icon = Icon::letters("ST", [0x12, 0x8C, 0x7E]);
    Description::new("streaming", NAME, env!("CARGO_PKG_VERSION"), icon)
        .group(chat)
        .connection(connection)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feed::MOST_HISTORY_LINES;

    fn line(author: &str, message: &str) -> ChatLine {
        ChatLine {
            author: author.to_owned(),
            message: message.to_owned(),
        }
    }

    #[test]
    fn lines_of_both_are_one_history_in_the_order_they_came() {
        let mut chat = MixedChat::default();
        let read = |chat: &MixedChat, name: &str| match chat.field(name, 1.0, 5.0) {
            Some(FieldValue::Text(text)) => text.to_owned(),
            other => panic!("{name} is {other:?}"),
        };
        assert_eq!(read(&chat, "chat.platform"), "");
        chat.add(Platform::YouTube, line("Ann", "hi"), 0.0);
        chat.add(Platform::Twitch, line("Bo", "o7"), 0.5);
        chat.add(Platform::YouTube, line("Cy", "gg"), 1.0);
        assert_eq!(chat.history(5), "YT Ann: hi\nTW Bo: o7\nYT Cy: gg");
        assert_eq!(chat.history(2), "TW Bo: o7\nYT Cy: gg");
        assert_eq!(read(&chat, "chat.author"), "Cy", "without the mark");
        assert_eq!(read(&chat, "chat.platform"), "YouTube");
        let count = chat.field("chat.count", 1.0, 5.0);
        assert_eq!(count, Some(FieldValue::Number(3.0)));
    }

    #[test]
    fn every_item_of_its_node_has_a_field() {
        assert!(MixedChat::description().problems().is_empty());
        let chat = MixedChat::default();
        for item in MixedChat::description().items() {
            assert!(chat.field(&item.id, 0.0, 5.0).is_some(), "{}", item.id);
        }
    }

    #[test]
    fn a_line_is_new_once_and_only_as_many_as_a_history_holds_wait() {
        let mut lines = ChatLines::default();
        for number in 0..=MOST_HISTORY_LINES {
            lines.add("Ann".to_owned(), number.to_string(), 0.0);
        }
        let new = lines.take_new();
        assert_eq!(new.len(), MOST_HISTORY_LINES);
        assert_eq!(new[0], line("Ann", "1"), "the oldest went first");
        assert!(lines.take_new().is_empty());
    }
}
