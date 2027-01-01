//! HoloFrames with all their Vizlets (D113): saved to the Library and used from there, templates, files and backups.

use starvizion_model::WindowPosition;

use super::*;

impl Bench {
    /// "Stick" and "Throttle" in a HoloFrame called "Racing", all off and not loaded, seen in the LIBRARY. The windows
    /// stand apart from each other.
    fn with_racing(test: &str) -> (Bench, HoloFrameId, [VizletId; 2]) {
        let (mut bench, ids) = Bench::with_vizlets(test, ["Stick", "Throttle"]);
        let racing = bench.holoframe_of(&["Stick", "Throttle"]);
        let rename = HoloFrameAction::Rename(racing, "Racing".to_owned());
        bench.app.holoframe_action(rename);
        for (id, x) in ids.into_iter().zip([-900.0, -500.0]) {
            bench.app.open_in_editor(id);
            bench.until(|app| app.library.vizlet(id).is_some());
            let mut vizlet = bench.app.library.vizlet(id).unwrap().clone();
            vizlet.window.position = WindowPosition { x, y: 77.0 };
            bench.app.gestures.single();
            bench.app.vizlet_changed(vizlet, By::User);
            bench.app.graph_editor.close(id);
        }
        bench.click("LIBRARY");
        bench.until(|app| ids.iter().all(|&id| app.library.vizlet(id).is_none()));
        (bench, racing, ids)
    }

    /// Picks `entry` in the "···" menu of a HoloFrame's card.
    fn pick(&mut self, id: HoloFrameId, entry: &str) {
        let name = self.app.library.holoframe(id).unwrap().name.clone();
        // WHY: every card has a "···", and this one's is level with its name.
        let name = self.place_of(&name);
        let menus = self.texts.iter().filter(|(text, _)| text == "···");
        let mut menus = menus.map(|&(_, at)| at);
        let menu = menus.find(|at| (at.y - name.y).abs() < 10.0 && at.x > name.x);
        self.click_at(menu.expect("it has a menu"));
        self.click(entry);
    }

    fn holoframe_called(&self, name: &str) -> Option<HoloFrame> {
        let mut all = self.app.library.holoframes();
        all.find(|holoframe| holoframe.name == name).cloned()
    }

    /// Waits for a HoloFrame called `name`.
    fn made(&mut self, name: &str) -> HoloFrame {
        self.until(|app| app.library.holoframes().any(|it| it.name == name));
        self.holoframe_called(name).unwrap()
    }

    fn names_in(&self, holoframe: &HoloFrame) -> Vec<String> {
        let names = holoframe.vizlets().map(|id| self.name(id).unwrap());
        names.collect()
    }

    /// Where the windows of its Vizlets are, read from the database.
    fn windows_of(&mut self, holoframe: &HoloFrame) -> Vec<(f32, f32)> {
        self.restart();
        let mut database = Database::open(&self.app.database_path).unwrap();
        let vizlets = holoframe.vizlets();
        let places = vizlets.map(|id| {
            let position = database
                .read_vizlet(id)
                .unwrap()
                .vizlet
                .vizlet
                .window
                .position;
            (position.x, position.y)
        });
        places.collect()
    }

    fn picture_in_the_database(&self, id: impl Into<ItemId>) -> bool {
        let database = Database::open(&self.app.database_path).unwrap();
        database.picture(id).unwrap().is_some()
    }

    /// Takes a Vizlet out of the database while the app still lists it, so that it cannot be read.
    fn lose(&self, id: VizletId) {
        let database = Database::open(&self.app.database_path).unwrap();
        let delays = starvizion_model::Delays {
            save: Duration::ZERO,
            retry: Duration::ZERO,
        };
        // WHY: dropping it waits until the change is saved.
        Autosave::start(database, delays, |_| {})
            .unwrap()
            .delete(id);
    }
}

#[test]
fn a_saved_holoframe_makes_new_vizlets_each_time_and_goes_back_in_one_undo() {
    let (mut bench, racing, [stick, throttle]) = Bench::with_racing("whole-saved");
    bench.pick(racing, "Save to Library");
    bench.until(|app| !app.user_library.saved().is_empty());
    let summary = bench.app.user_library.saved()[0].clone();
    assert_eq!(
        (summary.kind, &*summary.name),
        (SavedKind::HoloFrame, "Racing")
    );
    assert_eq!(summary.vizlets.len(), 2);
    assert_eq!(bench.vizlets(), 2, "its own are not among the user's");
    assert!(bench.has_text("HOLOFRAME"));

    // The user's own go, and the card still has all of it.
    bench.app.gestures.single();
    bench.app.holoframe_action(HoloFrameAction::Delete(racing));
    bench.delete_from_menu(stick, "Are you sure?");
    bench.until(|app| !app.library.has_vizlet(stick));
    bench.click_id(Id::unique(("library_use", summary.id)));
    let first = bench.made("Racing");
    assert_eq!(bench.names_in(&first), ["Stick", "Throttle 2"]);
    assert!(!bench.is_on(first.id()));
    assert_eq!(bench.on(), []);
    bench.click_id(Id::unique(("library_use", summary.id)));
    let second = bench.made("Racing 2");
    assert_eq!(bench.names_in(&second), ["Stick 2", "Throttle 3"]);
    let places = |holoframe: &HoloFrame| -> Vec<GraphPosition> {
        holoframe.nodes().map(|(_, place)| place).collect()
    };
    assert_eq!(places(&first), places(&second));
    assert_eq!(bench.vizlets(), 5);

    let next = bench.app.history.next(Way::Undo).unwrap();
    assert_eq!(next, "the HoloFrame \"Racing 2\"");
    bench.undo();
    assert_eq!(bench.vizlets(), 3);
    assert!(bench.holoframe_called("Racing 2").is_none());
    bench.press(Modifiers::COMMAND, Key::Y);
    assert_eq!(bench.holoframe_called("Racing 2"), Some(second.clone()));

    let as_saved = bench.windows_of(&second);
    assert_eq!(as_saved, [(-900.0, 77.0), (-500.0, 77.0)]);
    assert_eq!(bench.holoframe_called("Racing 2"), Some(second));
    assert_eq!(bench.name(throttle).as_deref(), Some("Throttle"));
    assert_eq!(bench.app.user_library.saved(), [summary]);
}

#[test]
fn a_saved_holoframe_shows_its_vizlets_pictures_asks_before_it_goes_and_comes_back() {
    let (mut bench, racing, ids) = Bench::with_racing("whole-card");
    bench.until(|app| {
        let database = Database::open(&app.database_path).unwrap();
        ids.iter()
            .all(|&id| database.picture(id).unwrap().is_some())
    });
    bench.pick(racing, "Save to Library");
    bench.until(|app| !app.user_library.saved().is_empty());
    let summary = bench.app.user_library.saved()[0].clone();
    let has_pictures = |bench: &mut Bench| {
        for &id in &summary.vizlets {
            let mut frames = 0..1000;
            while (bench.app.card_pictures.shown(Shown::Item(id.into()), None)).is_none() {
                assert!(frames.next().is_some(), "no picture in 10 seconds");
                std::thread::sleep(Duration::from_millis(10));
                bench.frame(Vec::new());
            }
        }
    };
    has_pictures(&mut bench);

    bench.click_id(Id::unique(("library_menu", summary.id)));
    bench.click("Delete…");
    assert!(bench.has_text("HoloFrames and Vizlets made from it stay."));
    bench.click("Delete");
    bench.until(|app| app.user_library.saved().is_empty());
    assert_eq!(bench.members(racing), ids, "the user's own stays");
    bench.undo();
    assert_eq!(
        bench.app.user_library.saved(),
        std::slice::from_ref(&summary)
    );
    has_pictures(&mut bench);
    bench.restart();
    assert!(
        summary
            .vizlets
            .iter()
            .all(|&id| bench.picture_in_the_database(id))
    );
    bench.click("User");
    has_pictures(&mut bench);
}

#[test]
fn a_card_goes_where_it_belongs_and_says_so_anywhere_else() {
    let (mut bench, racing, _) = Bench::with_racing("whole-dropped");
    bench.pick(racing, "Save to Library");
    bench.until(|app| !app.user_library.saved().is_empty());
    let id = bench.app.user_library.saved()[0].id;
    let card = |bench: &Bench| {
        let card = bench
            .context
            .read_response(Id::unique(("library_card", id)));
        card.expect("it is in view").rect.center()
    };
    let vizlets = bench.place_of("+ New Vizlet");
    bench.drag_from(card(&bench), vizlets);
    assert!(bench.has_text("Racing is a HoloFrame. Drop it on HoloFrames."));
    assert_eq!(bench.vizlets(), 2);

    bench.drag_from(card(&bench), bench.place_of(NEW) + vec2(0.0, 300.0));
    bench.made("Racing 2");
    assert_eq!(bench.vizlets(), 4);
    assert!(!bench.has_text("Drop it on HoloFrames."));
}

#[test]
fn a_template_opens_in_the_editor_on_with_its_windows_as_they_stand_to_each_other() {
    let mut bench = Bench::new("whole-template");
    let template = {
        let mut templates = bench.app.library_panel.whole_templates();
        let found = templates.find(|template| template.saved.name == "Flight Deck");
        found.unwrap().clone()
    };
    assert_eq!(template.saved.kind, SavedKind::HoloFrame);
    bench.app.use_in_editor(&template.saved, None);
    let deck = bench.made("Flight Deck");

    assert_eq!(
        bench.names_in(&deck),
        ["Stick Radar", "Throttle Bar", "Button Lights"]
    );
    assert_eq!(bench.app.shell.view, View::Editor);
    let tab = bench.app.graph_editor.focused_tab();
    assert_eq!(tab.and_then(|tab| tab.holoframe()), Some(deck.id()));
    assert!(bench.is_on(deck.id()));
    assert_eq!(bench.on(), deck.vizlets().collect::<Vec<_>>());
    let its_own = deck.vizlets().map(ItemId::from);
    assert!(
        its_own
            .into_iter()
            .all(|id| !template.saved.pictured().contains(&id))
    );

    // WHY: with no monitor in a test, the corner is at 10, 10.
    let windows = bench.windows_of(&deck);
    assert_eq!(windows, [(130.0, 50.0), (10.0, 10.0), (410.0, 50.0)]);
}

#[test]
fn an_exported_holoframe_is_imported_with_its_vizlets_off_in_one_step() {
    let (mut bench, racing, ids) = Bench::with_racing("whole-exported");
    let path = bench.answers("Racing.svholoframe");
    bench.pick(racing, "Export…");
    bench.until(|_| path.exists());
    bench.until(|app| ids.iter().all(|&id| app.library.vizlet(id).is_none()));
    assert!(bench.has_text("Racing.svholoframe is exported."));

    let imports = bench.texts.iter().filter(|(text, _)| text == "Import…");
    let mut imports: Vec<Pos2> = imports.map(|&(_, at)| at).collect();
    imports.sort_by(|one, other| one.x.total_cmp(&other.x));
    assert_eq!(imports.len(), 3, "one in each column");
    bench.click_at(imports[1]);
    let new = bench.made("Racing 2");
    let said = "\"Racing 2\" is with your HoloFrames, switched off, and its 2 Vizlets are with your Vizlets.";
    assert!(bench.has_text(said), "{:?}", bench.texts);
    assert_eq!(bench.names_in(&new), ["Stick 2", "Throttle 2"]);
    assert!(!bench.is_on(new.id()) && bench.on().is_empty());
    let path_of_database = bench.app.database_path.clone();
    bench.until(|_| {
        let database = Database::open(&path_of_database).unwrap();
        let mut vizlets = new.vizlets();
        vizlets.all(|id| database.picture(id).unwrap().is_some())
    });

    bench.undo();
    assert_eq!(bench.vizlets(), 2, "one step");
    assert!(bench.holoframe_called("Racing 2").is_none());
    assert!(!bench.has_text("switched off"));

    // Dropped on the EDITOR, it shows where it is.
    bench.app.open_in_editor(ids[0]);
    bench.until(|app| app.library.vizlet(ids[0]).is_some());
    bench.drop_file(&path);
    let new = bench.made("Racing 2");
    assert_eq!(bench.app.shell.view, View::Library);
    assert!(bench.has_text(said));
    let windows = bench.windows_of(&new);
    assert_eq!(windows, [(10.0, 10.0), (410.0, 10.0)], "as they stood");
}

#[test]
fn a_holoframe_with_a_vizlet_that_cannot_be_read_is_not_saved_or_exported_and_says_which() {
    let (mut bench, racing, [_, throttle]) = Bench::with_racing("whole-unreadable");
    // WHY: so that nothing of it is still to be saved.
    bench.restart();
    bench.lose(throttle);
    let path = bench.answers("Racing.svholoframe");
    for (entry, done) in [
        ("Save to Library", "saved to the Library"),
        ("Export…", "exported"),
    ] {
        bench.pick(racing, entry);
        bench.until(|app| app.to_gather.is_empty());
        let said = format!("\"Racing\" was not {done}: its Vizlet \"Throttle\" could not be read");
        assert!(bench.has_text(&said), "{:?}", bench.texts);
        bench.click("×");
    }
    assert!(!path.exists());
    assert!(bench.app.user_library.saved().is_empty());
}

#[test]
fn a_holoframe_out_of_a_backup_takes_the_vizlets_there_are_and_brings_back_the_others() {
    let (mut bench, racing, [stick, throttle]) = Bench::with_racing("whole-backup");
    (bench.app).holoframe_action(HoloFrameAction::SetOpenAtStart(racing, true));
    bench.look_into_a_new_backup();
    bench.click("Close");
    bench.rename(stick, "Stick now");
    bench.app.gestures.single();
    bench.app.holoframe_action(HoloFrameAction::Delete(racing));
    bench.delete_from_menu(throttle, "Are you sure?");
    bench.until(|app| !app.library.has_vizlet(throttle));

    bench.click("⚙");
    bench.open_own_backup();
    let wanted = crate::backups::Wanted::HoloFrame(racing, vec![throttle]);
    bench.app.backups.take(wanted);
    bench.until(|app| app.backups.state().said.is_some());
    let said = bench.app.backups.state().said.unwrap();
    let expected = "\"Racing\" is back, switched off, with 1 Vizlet that was gone.";
    assert_eq!(said, Ok(expected.to_owned()));
    assert_eq!(bench.members(racing), [stick, throttle]);
    assert_eq!(bench.name(stick).as_deref(), Some("Stick now"));
    assert!(!bench.is_on(racing));
    let back = bench.app.library.holoframe(racing).unwrap();
    assert!(back.open_at_start, "it still starts with StarVizion");

    // It is there now, so there is a copy of it beside it, with the same Vizlets.
    bench
        .app
        .backups
        .take(crate::backups::Wanted::HoloFrame(racing, Vec::new()));
    let copy = bench.made("Racing 2");
    assert!(copy.vizlets().eq([stick, throttle]));
    assert_eq!(bench.vizlets(), 2);
    bench.app.go(Way::Undo);
    bench.app.go(Way::Undo);
    assert!(bench.holoframes().is_empty());
    assert!(!bench.app.library.has_vizlet(throttle), "one step");
}
