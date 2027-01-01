//! "+ New Vizlet from template" and the list it opens (`docs/ui-layout.md`, Graph editor): the Vizlets that come with
//! StarVizion, each with its picture, its name, and what it shows and needs. One click on one makes the user's own.

use std::sync::Arc;

use eframe::egui::{
    self, CornerRadius, Galley, Id, PopupCloseBehavior, Rect, Role, Sense, TextStyle, Ui, Vec2,
    WidgetInfo, vec2,
};
use starvizion_model::{ItemId, TemplateSummary};

use crate::card;
use crate::card_pictures::{PictureOf, Shown};
use crate::theme;

/// A picture's side.
const PICTURE: f32 = 84.0;
/// The width of the name and the text beside a picture.
const WORDS: f32 = 220.0;
/// Around the picture and the words, and between them.
const PADDING: f32 = 6.0;
const ROW: f32 = PICTURE + WORDS + 3.0 * PADDING;
/// Between two rows, and between the two columns.
const BETWEEN: f32 = 4.0;
/// What the list leaves free of the window: its own frame, and a little beside and under it.
const MARGIN: f32 = 40.0;
const ROUNDING: u8 = 4;

/// The templates of Vizlets, and what gives their pictures. That is asked only while the list is open.
pub struct Templates<'a> {
    pub vizlets: &'a [TemplateSummary],
    pub picture_of: &'a mut PictureOf<'a>,
}

/// The button, with its list while that is open. Returns the template picked.
pub(super) fn button(ui: &mut Ui, templates: Templates<'_>) -> Option<ItemId> {
    let button = ui.button("+ New Vizlet from template");
    let popup = egui::Popup::from_toggle_button_response(&button)
        // WHY: a click between two of them, or on the scroll bar, must not close the list.
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside);
    let window = ui.ctx().content_rect();
    let room = vec2(window.width(), window.bottom() - button.rect.bottom()) - Vec2::splat(MARGIN);
    popup.show(|ui| list(ui, templates, room))?.inner
}

/// The templates, in two columns if there is `room`.
fn list(ui: &mut Ui, templates: Templates<'_>, room: Vec2) -> Option<ItemId> {
    if templates.vizlets.is_empty() {
        ui.label("The templates could not be read.");
        return None;
    }
    ui.spacing_mut().item_spacing = Vec2::splat(BETWEEN);
    let columns = if room.x < 2.0 * ROW + BETWEEN { 1 } else { 2 };
    let words: Vec<Words> = (templates.vizlets.iter())
        .map(|template| Words::of(ui, template))
        .collect();
    let highest = words.iter().map(Words::height).fold(PICTURE, f32::max);
    let size = vec2(ROW, highest + 2.0 * PADDING);
    let mut picked = None;
    // WHY: a popup is given about 400 pixels, however much room there is, and the rest would be out of sight.
    ui.set_max_height(room.y);
    egui::ScrollArea::vertical()
        .id_salt("template_list")
        .max_height(room.y)
        .show(ui, |ui| {
            let rows: Vec<_> = templates.vizlets.iter().zip(words).collect();
            for row in rows.chunks(columns) {
                ui.horizontal(|ui| {
                    for (template, words) in row {
                        if entry(ui, size, template, words, templates.picture_of) {
                            picked = Some(template.saved.id);
                        }
                    }
                });
            }
        });
    if picked.is_some() {
        ui.close();
    }
    picked
}

/// A template's name, and what it shows and needs, laid out.
struct Words {
    name: Arc<Galley>,
    description: Arc<Galley>,
}

impl Words {
    fn of(ui: &Ui, template: &TemplateSummary) -> Words {
        let visuals = ui.visuals();
        let lay_out = |text: &str, style: TextStyle, colour| {
            let font = style.resolve(ui.style());
            ui.painter().layout(text.to_owned(), font, colour, WORDS)
        };
        Words {
            name: lay_out(
                &template.saved.name,
                TextStyle::Button,
                visuals.strong_text_color(),
            ),
            description: lay_out(&template.description, TextStyle::Body, visuals.text_color()),
        }
    }

    fn height(&self) -> f32 {
        self.name.size().y + BETWEEN + self.description.size().y
    }
}

/// One template. Returns whether it was clicked.
fn entry(
    ui: &mut Ui,
    size: Vec2,
    template: &TemplateSummary,
    words: &Words,
    picture_of: &mut PictureOf<'_>,
) -> bool {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let response = ui.interact(rect, entry_id(template.saved.id), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &template.saved.name));
    if response.hovered() || response.has_focus() {
        let painter = ui.painter();
        painter.rect_filled(rect, ROUNDING, ui.visuals().widgets.hovered.weak_bg_fill);
        let line = (1.0, theme::palette(ui.ctx()).hot);
        painter.rect_stroke(rect, ROUNDING, line, egui::StrokeKind::Inside);
    }
    let inside = rect.shrink(PADDING);
    let poster = Rect::from_min_size(inside.min, Vec2::splat(PICTURE));
    let picture = picture_of(Shown::Item(template.saved.id));
    card::paint_poster(ui, poster, picture.as_ref(), CornerRadius::same(ROUNDING));
    let at = poster.right_top() + vec2(PADDING, 0.0);
    let under = at + vec2(0.0, words.name.size().y + BETWEEN);
    let colour = ui.visuals().text_color();
    ui.painter().galley(at, words.name.clone(), colour);
    ui.painter()
        .galley(under, words.description.clone(), colour);
    response.clicked()
}

fn entry_id(template: ItemId) -> Id {
    Id::unique(("template_list", template))
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton, RawInput, Shape, pos2};
    use starvizion_model::SavedKind;

    use super::*;

    /// The list, opened with its button, in a window of `size`: where each template is, and every text with its place.
    fn drawn(size: Vec2, vizlets: &[TemplateSummary]) -> (Vec<Rect>, Vec<(String, Rect)>) {
        let context = crate::theme::main_window_context();
        let mut texts = Vec::new();
        let at = pos2(30.0, 15.0);
        let press = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let mut events = vec![Event::PointerMoved(at), press(true), press(false)].into_iter();
        for _ in 0..8 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                events: events.next().into_iter().collect(),
                ..RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                let templates = Templates {
                    vizlets,
                    picture_of: &mut |_| None,
                };
                button(ui, templates);
            });
            output.textures_delta.clear();
            texts = (output.shapes.iter())
                .filter_map(|clipped| match &clipped.shape {
                    Shape::Text(text) => {
                        let rect = Rect::from_min_size(text.pos, text.galley.size());
                        Some((text.galley.text().to_owned(), rect))
                    }
                    _ => None,
                })
                .collect();
        }
        let places = vizlets
            .iter()
            .filter_map(|template| context.read_response(entry_id(template.saved.id)))
            .map(|response| response.rect)
            .collect();
        (places, texts)
    }

    fn templates() -> Vec<TemplateSummary> {
        let all = crate::templates::all().into_iter();
        all.map(|template| TemplateSummary {
            saved: template.saved.summary(),
            description: template.description,
        })
        .filter(|template| template.saved.kind == SavedKind::Vizlet)
        .collect()
    }

    #[test]
    fn every_template_has_its_name_and_all_of_its_description_beside_its_picture() {
        let vizlets = templates();
        let (places, texts) = drawn(vec2(1200.0, 800.0), &vizlets);
        assert_eq!(places.len(), vizlets.len(), "all in view");
        assert_eq!(places[0].top(), places[1].top(), "two columns");
        for (template, place) in vizlets.iter().zip(places) {
            for text in [&template.saved.name, &template.description] {
                let found = texts
                    .iter()
                    .find(|(shown, at)| shown == text && place.contains_rect(*at));
                assert!(found.is_some(), "{text} is not in {place:?}: {texts:?}");
            }
        }
    }

    #[test]
    fn a_small_window_has_one_column_that_scrolls() {
        let size = vec2(600.0, 300.0);
        let vizlets = templates();
        let (places, _) = drawn(size, &vizlets);
        assert!(places.len() < vizlets.len(), "the rest is scrolled to");
        assert!(places.len() > 1);
        assert!(places.iter().all(|place| place.right() < size.x));
        assert!(places.windows(2).all(|two| two[0].left() == two[1].left()));
    }

    #[test]
    fn without_templates_the_list_says_so() {
        let (_, texts) = drawn(vec2(1200.0, 800.0), &[]);
        assert!((texts.iter()).any(|(text, _)| text == "The templates could not be read."));
    }
}
