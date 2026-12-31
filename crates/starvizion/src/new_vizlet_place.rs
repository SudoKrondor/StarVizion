//! Where a new Vizlet's window opens (D90): at the top right of the main monitor, and further down
//! and to the left while other new ones are still there. The windows of a HoloFrame go there as one, as they stand to
//! each other (D113). In egui points, as a window's settings are.

use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};
use starvizion_model::{WindowPosition, WindowSettings};

/// How large a new Vizlet's window is.
pub const NEW_SIZE: Vec2 = vec2(300.0, 300.0);
/// How far it is from the top and the right edge of the screen.
const INSET: f32 = 10.0;
/// How much further down and to the left the next one is: its outline, and enough to take hold of,
/// show beside the one before.
const STEP: f32 = 30.0;

/// Where a Vizlet's window is.
pub fn area(window: &WindowSettings) -> Rect {
    let WindowSettings { position, size, .. } = window;
    let corner = pos2(position.x, position.y);
    Rect::from_min_size(corner, vec2(size.width(), size.height()))
}

/// Where the next new window, `size` large, goes on `screen`, the main monitor without a taskbar, when there are
/// windows at `taken`. With every place taken it is the first one again.
pub fn place(screen: Option<Rect>, size: Vec2, taken: &[Rect]) -> WindowPosition {
    corner_for(screen, &[Rect::from_min_size(Pos2::ZERO, size)], taken)
}

/// Where each of the new `windows` goes, which stand to each other as they are to: as one, or each as a new one by
/// itself if together they do not fit on `screen`.
pub fn place_together(
    screen: Option<Rect>,
    windows: &[Rect],
    taken: &[Rect],
) -> Vec<WindowPosition> {
    let around = around(windows);
    if screen.is_some_and(|screen| !fits(screen, around.size())) {
        let mut taken = taken.to_vec();
        let one_by_one = windows.iter().map(|window| {
            let at = place(screen, window.size(), &taken);
            taken.push(Rect::from_min_size(pos2(at.x, at.y), window.size()));
            at
        });
        return one_by_one.collect();
    }
    let corner = corner_for(screen, windows, taken);
    let moved = pos2(corner.x, corner.y) - around.min;
    let places = windows.iter().map(|window| window.min + moved);
    places
        .map(|at| WindowPosition { x: at.x, y: at.y })
        .collect()
}

fn around(windows: &[Rect]) -> Rect {
    let around = windows.iter().copied().reduce(Rect::union);
    around.unwrap_or(Rect::ZERO)
}

fn fits(screen: Rect, size: Vec2) -> bool {
    let room = screen.shrink(INSET).size();
    size.x <= room.x && size.y <= room.y
}

/// Where the top left corner of the box around `windows` goes, so that they stand at the top right of `screen`.
fn corner_for(screen: Option<Rect>, windows: &[Rect], taken: &[Rect]) -> WindowPosition {
    let (corner, size) = (around(windows).min, around(windows).size());
    let Some(screen) = screen else {
        // WHY: the main monitor is not known only where a window cannot place itself either
        // (D52). On any other system its top left corner is most likely here.
        return WindowPosition { x: INSET, y: INSET };
    };
    let room = screen.shrink(INSET);
    let first = pos2((room.right() - size.x).max(room.left()), room.top());
    let places = (0..)
        .map(|step| first + vec2(-STEP, STEP) * step as f32)
        .take_while(|&at| room.contains_rect(Rect::from_min_size(at, size)));
    // WHY: not exactly there, as a window says where it is in whole screen pixels.
    let near = |a: f32, b: f32| (a - b).abs() < STEP / 2.0;
    // WHY: by their right edges, as windows that open here are not all as wide.
    let is_taken = |at: Pos2| {
        let there = |window: &Rect| {
            let window = window.translate(at - corner);
            let mut taken = taken.iter();
            taken
                .any(|other| near(other.right(), window.right()) && near(other.top(), window.top()))
        };
        windows.iter().any(there)
    };
    let free = places.into_iter().find(|&at| !is_taken(at));
    let at = free.unwrap_or(first);
    WindowPosition { x: at.x, y: at.y }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32) -> WindowPosition {
        WindowPosition { x, y }
    }

    /// The window of a new Vizlet at that place.
    fn window(x: f32, y: f32) -> Rect {
        Rect::from_min_size(pos2(x, y), NEW_SIZE)
    }

    fn place(screen: Option<Rect>, taken: &[Rect]) -> WindowPosition {
        super::place(screen, NEW_SIZE, taken)
    }

    #[test]
    fn a_narrower_window_does_not_open_over_a_wider_one_at_the_same_corner() {
        let narrow = vec2(140.0, 300.0);
        let first = super::place(screen(), narrow, &[]);
        assert_eq!(first, at(1770.0, 10.0));

        let next = super::place(screen(), narrow, &[window(1610.0, 10.0)]);
        assert_eq!(next, at(1740.0, 40.0));
    }

    fn screen() -> Option<Rect> {
        Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1040.0)))
    }

    #[test]
    fn the_first_is_10_from_the_top_and_the_right_edge() {
        assert_eq!(place(screen(), &[]), at(1610.0, 10.0));
    }

    #[test]
    fn a_main_monitor_that_does_not_start_at_0_0_has_its_own_corner() {
        let screen = Rect::from_min_size(pos2(1920.0, 32.0), vec2(1280.0, 688.0));

        assert_eq!(place(Some(screen), &[]), at(2890.0, 42.0));
    }

    #[test]
    fn the_next_is_further_down_and_left_and_a_place_left_free_is_used_again() {
        let mut taken = vec![window(1610.0, 10.0)];
        assert_eq!(place(screen(), &taken), at(1580.0, 40.0));

        taken.push(window(1580.0, 40.0));
        assert_eq!(place(screen(), &taken), at(1550.0, 70.0));

        taken[0] = window(200.0, 500.0);
        assert_eq!(place(screen(), &taken), at(1610.0, 10.0));
    }

    #[test]
    fn a_place_is_taken_also_when_the_window_says_it_is_a_pixel_beside_it() {
        assert_eq!(place(screen(), &[window(1609.33, 10.67)]), at(1580.0, 40.0));
    }

    #[test]
    fn it_never_leaves_the_screen_and_starts_again_when_all_places_are_taken() {
        let mut taken = Vec::new();
        for _ in 0..25 {
            let next = place(screen(), &taken);
            let window = window(next.x, next.y);
            assert!(screen().unwrap().contains_rect(window), "{next:?}");
            assert!(!taken.contains(&window), "{next:?} twice");
            taken.push(window);
        }
        assert_eq!(place(screen(), &taken), at(1610.0, 10.0));
    }

    #[test]
    fn on_a_screen_smaller_than_the_window_its_top_left_corner_shows() {
        let small = Rect::from_min_size(pos2(0.0, 0.0), vec2(280.0, 200.0));

        assert_eq!(place(Some(small), &[]), at(10.0, 10.0));
    }

    #[test]
    fn with_no_monitor_known_it_is_at_the_top_left() {
        assert_eq!(place(None, &[]), at(10.0, 10.0));
    }

    /// A tall window, and a small one below and to the right of it.
    fn together() -> [Rect; 2] {
        let tall = Rect::from_min_size(pos2(-500.0, 40.0), vec2(100.0, 300.0));
        let small = Rect::from_min_size(pos2(-380.0, 240.0), vec2(200.0, 100.0));
        [tall, small]
    }

    #[test]
    fn windows_that_belong_together_go_to_the_corner_as_they_stand_to_each_other() {
        let first = place_together(screen(), &together(), &[]);
        assert_eq!(first, [at(1590.0, 10.0), at(1710.0, 210.0)]);

        let there = |places: &[WindowPosition]| -> Vec<Rect> {
            let windows = places.iter().zip(together());
            windows
                .map(|(at, window)| Rect::from_min_size(pos2(at.x, at.y), window.size()))
                .collect()
        };
        let second = place_together(screen(), &together(), &there(&first));
        assert_eq!(second, [at(1560.0, 40.0), at(1680.0, 240.0)], "beside them");
        let unknown = place_together(None, &together(), &[]);
        assert_eq!(unknown, [at(10.0, 10.0), at(130.0, 210.0)]);
        assert_eq!(place_together(screen(), &[], &[]), []);
    }

    #[test]
    fn windows_that_do_not_fit_together_open_each_as_a_new_one() {
        let mut apart = together();
        apart[1] = apart[1].translate(vec2(2500.0, 0.0));
        let places = place_together(screen(), &apart, &[]);
        assert_eq!(places, [at(1810.0, 10.0), at(1680.0, 40.0)]);
    }
}
