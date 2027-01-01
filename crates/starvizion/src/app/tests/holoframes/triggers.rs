//! Show/hide triggers (D113), set with clicks. YouTube is not connected here, so its one lasting state is off.

use starvizion_model::{PluginState, ShowKind, ShowWhen};

use super::*;
use crate::vizlet_windows::HoloFrameState;

impl Bench {
    fn when(&self, id: HoloFrameId) -> ShowWhen {
        self.app.library.holoframe(id).unwrap().show_when.clone()
    }

    fn plugins_in(&self, id: HoloFrameId) -> Vec<String> {
        let holoframe = self.app.library.holoframe(id).unwrap();
        holoframe.plugins().map(str::to_owned).collect()
    }

    fn state(&self, id: HoloFrameId) -> HoloFrameState {
        self.app.windows.holoframe(id)
    }
}

fn connected(kind: ShowKind) -> ShowWhen {
    let mut when = ShowWhen::new(kind);
    let state = PluginState {
        plugin: "youtube".to_owned(),
        state: "connected".to_owned(),
    };
    when.set(&state, true);
    when
}

#[test]
fn a_plugin_put_in_the_holoframe_editor_hides_its_vizlets_and_the_user_cannot_show_them() {
    let (mut bench, [stick]) = Bench::with_vizlets("trigger-holoframe", ["Stick"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.click_power(racing);
    bench.open("New HoloFrame");
    assert!(!bench.has_text("Hide while"), "there is no plugin in it");

    bench.click_at(bench.plus_of("YouTube"));
    assert_eq!(bench.plugins_in(racing), ["youtube"]);
    assert_eq!(bench.when(racing), connected(ShowKind::HideWhile));
    for _ in 0..4 {
        bench.frame(Vec::new());
    }
    assert!(bench.has_text("Connected"), "{:?}", bench.texts);
    assert_eq!(bench.state(racing), HoloFrameState::Shown);

    bench.click_at(bench.on_graph("Show while"));
    assert_eq!(bench.when(racing), connected(ShowKind::ShowWhile));
    bench.until(|app| app.windows.holoframe(racing) == HoloFrameState::HiddenByTrigger);
    assert!(bench.app.windows.is_hidden(stick));
    assert_eq!(bench.on(), [stick]);
    bench.click_at(bench.on_graph("Show"));
    assert_eq!(bench.state(racing), HoloFrameState::HiddenByTrigger, "grey");

    bench.undo();
    assert_eq!(bench.when(racing), connected(ShowKind::HideWhile));
    bench.until(|app| app.windows.holoframe(racing) == HoloFrameState::Shown);
    bench.undo();
    assert_eq!(bench.plugins_in(racing), [""; 0]);
    assert_eq!(bench.when(racing), ShowWhen::new(ShowKind::HideWhile));
}

#[test]
fn a_plugin_is_dropped_where_it_is_let_go_and_taken_out_with_its_cross_or_delete() {
    let (mut bench, [_]) = Bench::with_vizlets("trigger-plugin-node", ["Stick"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.open("New HoloFrame");

    let target = pos2(700.0, 900.0);
    bench.drag("YouTube", target);
    assert_eq!(bench.when(racing), connected(ShowKind::HideWhile));
    let title = bench.on_graph("YouTube");
    assert!(title.distance(target) < 100.0, "{title:?}");

    let cross = Id::unique(("holoframe_take_plugin_out", racing, "youtube".to_owned()));
    bench.click_on_graph(cross);
    assert_eq!(bench.plugins_in(racing), [""; 0]);
    assert!(bench.when(racing).states().is_empty());
    let said = "YouTube is removed from this graph";
    assert!(bench.has_text(said), "its ticked state went with it");

    bench.undo();
    assert!(!bench.has_text(said));
    bench.frame(Vec::new());
    bench.click_at(bench.on_graph("YouTube"));
    bench.press(Modifiers::NONE, Key::Delete);
    assert_eq!(bench.plugins_in(racing), [""; 0]);
    assert_eq!(bench.members(racing).len(), 1, "the Vizlet stays");
}

#[test]
fn a_trigger_is_there_after_a_restart_and_hides_from_the_start() {
    let (mut bench, [stick]) = Bench::with_vizlets("trigger-restart", ["Stick"]);
    let racing = bench.holoframe_of(&["Stick"]);
    bench.click_power(racing);
    bench.open("New HoloFrame");
    bench.click_at(bench.plus_of("YouTube"));
    let places = bench.places(racing);
    let when = connected(ShowKind::ShowWhile);
    let action = HoloFrameAction::SetShowWhen(racing, when.clone());
    bench.app.holoframe_action(action);
    bench.restart();
    bench.until(|app| !app.windows.visible().is_empty());

    assert_eq!(bench.when(racing), when);
    assert_eq!(bench.places(racing), places);
    assert!(bench.app.windows.is_hidden(stick));
    assert!(!bench.app.windows.visible()[&stick].is_on_the_way(std::time::Instant::now()));
}

#[test]
fn the_vizlet_window_tab_sets_a_vizlets_own_trigger() {
    let mut bench = Bench::new("trigger-vizlet");
    let id = bench.vizlet();
    bench.click("Library · Selected Node · Vizlet Window");
    bench.click("Vizlet Window");
    bench.frame(Vec::new());
    let when = |bench: &Bench| bench.app.library.vizlet(id).unwrap().show_when.clone();
    assert!(!bench.has_text("Connected"), "it is always shown");

    bench.click("Show while");
    bench.frame(Vec::new());
    assert!(bench.has_text("Tick a state. Until then it is always shown."));
    bench.click("Connected");
    assert_eq!(when(&bench), connected(ShowKind::ShowWhile), "YouTube's");
    bench.until(|app| app.windows.is_hidden(id));
    assert_eq!(bench.on(), [id]);
    let why = bench.app.windows.why_hidden(id, &bench.app.library);
    assert_eq!(why.unwrap(), "Hidden by its own trigger.");

    bench.click("Always");
    bench.until(|app| !app.windows.is_hidden(id));
    bench.undo_outside_text();
    assert_eq!(when(&bench), connected(ShowKind::ShowWhile));
    bench.undo_outside_text();
    assert_eq!(when(&bench), ShowWhen::new(ShowKind::ShowWhile));
}
