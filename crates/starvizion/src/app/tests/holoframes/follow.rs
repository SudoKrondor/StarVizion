//! Follow HoloFrame (D125): what turns a Vizlet on and off, set with clicks.

use super::*;
use crate::graph_editor::window_controls::{self, Switch};

impl Bench {
    fn let_go_of(&mut self, id: VizletId) {
        self.click_follow(id);
        assert!(!self.follows(id));
    }

    fn act(&mut self, action: HoloFrameAction) {
        self.app.gestures.single();
        self.app.holoframe_action(action);
        self.frame(Vec::new());
    }
}

#[test]
fn a_vizlet_in_no_holoframe_cannot_follow_and_one_put_in_does() {
    let (mut bench, [stick]) = Bench::with_vizlets("follow-in", ["Stick"]);
    bench.click_follow(stick);
    assert!(!bench.follows(stick), "there is nothing to follow");
    bench.click_power_of_vizlet(stick);
    assert_eq!(bench.on(), [stick], "its own buttons work");

    let racing = bench.holoframe_of(&["Stick"]);
    assert!(bench.follows(stick));
    assert_eq!(bench.on(), [], "the HoloFrame is off");
    bench.click_power(racing);
    bench.take_out(racing, stick);
    assert!(!bench.follows(stick));
    assert_eq!(bench.on(), [stick], "it stays as it is");
    bench.click_power_of_vizlet(stick);
    assert_eq!(bench.on(), []);
}

#[test]
fn a_vizlet_that_is_on_stays_on_in_one_more_holoframe_while_another_keeps_it_on() {
    let (mut bench, [stick, throttle]) = Bench::with_vizlets("follow-two", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.click_power(racing);
    bench.let_go_of(stick);
    let flight = bench.holoframe_of(&["Throttle", "Stick"]);
    assert!(bench.follows(stick), "both, also the one it did not follow");
    assert_eq!(bench.on(), [stick]);

    bench.click_power(flight);
    bench.click_power(racing);
    assert_eq!(bench.on(), [stick, throttle], "Flight is on");
    bench.click_power(flight);
    assert_eq!(bench.on(), []);
}

#[test]
fn following_again_makes_a_vizlet_as_its_holoframe_is_and_letting_go_changes_nothing() {
    let (mut bench, [stick]) = Bench::with_vizlets("follow-again", ["Stick"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.let_go_of(stick);
    bench.click_power(racing);
    assert_eq!(bench.on(), [], "it stays off");
    bench.click_follow(stick);
    assert_eq!(bench.on(), [stick]);

    bench.let_go_of(stick);
    assert_eq!(bench.on(), [stick]);
    bench.click_power(racing);
    assert_eq!(bench.on(), [stick], "it stays on");
    bench.click_follow(stick);
    assert_eq!(bench.on(), []);
    bench.undo();
    assert!(!bench.follows(stick), "one step");
}

#[test]
fn undo_of_letting_go_makes_a_vizlet_as_its_holoframe_is_and_leaves_one_that_does_not_follow() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("follow-undo-off", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle"]);
    bench.click_power(racing);
    bench.let_go_of(throttle);
    bench.click_power_of_vizlet(throttle);
    bench.let_go_of(stick);
    bench.click_power_of_vizlet(stick);
    assert_eq!(bench.on(), []);

    bench.undo();
    assert!(bench.follows(stick) && !bench.follows(throttle));
    assert_eq!(bench.on(), [stick], "its HoloFrame is on");
}

#[test]
fn a_vizlet_let_go_or_taken_out_while_its_holoframe_is_hidden_is_shown() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("follow-hidden", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle"]);
    bench.click_power(racing);
    bench.act(HoloFrameAction::Hide(racing, true));
    bench.frame(Vec::new());
    assert!(bench.app.windows.is_hidden(stick) && bench.app.windows.is_hidden(throttle));

    bench.act(HoloFrameAction::Follow(stick, false));
    bench.act(HoloFrameAction::TakeOut(racing, throttle));
    bench.frame(Vec::new());
    assert!(!bench.app.windows.is_hidden(stick) && !bench.app.windows.is_hidden(throttle));
    assert_eq!(bench.on(), [stick, throttle]);

    bench.act(HoloFrameAction::Hide(racing, false));
    bench.act(HoloFrameAction::Hide(racing, true));
    bench.frame(Vec::new());
    assert!(!bench.app.windows.is_hidden(stick), "Hide is not for it");
}

#[test]
fn undo_of_deleting_a_holoframe_gives_each_vizlet_the_follow_it_had() {
    let (mut bench, [stick, throttle]) = Bench::with_vizlets("follow-undo", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle"]);
    bench.click_power(racing);
    bench.let_go_of(stick);

    bench.act(HoloFrameAction::Delete(racing));
    assert_eq!(bench.on(), [stick], "Throttle followed it");
    bench.undo();
    assert!(!bench.follows(stick) && bench.follows(throttle));
    assert!(!bench.is_on(racing));
    assert_eq!(bench.on(), [stick], "its window is left alone");
}

#[test]
fn undo_of_making_a_holoframe_that_is_on_closes_what_follows_it_and_no_other_keeps_on() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("follow-undo-made", ["Stick", "Throttle"]);
    let flight = bench.holoframe_of(&["Throttle"]);
    bench.app.gestures.single();
    let racing = bench.holoframe_of(&["Stick"]);
    bench.click_power(racing);
    bench.click_power(flight);
    assert_eq!(bench.on(), [stick, throttle]);
    bench.undo();
    assert_eq!(bench.holoframes().len(), 1);
    assert_eq!(bench.on(), [throttle]);
}

#[test]
fn undo_of_deleting_a_vizlet_brings_back_its_follow_and_then_it_is_as_it_was_or_as_its_holoframe() {
    for follows in [true, false] {
        let (mut bench, [stick, throttle]) =
            Bench::with_vizlets("follow-undo-vizlet", ["Stick", "Throttle"]);
        let racing = bench.holoframe_of(&["Stick", "Throttle"]);
        bench.click_power(racing);
        if !follows {
            bench.let_go_of(stick);
        }
        bench.delete_from_menu(stick, "HoloFrame \"New HoloFrame\".");
        bench.click_power(racing);
        assert_eq!(bench.on(), []);
        bench.undo();
        assert_eq!(bench.follows(stick), follows);
        assert_eq!(bench.members(racing), [stick, throttle]);
        let expected: &[VizletId] = if follows { &[] } else { &[stick] };
        assert_eq!(bench.on(), expected);
    }
}

#[test]
fn closing_the_window_of_a_vizlet_that_follows_does_nothing() {
    let (mut bench, [stick]) = Bench::with_vizlets("follow-close", ["Stick"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.click_power(racing);
    bench.until(|app| app.runtime.picture(stick).is_some());
    bench.frame(Vec::new());

    bench.app.windows.press_alt_f4(stick);
    bench.frame(Vec::new());
    assert_eq!(bench.on(), [stick]);
    bench.let_go_of(stick);
    bench.app.windows.press_alt_f4(stick);
    bench.frame(Vec::new());
    assert_eq!(bench.on(), []);
}

#[test]
fn the_buttons_on_the_node_are_the_same_as_on_the_card() {
    let (mut bench, [stick]) = Bench::with_vizlets("follow-node", ["Stick"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.open("Stick");
    let row = Id::unique(("window_controls", stick));
    let (follow, power) = (
        window_controls::follow_id(row),
        window_controls::on_off_id(row),
    );
    let start = Switch::OpenAtStart.id(row);
    let left = |bench: &Bench, id| bench.context.read_response(id).unwrap().rect.left();
    let mut order = vec![follow, power, start];
    order.extend(Switch::ALL[1..].iter().map(|switch| switch.id(row)));
    let places: Vec<f32> = order.iter().map(|&id| left(&bench, id)).collect();
    assert!(places.is_sorted(), "{places:?}");
    let steps: Vec<f32> = places.windows(2).map(|two| two[1] - two[0]).collect();
    assert!(steps[2] > steps[1] + 5.0, "the line is there: {steps:?}");

    let opens = |bench: &Bench| {
        let vizlet = bench.app.library.vizlet(stick).unwrap();
        vizlet.window.open_at_start
    };
    bench.click_on_graph(power);
    bench.click_on_graph(start);
    assert!(bench.on().is_empty() && !opens(&bench), "grayed out");
    bench.click_on_graph(follow);
    assert!(!bench.follows(stick));
    bench.click_on_graph(power);
    bench.click_on_graph(start);
    assert!(bench.on() == [stick] && opens(&bench));
    bench.click_on_graph(follow);
    assert!(bench.follows(stick) && bench.on().is_empty());
    assert!(opens(&bench), "its own setting is kept");
    assert!(!bench.is_on(racing));
}

#[test]
fn a_holoframe_out_of_a_backup_asks_before_it_closes_windows() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("follow-backup", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle"]);
    bench.let_go_of(stick);
    bench.look_into_a_new_backup();
    bench.click("Close");
    bench.act(HoloFrameAction::Delete(racing));
    bench.click_power_of_vizlet(stick);
    assert_eq!(bench.on(), [stick]);

    bench.click("⚙");
    bench.open_own_backup();
    bench.click("Put back");
    bench.settle();
    assert!(
        bench.has_text("the window of \"Stick\""),
        "{:?}",
        bench.texts
    );
    bench.click("Cancel");
    bench.settle();
    assert!(bench.holoframes().is_empty());
    assert_eq!(bench.on(), [stick]);

    bench.click("Put back");
    bench.settle();
    bench.put_back("Put back").unwrap();
    assert_eq!(bench.members(racing), [stick, throttle]);
    assert!(
        bench.follows(stick) && bench.follows(throttle),
        "as put in by hand"
    );
    assert_eq!(bench.on(), []);
}

#[test]
fn a_holoframe_out_of_a_whole_backup_turns_off_all_that_follow_it() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("follow-everything", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle"]);
    bench.click_power(racing);
    bench.look_into_a_new_backup();
    bench.click("Put everything back…");
    bench.settle();
    bench.put_back("Put everything back").unwrap();
    bench.click("Close");
    bench.frame(Vec::new());
    assert_eq!(bench.on(), [stick, throttle]);
    assert!(bench.is_on(racing));
    bench.click("LIBRARY");
    bench.click_power(racing);
    assert_eq!(bench.on(), []);
}
