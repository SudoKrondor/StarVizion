//! The text size in the whole app (D115): picked, changed with the keys, and what it must not change.

use eframe::egui::Vec2;

use super::*;
use crate::text_size::TextSize;

const LARGEST: TextSize = TextSize::ALL[TextSize::ALL.len() - 1];

impl Bench {
    /// The app in a window of `pixels` at `size`.
    fn in_window(test: &str, pixels: Vec2, size: TextSize) -> Bench {
        let mut bench = Bench::new(test);
        bench.window = Some(Rect::from_min_size(pos2(300.0, 100.0), pixels));
        bench.frame(Vec::new());
        bench.size(size);
        bench
    }

    /// Picks `size` in Settings.
    fn size(&mut self, size: TextSize) {
        self.click("⚙");
        self.click(&size.label());
        self.click("Close");
    }

    /// What egui enlarges by, and what is saved.
    fn sizes(&self) -> (f32, TextSize) {
        let saved = self.app.settings.settings().text_size;
        (self.context.zoom_factor(), saved)
    }

    fn is_in_view(&self, text: &str) -> bool {
        let screen = self.context.content_rect();
        let mut found = self.texts.iter().filter(|(shown, _)| shown == text);
        found.any(|(_, at)| screen.contains(*at))
    }

    fn scroll(&mut self, over: Pos2, down: f32) {
        self.frame(vec![
            Event::PointerMoved(over),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -down),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            },
        ]);
        // WHY: egui scrolls smoothly, over several frames.
        for _ in 0..20 {
            self.frame(Vec::new());
        }
    }
}

#[test]
fn a_size_picked_in_settings_counts_at_once_and_after_a_restart() {
    let mut bench = Bench::new("text-size");
    let first = TextSize::default();
    assert_eq!(bench.sizes(), (first.factor(), first));

    bench.size(LARGEST);
    assert_eq!(bench.sizes(), (LARGEST.factor(), LARGEST));

    // WHY: a StarVizion that starts has an egui that knows nothing of before.
    bench.context = egui::Context::default();
    bench.restart();
    assert_eq!(bench.sizes(), (LARGEST.factor(), LARGEST));
}

#[test]
fn ctrl_with_plus_minus_and_0_changes_the_same_size() {
    let mut bench = Bench::new("text-size-keys");
    for (key, size) in [
        (Key::Plus, TextSize::ALL[4]),
        (Key::Equals, TextSize::ALL[5]),
        (Key::Num0, TextSize::default()),
        (Key::Minus, TextSize::ALL[2]),
    ] {
        bench.press(Modifiers::COMMAND, key);
        assert_eq!(bench.sizes(), (size.factor(), size), "{key:?}");
    }
}

#[test]
fn the_main_window_is_kept_as_large_as_it_is_whatever_the_text_size() {
    let mut bench = Bench::in_window("text-size-window", vec2(1400.0, 860.0), LARGEST);
    let is_right = |bench: &Bench| {
        let kept = bench.app.main_window.unwrap();
        let close = |one: f32, other: f32| (one - other).abs() < 0.01;
        close(kept.x, 300.0) && close(kept.width, 1400.0) && close(kept.height, 860.0)
    };
    assert!(is_right(&bench), "{:?}", bench.app.main_window);
    for _ in 0..TextSize::ALL.len() {
        // WHY: one frame at a time, as the one with a new size is measured with the one before.
        bench.frame(vec![Event::Key {
            key: Key::Minus,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        }]);
        assert!(is_right(&bench), "{:?}", bench.app.main_window);
        bench.frame(Vec::new());
        assert!(is_right(&bench), "{:?}", bench.app.main_window);
    }
}

#[test]
fn a_window_on_the_second_monitor_stays_there_at_the_start() {
    let mut bench = Bench::new("text-size-monitor");
    let monitor = Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0));
    let second = monitor.translate(vec2(1920.0, 0.0));
    bench.window = Some(Rect::from_min_size(
        pos2(3600.0, 100.0),
        vec2(1400.0, 860.0),
    ));
    bench.context = egui::Context::default();
    bench.app = started(&bench.context, &bench.folder);
    let monitors = MonitorsLink::default();
    monitors.set(vec![monitor, second]).unwrap();
    bench.app.monitors = Some(monitors);

    for _ in 0..3 {
        bench.frame(Vec::new());
        assert!(!bench.moves, "it shows on the second monitor");
    }
    assert!(bench.app.monitors.is_none(), "it was looked at");
}

#[test]
fn at_the_largest_size_settings_scrolls_and_close_stays_in_view() {
    let mut bench = Bench::in_window("text-size-settings", vec2(1400.0, 860.0), LARGEST);
    bench.click("⚙");
    bench.frame(Vec::new());
    assert!(bench.is_in_view("Close"));
    let theme = bench.place_of("Theme");
    bench.scroll(theme, 2000.0);
    assert!(bench.is_in_view("Back up now"));
    assert!(bench.is_in_view("No backups yet."));
    assert!(bench.is_in_view("Close"));
    bench.click("Close");
    assert!(!bench.has_text("Back up now"));
}

#[test]
fn at_the_largest_size_every_button_of_the_editor_can_be_reached() {
    let mut bench = Bench::in_window("text-size-editor", vec2(1400.0, 860.0), LARGEST);
    bench.vizlet();
    for button in [
        "LIBRARY",
        "EDITOR",
        "⚙",
        "+ New Vizlet",
        "+ Engram",
        "+ Synapse",
        "+ Glia",
        "+ Kinesis",
        "Make Cortex",
        "Output Log",
    ] {
        assert!(bench.is_in_view(button), "{button}: {:?}", bench.texts);
    }
    bench.click("YouTube");
    let plugins = bench.place_of("PLUGINS");
    bench.scroll(plugins, 2000.0);
    assert!(bench.is_in_view("Go live"), "the end of the left pane");
}

/// The × on the line of "Settings".
fn cross_of_settings(bench: &Bench) -> Pos2 {
    let title = bench.place_of("Settings");
    let on_its_line = |at: Pos2| (at.y - title.y).abs() < 12.0 && at.x > title.x;
    let mut crosses = bench.texts.iter().filter(|(text, _)| text == "×");
    let found = crosses.find(|(_, at)| on_its_line(*at) && at.x < title.x + 400.0);
    found.expect("it is beside the title").1
}

#[test]
fn the_cross_of_settings_stays_in_view_when_it_scrolls_and_closes_it() {
    let mut bench = Bench::new("text-size-cross");
    bench.window = Some(Rect::from_min_size(pos2(300.0, 100.0), vec2(1400.0, 500.0)));
    for _ in 0..TextSize::ALL.len() {
        bench.press(Modifiers::COMMAND, Key::Plus);
    }
    assert_eq!(bench.sizes().1, LARGEST);
    bench.click("⚙");
    bench.frame(Vec::new());
    let before = cross_of_settings(&bench);
    let theme = bench.place_of("Theme");
    bench.scroll(theme, 2000.0);
    let now = bench.texts.iter().find(|(text, _)| text == "Theme");
    assert!(now.is_none_or(|(_, at)| at.y < theme.y - 10.0), "scrolled");
    assert_eq!(cross_of_settings(&bench), before);
    assert!(bench.is_in_view("Settings") && bench.is_in_view("Close"));
    assert!(bench.context.content_rect().contains(before));

    bench.click_at(before);
    assert!(!bench.has_text("Settings") && !bench.has_text("Back up now"));
}
