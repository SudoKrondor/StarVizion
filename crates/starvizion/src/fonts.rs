//! The installed fonts a Text Engram can be drawn in (Krondor, 2026-12-21, D55).
//!
//! They are looked for once, on a thread of their own at start, and a face is read from disk the
//! first time a Text uses it. Each Vizlet window has its own egui context (D47), so a face is
//! added to every window that draws it. A font that is not installed on this computer, or asked
//! for before the search is done, is drawn in the bundled font, with bold and italic faked
//! (`docs/vizlet-and-node-system.md`, Text Properties).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::Duration;

use eframe::egui::{self, FontData, FontFamily};
use starvizion_render::{Face, TextFont};

/// How soon a window drawn in the bundled font, because the search was not done yet, looks again.
const SEARCH_POLL: Duration = Duration::from_millis(250);

/// The fonts installed on this computer, shared by the editor and every Vizlet window.
pub struct SystemFonts {
    found: OnceLock<Found>,
    /// The faces read so far, by the font asked for; `None` where it is not installed.
    faces: Mutex<HashMap<TextFont, Option<Arc<LoadedFace>>>>,
}

struct Found {
    database: fontdb::Database,
    /// Every family once, sorted as a person reads a list: capitals ignored.
    families: Vec<String>,
}

/// A face read from disk.
struct LoadedFace {
    /// Its font name, and its family's, in egui's fonts.
    name: String,
    data: Arc<FontData>,
    /// The face really is bold, or italic; otherwise that is faked.
    bold: bool,
    italic: bool,
}

impl SystemFonts {
    /// Starts looking for the installed fonts, on a thread of its own.
    pub fn search() -> Arc<SystemFonts> {
        let fonts = Arc::new(SystemFonts {
            found: OnceLock::new(),
            faces: Mutex::default(),
        });
        let filling = Arc::clone(&fonts);
        let spawned = thread::Builder::new()
            .name("fonts".to_owned())
            .spawn(move || {
                let found = Found::on_this_computer();
                tracing::info!(
                    families = found.families.len(),
                    faces = found.database.len(),
                    "installed fonts found"
                );
                assert!(
                    filling.found.set(found).is_ok(),
                    "only this thread fills in the fonts"
                );
            });
        if let Err(error) = spawned {
            // WHY: Texts are still drawn, in the bundled font; only the choice of font is lost.
            tracing::error!(%error, "installed fonts are not looked for: Texts use the bundled font");
        }
        fonts
    }

    /// Fonts that are only ever the bundled one, for tests.
    #[cfg(test)]
    pub fn none() -> Arc<SystemFonts> {
        let fonts = SystemFonts {
            found: OnceLock::new(),
            faces: Mutex::default(),
        };
        assert!(
            fonts
                .found
                .set(Found {
                    database: fontdb::Database::new(),
                    families: Vec::new(),
                })
                .is_ok(),
            "just made"
        );
        Arc::new(fonts)
    }

    /// The installed font families, sorted; `None` while they are still being looked for.
    pub fn families(&self) -> Option<&[String]> {
        self.found.get().map(|found| found.families.as_slice())
    }

    /// Whether `family` is installed; `None` while the fonts are still being looked for.
    pub fn has(&self, family: &str) -> Option<bool> {
        self.families()
            .map(|families| families.iter().any(|name| name == family))
    }

    /// The face that draws `font`, read the first time it is asked for; `None` for the bundled
    /// font, a font not installed here, or while the fonts are still being looked for.
    fn face(&self, font: &TextFont) -> Option<Arc<LoadedFace>> {
        let family = font.family.as_deref()?;
        let found = self.found.get()?;
        let mut faces = self.faces.lock().unwrap_or_else(PoisonError::into_inner);
        faces
            .entry(font.clone())
            .or_insert_with(|| found.load(family, font))
            .clone()
    }
}

impl Found {
    fn on_this_computer() -> Found {
        let mut database = fontdb::Database::new();
        database.load_system_fonts();
        let mut families: Vec<String> = database
            .faces()
            .filter_map(|face| face.families.first())
            .map(|(name, _)| name.clone())
            .collect();
        families.sort_by_cached_key(|name| (name.to_lowercase(), name.clone()));
        families.dedup();
        Found { database, families }
    }

    /// The face of `family` nearest to `font`'s bold and italic, read from disk.
    fn load(&self, family: &str, font: &TextFont) -> Option<Arc<LoadedFace>> {
        let query = fontdb::Query {
            families: &[fontdb::Family::Name(family)],
            weight: if font.bold {
                fontdb::Weight::BOLD
            } else {
                fontdb::Weight::NORMAL
            },
            stretch: fontdb::Stretch::Normal,
            style: if font.italic {
                fontdb::Style::Italic
            } else {
                fontdb::Style::Normal
            },
        };
        let id = self.database.query(&query)?;
        let info = self.database.face(id)?;
        let data = self.database.with_face_data(id, |bytes, index| {
            let mut data = FontData::from_owned(bytes.to_vec());
            data.index = index;
            data
        });
        let Some(data) = data else {
            // WHY: a font file can vanish or be unreadable; the Text is still drawn, in the
            // bundled font.
            tracing::warn!(
                family,
                "an installed font could not be read: drawn in the bundled font"
            );
            return None;
        };
        Some(Arc::new(LoadedFace {
            name: format!("{family} ({})", info.post_script_name),
            data: Arc::new(data),
            bold: info.weight >= fontdb::Weight::SEMIBOLD,
            italic: info.style != fontdb::Style::Normal,
        }))
    }
}

/// What `font` is drawn in, in `context`: its installed face once `context` has it, else the
/// bundled font with bold and italic faked. A face `context` does not have yet is added to it
/// and is used from its next pass.
pub fn face(context: &egui::Context, fonts: &SystemFonts, font: &TextFont) -> Face {
    let Some(loaded) = fonts.face(font) else {
        if font.family.is_some() && fonts.families().is_none() {
            // WHY: drawn in the bundled font until the search is done, then in its own.
            context.request_repaint_after(SEARCH_POLL);
        }
        return Face::bundled(font);
    };
    let family = FontFamily::Name(loaded.name.as_str().into());
    let installed = context.fonts(|fonts| fonts.definitions().families.contains_key(&family));
    if !installed {
        install(context, &loaded, family);
        context.request_repaint();
        return Face::bundled(font);
    }
    Face {
        family,
        fake_bold: font.bold && !loaded.bold,
        fake_italic: font.italic && !loaded.italic,
    }
}

/// Adds `loaded` to `context`'s fonts as `family`, falling back to the bundled fonts for the
/// characters it has none for (emoji, symbols).
fn install(context: &egui::Context, loaded: &LoadedFace, family: FontFamily) {
    let mut definitions = context.fonts(|fonts| fonts.definitions().clone());
    let bundled = definitions
        .families
        .get(&FontFamily::Proportional)
        .expect("egui always has a proportional family")
        .clone();
    definitions
        .font_data
        .insert(loaded.name.clone(), Arc::clone(&loaded.data));
    let chain = std::iter::once(loaded.name.clone()).chain(bundled);
    definitions.families.insert(family, chain.collect());
    context.set_fonts(definitions);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_font_and_a_missing_font_fake_bold_and_italic() {
        let fonts = SystemFonts::none();
        let context = egui::Context::default();
        for family in [None, Some("No Such Font".to_owned())] {
            let font = TextFont {
                family,
                bold: true,
                italic: false,
            };
            assert_eq!(face(&context, &fonts, &font), Face::bundled(&font));
        }
        assert_eq!(fonts.has("No Such Font"), Some(false));
    }

    /// Reads a real installed font, when this computer has one, into a context: drawn in the
    /// bundled font on the first pass, then in its own face once the context has it.
    #[test]
    fn an_installed_font_is_added_to_a_context_and_used_from_its_next_pass() {
        let found = Found::on_this_computer();
        let Some(family) = found.families.first().cloned() else {
            return;
        };
        let fonts = SystemFonts {
            found: OnceLock::new(),
            faces: Mutex::default(),
        };
        assert!(fonts.found.set(found).is_ok());
        let font = TextFont {
            family: Some(family),
            bold: false,
            italic: false,
        };
        let context = egui::Context::default();
        let mut faces = Vec::new();
        for _ in 0..2 {
            let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                faces.push(face(ui.ctx(), &fonts, &font));
            });
            output.textures_delta.clear();
        }
        assert_eq!(faces[0], Face::bundled(&font));
        assert!(
            matches!(&faces[1].family, FontFamily::Name(name) if name.starts_with(font.family.as_deref().unwrap())),
            "{faces:?}"
        );
    }
}
