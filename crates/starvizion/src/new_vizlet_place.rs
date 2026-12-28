//! Where a new Vizlet's window opens (D90): at the top right of the main monitor, and further down
//! and to the left while other new ones are still there. In egui points, as a window's settings are.

use eframe::egui::{Rect, Vec2, pos2, vec2};
use starvizion_model::WindowPosition;

/// How large a new Vizlet's window is.
pub const NEW_SIZE: Vec2 = vec2(300.0, 300.0);
/// How far it is from the top and the right edge of the screen.
const INSET: f32 = 10.0;
/// How much further down and to the left the next one is: its outline, and enough to take hold of,
/// show beside the one before.
const STEP: f32 = 30.0;

/// Where the next new window goes on `screen`, the main monitor without a taskbar, when there are
/// windows at `taken`. With every place taken it is the first one again.
pub fn place(screen: Option<Rect>, taken: &[WindowPosition]) -> WindowPosition {
    let Some(screen) = screen else {
        // WHY: the main monitor is not known only where a window cannot place itself either
        // (D52). On any other system its top left corner is most likely here.
        return WindowPosition { x: INSET, y: INSET };
    };
    let room = screen.shrink(INSET);
    let first = pos2((room.right() - NEW_SIZE.x).max(room.left()), room.top());
    let places = (0..)
        .map(|step| first + vec2(-STEP, STEP) * step as f32)
        .take_while(|&at| room.contains_rect(Rect::from_min_size(at, NEW_SIZE)));
    // WHY: not exactly there, as a window says where it is in whole screen pixels.
    let is_taken = |at: eframe::egui::Pos2| {
        let near = |a: f32, b: f32| (a - b).abs() < STEP / 2.0;
        taken
            .iter()
            .any(|other| near(other.x, at.x) && near(other.y, at.y))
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
        let mut taken = vec![at(1610.0, 10.0)];
        assert_eq!(place(screen(), &taken), at(1580.0, 40.0));

        taken.push(at(1580.0, 40.0));
        assert_eq!(place(screen(), &taken), at(1550.0, 70.0));

        taken[0] = at(200.0, 500.0);
        assert_eq!(place(screen(), &taken), at(1610.0, 10.0));
    }

    #[test]
    fn a_place_is_taken_also_when_the_window_says_it_is_a_pixel_beside_it() {
        assert_eq!(place(screen(), &[at(1609.33, 10.67)]), at(1580.0, 40.0));
    }

    #[test]
    fn it_never_leaves_the_screen_and_starts_again_when_all_places_are_taken() {
        let mut taken = Vec::new();
        for _ in 0..25 {
            let next = place(screen(), &taken);
            let window = Rect::from_min_size(pos2(next.x, next.y), NEW_SIZE);
            assert!(screen().unwrap().contains_rect(window), "{next:?}");
            assert!(!taken.contains(&next), "{next:?} twice");
            taken.push(next);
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
}
