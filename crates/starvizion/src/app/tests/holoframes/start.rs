//! "Start this HoloFrame with StarVizion" (D120), set with clicks and seen after a restart.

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

    /// Closes the main window, as its × does. Returns what StarVizion tells it then.
    fn quit(&mut self) -> Vec<ViewportCommand> {
        let mut input = RawInput::default();
        let root = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
        root.events.push(egui::ViewportEvent::Close);
        let app = &mut self.app;
        let mut output = self.context.clone().run_ui(input, |ui| {
            let mut frame = eframe::Frame::_new_kittest();
            app.logic(&ui.ctx().clone(), &mut frame);
            app.ui(ui, &mut frame);
        });
        output.textures_delta.clear();
        self.app.on_exit(None);
        output.viewport_output[&ViewportId::ROOT].commands.clone()
    }

    /// Sets the start setting of the Vizlet itself.
    fn set_opens_itself(&mut self, id: VizletId) {
        let mut vizlet = self.app.library.vizlet(id).unwrap().clone();
        vizlet.window.open_at_start = true;
        self.app.library.insert_vizlet(vizlet.clone());
        (self.app).library_changed(vec![Item::Vizlet(vizlet)], By::User);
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
fn a_vizlet_that_also_starts_itself_opens_once_and_goes_off_with_its_holoframe() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("holoframe-start-both", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Throttle", "Stick"]);
    bench.click_id(Bench::start_id(racing));
    bench.set_opens_itself(stick);

    bench.restart();
    bench.frame(Vec::new());
    assert_eq!(bench.on(), [stick, throttle], "each once");
    assert!(bench.opens_itself(stick) && !bench.opens_itself(throttle));
    bench.click("LIBRARY");
    bench.click_power(racing);
    assert_eq!(bench.on(), []);
}

#[test]
fn a_vizlet_without_follow_turned_off_by_hand_stays_off_after_a_restart() {
    for starts in [true, false] {
        let (mut bench, [stick, throttle, chat]) =
            Bench::with_vizlets("holoframe-by-hand-restart", ["Stick", "Throttle", "Chat"]);
        let racing = bench.holoframe_of(&["Stick", "Throttle", "Chat"]);
        if starts {
            bench.click_id(Bench::start_id(racing));
        }
        bench.click_power(racing);
        bench.click_follow(stick);
        bench.click_power_of_vizlet(stick);

        bench.restart();
        bench.frame(Vec::new());

        assert!(bench.is_on(racing));
        assert_eq!(bench.on(), [throttle, chat], "the rest, as they were");
        assert!(!bench.follows(stick) && bench.follows(chat), "kept");
    }
}

#[test]
fn the_start_setting_of_a_vizlet_is_kept_and_counts_only_without_follow() {
    let (mut bench, [stick]) = Bench::with_vizlets("holoframe-own-start", ["Stick"]);
    bench.holoframe_of(&["Stick"]);
    bench.set_opens_itself(stick);
    bench.restart();
    bench.frame(Vec::new());
    assert_eq!(bench.on(), [], "its HoloFrame is off");
    bench.app.open_in_editor(stick);
    bench.until(|app| app.library.vizlet(stick).is_some());
    assert!(bench.opens_itself(stick));

    bench.click("LIBRARY");
    bench.click_follow(stick);
    bench.restart();
    bench.frame(Vec::new());
    assert_eq!(bench.on(), [stick]);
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

/// Alan's steps, 2027-01-02: only some of the Vizlets went off.
#[test]
fn a_holoframe_turned_off_after_a_restart_turns_all_its_vizlets_off() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("holoframe-off-all", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle"]);
    bench.click_id(Bench::start_id(racing));
    bench.set_opens_itself(stick);

    bench.restart();
    bench.frame(Vec::new());
    assert_eq!(bench.on(), [stick, throttle]);
    bench.click("LIBRARY");
    bench.click_power(racing);
    assert_eq!(bench.on(), [], "after the first restart");

    // Out, off by hand, and in again while the HoloFrame is on.
    bench.click_power(racing);
    (bench.app).holoframe_action(HoloFrameAction::TakeOut(racing, stick));
    bench.frame(Vec::new());
    bench.click_power_of_vizlet(stick);
    assert_eq!(bench.on(), [throttle]);
    (bench.app).holoframe_action(HoloFrameAction::PutIn(racing, stick, None));
    bench.frame(Vec::new());
    assert_eq!(bench.on(), [throttle, stick]);
    bench.click_power(racing);
    assert_eq!(bench.on(), [], "after out and in");

    bench.click_power(racing);
    bench.restart();
    bench.frame(Vec::new());
    assert_eq!(bench.on().len(), 2);
    bench.click("LIBRARY");
    bench.click_power(racing);
    assert_eq!(bench.on(), [], "after the second restart");
}

#[test]
fn a_vizlet_turned_on_by_hand_before_it_went_into_a_holoframe_goes_off_with_it() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("holoframe-off-by-hand", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Throttle"]);
    bench.click_power_of_vizlet(stick);
    bench.click_power(racing);
    bench.drag("Stick", bench.place_of("New HoloFrame"));
    assert_eq!(bench.on(), [stick, throttle]);
    bench.click_power(racing);
    assert_eq!(bench.on(), []);
}

/// The windows themselves go in `own_window.rs`, all of them, as the program ends.
#[test]
fn closing_starvizion_keeps_what_is_on_for_the_next_start_also_what_follows_a_holoframe() {
    let (mut bench, [stick, throttle, chat]) =
        Bench::with_vizlets("holoframe-quit", ["Stick", "Throttle", "Chat"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle"]);
    let flight = bench.holoframe_of(&["Chat"]);
    bench.click_power(racing);
    bench.click_follow(throttle);
    for _ in 0..2 {
        let commands = bench.quit();
        assert!(!commands.contains(&ViewportCommand::CancelClose), "it may");
        bench.restart();
        bench.frame(Vec::new());
        assert!(bench.is_on(racing) && !bench.is_on(flight));
        assert_eq!(bench.on(), [stick, throttle]);
        assert!(bench.follows(stick) && !bench.follows(throttle));
        assert!(bench.follows(chat));
    }
}
