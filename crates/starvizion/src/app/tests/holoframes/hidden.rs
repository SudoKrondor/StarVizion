//! Hiding a HoloFrame that is on, and how its Vizlets go (D113).

use starvizion_model::{Transition, TransitionKind};

use super::*;

impl Bench {
    fn is_hidden(&self, id: VizletId) -> bool {
        self.app.windows.is_hidden(id)
    }

    /// How often `text` is on screen.
    fn count(&self, text: &str) -> usize {
        self.texts.iter().filter(|(shown, _)| shown == text).count()
    }

    fn transition(&self, id: VizletId) -> Transition {
        self.app.library.vizlet(id).unwrap().window.transition
    }
}

#[test]
fn a_holoframe_that_is_on_is_hidden_and_shown_on_its_card_and_its_vizlets_stay_on() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("holoframe-hidden", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle"]);
    assert_eq!(bench.count("Hide"), 0, "it is off");
    bench.click_power(racing);

    bench.click("Hide");
    bench.frame(Vec::new());
    assert!(bench.is_hidden(stick) && bench.is_hidden(throttle));
    assert_eq!(bench.on(), [stick, throttle]);
    assert!(bench.is_on(racing));
    assert_eq!(
        bench.count("ON, hidden"),
        3,
        "two Vizlets and the HoloFrame"
    );

    bench.click("Show");
    bench.frame(Vec::new());
    assert!(!bench.is_hidden(stick));
    assert_eq!((bench.count("ON, hidden"), bench.count("ON")), (0, 3));
}

#[test]
fn a_vizlet_in_two_running_holoframes_is_hidden_when_both_hide_it() {
    let (mut bench, [chat, stick]) = Bench::with_vizlets("holoframe-both", ["Chat", "Stick"]);
    let racing = bench.holoframe_of(&["Chat", "Stick"]);
    let flight = bench.holoframe_of(&["Stick"]);
    bench.click_power(racing);
    bench.click_power(flight);
    let hide = |bench: &mut Bench, id| {
        let action = HoloFrameAction::Hide(id, true);
        bench.app.holoframe_action(action);
        // WHY: the button beside "ON, hidden" is elsewhere, and is found where it was a frame ago.
        for _ in 0..2 {
            bench.frame(Vec::new());
        }
    };

    hide(&mut bench, racing);
    assert!(bench.is_hidden(chat) && !bench.is_hidden(stick));
    hide(&mut bench, flight);
    assert!(bench.is_hidden(stick));

    bench.click_power(flight);
    assert!(!bench.is_on(flight));
    assert!(bench.is_hidden(stick), "Racing alone has it now");
    bench.take_out(racing, stick);
    bench.frame(Vec::new());
    assert_eq!(bench.members(racing), [chat]);
    assert_eq!(bench.on(), [chat], "Stick follows Flight, which is off");
    assert!(!bench.is_hidden(stick));
}

#[test]
fn hiding_is_no_step_of_undo_and_a_restart_shows_what_was_hidden() {
    let (mut bench, [stick]) = Bench::with_vizlets("holoframe-hidden-restart", ["Stick"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.click_power(racing);
    bench.click("Hide");
    bench.undo();
    assert!(
        bench.holoframes().is_empty(),
        "it undid making the HoloFrame"
    );
    bench.press(Modifiers::COMMAND, Key::Y);

    bench.click_power(racing);
    assert!(!bench.is_hidden(stick), "turned on, it is shown");
    bench.click("Hide");
    bench.restart();
    bench.frame(Vec::new());
    assert!(bench.is_on(racing) && !bench.is_hidden(stick));
    assert_eq!(bench.on(), [stick]);
}

#[test]
fn the_holoframe_editor_hides_and_shows_it_too() {
    let (mut bench, [stick]) = Bench::with_vizlets("holoframe-editor-hide", ["Stick"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.click_power(racing);
    bench.open("New HoloFrame");

    bench.click_at(bench.on_graph("Hide"));
    bench.frame(Vec::new());
    assert!(bench.is_hidden(stick));
    bench.on_graph("hidden");
    bench.click_at(bench.on_graph("Show"));
    bench.frame(Vec::new());
    assert!(!bench.is_hidden(stick));
}

#[test]
fn the_vizlet_window_tab_sets_the_transition_and_try_shows_it() {
    let mut bench = Bench::new("transition");
    let id = bench.vizlet();
    bench.click("Library · Selected Node · Vizlet Window");
    bench.click("Vizlet Window");
    bench.frame(Vec::new());
    assert_eq!(bench.transition(id), Transition::default());
    assert_eq!(bench.count("Side"), 0, "it fades");

    bench.click("Slide");
    bench.frame(Vec::new());
    assert_eq!(bench.transition(id).kind, TransitionKind::Left);
    bench.click("Bottom");
    assert_eq!(bench.transition(id).kind, TransitionKind::Bottom);

    let is_going = |bench: &Bench| !bench.app.windows.visible()[&id].is_shown();
    bench.click("Try");
    assert!(is_going(&bench) && !bench.is_hidden(id));
    bench.until(|app| app.windows.visible()[&id].is_shown());

    bench.click("None");
    bench.frame(Vec::new());
    assert_eq!(bench.count("Seconds"), 0);
    bench.undo_outside_text();
    assert_eq!(bench.transition(id).kind, TransitionKind::Bottom);

    bench.app.switch(id, false);
    bench.frame(Vec::new());
    bench.click("Try");
    bench.app.switch(id, true);
    bench.frame(Vec::new());
    assert!(!is_going(&bench), "Try is grey while the Vizlet is off");
}
