//! "Start this HoloFrame with StarVizion" (D119), set with clicks and seen after a restart.

use super::*;

impl Bench {
    fn start_id(id: HoloFrameId) -> Id {
        Id::unique(("holoframe_start", id))
    }

    fn starts(&self, id: HoloFrameId) -> bool {
        self.app.library.holoframe(id).unwrap().open_at_start
    }

    fn opens_itself(&self, id: VizletId) -> bool {
        let vizlet = self.app.library.vizlet(id).expect("it is loaded");
        vizlet.window.open_at_start
    }
}

#[test]
fn a_holoframe_set_to_start_on_its_card_is_on_and_shown_after_a_restart() {
    let (mut bench, [stick, throttle, chat]) =
        Bench::with_vizlets("holoframe-start", ["Stick", "Throttle", "Chat"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle"]);
    assert!(!bench.starts(racing), "a new one does not");

    bench.click_id(Bench::start_id(racing));
    assert!(bench.starts(racing));
    assert!(!bench.is_on(racing), "only the next start is changed");
    assert_eq!(bench.on(), []);

    bench.restart();
    bench.frame(Vec::new());
    assert!(bench.is_on(racing) && bench.starts(racing));
    assert_eq!(bench.on(), [stick, throttle]);
    assert!(!bench.app.windows.is_hidden(stick));
    assert!(!bench.opens_itself(stick) && !bench.opens_itself(throttle));
    assert!(!bench.on().contains(&chat));

    // Turned off, it is on again at the next start; with the setting off, it is not.
    bench.click("LIBRARY");
    bench.click_power(racing);
    assert_eq!(bench.on(), []);
    bench.restart();
    bench.frame(Vec::new());
    assert_eq!(bench.on(), [stick, throttle]);
    bench.click("LIBRARY");
    bench.click_id(Bench::start_id(racing));
    assert!(bench.is_on(racing), "nothing closes");
    bench.click_power(racing);
    bench.restart();
    bench.frame(Vec::new());
    assert!(!bench.is_on(racing) && !bench.starts(racing));
    assert_eq!(bench.on(), []);
}

#[test]
fn a_vizlet_that_also_starts_itself_opens_once_and_outlasts_its_holoframe() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("holoframe-start-both", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Throttle", "Stick"]);
    bench.click_id(Bench::start_id(racing));
    let mut vizlet = bench.app.library.vizlet(stick).unwrap().clone();
    vizlet.window.open_at_start = true;
    bench.app.library.insert_vizlet(vizlet.clone());
    bench
        .app
        .library_changed(vec![Item::Vizlet(vizlet)], By::User);

    bench.restart();
    bench.frame(Vec::new());
    assert_eq!(bench.on(), [stick, throttle], "each once");
    assert!(bench.opens_itself(stick) && !bench.opens_itself(throttle));
    bench.click("LIBRARY");
    bench.click_power(racing);
    assert_eq!(bench.on(), [stick], "it is on for itself too");
}

#[test]
fn a_vizlet_turned_off_by_hand_is_on_again_after_a_restart_if_its_holoframe_starts() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("holoframe-start-by-hand", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle"]);
    bench.click_id(Bench::start_id(racing));
    bench.click_power(racing);
    bench.click_power_of_vizlet(stick);
    assert_eq!(bench.on(), [throttle]);

    bench.restart();
    bench.frame(Vec::new());

    assert!(bench.is_on(racing));
    assert_eq!(bench.on(), [throttle, stick], "all of it");
}

#[test]
fn a_vizlet_turned_off_by_hand_stays_off_after_a_restart_if_its_holoframe_does_not_start() {
    let (mut bench, [stick, throttle, chat]) =
        Bench::with_vizlets("holoframe-by-hand-restart", ["Stick", "Throttle", "Chat"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle", "Chat"]);
    assert!(!bench.starts(racing));
    bench.click_power(racing);
    bench.click_power_of_vizlet(stick);

    bench.restart();
    bench.frame(Vec::new());

    assert!(bench.is_on(racing));
    assert_eq!(bench.on(), [throttle, chat], "the rest, as they were");
}

#[test]
fn the_editor_and_the_card_change_the_same_setting_and_it_is_one_undo() {
    let (mut bench, [_]) = Bench::with_vizlets("holoframe-start-editor", ["Stick"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.open("New HoloFrame");
    bench.click_on_graph(Bench::start_id(racing));
    assert!(bench.starts(racing));
    assert_eq!(bench.on(), []);
    bench.undo();
    assert!(!bench.starts(racing));
    bench.press(Modifiers::COMMAND, Key::Y);
    assert!(bench.starts(racing));

    bench.click("LIBRARY");
    bench.click_id(Bench::start_id(racing));
    assert!(!bench.starts(racing));
}
