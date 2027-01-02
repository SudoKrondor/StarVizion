//! HoloFrames in the whole app (D113): made, filled, turned on and off, deleted, undone, and back after a restart.

use starvizion_model::{GraphPosition, HoloFrame, HoloFrameId, HoloFrameNode};

use super::*;

mod follow;
mod hidden;
mod start;
mod triggers;
mod whole;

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
        holoframe.expect("it is there").vizlets().collect()
    }

    fn click_id(&mut self, id: Id) {
        let button = self.context.read_response(id).expect("it is in view");
        self.click_at(button.rect.center());
    }

    fn click_power(&mut self, id: HoloFrameId) {
        self.click_id(Id::unique(("holoframe_on_off", id)));
    }

    fn click_power_of_vizlet(&mut self, id: VizletId) {
        self.click_id(Id::unique(("vizlet_on_off", id)));
    }

    fn click_follow(&mut self, id: VizletId) {
        self.click_id(Id::unique(("vizlet_follow", id)));
    }

    fn follows(&self, id: VizletId) -> bool {
        self.app.library.follows_holoframes(id)
    }

    fn take_out(&mut self, id: HoloFrameId, vizlet: VizletId) {
        self.click_id(Id::unique(("chip", id, vizlet)));
    }

    /// Opens the card called `name` with a double-click.
    fn open(&mut self, name: &str) {
        self.double_click(name);
        // WHY: the graph is fitted into view over the first frames.
        for _ in 0..4 {
            self.frame(Vec::new());
        }
    }

    /// Where the last text `text` is: on the graph, and not in the left pane or on the tab.
    fn on_graph(&self, text: &str) -> Pos2 {
        let mut texts = self.texts.iter().rev();
        texts.find(|(shown, _)| shown == text).expect("it shows").1
    }

    /// The + on the line of the left pane that is called `name`.
    fn plus_of(&self, name: &str) -> Pos2 {
        let line = self.place_of(name).y;
        let pluses = self.texts.iter().filter(|(text, _)| text == "+");
        let distance = |at: &Pos2| (at.y - line).abs();
        let pluses = pluses.map(|(_, at)| *at);
        let nearest = pluses.min_by(|a, b| distance(a).total_cmp(&distance(b)));
        nearest.expect("one can be put in")
    }

    fn rename_holoframe(&mut self, id: HoloFrameId, name: &str) {
        let rename = HoloFrameAction::Rename(id, name.to_owned());
        self.app.holoframe_action(rename);
        self.frame(Vec::new());
    }

    /// How wide the HoloFrame's own node is in its editor.
    fn node_width(&self, id: HoloFrameId) -> f32 {
        self.app.graph_editor.holoframe_node_width(id)
    }

    /// Clicks what has the id `id` on the graph.
    fn click_on_graph(&mut self, id: Id) {
        // WHY: Remove on a node is found by an id that leads to its own.
        let own = self.context.data(|data| data.get_temp::<Id>(id));
        let id = own.unwrap_or(id);
        let button = self.context.read_response(id).expect("it is in view");
        let to_screen = self.context.layer_transform_to_global(button.layer_id);
        self.click_at(to_screen.unwrap_or_default() * button.rect.center());
    }

    fn drag_from(&mut self, from: Pos2, to: Pos2) {
        self.frame(vec![Event::PointerMoved(from)]);
        self.button(from, true);
        for step in [0.3, 0.7, 1.0] {
            self.frame(vec![Event::PointerMoved(from + (to - from) * step)]);
        }
        self.button(to, false);
        self.frame(Vec::new());
    }

    fn places(&self, id: HoloFrameId) -> Vec<(HoloFrameNode, GraphPosition)> {
        self.app.library.holoframe(id).unwrap().nodes().collect()
    }

    fn is_on(&self, id: HoloFrameId) -> bool {
        self.app.windows.on().has_holoframe(id)
    }

    fn on(&self) -> &[VizletId] {
        self.app.windows.switched_on()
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
fn a_holoframe_turns_on_its_vizlets_and_off_all_but_those_another_keeps_on() {
    let (mut bench, [chat, stick, throttle]) =
        Bench::with_vizlets("holoframe-on", ["Chat", "Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Chat", "Stick"]);
    let flight = bench.holoframe_of(&["Stick", "Throttle"]);
    bench.click_power_of_vizlet(chat);

    bench.click_power(racing);
    assert_eq!(bench.on(), [chat, stick]);
    bench.click_power(flight);
    assert_eq!(bench.on(), [chat, stick, throttle]);
    assert!(bench.is_on(racing) && bench.is_on(flight), "both at once");

    bench.click_power(racing);
    assert_eq!(bench.on(), [stick, throttle], "Flight has Stick");
    bench.click_power(flight);
    assert_eq!(bench.on(), []);
}

#[test]
fn a_vizlet_of_a_running_holoframe_is_turned_off_and_on_by_hand_only_without_following_it() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("holoframe-by-hand", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle"]);
    bench.click_power(racing);
    bench.click_power_of_vizlet(stick);
    assert_eq!(bench.on(), [stick, throttle], "grayed out");

    bench.click_follow(stick);
    bench.click_power_of_vizlet(stick);
    assert_eq!(bench.on(), [throttle]);
    assert!(bench.is_on(racing));
    bench.click_power_of_vizlet(stick);
    bench.click_power(racing);
    assert_eq!(bench.on(), [stick], "it does not follow");
}

#[test]
fn a_vizlet_put_in_a_running_holoframe_goes_on_and_one_taken_out_stays_on() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("holoframe-running", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.click_power(racing);

    bench.drag("Throttle", bench.place_of("New HoloFrame"));
    assert_eq!(bench.on(), [stick, throttle]);
    bench.take_out(racing, stick);
    assert_eq!(bench.on(), [stick, throttle], "or OBS would lose it");
    bench.undo();
    assert_eq!(bench.members(racing), [stick, throttle]);
    bench.click_power(racing);
    assert_eq!(bench.on(), [], "it follows again");

    bench.click_power(racing);
    bench.take_out(racing, stick);
    bench.click_power(racing);
    assert_eq!(bench.on(), [stick], "it is in none");
}

#[test]
fn a_deleted_vizlet_is_back_in_its_holoframes_with_one_undo() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("holoframe-vizlet-deleted", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle"]);
    let flight = bench.holoframe_of(&["Stick"]);
    bench.click_power(racing);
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

    // It follows HoloFrames that are off when it comes back.
    bench.click_power(racing);
    bench.undo();
    assert_eq!(bench.members(racing), [stick, throttle]);
    assert_eq!(bench.on(), []);
}

#[test]
fn a_vizlet_without_follow_that_was_off_when_deleted_comes_back_off_into_a_running_holoframe() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("holoframe-vizlet-off", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick", "Throttle"]);
    bench.click_power(racing);
    bench.click_follow(stick);
    bench.click_power_of_vizlet(stick);

    bench.delete_from_menu(stick, "HoloFrame \"New HoloFrame\".");
    bench.undo();
    assert_eq!(bench.members(racing), [stick, throttle]);
    assert_eq!(bench.on(), [throttle]);
}

#[test]
fn a_deleted_holoframe_goes_off_and_comes_back_off_and_its_vizlets_stay() {
    let (mut bench, [stick]) = Bench::with_vizlets("holoframe-deleted", ["Stick"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.click_power(racing);
    let menu = |bench: &Bench| {
        let mut texts = bench.texts.iter().rev();
        texts.find(|(text, _)| text == "···").unwrap().1
    };

    bench.click_at(menu(&bench));
    bench.click("Delete…");
    bench.frame(Vec::new());
    assert!(bench.has_text("Delete this HoloFrame?"));
    let closes =
        "the windows of the Vizlets that follow it close, unless another HoloFrame keeps them on.";
    assert!(bench.has_text(closes), "{:?}", bench.texts);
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
    bench.click_power_of_vizlet(chat);
    bench.click_power(racing);
    let before = bench.on().to_vec();

    bench.restart();
    assert_eq!(bench.members(racing), [throttle, chat, stick]);
    assert_eq!(bench.members(flight), [stick]);
    assert!(bench.is_on(racing) && !bench.is_on(flight));
    assert_eq!(bench.on(), before);

    bench.click_power(racing);
    assert_eq!(bench.on(), [], "also the one the user had turned on");
}

#[test]
fn a_double_click_on_a_card_opens_the_editor_and_what_is_done_there_is_on_the_card() {
    let (mut bench, [chat, stick, throttle]) =
        Bench::with_vizlets("holoframe-editor", ["Chat", "Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.open("New HoloFrame");
    assert_eq!(bench.app.shell.view, View::Editor);
    let tab = bench.app.graph_editor.focused_tab();
    assert_eq!(tab, Some(EditorTab::HoloFrame { holoframe: racing }));
    assert!(bench.has_text("1 Vizlet") && !bench.has_text("Input sources"));

    bench.click_at(bench.plus_of("Chat"));
    assert_eq!(bench.members(racing), [stick, chat]);
    let before = bench.on_graph("Stick");
    bench.click_at(before + vec2(0.0, 60.0));
    bench.press(Modifiers::NONE, Key::Delete);
    assert_eq!(bench.members(racing), [chat]);
    assert_eq!(bench.vizlets(), 3, "only taken out");
    bench.click_on_graph(Id::unique(("holoframe_take_out", racing, chat)));
    assert_eq!(bench.members(racing), []);
    assert!(bench.has_text("Drag Vizlets here"));

    for left in [vec![chat], vec![stick, chat], vec![stick]] {
        bench.undo();
        assert_eq!(bench.members(racing), left);
    }
    bench.press(Modifiers::COMMAND, Key::Y);
    bench.click("LIBRARY");
    bench.take_out(racing, chat);
    bench.drag("Throttle", bench.place_of("New HoloFrame"));
    bench.app.shell.view = View::Editor;
    bench.frame(Vec::new());
    assert_eq!(bench.members(racing), [stick, throttle]);
    assert!(bench.has_text("2 Vizlets"));
}

#[test]
fn a_holoframe_is_turned_on_in_its_editor() {
    let (mut bench, [stick]) = Bench::with_vizlets("holoframe-editor-on", ["Stick"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.open("New HoloFrame");
    let power = Id::unique(("holoframe_on_off", racing));
    bench.click_on_graph(power);
    assert!(bench.is_on(racing));
    assert_eq!(bench.on(), [stick]);
    bench.click_on_graph(power);
    assert_eq!(bench.on(), []);
}

/// Where the round button, the button that hides, if it is there, and the name are: on the card, or on the graph.
fn buttons(bench: &Bench, id: HoloFrameId) -> (Rect, Option<Pos2>, Pos2) {
    let power = Id::unique(("holoframe_on_off", id));
    let power = bench.context.read_response(power).expect("it is in view");
    let to_screen = bench.context.layer_transform_to_global(power.layer_id);
    let mut texts = bench.texts.iter();
    let hide = texts.find(|(text, _)| text == "Hide" || text == "Show");
    let power = to_screen.unwrap_or_default() * power.rect;
    (power, hide.map(|it| it.1), bench.on_graph("New HoloFrame"))
}

/// Where the button is that starts it with StarVizion.
fn place_of_start(bench: &Bench, id: HoloFrameId) -> Rect {
    let start = Id::unique(("holoframe_start", id));
    let start = bench.context.read_response(start).expect("it is in view");
    let to_screen = bench.context.layer_transform_to_global(start.layer_id);
    to_screen.unwrap_or_default() * start.rect
}

/// Sets it to start with StarVizion and back, turns it on, hides it, shows it and turns it off, with the mouse where
/// the buttons were at first.
fn click_through(bench: &mut Bench, id: HoloFrameId) {
    let (power, hide, name) = buttons(bench, id);
    assert_eq!(hide, None, "there is nothing to hide while it is off");
    let start = place_of_start(bench, id);
    assert!(start.left() > power.right() && start.size() == power.size());
    for _ in 0..2 {
        bench.click_at(start.center());
        assert_eq!(buttons(bench, id), (power, None, name));
        assert_eq!(place_of_start(bench, id), start);
    }
    bench.click_at(power.center());
    let (on, hide, _) = buttons(bench, id);
    let hide = hide.expect("it is on");
    assert_eq!(on, power);
    for is_hidden in [true, false, true, false] {
        bench.click_at(hide);
        assert_eq!(bench.app.windows.holoframe(id).is_hidden(), is_hidden);
        let (now, word, still) = buttons(bench, id);
        assert_eq!((now, still), (power, name), "hidden: {is_hidden}");
        assert_eq!(place_of_start(bench, id), start, "hidden: {is_hidden}");
        assert!(word.unwrap().distance(hide) < 1.0, "hidden: {is_hidden}");
    }
    bench.click_at(power.center());
    assert!(!bench.is_on(id));
    assert_eq!(buttons(bench, id), (power, None, name));
}

#[test]
fn the_buttons_and_the_name_stay_where_they_are_at_every_text_size() {
    let (mut bench, [_]) = Bench::with_vizlets("holoframe-still", ["Stick"]);
    let racing = bench.holoframe_of(&["Stick"]);
    for _ in 0..3 {
        click_through(&mut bench, racing);
        bench.press(Modifiers::COMMAND, Key::Minus);
        // WHY: the columns take a few frames to fit another text size.
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
    }
    bench.open("New HoloFrame");
    for _ in 0..4 {
        click_through(&mut bench, racing);
        bench.press(Modifiers::COMMAND, Key::Plus);
        for _ in 0..4 {
            bench.frame(Vec::new());
        }
    }
}

#[test]
fn the_node_says_what_the_holoframe_is_in_badges_and_keeps_its_width() {
    let (mut bench, [_]) = Bench::with_vizlets("holoframe-badges", ["Stick"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.rename_holoframe(racing, "A name that is much too long for the title bar");
    bench.open("A name that is much too long for the title bar");
    let badges = |bench: &Bench| {
        let words = bench.texts.iter().map(|(text, _)| text.as_str());
        let words = words.filter(|text| ["ON", "OFF", "hidden"].contains(text));
        words.map(str::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(badges(&bench), ["OFF"]);
    let width = bench.node_width(racing);
    bench
        .app
        .holoframe_action(HoloFrameAction::Switch(racing, true));
    bench.frame(Vec::new());
    bench.frame(Vec::new());
    assert_eq!(badges(&bench), ["ON"]);
    assert_eq!(bench.node_width(racing), width);
    bench
        .app
        .holoframe_action(HoloFrameAction::Hide(racing, true));
    bench.frame(Vec::new());
    bench.frame(Vec::new());
    assert_eq!(badges(&bench), ["ON", "hidden"]);
    assert_eq!(bench.node_width(racing), width);
}

#[test]
fn a_drag_that_starts_on_a_button_of_its_node_moves_nothing() {
    let (mut bench, [stick]) = Bench::with_vizlets("holoframe-held", ["Stick"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.open("New HoloFrame");
    bench
        .app
        .holoframe_action(HoloFrameAction::Switch(racing, true));
    bench.frame(Vec::new());
    bench.frame(Vec::new());
    let before = bench.app.library.holoframe(racing).unwrap().clone();
    let on_graph = |bench: &Bench, id: Id| {
        let own = bench.context.data(|data| data.get_temp::<Id>(id));
        let button = bench.context.read_response(own.unwrap_or(id)).unwrap();
        let to_screen = bench.context.layer_transform_to_global(button.layer_id);
        to_screen.unwrap_or_default() * button.rect.center()
    };
    let buttons = [
        Id::unique(("holoframe_on_off", racing)),
        Id::unique(("holoframe_start", racing)),
        Id::unique(("holoframe_take_out", racing, stick)),
    ];
    let mut held = buttons.map(|id| on_graph(&bench, id)).to_vec();
    held.push(bench.place_of("Hide"));
    for at in held {
        bench.drag_from(at, at + vec2(70.0, 50.0));
        assert_eq!(*bench.app.library.holoframe(racing).unwrap(), before);
        assert!(bench.is_on(racing));
    }
}

#[test]
fn nodes_dropped_and_dragged_stay_where_they_are_and_a_drag_is_one_undo() {
    let (mut bench, [stick, throttle]) =
        Bench::with_vizlets("holoframe-places", ["Stick", "Throttle"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.open("New HoloFrame");
    let first = bench.places(racing);

    let target = pos2(1200.0, 900.0);
    bench.drag("Throttle", target);
    assert_eq!(bench.members(racing), [stick, throttle]);
    let dropped = bench.places(racing);
    assert_eq!(dropped[..2], first);
    let title = bench.on_graph("Throttle");
    assert!(title.distance(target) < 100.0, "{title:?}");

    let from = bench.on_graph("Stick") + vec2(0.0, 60.0);
    bench.drag_from(from, from + vec2(90.0, 45.0));
    let moved = bench.places(racing);
    assert!(moved[1].1.x > dropped[1].1.x && moved[1].1.y > dropped[1].1.y);
    assert_eq!((&moved[0], &moved[2]), (&dropped[0], &dropped[2]));
    let view = bench.app.graph_editor.places()[&racing.into()];

    bench.restart();
    assert_eq!(bench.places(racing), moved);
    let tab = bench.app.graph_editor.focused_tab();
    assert_eq!(tab, Some(EditorTab::HoloFrame { holoframe: racing }));
    assert_eq!(bench.app.graph_editor.places()[&racing.into()], view);

    let from = bench.on_graph("New HoloFrame");
    bench.drag_from(from, from + vec2(0.0, 120.0));
    assert_ne!(bench.places(racing), moved);
    bench.undo();
    assert_eq!(bench.places(racing), moved);
}

#[test]
fn a_holoframes_tab_takes_its_new_name_and_goes_with_it() {
    let (mut bench, [stick]) = Bench::with_vizlets("holoframe-tab", ["Stick"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.open("New HoloFrame");
    bench.double_click("New HoloFrame");
    bench.frame(vec![Event::Text("Racing".to_owned())]);
    bench.press(Modifiers::NONE, Key::Enter);
    let named = bench.texts.iter().filter(|(text, _)| text == "Racing");
    assert_eq!(named.count(), 2, "on the tab and on its node");

    let picture = bench.on_graph("Stick") + vec2(0.0, 60.0);
    bench.time += 1.0;
    bench.frame(vec![Event::PointerMoved(picture)]);
    for pressed in [true, false, true, false] {
        bench.button(picture, pressed);
    }
    bench.until(|app| app.library.vizlet(stick).is_some());
    let tab = bench.app.graph_editor.focused_tab();
    assert_eq!(tab, Some(EditorTab::Vizlet(stick)));

    let tabs = |bench: &Bench| bench.app.graph_editor.layout().iter_all_tabs().count();
    let before = tabs(&bench);
    bench.app.holoframe_action(HoloFrameAction::Delete(racing));
    bench.frame(Vec::new());
    assert_eq!(tabs(&bench), before - 1);
    assert!(!bench.app.graph_editor.places().contains_key(&racing.into()));
}

#[test]
fn a_vizlet_is_put_in_and_taken_out_in_the_vizlet_window_tab() {
    let (mut bench, [stick]) = Bench::with_vizlets("holoframe-member-of", ["Stick"]);
    bench.click(NEW);
    let racing = bench.holoframes()[0].id();
    bench.app.open_in_editor(stick);
    bench.app.shell.right_folded = false;
    bench.app.shell.right_tab = RightTab::VizletWindow;
    bench.frame(Vec::new());
    bench.frame(Vec::new());

    bench.click("No HoloFrame");
    bench.click("New HoloFrame");
    assert_eq!(bench.members(racing), [stick]);
    bench.click_at(bench.on_graph("New HoloFrame"));
    assert_eq!(bench.members(racing), [], "the list stayed open");
    bench.click("+ New HoloFrame…");
    let holoframes = bench.holoframes();
    let mut others = holoframes.iter().filter(|it| it.id() != racing);
    let second = others.next().expect("one was made").id();
    assert_eq!(bench.members(second), [stick]);
    assert_eq!(bench.app.shell.view, View::Editor);
    assert!(bench.has_text("New HoloFrame 2"));

    bench.press(Modifiers::NONE, Key::Escape);
    bench.undo();
    assert!(bench.app.library.holoframe(second).is_none());
    bench.undo();
    assert_eq!(bench.members(racing), [stick]);
    bench.undo();
    assert_eq!(bench.members(racing), []);
}
