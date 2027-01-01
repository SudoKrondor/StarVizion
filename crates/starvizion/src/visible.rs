//! How visible a Vizlet that is on is, from hidden (0) to shown (1), while it goes from one to the other (D113). Its
//! window (`vizlet_windows.rs`) and its sounds (`sounds.rs`) each work it out from the clock, so they go together, and
//! go on while the main window is minimised.

use std::time::{Duration, Instant};

/// Hidden, shown, or on the way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Visible {
    from: f32,
    is_shown: bool,
    since: Instant,
    /// How long it takes from `from`.
    takes: Duration,
}

impl Visible {
    /// Hidden or shown, without a way there.
    pub fn at_once(is_shown: bool, now: Instant) -> Visible {
        Visible {
            from: level_of(is_shown),
            is_shown,
            since: now,
            takes: Duration::ZERO,
        }
    }

    /// Goes to shown or hidden, from as visible as it is `now`. The whole way takes `whole`, and a part of it as
    /// much less.
    pub fn turn(&mut self, is_shown: bool, whole: Duration, now: Instant) {
        if self.is_shown == is_shown {
            return;
        }
        let from = self.level(now);
        *self = Visible {
            from,
            is_shown,
            since: now,
            takes: whole.mul_f32((level_of(is_shown) - from).abs()),
        };
    }

    /// Whether it is shown, or on the way there.
    pub fn is_shown(&self) -> bool {
        self.is_shown
    }

    /// 0 for hidden to 1 for shown.
    pub fn level(&self, now: Instant) -> f32 {
        let to = level_of(self.is_shown);
        let passed = now.saturating_duration_since(self.since);
        if passed >= self.takes {
            return to;
        }
        self.from + (to - self.from) * passed.div_duration_f32(self.takes)
    }

    /// Whether it still changes.
    pub fn is_on_the_way(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) < self.takes
    }

    /// Whether it is hidden, and no longer on the way there.
    pub fn is_gone(&self, now: Instant) -> bool {
        !self.is_shown && !self.is_on_the_way(now)
    }
}

fn level_of(is_shown: bool) -> f32 {
    if is_shown { 1.0 } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: Duration = Duration::from_secs(2);

    #[test]
    fn it_goes_evenly_and_is_gone_only_at_the_end() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs_f32(seconds);
        let mut visible = Visible::at_once(true, start);
        assert_eq!(visible.level(start), 1.0);
        assert!(!visible.is_on_the_way(start));

        visible.turn(false, WHOLE, start);
        assert_eq!(
            [0.0, 0.5, 1.5, 2.0, 9.0].map(|s| visible.level(at(s))),
            [1.0, 0.75, 0.25, 0.0, 0.0]
        );
        assert_eq!(
            [0.0, 1.9, 2.0].map(|s| visible.is_gone(at(s))),
            [false, false, true]
        );
        assert!(visible.is_on_the_way(at(1.9)) && !visible.is_on_the_way(at(2.0)));
    }

    #[test]
    fn turned_back_on_the_way_it_goes_on_from_where_it_is_in_as_much_less_time() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs_f32(seconds);
        let mut visible = Visible::at_once(true, start);
        visible.turn(false, WHOLE, start);
        let on_its_way = visible;
        visible.turn(false, WHOLE, at(0.5));
        assert_eq!(visible, on_its_way, "it goes there already");

        visible.turn(true, WHOLE, at(0.5));
        assert_eq!(
            [0.5, 0.75, 1.0].map(|s| visible.level(at(s))),
            [0.75, 0.875, 1.0]
        );
        assert!(!visible.is_on_the_way(at(1.0)));
    }

    #[test]
    fn with_no_time_it_is_there_at_once() {
        let now = Instant::now();
        let mut visible = Visible::at_once(true, now);
        visible.turn(false, Duration::ZERO, now);
        assert!(visible.is_gone(now) && visible.level(now) == 0.0);
    }
}
