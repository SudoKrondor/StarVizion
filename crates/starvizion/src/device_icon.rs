//! The temporary icons of devices and plugins (D61): the mockup's, drawn with egui's painter, and
//! the guess which one a device gets.

use eframe::egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, epaint::PathShape,
    vec2,
};
use starvizion_model::DeviceIcon;

/// Every icon the user can pick, with its name.
pub const ICONS: [(DeviceIcon, &str); 8] = [
    (DeviceIcon::LeftStick, "Left stick"),
    (DeviceIcon::RightStick, "Right stick"),
    (DeviceIcon::Throttle, "Throttle"),
    (DeviceIcon::Pedals, "Pedals"),
    (DeviceIcon::Wheel, "Wheel"),
    (DeviceIcon::Gamepad, "Gamepad"),
    (DeviceIcon::ButtonBox, "Button box"),
    (DeviceIcon::Other, "Something else"),
];

/// The icon that fits what a device calls itself, by the words in it. Only general words: which
/// makes and models there are is not StarVizion's to know.
pub fn guess(model: &str) -> DeviceIcon {
    let model = model.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| model.contains(word));
    let is_left = model
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| matches!(word, "l" | "left" | "lh"));
    let is_right = model
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| matches!(word, "r" | "right" | "rh"));
    if has(&["throttle", "quadrant"]) {
        DeviceIcon::Throttle
    } else if has(&["pedal", "rudder"]) {
        DeviceIcon::Pedals
    } else if has(&["wheel"]) {
        DeviceIcon::Wheel
    } else if has(&["gamepad", "game pad", "controller", "x-box", "xbox"]) {
        DeviceIcon::Gamepad
    } else if has(&["button", "panel", "box"]) {
        DeviceIcon::ButtonBox
    } else if is_left {
        DeviceIcon::LeftStick
    } else if is_right || has(&["stick"]) {
        DeviceIcon::RightStick
    } else {
        DeviceIcon::Other
    }
}

/// Draws `icon` into `rect`.
pub fn paint(painter: &Painter, rect: Rect, icon: DeviceIcon, colour: Color32) {
    let pen = Pen {
        painter,
        rect,
        colour,
    };
    match icon {
        DeviceIcon::LeftStick => pen.stick(|x| x),
        DeviceIcon::RightStick => pen.stick(|x| SIZE - x),
        DeviceIcon::Throttle => {
            pen.closed(&[
                (6., 44.),
                (6., 36.),
                (12., 31.),
                (36., 31.),
                (42., 36.),
                (42., 44.),
            ]);
            pen.line(&[(17., 31.), (20., 16.)]);
            pen.line(&[(31., 31.), (29., 20.)]);
            pen.block((12., 6.), (27., 16.), 3.);
            pen.block((26., 12.), (38., 21.), 3.);
        }
        DeviceIcon::Pedals => {
            for x in [0., 21.] {
                pen.closed(&[(8. + x, 8.), (19. + x, 8.), (21. + x, 32.), (6. + x, 32.)]);
                pen.line(&[(10. + x, 15.), (17. + x, 15.)]);
                pen.line(&[(10. + x, 21.), (17. + x, 21.)]);
                pen.line(&[(13. + x, 32.), (13. + x, 41.)]);
            }
            pen.line(&[(4., 41.), (44., 41.)]);
        }
        DeviceIcon::Wheel => {
            pen.circle((24., 24.), 19.);
            pen.circle((24., 24.), 5.);
            pen.line(&[(5.5, 21.), (19., 23.)]);
            pen.line(&[(42.5, 21.), (29., 23.)]);
            pen.line(&[(24., 29.), (24., 43.)]);
        }
        DeviceIcon::Gamepad => {
            pen.block((5., 13.), (43., 33.), 9.);
            pen.line(&[(15., 18.), (15., 26.)]);
            pen.line(&[(11., 22.), (19., 22.)]);
            pen.circle((31., 25.), 1.5);
            pen.circle((35., 20.), 1.5);
        }
        DeviceIcon::ButtonBox => {
            pen.block((5., 9.), (43., 39.), 4.);
            for x in [14., 24., 34.] {
                pen.circle((x, 18.), 3.);
                pen.circle((x, 30.), 3.);
            }
        }
        DeviceIcon::Other => {
            pen.block((8., 16.), (40., 40.), 4.);
            pen.line(&[(24., 16.), (24., 6.)]);
            pen.line(&[(17., 28.), (31., 28.)]);
            pen.line(&[(24., 21.), (24., 35.)]);
        }
    }
}

/// Draws a plugin's icon, two letters on its colour.
pub fn paint_letters(painter: &Painter, rect: Rect, letters: &str, fill: Color32) {
    let scale = rect.width() / SIZE;
    let body = Rect::from_center_size(rect.center(), vec2(42.0, 34.0) * scale);
    painter.rect_filled(body, 10.0 * scale, fill);
    let font = FontId::proportional(19.0 * scale);
    painter.text(
        body.center(),
        Align2::CENTER_CENTER,
        letters,
        font,
        Color32::WHITE,
    );
}

/// The icons are laid out on a square this large.
const SIZE: f32 = 48.0;

/// Draws in an icon's own coordinates.
struct Pen<'a> {
    painter: &'a Painter,
    rect: Rect,
    colour: Color32,
}

impl Pen<'_> {
    /// A stick seen from its left; `x` mirrors it.
    fn stick(&self, x: impl Fn(f32) -> f32) {
        let mirrored =
            |points: &[(f32, f32)]| points.iter().map(|p| (x(p.0), p.1)).collect::<Vec<_>>();
        self.block((6., 38.), (42., 44.), 2.);
        self.closed(&mirrored(&[(14., 38.), (17., 33.), (31., 33.), (34., 38.)]));
        self.line(&mirrored(&[(21., 32.), (19., 26.)]));
        self.line(&mirrored(&[(27., 32.), (26., 26.)]));
        // WHY: only the outline, because egui fills no shape that bends inwards.
        self.outline(&mirrored(&[
            (18., 26.),
            (12., 11.),
            (13., 6.),
            (17., 3.),
            (23., 2.),
            (27., 5.),
            (27., 11.),
            (30., 22.),
            (26., 26.),
        ]));
        self.line(&mirrored(&[(26., 12.), (31., 13.5), (29., 18.5)]));
        self.circle((x(18.5), 8.), 2.);
    }

    fn at(&self, (x, y): (f32, f32)) -> Pos2 {
        self.rect.min + vec2(x, y) * self.scale()
    }

    fn scale(&self) -> f32 {
        self.rect.width() / SIZE
    }

    fn stroke(&self) -> Stroke {
        Stroke::new(2.0 * self.scale(), self.colour)
    }

    fn fill(&self) -> Color32 {
        self.colour.gamma_multiply(0.2)
    }

    fn line(&self, points: &[(f32, f32)]) {
        let points = points.iter().map(|&point| self.at(point)).collect();
        self.painter.add(Shape::line(points, self.stroke()));
    }

    fn outline(&self, points: &[(f32, f32)]) {
        let points = points.iter().map(|&point| self.at(point)).collect();
        self.painter
            .add(PathShape::closed_line(points, self.stroke()));
    }

    /// A filled shape; it has to be convex.
    fn closed(&self, points: &[(f32, f32)]) {
        let points = points.iter().map(|&point| self.at(point)).collect();
        let shape = PathShape::convex_polygon(points, self.fill(), self.stroke());
        self.painter.add(shape);
    }

    fn block(&self, min: (f32, f32), max: (f32, f32), corner: f32) {
        let rect = Rect::from_min_max(self.at(min), self.at(max));
        let corner = corner * self.scale();
        let (fill, stroke) = (self.fill(), self.stroke());
        self.painter
            .rect(rect, corner, fill, stroke, StrokeKind::Middle);
    }

    fn circle(&self, centre: (f32, f32), radius: f32) {
        let (centre, radius) = (self.at(centre), radius * self.scale());
        self.painter
            .circle(centre, radius, self.fill(), self.stroke());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_is_guessed_from_the_words_in_the_model() {
        for (model, icon) in [
            ("Left flight stick", DeviceIcon::LeftStick),
            ("L-VPC Stick MT-50", DeviceIcon::LeftStick),
            ("Gladiator EVO R", DeviceIcon::RightStick),
            ("Joystick", DeviceIcon::RightStick),
            ("Throttle - HOTAS", DeviceIcon::Throttle),
            ("T-Rudder", DeviceIcon::Pedals),
            ("Racing Wheel", DeviceIcon::Wheel),
            ("Wireless Controller", DeviceIcon::Gamepad),
            ("Button Box", DeviceIcon::ButtonBox),
            ("T.16000M", DeviceIcon::Other),
            ("", DeviceIcon::Other),
        ] {
            assert_eq!(guess(model), icon, "{model}");
        }
    }
}
