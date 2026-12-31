//! The chat lines a stream has received: the latest one, and the last few as one text.

use std::collections::VecDeque;

use crate::feed::{MOST_HISTORY_LINES, Shown};

/// One chat line, as the viewer wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatLine {
    pub author: String,
    pub message: String,
}

/// The latest chat line, how many there were, and the last of them for `chat.history`.
#[derive(Debug, Default)]
pub struct ChatLines {
    author: String,
    message: String,
    count: u32,
    at: Option<f64>,
    history: History,
    /// Those not taken yet by [`ChatLines::take_new`], oldest first.
    // WHY: no more than a history holds, so one that nobody takes from does not grow.
    new: VecDeque<ChatLine>,
}

impl ChatLines {
    /// Takes the line `message` by `author`, which arrived at `now`.
    pub fn add(&mut self, author: String, message: String, now: f64) {
        self.add_marked("", author, message, now);
    }

    /// [`ChatLines::add`], with `mark` before the author in the history.
    pub fn add_marked(&mut self, mark: &str, author: String, message: String, now: f64) {
        self.history.add(&[mark, &author].concat(), &message);
        if self.new.len() == MOST_HISTORY_LINES {
            self.new.pop_front();
        }
        self.new.push_back(ChatLine {
            author: author.clone(),
            message: message.clone(),
        });
        self.author = author;
        self.message = message;
        self.count = self.count.saturating_add(1);
        self.at = Some(now);
    }

    /// The lines since the last time this was asked, oldest first, at most [`MOST_HISTORY_LINES`].
    pub fn take_new(&mut self) -> VecDeque<ChatLine> {
        std::mem::take(&mut self.new)
    }

    /// Who wrote the latest line; empty before the first.
    pub fn author(&self) -> &str {
        &self.author
    }

    /// The latest line; empty before the first.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// How many lines there were.
    pub fn count(&self) -> u32 {
        self.count
    }

    /// The latest `lines` lines, "Author: message", oldest first, one to a line: fewer before that many have
    /// come.
    pub fn history(&self, lines: usize) -> &str {
        self.history.latest(lines)
    }

    /// When the latest line came; `None` before the first. A line does not wait for the one before it.
    pub fn shown(&self) -> Option<Shown> {
        Some(Shown {
            began: self.at?,
            count: self.count,
            waiting: 0,
        })
    }
}

/// The latest [`MOST_HISTORY_LINES`] chat lines as one text, so any number of the latest is a
/// slice of it, with no text built per Vizlet or per frame.
#[derive(Debug, Default)]
struct History {
    text: String,
    /// Where each line starts in `text`, oldest first.
    starts: VecDeque<usize>,
}

impl History {
    /// Adds the line "author: message".
    fn add(&mut self, author: &str, message: &str) {
        if !self.text.is_empty() {
            self.text.push('\n');
        }
        self.starts.push_back(self.text.len());
        self.text.push_str(author);
        self.text.push_str(": ");
        // WHY: a line break inside a message would read as two chat lines.
        let one_line = message.split(['\r', '\n']).filter(|part| !part.is_empty());
        for (at, part) in one_line.enumerate() {
            if at > 0 {
                self.text.push(' ');
            }
            self.text.push_str(part);
        }
        if self.starts.len() > MOST_HISTORY_LINES {
            self.starts.pop_front();
            let cut = self.starts[0];
            self.text.drain(..cut);
            for start in &mut self.starts {
                *start -= cut;
            }
        }
    }

    fn latest(&self, lines: usize) -> &str {
        let first = self.starts.len().saturating_sub(lines);
        self.starts.get(first).map_or("", |&at| &self.text[at..])
    }
}
