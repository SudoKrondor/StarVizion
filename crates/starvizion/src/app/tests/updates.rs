//! A new version in the whole app (D114): offered, read about, downloaded and put in place, with the test in place of
//! the thread that does it.

use super::*;
use crate::updates::tests::InPlaceOfThread;
use crate::updates::{Look, Step};

const UPDATE: &str = "Update and restart";

impl Bench {
    /// An installed StarVizion, which looks for new versions.
    fn installed(test: &str) -> (Bench, InPlaceOfThread) {
        let mut bench = Bench::new(test);
        let thread = bench.installs();
        (bench, thread)
    }

    fn installs(&mut self) -> InPlaceOfThread {
        let (updates, thread) = InPlaceOfThread::new();
        self.app.update_notice = UpdateNotice::new(updates);
        self.frame(Vec::new());
        thread
    }
}

#[test]
fn a_new_version_is_read_about_and_replaces_this_one_once_it_is_clicked() {
    let (mut bench, thread) = Bench::installed("update");
    assert_eq!(thread.asked(), ["look for betas"]);
    assert!(!bench.has_text("is here"));
    thread.finds(Look::Betas, Step::Offered);
    bench.frame(Vec::new());
    assert!(bench.has_text("StarVizion 9.0.0 is here"));

    assert!(!bench.has_text("Glow is brighter"));
    bench.click("What is new");
    assert!(bench.has_text("Glow is brighter"));
    bench.click("What is new");
    assert!(!bench.has_text("Glow is brighter"));

    assert!(thread.asked().is_empty(), "nothing is done by itself");
    bench.click(UPDATE);
    assert_eq!(thread.asked(), ["download"]);
    assert!(!bench.has_text(UPDATE));
    thread.is_at(Step::Downloading(Some(42)));
    bench.frame(Vec::new());
    assert!(bench.has_text("42%"));

    thread.is_at(Step::Downloaded);
    bench.frame(Vec::new());
    assert_eq!(thread.asked(), ["put in place"]);
    assert!(!bench.closes);
    thread.is_at(Step::InPlace);
    bench.frame(Vec::new());
    assert!(bench.closes);
}

#[test]
fn an_update_that_fails_says_why_and_can_be_tried_again() {
    let (mut bench, thread) = Bench::installed("update-failed");
    thread.finds(Look::Betas, Step::Offered);
    bench.frame(Vec::new());
    bench.click(UPDATE);
    thread.is_at(Step::Failed("The disk is full".to_owned()));
    bench.frame(Vec::new());
    bench.frame(Vec::new());
    assert!(bench.has_text("The disk is full. Nothing was changed."));
    assert!(bench.has_text("Open the download page"));
    assert!(!bench.closes);
    thread.asked();
    bench.click("Try again");
    assert_eq!(thread.asked(), ["download"]);
}

#[test]
fn one_that_cannot_be_replaced_gets_the_download_page_in_place_of_update() {
    let (mut bench, thread) = Bench::installed("update-read-only");
    thread.finds(Look::Betas, Step::CannotReplace("/opt is read-only".into()));
    bench.frame(Vec::new());
    assert!(bench.has_text("Open the download page"));
    assert!(!bench.has_text(UPDATE));
    bench.click("What is new");
    assert!(bench.has_text("/opt is read-only"));
}

#[test]
fn nothing_is_replaced_while_something_is_not_saved() {
    let (mut bench, thread) = Bench::installed("update-unsaved");
    thread.finds(Look::Betas, Step::Offered);
    bench.app.autosave = Err(DatabaseError::Failed("the disk is full".to_owned()));
    bench.frame(Vec::new());
    thread.asked();
    bench.click(UPDATE);
    assert!(thread.asked().is_empty());
    // It went wrong only after the click.
    thread.is_at(Step::Downloaded);
    bench.frame(Vec::new());
    assert!(thread.asked().is_empty());
}

#[test]
fn the_switches_change_what_is_offered_at_once_and_are_there_after_a_restart() {
    let (mut bench, thread) = Bench::installed("update-switches");
    thread.finds(Look::Betas, Step::Offered);
    thread.asked();
    bench.click("⚙");
    bench.frame(Vec::new());
    bench.click("Also offer beta versions");
    assert_eq!(thread.asked(), ["look for the latest"]);
    assert!(!bench.has_text("is here"));
    bench.click("Look for a new version at start");
    bench.click("Look for a new version at start");
    assert_eq!(thread.asked(), ["look for the latest"]);
    bench.click("Look for a new version at start");

    bench.restart();
    let thread = bench.installs();
    assert!(thread.asked().is_empty(), "it was switched off");
}

#[test]
fn one_built_for_oneself_never_looks_and_has_no_switches_for_it() {
    let mut bench = Bench::new("update-built");
    bench.click("⚙");
    bench.frame(Vec::new());
    assert!(bench.has_text("Backups"));
    assert!(!bench.has_text("Updates"));
}
