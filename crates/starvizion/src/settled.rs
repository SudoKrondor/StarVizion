//! What a show/hide trigger says, once it has said so for a while (D113): a state that comes and goes at once does not
//! make a Vizlet flicker.

use std::time::{Duration, Instant};

/// How long a trigger has to say something else before that counts.
const LASTS: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settled {
    says_show: bool,
    /// Since when it says the other thing, while that does not count yet.
    other_since: Option<Instant>,
}

impl Settled {
    /// What it says first counts at once: what is turned on while it is to be hidden is hidden from the start.
    pub fn at_once(says_show: bool) -> Settled {
        Settled {
            says_show,
            other_since: None,
        }
    }

    /// Takes what the trigger says `now`.
    pub fn hear(&mut self, says_show: bool, now: Instant) {
        if says_show == self.says_show {
            self.other_since = None;
            return;
        }
        let since = *self.other_since.get_or_insert(now);
        if now.saturating_duration_since(since) >= LASTS {
            *self = Settled::at_once(says_show);
        }
    }

    pub fn says_show(&self) -> bool {
        self.says_show
    }

    /// When the other thing it says now will count, if it goes on saying it.
    pub fn due(&self) -> Option<Instant> {
        Some(self.other_since? + LASTS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_lasts_counts() {
        let start = Instant::now();
        let at = |milliseconds| start + Duration::from_millis(milliseconds);
        let mut trigger = Settled::at_once(true);
        assert_eq!(trigger.due(), None);

        trigger.hear(false, at(0));
        trigger.hear(false, at(200));
        assert!(trigger.says_show());
        assert_eq!(trigger.due(), Some(at(250)));

        trigger.hear(true, at(210));
        assert_eq!(trigger.due(), None);
        trigger.hear(false, at(220));
        trigger.hear(false, at(469));
        assert!(trigger.says_show(), "it starts anew");
        trigger.hear(false, at(470));
        assert!(!trigger.says_show());
        assert_eq!(trigger.due(), None);
    }
}
