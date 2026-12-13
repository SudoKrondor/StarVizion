//! A count per second for the bottom bar's performance readout (`docs/signals-and-synapses.md`,
//! Performance).

/// Counts events and, once a second, says how many there were in the second before.
#[derive(Debug, Default)]
pub struct PerSecond {
    since: f64,
    count: u32,
    rate: u32,
}

impl PerSecond {
    /// Adds `events` that happened at `now`, in seconds.
    pub fn add(&mut self, events: u32, now: f64) {
        let elapsed = now - self.since;
        if elapsed >= 1.0 {
            // WHY: after a gap, what was counted is older than the last second.
            self.rate = if elapsed < 2.0 { self.count } else { 0 };
            self.count = 0;
            self.since = now;
        }
        self.count += events;
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Whether the readout still has to change although nothing more happens.
    pub fn is_settling(&self) -> bool {
        self.rate != 0 || self.count != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_shows_the_last_second_and_falls_to_zero() {
        let mut rate = PerSecond::default();
        for frame in 0..10 {
            rate.add(2, f64::from(frame) / 10.0);
        }
        assert_eq!(rate.rate(), 0, "the first second is not over");
        rate.add(0, 1.0);
        assert_eq!(rate.rate(), 20);
        assert!(rate.is_settling());
        rate.add(0, 2.0);
        assert_eq!(rate.rate(), 0);
        assert!(!rate.is_settling());
    }
}
