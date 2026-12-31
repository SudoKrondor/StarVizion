//! HoloFrames in the whole app (D113): made, filled, turned on and off, deleted, undone, and back after a restart.

use starvizion_model::{HoloFrame, HoloFrameId};

use super::*;

const NEW: &str = "+ New HoloFrame (or drop a Vizlet here)";

impl Bench {
    /// The LIBRARY with a Vizlet for each of `names`, all off.
    fn with_vizlets<const N: usize>(test: &str, names: [&str; N]) -> (Bench, [VizletId; N]) {
        let mut bench = Bench::new(test);
        let ids = names.map(|name| {
            bench.click("LIBRARY");
            let id = bench.vizlet();
            bench.rename(id, name);
            bench.app.gestures.single();
            bench.app.switch(id, false);
            id
        });
        bench.click("LIBRARY");
        bench.frame(Vec::new());
        (bench, ids)
    }

    /// Drags the card of each of `vizlets` onto the button, the first, and then onto the new HoloFrame's card.
    fn holoframe_of(&mut self, vizlets: &[&str]) -> HoloFrameId {
        let there: Vec<HoloFrameId> = self.holoframes().iter().map(HoloFrame::id).collect();
        let (first, others) = vizlets.split_first().unwrap();
        self.drag(first, self.place_of(NEW));
        let holoframes = self.holoframes();
        let mut new = holoframes.iter().filter(|it| !there.contains(&it.id()));
        let new = new.next().expect("one was made").clone();
        for vizlet in others {
            self.drag(vizlet, self.place_of(&new.name));
        }
        new.id()
    }

    fn holoframes(&self) -> Vec<HoloFrame> {
        self.app.library.holoframes().cloned().collect()
    }

    fn members(&self, id: HoloFrameId) -> Vec<VizletId> {
        let holoframe = self.app.library.holoframe(id);
        holoframe.expect("it is there").vizlets().to_vec()
    }

    fn click_id(&mut self, id: Id) {
        let button = self.context.read_response(id).expect("it is in view");
        self.click_at(button.rect.center());
    }

    fn play(&mut self, id: HoloFrameId) {
        self.click_id(Id::unique(("holoframe_play", id)));
    }

    fn play_vizlet(&mut self, id: VizletId) {
        self.click_id(Id::unique(("vizlet_play", id)));
    }

    fn take_out(&mut self, id: HoloFrameId, vizlet: VizletId) {
        self.click_id(Id::unique(("chip", id, vizlet)));
    }

    fn is_on(&self, id: HoloFrameId) -> bool {
        self.app.windows.on().has_holoframe(id)
    }

    fn on(&self) -> &[VizletId] {
        self.app.windows.shown()
    }

    /// Deletes a Vizlet with its "···" menu, whose question is to name `holoframes`.
    fn delete_from_menu(&mut self, id: VizletId, question: &str) {
        self.click_id(Id::unique(("vizlet_menu", id)));
        self.click("Delete…");
        assert!(self.has_text(question), "{:?}", self.texts);
        self.click("Delete");
    }
}

#[test]
fn a_holoframe_is_made_with_the_button_and_filled_by_dragging_cards() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("holoframe-made", ["Stick", "Throttle"]);
    assert!(bench.has_text("No HoloFrames yet."));
    bench.click(NEW);
    let id = bench.holoframes()[0].id();
    assert!(bench.has_text("Drag Vizlets here"));

    bench.drag("Throttle", bench.place_of("Drag Vizlets here"));
    bench.drag("Stick", bench.place_of("New HoloFrame"));
    assert_eq!(bench.members(id), [throttle, stick]);
    assert_eq!(bench.on(), [], "it is off");
    bench.drag("Throttle", bench.place_of("New HoloFrame"));
    assert_eq!(bench.members(id), [throttle, stick], "each once");

    let second = bench.holoframe_of(&["Stick"]);
    assert_eq!(bench.members(second), [stick]);
    bench.take_out(id, throttle);
    assert_eq!(bench.members(id), [stick]);

    for left in [vec![throttle, stick], vec![throttle, stick]] {
        bench.undo();
        assert_eq!(bench.members(id), left);
    }
    assert!(bench.app.library.holoframe(second).is_none());
    bench.undo();
    bench.undo();
    assert_eq!(bench.members(id), []);
    bench.undo();
    assert!(bench.holoframes().is_empty());
}

#[test]
fn a_holoframe_turns_on_its_vizlets_and_off_only_those_it_turned_on() {
    let (mut bench, [chat, stick, throttle]) =
        Bench::with_vizlets("holoframe-on", ["Chat", "Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Chat", "Stick"]);
    let flight = bench.holoframe_of(&["Stick", "Throttle"]);
    bench.play_vizlet(chat);

    bench.play(racing);
    assert_eq!(bench.on(), [chat, stick]);
    bench.play(flight);
    assert_eq!(bench.on(), [chat, stick, throttle]);
    assert!(bench.is_on(racing) && bench.is_on(flight), "both at once");

    bench.play(racing);
    assert_eq!(bench.on(), [chat, stick, throttle], "Flight has Stick");
    bench.play(flight);
    assert_eq!(bench.on(), [chat], "it was on before");
}

#[test]
fn a_vizlet_of_a_running_holoframe_can_be_turned_off_and_on_by_hand() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("holoframe-by-hand", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle"]);
    bench.play(racing);

    bench.play_vizlet(stick);
    assert_eq!(bench.on(), [throttle]);
    assert!(bench.is_on(racing));
    bench.play_vizlet(stick);
    bench.play(racing);
    assert_eq!(bench.on(), [stick], "it is the user's now");
}

#[test]
fn a_vizlet_put_in_a_running_holoframe_goes_on_and_one_taken_out_goes_off() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("holoframe-running", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.play(racing);

    bench.drag("Throttle", bench.place_of("New HoloFrame"));
    assert_eq!(bench.on(), [stick, throttle]);
    bench.take_out(racing, stick);
    assert_eq!(bench.on(), [throttle]);
    bench.undo();
    assert_eq!(bench.on(), [throttle, stick], "back in, and on");
    bench.undo();
    assert_eq!(bench.on(), [stick]);
}

#[test]
fn a_deleted_vizlet_is_back_in_its_holoframes_with_one_undo() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("holoframe-vizlet-deleted", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle"]);
    let flight = bench.holoframe_of(&["Stick"]);
    bench.play(racing);
    let names = "HoloFrames \"New HoloFrame\" and \"New HoloFrame 2\".";

    bench.delete_from_menu(stick, names);
    assert_eq!(bench.vizlets(), 1);
    assert_eq!(bench.members(racing), [throttle]);
    assert_eq!(bench.members(flight), []);
    assert_eq!(bench.on(), [throttle]);

    bench.undo();
    assert_eq!(bench.name(stick).as_deref(), Some("Stick"));
    assert_eq!(bench.members(racing), [stick, throttle]);
    assert_eq!(bench.members(flight), [stick]);
    assert_eq!(bench.on(), [throttle, stick], "on, as it was");

    bench.press(Modifiers::COMMAND, Key::Y);
    assert_eq!(bench.members(flight), []);
    assert_eq!(bench.vizlets(), 1);

    // It had been turned on by a HoloFrame that is off when it comes back.
    bench.play(racing);
    bench.undo();
    assert_eq!(bench.members(racing), [stick, throttle]);
    assert_eq!(bench.on(), []);
}

#[test]
fn a_vizlet_that_was_off_when_deleted_comes_back_off_into_a_running_holoframe() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("holoframe-vizlet-off", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle"]);
    bench.play(racing);
    bench.play_vizlet(stick);

    bench.delete_from_menu(stick, "HoloFrame \"New HoloFrame\".");
    bench.undo();
    assert_eq!(bench.members(racing), [stick, throttle]);
    assert_eq!(bench.on(), [throttle]);
}

#[test]
fn a_deleted_holoframe_goes_off_and_comes_back_off_and_its_vizlets_stay() {
    let (mut bench, [stick]) = Bench::with_vizlets("holoframe-deleted", ["Stick"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.play(racing);
    let menu = |bench: &Bench| {
        let mut texts = bench.texts.iter().rev();
        texts.find(|(text, _)| text == "···").unwrap().1
    };

    bench.click_at(menu(&bench));
    bench.click("Delete…");
    bench.frame(Vec::new());
    assert!(bench.has_text("Delete this HoloFrame?"));
    assert!(bench.has_text("The Vizlets it turned on go off."));
    bench.click("Cancel");
    assert!(bench.is_on(racing));
    bench.click_at(menu(&bench));
    bench.click("Delete…");
    bench.frame(Vec::new());
    bench.click("Delete");

    assert!(bench.holoframes().is_empty());
    assert_eq!((bench.vizlets(), bench.on()), (1, &[][..]));
    bench.undo();
    assert_eq!(bench.members(racing), [stick]);
    assert!(!bench.is_on(racing));
}

#[test]
fn a_holoframe_is_renamed_in_its_menu_and_a_taken_name_is_refused() {
    let (mut bench, [_]) = Bench::with_vizlets("holoframe-renamed", ["Stick"]);
    bench.click(NEW);
    let id = bench.holoframes()[0].id();
    let rename = |bench: &mut Bench, name: &str| {
        let mut texts = bench.texts.iter().rev();
        let menu = texts.find(|(text, _)| text == "···").unwrap().1;
        bench.click_at(menu);
        bench.click("Rename…");
        bench.frame(vec![Event::Text(name.to_owned())]);
        bench.press(Modifiers::NONE, Key::Enter);
    };
    let name = |bench: &Bench| bench.app.library.holoframe(id).unwrap().name.clone();

    rename(&mut bench, "Stick");
    assert_eq!(name(&bench), "Stick", "a Vizlet may have the same name");
    bench.undo();
    assert_eq!(name(&bench), "New HoloFrame");

    bench.click(NEW);
    rename(&mut bench, "New HoloFrame");
    assert!(bench.has_text("The name \"New HoloFrame\" is already taken."));
}

#[test]
fn holoframes_are_there_after_a_restart_and_on_if_they_were() {
    let (mut bench, [chat, stick, throttle]) =
        Bench::with_vizlets("holoframe-restart", ["Chat", "Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Throttle", "Chat", "Stick"]);
    let flight = bench.holoframe_of(&["Stick"]);
    bench.play_vizlet(chat);
    bench.play(racing);
    let before = bench.on().to_vec();

    bench.restart();
    assert_eq!(bench.members(racing), [throttle, chat, stick]);
    assert_eq!(bench.members(flight), [stick]);
    assert!(bench.is_on(racing) && !bench.is_on(flight));
    assert_eq!(bench.on(), before);

    bench.play(racing);
    assert_eq!(bench.on(), [chat], "the user had turned it on");
}
