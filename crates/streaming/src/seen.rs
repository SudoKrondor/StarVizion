//! Which messages were shown already, so a connection that sends one again shows nothing twice.

use std::collections::{HashSet, VecDeque};

/// How many message ids are remembered.
const REMEMBERED_IDS: usize = 500;

/// The ids of the last [`REMEMBERED_IDS`] messages shown.
#[derive(Debug, Default)]
pub struct Seen {
    order: VecDeque<String>,
    ids: HashSet<String>,
}

impl Seen {
    /// True if `id` is new.
    pub fn insert(&mut self, id: &str) -> bool {
        if !self.ids.insert(id.to_owned()) {
            return false;
        }
        self.order.push_back(id.to_owned());
        if self.order.len() > REMEMBERED_IDS
            && let Some(oldest) = self.order.pop_front()
        {
            self.ids.remove(&oldest);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_new_once() {
        let mut seen = Seen::default();
        assert!(seen.insert("a"));
        assert!(!seen.insert("a"));
    }

    #[test]
    fn only_the_last_ids_are_remembered() {
        let mut seen = Seen::default();
        for number in 0..=REMEMBERED_IDS {
            seen.insert(&number.to_string());
        }
        assert!(seen.insert("0"), "the oldest id is forgotten");
        assert!(!seen.insert(&REMEMBERED_IDS.to_string()));
    }
}
