//! Events of one kind that take turns on the screen (D94): each shows for its full time, and the
//! ones that arrive meanwhile wait in line.

use std::collections::VecDeque;

use crate::feed::Shown;

/// The most events kept. A stream does not reach it in one sitting; beyond it the oldest go.
const MOST_EVENTS: usize = 1000;

/// The events of one kind, with when each arrived.
///
/// Whose turn it is follows from the arrival times and the seconds each shows, and nothing is
/// stored about it: every Plugin node has seconds of its own, so each has a line of its own.
#[derive(Debug)]
pub struct Turns<T> {
    /// Oldest first.
    events: VecDeque<Arrived<T>>,
    /// How many were let go from the front.
    gone: u32,
}

#[derive(Debug)]
struct Arrived<T> {
    at: f64,
    event: T,
}

/// The event on the screen, or the last one that was.
#[derive(Debug, PartialEq)]
pub struct Turn<'a, T> {
    pub event: &'a T,
    /// When its turn began.
    pub began: f64,
    /// How many have had their turn, this one included.
    pub count: u32,
    /// How many wait behind it.
    pub waiting: u32,
}

impl<T> Turn<'_, T> {
    /// When it began, and how many came before and wait behind it.
    pub fn shown(&self) -> Shown {
        Shown {
            began: self.began,
            count: self.count,
            waiting: self.waiting,
        }
    }
}

impl<T> Default for Turns<T> {
    fn default() -> Turns<T> {
        Turns {
            events: VecDeque::new(),
            gone: 0,
        }
    }
}

impl<T> Turns<T> {
    /// Puts `event`, which arrived at `at`, at the end of the line.
    pub fn arrive(&mut self, event: T, at: f64) {
        self.events.push_back(Arrived { at, event });
        if self.events.len() > MOST_EVENTS {
            self.events.pop_front();
            self.gone = self.gone.saturating_add(1);
        }
    }

    /// Whose turn it is at `now`, when each shows for `seconds`: the last one's still once
    /// everyone had theirs. `None` before the first event.
    pub fn turn(&self, now: f64, seconds: f64) -> Option<Turn<'_, T>> {
        let mut events = self.events.iter();
        let first = events.next()?;
        let (mut current, mut began, mut had) = (first, first.at, 1);
        for next in events {
            let begins = next.at.max(began + seconds);
            if begins > now {
                break;
            }
            (current, began, had) = (next, begins, had + 1);
        }
        Some(Turn {
            event: &current.event,
            began,
            count: self.gone.saturating_add(had),
            waiting: self.kept() - had,
        })
    }

    fn kept(&self) -> u32 {
        u32::try_from(self.events.len()).expect("at most MOST_EVENTS are kept")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Which event has its turn at `now`, since when, how many had theirs and how many wait.
    fn at(turns: &Turns<&'static str>, now: f64) -> (&'static str, f64, u32, u32) {
        let turn = turns.turn(now, 5.0).unwrap();
        (*turn.event, turn.began, turn.count, turn.waiting)
    }

    #[test]
    fn three_that_arrive_together_each_get_their_full_time() {
        let mut turns = Turns::default();
        assert_eq!(turns.turn(0.0, 5.0), None);
        for event in ["a", "b", "c"] {
            turns.arrive(event, 10.0);
        }
        assert_eq!(at(&turns, 10.0), ("a", 10.0, 1, 2));
        assert_eq!(at(&turns, 14.9), ("a", 10.0, 1, 2));
        assert_eq!(at(&turns, 15.0), ("b", 15.0, 2, 1));
        assert_eq!(at(&turns, 20.0), ("c", 20.0, 3, 0));
        assert_eq!(at(&turns, 900.0), ("c", 20.0, 3, 0), "the last one stays");
    }

    #[test]
    fn one_that_arrives_alone_starts_at_once() {
        let mut turns = Turns::default();
        turns.arrive("a", 0.0);
        turns.arrive("b", 60.0);
        assert_eq!(at(&turns, 60.0), ("b", 60.0, 2, 0));
    }

    #[test]
    fn one_that_arrives_halfway_waits_for_the_rest_of_the_turn() {
        let mut turns = Turns::default();
        turns.arrive("a", 0.0);
        turns.arrive("b", 3.0);
        assert_eq!(at(&turns, 4.0), ("a", 0.0, 1, 1));
        assert_eq!(at(&turns, 5.0), ("b", 5.0, 2, 0));
    }

    #[test]
    fn the_oldest_go_when_there_are_too_many_and_still_count() {
        let mut turns = Turns::default();
        let events = u32::try_from(MOST_EVENTS).unwrap() + 2;
        for number in 0..events {
            turns.arrive(number, f64::from(number) * 10.0);
        }
        assert_eq!(turns.events.len(), MOST_EVENTS);
        let turn = turns.turn(f64::from(events) * 10.0, 5.0).unwrap();
        assert_eq!((*turn.event, turn.count), (events - 1, events));
    }
}
