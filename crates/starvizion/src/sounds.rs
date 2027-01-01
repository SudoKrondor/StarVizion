//! The sound files of the Audio Engrams (D105): StarVizion's own copies in its `sounds` folder, checked
//! before they can play, Listen, and what plays for an event in a Vizlet.
//!
//! Files are read and checked on a thread, never on the one that draws. What was found is kept for the
//! Vizlets that are on or open; a file that is missing or damaged stays linked and is said on its node and
//! in Problems (Krondor, 2026-12-29).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Instant;

use eframe::egui;
use starvizion_model::{Engram, EngramId, Library, NodeKind, SoundFile, VizletId, add_sound};
use starvizion_sound::{Playback, Sound, Speaker};

use crate::engram_formulas;
use crate::problems::InGraph;
use crate::runtime::Problem;
use crate::visible::Visible;

/// The sounds of the Vizlets in use. A copy is the same sounds.
#[derive(Clone)]
pub struct Sounds {
    folder: Arc<Path>,
    /// The files to read, for the thread that does.
    to_read: Sender<SoundFile>,
    /// What plays them, or why nothing can.
    speaker: Arc<Result<Speaker, String>>,
    state: Arc<Mutex<State>>,
    /// Asked to draw again when something changed on another thread.
    context: egui::Context,
}

struct State {
    /// Every file in use; `None` until it is read for the first time.
    files: HashMap<SoundFile, Option<Checked>>,
    /// Whose file is being chosen: one at a time.
    choosing: Option<EngramId>,
    /// Files chosen that are not on their Engram yet.
    chosen: Vec<(EngramId, SoundFile)>,
    /// Why the file last chosen for an Engram was not taken.
    refused: HashMap<EngramId, String>,
    /// What Listen plays, or last played.
    listening: Option<(EngramId, Playback)>,
    /// What an event played last of each Audio, in each Vizlet that is on.
    played: HashMap<(VizletId, EngramId), Played>,
    /// What every Volume is multiplied by.
    volume: f64,
    is_muted: bool,
}

/// A sound an event played in a Vizlet. It is as loud as the Vizlet is visible, and goes on unheard while that is
/// hidden (D113).
struct Played {
    playback: Playback,
    visible: Arc<Mutex<Visible>>,
}

impl Default for State {
    fn default() -> State {
        State {
            files: HashMap::new(),
            choosing: None,
            chosen: Vec::new(),
            refused: HashMap::new(),
            listening: None,
            played: HashMap::new(),
            volume: 1.0,
            is_muted: false,
        }
    }
}

impl State {
    /// The sound of `engram`, if its file is known to be good and it may be heard.
    fn playable(&self, engram: &Engram) -> Option<&Sound> {
        let checked = self.files.get(engram.sound_file()?)?.as_ref()?;
        checked.as_ref().ok().filter(|_| !self.is_muted)
    }
}

/// The lock, whether or not a thread panicked holding it: what it guards is replaced whole.
fn now_visible(visible: &Mutex<Visible>) -> MutexGuard<'_, Visible> {
    visible.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A sound that can play, or what is wrong with the file, after its name: "is missing".
type Checked = Result<Sound, String>;

/// How a Vizlet is in use: on (`true`), or open in the Editor.
pub type Use = (VizletId, bool);

/// What the node of an Audio shows of its sound.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Shown {
    /// What is wrong: with the file, with the one last chosen, or with playing it.
    pub wrong: Option<String>,
    pub can_listen: bool,
    pub is_playing: bool,
    /// Every sound is muted, so Listen is too.
    pub is_muted: bool,
    /// A file can be chosen: no other window for that is open.
    pub can_choose: bool,
}

impl Sounds {
    /// The sounds in `folder`, which is made when the first is chosen.
    pub fn start(context: &egui::Context, folder: PathBuf) -> Sounds {
        let repaint = context.clone();
        let speaker = Speaker::start(move || repaint.request_repaint())
            .inspect_err(|error| tracing::error!(%error, "sounds cannot be played"))
            .map_err(|error| format!("Sounds cannot be played: {error}"));
        let (to_read, asked) = mpsc::channel::<SoundFile>();
        let sounds = Sounds {
            folder: folder.into(),
            to_read,
            speaker: Arc::new(speaker),
            state: Arc::default(),
            context: context.clone(),
        };
        let (folder, state) = (Arc::clone(&sounds.folder), Arc::clone(&sounds.state));
        let repaint = context.clone();
        let reading = thread::Builder::new()
            .name("sound files".to_owned())
            .spawn(move || {
                for file in asked {
                    let checked = check(&folder, &file);
                    keep(&state, file, checked);
                    repaint.request_repaint();
                }
            });
        if let Err(error) = reading {
            tracing::error!(%error, "sound files cannot be read");
        }
        sounds
    }

    /// Where the copies are.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Makes these the sounds the rows of an Audio in `context` show, choose and play.
    // WHY: as the colour palette is given (`colour_picker::set_palette`): the rows are drawn in three places,
    // far from the app.
    pub fn share(&self, context: &egui::Context) {
        context.data_mut(|data| data.insert_temp(shared_id(), self.clone()));
    }

    /// The sounds shared in `context`; `None` in a test without any.
    pub fn shared(context: &egui::Context) -> Option<Sounds> {
        context.data(|data| data.get_temp(shared_id()))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps the sounds in `files` and forgets the others. Reads those not known yet, and those in
    /// `again` once more: the user may have put a file back.
    pub fn keep_only(&self, files: &HashSet<SoundFile>, again: &HashSet<SoundFile>) {
        let mut state = self.state();
        state.files.retain(|file, _| files.contains(file));
        for file in files {
            if state.files.contains_key(file) && !again.contains(file) {
                continue;
            }
            state.files.entry(file.clone()).or_insert(None);
            // WHY: it only fails when the thread could not start, which was logged.
            let _ = self.to_read.send(file.clone());
        }
    }

    /// Opens the system's window to choose a file for the Audio `engram`. The file is checked, then
    /// copied into the folder; [`Sounds::take_chosen`] then has it.
    pub fn choose(&self, engram: EngramId) {
        {
            let mut state = self.state();
            if state.choosing.is_some() {
                return;
            }
            state.choosing = Some(engram);
            state.refused.remove(&engram);
        }
        let sounds = self.clone();
        // WHY: the window blocks until it is closed, and the Vizlets go on meanwhile.
        let opened = thread::Builder::new()
            .name("choose a sound".to_owned())
            .spawn(move || {
                let path = ask_for_a_file();
                let taken = path.map(|path| (take(&sounds.folder, &path), path));
                sounds.chosen(engram, taken);
            });
        if let Err(error) = opened {
            let mut state = self.state();
            state.choosing = None;
            let why = format!("The window to choose a file could not open: {error}");
            state.refused.insert(engram, why);
        }
    }

    /// The window is closed, with what became of the file at the path chosen, if one was.
    fn chosen(&self, engram: EngramId, taken: Option<(Result<Taken, String>, PathBuf)>) {
        let mut state = self.state();
        state.choosing = None;
        match taken {
            None => {}
            Some((Ok((file, sound)), _)) => {
                state.files.insert(file.clone(), Some(Ok(sound)));
                state.chosen.push((engram, file));
            }
            Some((Err(why), path)) => {
                let name = path.file_name().unwrap_or(path.as_os_str());
                let why = format!("{} {why}", name.display());
                tracing::warn!("a sound was not taken: {why}");
                state.refused.insert(engram, why);
            }
        }
        drop(state);
        self.context.request_repaint();
    }

    /// What [`Sounds::choose`] does once the file at `path` is chosen in the system's window.
    #[cfg(test)]
    pub fn choose_at(&self, engram: EngramId, path: &Path) {
        let taken = take(&self.folder, path);
        self.chosen(engram, Some((taken, path.to_owned())));
    }

    /// The Audios an event played, each in its Vizlet, and whether each is over.
    #[cfg(test)]
    pub fn played(&self) -> Vec<(VizletId, EngramId, bool)> {
        let state = self.state();
        let played = state.played.iter();
        played
            .map(|(&(vizlet, engram), played)| (vizlet, engram, played.playback.is_over()))
            .collect()
    }

    /// The files chosen since this was last asked, each with its Engram.
    pub fn take_chosen(&self) -> Vec<(EngramId, SoundFile)> {
        std::mem::take(&mut self.state().chosen)
    }

    /// How loud every sound is from the next one on, and whether they are muted, which also stops those that
    /// play.
    pub fn set_volume(&self, volume: f64, is_muted: bool) {
        let mut state = self.state();
        state.volume = volume;
        if is_muted && !state.is_muted {
            let listening = state.listening.iter().map(|(_, playback)| playback);
            let played = state.played.values().map(|played| &played.playback);
            for playback in listening.chain(played) {
                playback.stop();
            }
        }
        state.is_muted = is_muted;
    }

    /// Plays the sound of `engram`, as its Synapse in `vizlet`, which is so `visible`, leaves it, once: from its
    /// beginning if it still plays there.
    pub fn play(&self, vizlet: VizletId, visible: Visible, engram: &Engram) {
        let mut state = self.state();
        let (Some(sound), Ok(speaker)) = (state.playable(engram), &*self.speaker) else {
            return;
        };
        let visible = Arc::new(Mutex::new(visible));
        let level = {
            let visible = Arc::clone(&visible);
            move || now_visible(&visible).level(Instant::now())
        };
        let volume = (volume_of(engram) * state.volume) as f32;
        let playback = speaker.play_at(sound, volume, level);
        let played = Played { playback, visible };
        if let Some(before) = state.played.insert((vizlet, engram.id()), played) {
            before.playback.stop();
        }
    }

    /// Has what plays in the Vizlets that are on, whose keys `visible` has, fade out and in as they do. Stops what
    /// plays in any other.
    pub fn follow(&self, visible: &HashMap<VizletId, Visible>) {
        self.state().played.retain(|(vizlet, _), played| {
            match visible.get(vizlet) {
                Some(now) => *now_visible(&played.visible) = *now,
                None => played.playback.stop(),
            }
            visible.contains_key(vizlet)
        });
    }

    /// Plays the sound of `engram` once, in place of the one Listen played before. Nothing plays if the file
    /// is not known to be good, or sounds are muted.
    pub fn listen(&self, engram: &Engram) {
        let mut state = self.state();
        let (Some(sound), Ok(speaker)) = (state.playable(engram), &*self.speaker) else {
            return;
        };
        let volume = volume_of(&engram_formulas::resolved(engram));
        let playback = speaker.play(sound, (volume * state.volume) as f32);
        if let Some((_, before)) = state.listening.replace((engram.id(), playback)) {
            before.stop();
        }
    }

    /// Stops what Listen plays.
    pub fn stop(&self) {
        if let Some((_, playback)) = &self.state().listening {
            playback.stop();
        }
    }

    /// What the node of the Audio `engram` shows.
    pub fn shown(&self, engram: &Engram) -> Shown {
        let state = self.state();
        let id = engram.id();
        let file = engram.sound_file();
        let checked = file.and_then(|file| Some((file, state.files.get(file)?.as_ref()?)));
        let playback = state.listening.as_ref().filter(|(of, _)| *of == id);
        let playback = playback.map(|(_, playback)| playback);
        let bad = checked.and_then(|(file, checked)| Some(said(file, checked.as_ref().err()?)));
        let is_good = checked.is_some_and(|(_, checked)| checked.is_ok());
        let in_vizlets = state.played.iter().filter(|((_, of), _)| *of == id);
        let mut plays = playback
            .into_iter()
            .chain(in_vizlets.map(|(_, one)| &one.playback));
        let wrong = (state.refused.get(&id).cloned())
            .or(bad)
            .or_else(|| self.speaker.as_ref().as_ref().err().cloned())
            .or_else(|| {
                Some(format!(
                    "It did not play: {}",
                    plays.find_map(Playback::failure)?
                ))
            });
        Shown {
            wrong,
            can_listen: is_good && self.speaker.is_ok() && !state.is_muted,
            is_playing: playback.is_some_and(|playback| !playback.is_over()),
            is_muted: state.is_muted,
            can_choose: state.choosing.is_none(),
        }
    }

    /// The Audios in `vizlets` whose file is missing or damaged, for the Problems drawer.
    pub fn problems(&self, library: &Library, vizlets: &[VizletId]) -> Vec<Problem> {
        let state = self.state();
        let mut problems = Vec::new();
        for &id in vizlets {
            let Some(vizlet) = library.vizlet(id) else {
                continue;
            };
            for node in vizlet.graph.nodes() {
                let NodeKind::Engram(engram) = node.kind else {
                    continue;
                };
                let engram = library.engram(engram);
                let file = engram.and_then(|engram| Some((engram, engram.sound_file()?)));
                let Some((engram, file)) = file else {
                    continue;
                };
                let Some(Some(Err(why))) = state.files.get(file) else {
                    continue;
                };
                problems.push(Problem {
                    vizlet: vizlet.name.clone(),
                    node: Some(engram.name.clone()),
                    message: said(file, why),
                    place: Some(InGraph {
                        vizlet: id,
                        node: Some(node.id),
                    }),
                });
            }
        }
        problems
    }
}

/// The Volume of an Audio whose formulas are worked out.
fn volume_of(engram: &Engram) -> f64 {
    engram.number("Volume").map_or(1.0, |volume| volume.value)
}

fn shared_id() -> egui::Id {
    egui::Id::unique("sounds")
}

fn said(file: &SoundFile, why: &str) -> String {
    format!("{file} {why}")
}

/// The files of the Audios in the Vizlet `id`.
pub fn files_of(library: &Library, id: VizletId) -> impl Iterator<Item = SoundFile> + '_ {
    let nodes = library.vizlet(id).into_iter();
    let nodes = nodes.flat_map(|vizlet| vizlet.graph.nodes());
    nodes.filter_map(|node| match node.kind {
        NodeKind::Engram(engram) => library.engram(engram)?.sound_file().cloned(),
        _ => None,
    })
}

/// Puts what was found of `file` into `state`, if it is still in use.
fn keep(state: &Mutex<State>, file: SoundFile, checked: Checked) {
    let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(known) = state.files.get_mut(&file) else {
        return;
    };
    if let Err(why) = &checked
        && known.as_ref() != Some(&checked)
    {
        tracing::warn!("the sound file {}", said(&file, why));
    }
    *known = Some(checked);
}

/// Reads and checks a file of the folder.
fn check(folder: &Path, file: &SoundFile) -> Checked {
    let bytes = read(&folder.join(file.name())).map_err(|error| match error.kind() {
        ErrorKind::NotFound => "is missing".to_owned(),
        _ => format!("could not be read: {error}"),
    })?;
    Sound::read(bytes).map_err(|error| error.to_string())
}

/// The bytes of the file at `path`, and of one that is too large only as many as show that it is.
fn read(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let most = Sound::LARGEST as u64 + 1;
    fs::File::open(path)?.take(most).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// A file of the folder, and its sound.
type Taken = (SoundFile, Sound);

/// Checks the file at `path` and copies it into `folder`. One that is there already is not copied again,
/// and another of the same name gets a number after its name.
///
/// # Errors
///
/// What is wrong with it, to be read after its name; nothing was copied then.
fn take(folder: &Path, path: &Path) -> Result<Taken, String> {
    let bytes = read(path).map_err(|error| format!("could not be read: {error}"))?;
    let sound = Sound::read(bytes.clone()).map_err(|error| error.to_string())?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let file = add_sound(folder, &name, &bytes)
        .map_err(|error| format!("could not be copied: {error}"))?;
    Ok((file, sound))
}

/// The system's own window to choose a file; `None` if none was chosen.
fn ask_for_a_file() -> Option<PathBuf> {
    let mut endings: Vec<String> = Sound::ENDINGS.map(str::to_owned).into();
    if cfg!(target_os = "linux") {
        // WHY: there `HORN.WAV` does not end in `wav`.
        endings.extend(Sound::ENDINGS.map(str::to_uppercase));
    }
    rfd::FileDialog::new()
        .set_title("Choose a sound")
        .add_filter("Sounds", &endings)
        .pick_file()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use starvizion_model::{Look, Preset, Rgba};

    use super::*;
    use crate::settings_file::tests::Folder;

    const WAV: &[u8] = include_bytes!("../../sound/tests/files/beep.wav");
    const FLAC: &[u8] = include_bytes!("../../sound/tests/files/beep.flac");

    /// A folder with the user's own files, and the `sounds` folder beside them.
    struct Bench {
        sounds: Sounds,
        own: PathBuf,
        folder: PathBuf,
        _temp: Folder,
    }

    impl Bench {
        fn new(test: &str) -> Bench {
            let temp = Folder::new(test);
            let own = temp.file().with_file_name("own");
            let folder = temp.file().with_file_name("sounds");
            fs::create_dir_all(&own).unwrap();
            Bench {
                sounds: Sounds::start(&egui::Context::default(), folder.clone()),
                own,
                folder,
                _temp: temp,
            }
        }

        fn take(&self, name: &str, bytes: &[u8]) -> Result<String, String> {
            let path = self.own.join(name);
            fs::write(&path, bytes).unwrap();
            take(&self.folder, &path).map(|(file, _)| file.to_string())
        }

        /// The names in the `sounds` folder.
        fn copies(&self) -> Vec<String> {
            let Ok(entries) = fs::read_dir(&self.folder) else {
                return Vec::new();
            };
            let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
            let mut names: Vec<String> = names.collect();
            names.sort();
            names
        }

        /// Reads the file of `engram` again and waits until what is wrong with it is `wrong`.
        fn read_until(&self, engram: &Engram, wrong: Option<&str>) {
            let files = HashSet::from([engram.sound_file().unwrap().clone()]);
            self.sounds.keep_only(&files, &files);
            let gives_up = Instant::now() + Duration::from_secs(10);
            loop {
                let shown = self.sounds.shown(engram);
                let is_read = shown.can_listen || shown.wrong.is_some();
                if is_read && shown.wrong.as_deref() == wrong {
                    assert_eq!(shown.can_listen, wrong.is_none());
                    return;
                }
                assert!(Instant::now() < gives_up, "{shown:?}, not {wrong:?}");
                thread::sleep(Duration::from_millis(5));
            }
        }
    }

    fn audio(file: &str) -> Engram {
        let preset = Preset::named("Audio").unwrap();
        let mut engram = Engram::new("Horn", preset, Look::solid(Rgba::WHITE));
        engram.set_sound_file(SoundFile::try_from(file.to_owned()).unwrap());
        engram
    }

    #[test]
    fn a_file_is_copied_once_and_another_of_its_name_beside_it() {
        let bench = Bench::new("sounds-copied");
        assert_eq!(bench.take("horn.wav", WAV).unwrap(), "horn.wav");
        assert_eq!(bench.take("horn.wav", WAV).unwrap(), "horn.wav");
        assert_eq!(bench.take("horn.wav", FLAC).unwrap(), "horn (2).wav");
        assert_eq!(bench.take("horn.wav", FLAC).unwrap(), "horn (2).wav");
        assert_eq!(bench.copies(), ["horn (2).wav", "horn.wav"]);
        assert_eq!(fs::read(bench.folder.join("horn.wav")).unwrap(), WAV);
        // A copy chosen from the folder itself is that copy.
        let copy = take(&bench.folder, &bench.folder.join("horn (2).wav")).unwrap();
        assert_eq!(copy.0.name(), "horn (2).wav");
    }

    #[test]
    fn a_file_that_cannot_play_is_refused_and_not_copied() {
        let bench = Bench::new("sounds-refused");
        let not_a_sound = "is not a WAV, MP3, Ogg Vorbis or FLAC file";
        assert_eq!(bench.take("a.wav", b"").unwrap_err(), "has no sound in it");
        assert_eq!(bench.take("a.mp3", b"hello").unwrap_err(), not_a_sound);
        let cut_off = bench.take("a.wav", &WAV[..4000]).unwrap_err();
        assert!(cut_off.starts_with("is damaged"), "{cut_off}");
        assert!(take(&bench.folder, &bench.own.join("gone.wav")).is_err());
        assert!(bench.copies().is_empty());

        let engram = audio("horn.wav");
        fs::write(bench.own.join("bad.wav"), b"hello").unwrap();
        bench
            .sounds
            .choose_at(engram.id(), &bench.own.join("bad.wav"));
        assert!(bench.sounds.take_chosen().is_empty());
        let wrong = bench.sounds.shown(&engram).wrong.unwrap();
        assert_eq!(wrong, format!("bad.wav {not_a_sound}"));
    }

    #[test]
    fn a_missing_or_damaged_file_cannot_play_until_it_is_put_back() {
        let bench = Bench::new("sounds-missing");
        let engram = audio("horn.wav");
        bench.read_until(&engram, Some("horn.wav is missing"));
        bench.sounds.listen(&engram);
        assert!(!bench.sounds.shown(&engram).is_playing, "nothing to play");

        fs::create_dir_all(&bench.folder).unwrap();
        fs::write(bench.folder.join("horn.wav"), b"").unwrap();
        bench.read_until(&engram, Some("horn.wav has no sound in it"));
        fs::write(bench.folder.join("horn.wav"), WAV).unwrap();
        bench.read_until(&engram, None);
        fs::remove_file(bench.folder.join("horn.wav")).unwrap();
        bench.read_until(&engram, Some("horn.wav is missing"));
    }

    #[test]
    fn a_vizlet_that_is_off_and_mute_stop_what_an_event_played_and_a_muted_event_is_lost() {
        let bench = Bench::new("sounds-played");
        bench.take("horn.wav", WAV).unwrap();
        let engram = audio("horn.wav");
        bench.read_until(&engram, None);
        // WHY: at 0 the test makes no noise. Without an output each is over at once, which this allows.
        bench.sounds.set_volume(0.0, false);
        let (one, other) = (VizletId::generate(), VizletId::generate());
        let seen = Visible::at_once(true, Instant::now());
        for vizlet in [one, other, one] {
            bench.sounds.play(vizlet, seen, &engram);
        }
        assert_eq!(bench.sounds.played().len(), 2, "one in each Vizlet");
        bench.sounds.follow(&HashMap::from([(other, seen)]));
        let played = bench.sounds.played();
        assert_eq!((played.len(), played[0].0), (1, other));

        bench.sounds.set_volume(0.0, true);
        let gives_up = Instant::now() + Duration::from_secs(10);
        while !bench.sounds.played()[0].2 {
            assert!(Instant::now() < gives_up, "it never stopped");
            thread::sleep(Duration::from_millis(5));
        }
        let shown = bench.sounds.shown(&engram);
        assert!(shown.is_muted && !shown.can_listen);
        bench.sounds.play(one, seen, &engram);
        bench.sounds.listen(&engram);
        assert_eq!(bench.sounds.played().len(), 1, "nothing starts");
        bench.sounds.set_volume(0.0, false);
        assert_eq!(bench.sounds.played().len(), 1, "nor later");
    }

    #[test]
    fn a_sound_that_plays_goes_on_as_visible_as_its_vizlet_is() {
        let bench = Bench::new("sounds-hidden");
        bench.take("horn.wav", WAV).unwrap();
        let engram = audio("horn.wav");
        bench.read_until(&engram, None);
        // WHY: at 0 the test makes no noise.
        bench.sounds.set_volume(0.0, false);
        let (one, other) = (VizletId::generate(), VizletId::generate());
        let now = Instant::now();
        let shown = Visible::at_once(true, now);
        for vizlet in [one, other] {
            bench.sounds.play(vizlet, shown, &engram);
        }
        let mut going = shown;
        going.turn(false, Duration::from_secs(2), now);
        bench
            .sounds
            .follow(&HashMap::from([(one, going), (other, shown)]));

        let state = bench.sounds.state();
        assert_eq!(state.played.len(), 2, "hiding stops nothing");
        let half = now + Duration::from_secs(1);
        let level = |vizlet| now_visible(&state.played[&(vizlet, engram.id())].visible).level(half);
        assert_eq!((level(one), level(other)), (0.5, 1.0));
    }

    #[test]
    fn a_file_no_longer_in_use_is_forgotten() {
        let bench = Bench::new("sounds-forgotten");
        bench.take("horn.wav", WAV).unwrap();
        let engram = audio("horn.wav");
        bench.read_until(&engram, None);
        bench.sounds.keep_only(&HashSet::new(), &HashSet::new());
        assert!(!bench.sounds.shown(&engram).can_listen);
        assert_eq!(bench.copies(), ["horn.wav"], "its copy stays");
    }
}
