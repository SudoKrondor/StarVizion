//! The switch for being counted (D119) in the whole app, with the test in place of the thread that counts.

use std::sync::mpsc::Receiver;

use super::*;
use crate::install_count::tests::in_place_of_thread;

const SWITCH: &str = "Count this installation";

impl Bench {
    /// Makes this StarVizion one that is counted, and returns what its thread is told.
    fn is_counted(&mut self) -> Receiver<bool> {
        let (count, told) = in_place_of_thread();
        self.app.install_count = count;
        self.frame(Vec::new());
        told
    }
}

#[test]
fn it_is_counted_until_the_user_switches_that_off_also_after_a_restart() {
    let mut bench = Bench::new("count-switch");
    let told = bench.is_counted();
    assert_eq!(told.try_iter().collect::<Vec<_>>(), [true]);
    bench.click("⚙");
    bench.frame(Vec::new());
    bench.click(SWITCH);
    bench.frame(Vec::new());
    assert_eq!(told.try_iter().collect::<Vec<_>>(), [false]);

    bench.restart();
    let told = bench.is_counted();
    assert!(told.try_iter().next().is_none(), "it was switched off");
}

#[test]
fn one_built_for_oneself_is_never_counted_and_has_no_switch_for_it() {
    let mut bench = Bench::new("count-built");
    assert!(!bench.app.install_count.can_count());
    bench.click("⚙");
    bench.frame(Vec::new());
    assert!(bench.has_text("Backups"));
    assert!(!bench.has_text(SWITCH));
}
