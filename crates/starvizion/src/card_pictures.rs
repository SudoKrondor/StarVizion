//! The still pictures on the Vizlets' cards (D60): what each Vizlet last drew.
//!
//! One is taken when a Vizlet is switched off, when the LIBRARY is opened, when StarVizion closes,
//! and once for a Vizlet that is on and has none. Never while Vizlets are only being shown (D77).
//! They are drawn, and read back, on a thread of their own, so neither the main window nor a
//! Vizlet waits. They are kept in the database, and only those of cards in view are read.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use starvizion_model::{Autosave, VizletId, WindowSize};

use crate::fonts::SystemFonts;
use crate::still;
use crate::vizlet_picture::Picture;

/// How many pictures stay in memory before those out of view are dropped.
const KEPT: usize = 100;

pub struct CardPictures {
    context: egui::Context,
    cards: HashMap<VizletId, Card>,
    /// Asked for since the last [`CardPictures::update`]: the cards in view.
    in_view: HashSet<VizletId>,
    /// What the picture last taken of each Vizlet was of, so the same is not drawn again.
    taken: HashMap<VizletId, (Picture, WindowSize)>,
    /// Duplicates that wait for the picture of what they are a copy of: from, to.
    copies: Vec<(VizletId, VizletId)>,
    /// The pictures of deleted Vizlets, as PNGs, for when Undo brings one back; `None` for one
    /// without, or whose picture is not read yet.
    deleted: HashMap<VizletId, Option<Vec<u8>>>,
    artist: Option<Artist>,
}

enum Card {
    /// Asked for, and not there yet.
    Asked,
    /// The Vizlet has no picture.
    Blank,
    Drawn(TextureHandle),
}

/// The thread that draws and reads pictures.
struct Artist {
    jobs: Sender<(VizletId, Job)>,
    done: Receiver<Done>,
    thread: JoinHandle<()>,
}

enum Job {
    Draw(Box<(Picture, WindowSize)>),
    Read(Vec<u8>),
}

struct Done {
    id: VizletId,
    /// `None` if it could not be read; the log says why.
    image: Option<ColorImage>,
    /// The picture to save, if it was drawn and not read.
    png: Option<Vec<u8>>,
}

impl CardPictures {
    /// Starts the thread, which draws Texts in `fonts` and wakes `context` for each picture.
    pub fn start(context: &egui::Context, fonts: Arc<SystemFonts>) -> CardPictures {
        let artist = Artist::start(context.clone(), fonts)
            // WHY: a card without its picture still does everything else.
            .inspect_err(|error| tracing::error!(%error, "cards have no pictures"))
            .ok();
        CardPictures {
            context: context.clone(),
            cards: HashMap::new(),
            in_view: HashSet::new(),
            taken: HashMap::new(),
            copies: Vec::new(),
            deleted: HashMap::new(),
            artist,
        }
    }

    /// The picture on a card in view; `None` if it has none, or none yet.
    pub fn of(&mut self, id: VizletId, autosave: Option<&Autosave>) -> Option<TextureHandle> {
        self.in_view.insert(id);
        match self.cards.get(&id) {
            Some(Card::Drawn(texture)) => return Some(texture.clone()),
            Some(Card::Asked | Card::Blank) => {}
            None => {
                if let Some(autosave) = autosave {
                    autosave.load_picture(id);
                    self.cards.insert(id, Card::Asked);
                }
            }
        }
        None
    }

    /// Whether the Vizlet is known to have no picture.
    pub fn is_blank(&self, id: VizletId) -> bool {
        matches!(self.cards.get(&id), Some(Card::Blank))
    }

    /// Takes a picture of what a Vizlet's window draws now, unless the last one was of the same.
    pub fn take(&mut self, id: VizletId, picture: &Picture, window: WindowSize) {
        let same = |(taken, size): &(Picture, WindowSize)| taken == picture && *size == window;
        if self.taken.get(&id).is_some_and(same) {
            return;
        }
        let now = (picture.clone(), window);
        self.taken.insert(id, now.clone());
        self.send(id, Job::Draw(Box::new(now)));
        // WHY: one that had none is not to be taken again while this one is drawn.
        if self.is_blank(id) {
            self.cards.insert(id, Card::Asked);
        }
    }

    /// Gives the duplicate `to` the picture `from` has.
    pub fn copy(&mut self, from: VizletId, to: VizletId, autosave: &Autosave) {
        self.cards.insert(to, Card::Asked);
        self.copies.push((from, to));
        autosave.load_picture(from);
    }

    /// A Vizlet is about to be deleted from the database: its picture is kept apart, in case it
    /// comes back.
    pub fn deleted(&mut self, id: VizletId, autosave: Option<&Autosave>) {
        self.cards.remove(&id);
        self.taken.remove(&id);
        self.deleted.insert(id, None);
        if let Some(autosave) = autosave {
            autosave.load_picture(id);
        }
    }

    /// A deleted Vizlet is there again, already handed over to be saved: so is its picture.
    pub fn restored(&mut self, id: VizletId, autosave: Option<&Autosave>) {
        // WHY: with none here, the database is asked once the card is in view. It still has the
        // picture if the Vizlet came back before the delete was saved.
        let Some(Some(png)) = self.deleted.remove(&id) else {
            return;
        };
        if let Some(autosave) = autosave {
            autosave.picture_changed(id, png.clone());
        }
        self.cards.insert(id, Card::Asked);
        self.read(id, Some(png));
    }

    /// Takes in what was read and drawn since the last call, and hands what was drawn over to be
    /// saved. Drops the pictures of cards out of view once there are many.
    pub fn update(&mut self, autosave: Option<&Autosave>) {
        if let Some(autosave) = autosave {
            for loaded in autosave.pictures() {
                let png = loaded.png.unwrap_or_else(|error| {
                    tracing::error!("the picture of a Vizlet was not read: {error}");
                    None
                });
                self.loaded(loaded.id, png, autosave);
            }
        }
        let done: Vec<Done> = match &self.artist {
            Some(artist) => artist.done.try_iter().collect(),
            None => Vec::new(),
        };
        for done in done {
            self.done(done, autosave);
        }
        if self.cards.len() > KEPT {
            let in_view = &self.in_view;
            self.cards.retain(|id, card| {
                in_view.contains(id) || !matches!(card, Card::Drawn(_) | Card::Blank)
            });
        }
        self.in_view.clear();
    }

    /// The database answered: `png` is the picture of the Vizlet `id`.
    fn loaded(&mut self, id: VizletId, png: Option<Vec<u8>>, autosave: &Autosave) {
        let (copies, others) = std::mem::take(&mut self.copies)
            .into_iter()
            .partition(|&(from, _)| from == id);
        self.copies = others;
        let copies: Vec<(VizletId, VizletId)> = copies;
        for to in copies.into_iter().map(|(_, to)| to) {
            // WHY: the duplicate may have been deleted meanwhile.
            if !self.cards.contains_key(&to) {
                continue;
            }
            if let Some(png) = &png {
                autosave.picture_changed(to, png.clone());
            }
            self.read(to, png.clone());
        }
        if let Some(kept) = self.deleted.get_mut(&id) {
            // WHY: one drawn since it was asked for is newer.
            *kept = kept.take().or(png);
            return;
        }
        self.read(id, png);
    }

    /// Has the picture a card waits for read. One drawn since it was asked for is newer.
    fn read(&mut self, id: VizletId, png: Option<Vec<u8>>) {
        if !matches!(self.cards.get(&id), Some(Card::Asked)) {
            return;
        }
        match png {
            Some(png) => self.send(id, Job::Read(png)),
            // WHY: the first one is being drawn.
            None if self.taken.contains_key(&id) => {}
            None => {
                self.cards.insert(id, Card::Blank);
                // WHY: a Vizlet that is on is now to be given its first one.
                self.context.request_repaint();
            }
        }
    }

    fn done(&mut self, done: Done, autosave: Option<&Autosave>) {
        let Done { id, image, png } = done;
        if let Some(kept) = self.deleted.get_mut(&id) {
            *kept = png.or(kept.take());
            return;
        }
        let drawn = png.is_some();
        if drawn && !self.taken.contains_key(&id) {
            // WHY: deleted while it was drawn, and back since.
            return;
        }
        if let (Some(png), Some(autosave)) = (png, autosave) {
            autosave.picture_changed(id, png);
        }
        if !drawn && !matches!(self.cards.get(&id), Some(Card::Asked)) {
            return;
        }
        let card = match image {
            Some(image) => {
                let name = format!("card {id}");
                Card::Drawn(
                    self.context
                        .load_texture(name, image, TextureOptions::LINEAR),
                )
            }
            None => Card::Blank,
        };
        self.cards.insert(id, card);
    }

    /// Waits for the pictures being drawn and hands them over to be saved: StarVizion closes.
    pub fn finish(&mut self, autosave: Option<&Autosave>) {
        let Some(artist) = self.artist.take() else {
            return;
        };
        let Artist { jobs, done, thread } = artist;
        drop(jobs);
        if thread.join().is_err() {
            tracing::error!("the pictures of cards could not all be drawn");
        }
        let Some(autosave) = autosave else {
            return;
        };
        for Done { id, png, .. } in done.try_iter() {
            if let Some(png) = png.filter(|_| self.taken.contains_key(&id)) {
                autosave.picture_changed(id, png);
            }
        }
    }

    fn send(&mut self, id: VizletId, job: Job) {
        let Some(artist) = &self.artist else {
            return;
        };
        if artist.jobs.send((id, job)).is_err() {
            // WHY: the thread ended by a bug of ours. Its panic was printed, and a card without
            // its picture still does everything else.
            tracing::error!("the pictures of cards are no longer drawn");
            self.artist = None;
        }
    }
}

impl Artist {
    fn start(context: egui::Context, fonts: Arc<SystemFonts>) -> std::io::Result<Artist> {
        let (jobs, to_do) = mpsc::channel();
        let (finished, done) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("card pictures".to_owned())
            .spawn(move || {
                // WHY: kept from one picture to the next, with the fonts already in it.
                let canvas = egui::Context::default();
                for (id, job) in to_do {
                    if finished.send(work(&canvas, &fonts, id, job)).is_err() {
                        return;
                    }
                    context.request_repaint();
                }
            })?;
        Ok(Artist { jobs, done, thread })
    }
}

fn work(canvas: &egui::Context, fonts: &SystemFonts, id: VizletId, job: Job) -> Done {
    match job {
        Job::Draw(drawn) => {
            let (picture, window) = *drawn;
            let image = still::draw(canvas, fonts, &picture, window);
            let png = still::to_png(&image)
                .inspect_err(|error| tracing::error!(%error, "a card's picture was not saved"))
                .ok();
            Done {
                id,
                image: Some(image),
                png,
            }
        }
        Job::Read(png) => {
            let image = still::from_png(&png)
                .inspect_err(|error| tracing::error!(%error, "a card's picture was not read"))
                .ok();
            Done {
                id,
                image,
                png: None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use eframe::egui::Color32;
    use starvizion_model::{Database, Delays, Item, Library};

    use super::*;
    use crate::graph_editor::GraphEditor;

    /// The pictures, with a database that has one Vizlet.
    struct Bench {
        folder: PathBuf,
        library: Library,
        vizlet: VizletId,
        autosave: Option<Autosave>,
        pictures: CardPictures,
        context: egui::Context,
    }

    impl Bench {
        fn new() -> Bench {
            let name = format!("starvizion-cards-{}", VizletId::generate());
            let folder = std::env::temp_dir().join(name);
            std::fs::create_dir(&folder).unwrap();
            let context = egui::Context::default();
            let mut bench = Bench {
                pictures: CardPictures::start(&context, SystemFonts::none()),
                context,
                library: Library::default(),
                vizlet: VizletId::generate(),
                autosave: None,
                folder,
            };
            bench.open();
            let item = GraphEditor::default().create_vizlet(&mut bench.library);
            let Item::Vizlet(vizlet) = item else {
                unreachable!("a Vizlet was created");
            };
            bench.vizlet = vizlet.id();
            bench.save(vizlet.id());
            bench
        }

        /// Starts as StarVizion does: nothing of a picture is in memory.
        fn open(&mut self) {
            // WHY: closed first, so everything handed over is saved.
            self.autosave = None;
            let database = Database::open(&self.folder.join("starvizion.db")).unwrap();
            let delays = Delays {
                save: Duration::from_secs(3600),
                retry: Duration::from_secs(3600),
            };
            self.autosave = Some(Autosave::start(database, delays, |_| {}).unwrap());
            self.pictures = CardPictures::start(&self.context, SystemFonts::none());
        }

        fn autosave(&self) -> &Autosave {
            self.autosave.as_ref().unwrap()
        }

        fn save(&self, id: VizletId) {
            let whole = self.library.whole_vizlet(id).unwrap();
            self.autosave().vizlet_changed(whole);
        }

        fn take(&mut self, id: VizletId, background: Color32) {
            let picture = Picture {
                layers: Vec::new(),
                background,
                typewriters: Vec::new(),
            };
            let window = WindowSize::new(100.0, 50.0).unwrap();
            self.pictures.take(id, &picture, window);
        }

        /// Looks at the cards until `done`, for 10 seconds at most.
        fn until(&mut self, done: impl Fn(&CardPictures) -> bool, looked_at: &[VizletId]) -> bool {
            for _ in 0..1000 {
                for &id in looked_at {
                    self.pictures.of(id, self.autosave.as_ref());
                }
                self.pictures.update(self.autosave.as_ref());
                if done(&self.pictures) {
                    return true;
                }
                thread::sleep(Duration::from_millis(10));
            }
            false
        }

        fn drawn(&mut self, id: VizletId) -> bool {
            self.until(|pictures| is_drawn(pictures, id), &[id])
        }

        fn close(&mut self) {
            self.pictures.finish(self.autosave.as_ref());
            self.autosave = None;
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            self.autosave = None;
            // WHY: a test folder left behind in the temporary folder harms nothing.
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    fn is_drawn(pictures: &CardPictures, id: VizletId) -> bool {
        matches!(pictures.cards.get(&id), Some(Card::Drawn(_)))
    }

    #[test]
    fn a_picture_taken_as_starvizion_closes_is_on_the_card_at_the_next_start() {
        let mut bench = Bench::new();
        let id = bench.vizlet;
        assert!(bench.until(|pictures| pictures.is_blank(id), &[id]));

        bench.take(id, Color32::RED);
        assert!(!bench.pictures.is_blank(id));
        bench.close();
        bench.open();

        assert!(bench.drawn(id));
    }

    #[test]
    fn a_duplicate_has_the_picture_of_its_original_and_keeps_it() {
        let mut bench = Bench::new();
        let id = bench.vizlet;
        bench.take(id, Color32::RED);
        assert!(bench.drawn(id));
        let copy = bench.library.duplicate_vizlet(id).unwrap().id();
        bench.save(copy);

        let autosave = bench.autosave.as_ref().unwrap();
        bench.pictures.copy(id, copy, autosave);
        assert!(bench.drawn(copy));

        bench.close();
        bench.open();
        assert!(bench.drawn(copy));
        assert!(bench.drawn(id));
    }

    #[test]
    fn a_vizlet_deleted_and_brought_back_has_its_picture() {
        let mut bench = Bench::new();
        let id = bench.vizlet;
        let whole = bench.library.whole_vizlet(id).unwrap();
        bench.take(id, Color32::RED);
        assert!(bench.drawn(id));

        bench.pictures.deleted(id, bench.autosave.as_ref());
        bench.autosave().delete(id);
        assert!(!is_drawn(&bench.pictures, id));
        let kept = |pictures: &CardPictures| pictures.deleted[&id].is_some();
        assert!(bench.until(kept, &[]));
        bench.autosave().vizlet_changed(whole);
        bench.pictures.restored(id, bench.autosave.as_ref());
        assert!(bench.drawn(id));

        bench.close();
        bench.open();
        assert!(bench.drawn(id));
    }

    #[test]
    fn the_same_is_not_drawn_twice_and_a_deleted_vizlet_gets_no_picture() {
        let mut bench = Bench::new();
        let id = bench.vizlet;
        bench.take(id, Color32::RED);
        assert!(bench.drawn(id));
        let Some(Card::Drawn(first)) = bench.pictures.cards.get(&id) else {
            unreachable!("it is drawn");
        };
        let first = first.id();
        bench.take(id, Color32::RED);
        bench.take(id, Color32::GREEN);
        let another = |pictures: &CardPictures| {
            let card = pictures.cards.get(&id);
            matches!(card, Some(Card::Drawn(texture)) if texture.id() != first)
        };
        assert!(bench.until(another, &[id]));

        bench.take(id, Color32::BLUE);
        bench.pictures.deleted(id, None);
        let artist = bench.pictures.artist.as_ref().unwrap();
        while artist.done.try_recv().is_err() {
            thread::sleep(Duration::from_millis(1));
        }
        bench.take(id, Color32::WHITE);
        bench.pictures.deleted(id, None);
        thread::sleep(Duration::from_millis(200));
        bench.pictures.update(bench.autosave.as_ref());
        assert!(!is_drawn(&bench.pictures, id));
    }
}
