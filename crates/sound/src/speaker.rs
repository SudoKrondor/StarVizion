//! Plays sounds on the system's default output, on one thread of its own that owns the device and
//! mixes everything that plays.
//!
//! The device is opened when a sound is to be played and let go a while after the last one ended, so
//! StarVizion costs nothing while it is silent, and plays on the output that is the default by then.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use rodio::mixer::Mixer;
use rodio::{CpalError, CpalErrorKind, DeviceSinkBuilder, Player, Source};

use crate::Sound;

/// How often the thread looks whether a sound ended or was stopped, while one plays.
const LOOK: Duration = Duration::from_millis(30);
/// How long the device stays open after the last sound.
// WHY: closing and opening it between sounds that follow each other can be heard as a pop.
const KEPT_OPEN: Duration = Duration::from_secs(5);
/// How often a sound's level is asked for while it plays. No step from one to the next can be heard.
const LEVEL_EVERY: Duration = Duration::from_millis(5);
/// Silence before the first sound on a device just opened, against the same pop.
const LEAD_IN: Duration = Duration::from_millis(20);

/// Plays sounds, any number at once. Dropped, it stops them.
#[derive(Debug)]
pub struct Speaker {
    orders: Sender<Order>,
}

/// One sound being played, to stop it or to see that it is over.
#[derive(Debug, Clone)]
pub struct Playback {
    state: Arc<State>,
}

#[derive(Debug, Default)]
struct State {
    stop: AtomicBool,
    /// Set once: that it played to its end or was stopped, or why it could not be played.
    over: OnceLock<Result<(), String>>,
}

struct Order {
    sound: Sound,
    volume: f32,
    level: Box<dyn Fn() -> f32 + Send>,
    state: Arc<State>,
}

/// An open output.
struct Device {
    mixer: Mixer,
    /// Set by the system's own thread when the device is gone.
    is_lost: Arc<AtomicBool>,
    /// What keeps it open.
    _stream: Box<dyn std::any::Any>,
}

struct Playing {
    player: Player,
    state: Arc<State>,
}

impl Speaker {
    /// Starts the thread. `on_over` is called on it each time a sound is over, however it ended.
    ///
    /// # Errors
    ///
    /// If the thread cannot start.
    pub fn start(on_over: impl Fn() + Send + 'static) -> io::Result<Speaker> {
        Speaker::on(default_output, on_over)
    }

    /// A Speaker that plays on what `open` opens.
    fn on(
        open: impl Fn() -> Result<Device, String> + Send + 'static,
        on_over: impl Fn() + Send + 'static,
    ) -> io::Result<Speaker> {
        let (orders, to_play) = mpsc::channel();
        thread::Builder::new()
            .name("sound".to_owned())
            .spawn(move || play_all(&to_play, open, on_over))?;
        Ok(Speaker { orders })
    }

    /// Plays `sound` once, from its beginning, beside whatever else plays. A `volume` of 1 is as loud
    /// as the file, 0 is silent, and nothing is louder than 1.
    pub fn play(&self, sound: &Sound, volume: f32) -> Playback {
        self.play_at(sound, volume, || 1.0)
    }

    /// As [`Speaker::play`], at `level` of the volume, 0 to 1, which is asked for again and again while the sound
    /// plays: it can fade out and in, and goes on unheard at 0.
    ///
    /// `level` is called on the thread that fills the output, so it must be quick.
    pub fn play_at(
        &self,
        sound: &Sound,
        volume: f32,
        level: impl Fn() -> f32 + Send + 'static,
    ) -> Playback {
        let state = Arc::new(State::default());
        // WHY: a formula can give a volume that is not a number.
        let volume = if volume.is_nan() { 0.0 } else { volume };
        let order = Order {
            sound: sound.clone(),
            volume: volume.clamp(0.0, 1.0),
            level: Box::new(level),
            state: Arc::clone(&state),
        };
        if self.orders.send(order).is_err() {
            state.end(Err("the sound thread has stopped".to_owned()));
        }
        Playback { state }
    }
}

impl Playback {
    pub fn stop(&self) {
        self.state.stop.store(true, Ordering::Relaxed);
    }

    /// Whether it played to its end, was stopped or failed.
    pub fn is_over(&self) -> bool {
        self.state.over.get().is_some()
    }

    /// Why it could not be played, or not to its end.
    pub fn failure(&self) -> Option<&str> {
        self.state.over.get()?.as_ref().err().map(String::as_str)
    }
}

impl State {
    fn end(&self, how: Result<(), String>) {
        // WHY: a sound is over once; what it ended with first stands.
        let _ = self.over.set(how);
    }
}

/// The thread: plays each order as it comes, until the [`Speaker`] is gone.
fn play_all(
    orders: &Receiver<Order>,
    open: impl Fn() -> Result<Device, String>,
    on_over: impl Fn(),
) {
    let mut device: Option<Device> = None;
    let mut playing: Vec<Playing> = Vec::new();
    let mut last_heard = Instant::now();
    loop {
        let order = match (&device, playing.is_empty()) {
            (None, _) => orders.recv().map_err(|_| RecvTimeoutError::Disconnected),
            (Some(_), true) => orders.recv_timeout(KEPT_OPEN),
            (Some(_), false) => orders.recv_timeout(LOOK),
        };
        if matches!(order, Err(RecvTimeoutError::Disconnected)) {
            return;
        }
        if (device.as_ref()).is_some_and(|device| device.is_lost.load(Ordering::Relaxed)) {
            device = None;
            for lost in playing.drain(..) {
                let why = "the sound output went away while it played";
                tracing::warn!("a sound was cut off: {why}");
                lost.state.end(Err(why.to_owned()));
                on_over();
            }
        }
        if let Ok(order) = order {
            let state = Arc::clone(&order.state);
            match start(&mut device, &open, order) {
                Ok(started) => playing.push(started),
                Err(why) => {
                    tracing::error!("a sound could not be played: {why}");
                    state.end(Err(why));
                    on_over();
                }
            }
        }
        playing.retain(|one| {
            let goes_on = !one.player.empty() && !one.state.stop.load(Ordering::Relaxed);
            if !goes_on {
                one.state.end(Ok(()));
                on_over();
            }
            goes_on
        });
        if !playing.is_empty() {
            last_heard = Instant::now();
        } else if last_heard.elapsed() >= KEPT_OPEN {
            device = None;
        }
    }
}

/// Starts playing `order` on `device`, which is opened first if it is not.
fn start(
    device: &mut Option<Device>,
    open: impl Fn() -> Result<Device, String>,
    order: Order,
) -> Result<Playing, String> {
    let samples = (order.sound.samples()).ok_or("the file could not be decoded again")?;
    let level = order.level;
    let samples = samples
        .amplify(level())
        .periodic_access(LEVEL_EVERY, move |samples| samples.set_factor(level()));
    let is_open = device.is_some();
    let device = match device {
        Some(device) => device,
        None => device.insert(open()?),
    };
    let (player, source) = Player::new();
    player.set_volume(order.volume);
    if is_open {
        player.append(samples);
    } else {
        player.append(samples.delay(LEAD_IN));
    }
    // WHY: only now, so the device never starts on a player that is still empty.
    device.mixer.add(source);
    Ok(Playing {
        player,
        state: order.state,
    })
}

/// Opens the system's default output.
// WHY: only that one. rodio's own way tries every other output when it fails, and a sound would come out
// of a screen the user does not listen to.
fn default_output() -> Result<Device, String> {
    let is_lost = Arc::new(AtomicBool::new(false));
    let lost = Arc::clone(&is_lost);
    let on_error = move |error: CpalError| match error.kind() {
        CpalErrorKind::StreamInvalidated
        | CpalErrorKind::DeviceNotAvailable
        | CpalErrorKind::HostUnavailable => lost.store(true, Ordering::Relaxed),
        // WHY: the rest goes on playing: a crackle, or a move to another output.
        _ => tracing::debug!(%error, "sound output"),
    };
    let failed = |error| format!("the sound output could not be opened: {}", whole(&error));
    let mut stream = DeviceSinkBuilder::from_default_device()
        .map_err(failed)?
        .with_error_callback(on_error)
        .open_sink_or_fallback()
        .map_err(failed)?;
    stream.log_on_drop(false);
    tracing::debug!(config = ?stream.config(), "sound output opened");
    Ok(Device {
        mixer: stream.mixer().clone(),
        is_lost,
        _stream: Box::new(stream),
    })
}

/// `error` with what caused it, which rodio leaves out of its own words.
fn whole(error: &dyn std::error::Error) -> String {
    let causes = std::iter::successors(error.source(), |error| error.source());
    causes.fold(error.to_string(), |said, cause| format!("{said}: {cause}"))
}

#[cfg(test)]
mod tests {
    use std::num::NonZero;
    use std::sync::Mutex;
    use std::sync::atomic::AtomicUsize;

    use rodio::mixer::{self, MixerSource};

    use super::*;

    /// What an output plays, and what makes it go away.
    type Output = (MixerSource, Arc<AtomicBool>);

    /// An output without a device: the test takes the samples itself.
    #[derive(Default)]
    struct Bench {
        /// Each output opened so far.
        opened: Arc<Mutex<Vec<Output>>>,
        over: Arc<AtomicUsize>,
    }

    impl Bench {
        fn speaker(&self) -> Speaker {
            let (opened, over) = (Arc::clone(&self.opened), Arc::clone(&self.over));
            let open = move || {
                let (channels, rate) = (NonZero::new(1).unwrap(), NonZero::new(8000).unwrap());
                let (mixer, source) = mixer::mixer(channels, rate);
                let is_lost = Arc::new(AtomicBool::new(false));
                opened.lock().unwrap().push((source, Arc::clone(&is_lost)));
                Ok(Device {
                    mixer,
                    is_lost,
                    _stream: Box::new(()),
                })
            };
            let count = move || {
                over.fetch_add(1, Ordering::Relaxed);
            };
            Speaker::on(open, count).unwrap()
        }

        /// Takes samples from the last output until `done`, and returns the loudest.
        fn hear_until(&self, done: impl Fn() -> bool) -> f32 {
            let mut loudest = 0.0_f32;
            let gives_up = Instant::now() + Duration::from_secs(10);
            while !done() {
                assert!(Instant::now() < gives_up, "it never came");
                if let Some((source, _)) = self.opened.lock().unwrap().last_mut() {
                    for sample in source.take(80) {
                        loudest = loudest.max(sample.abs());
                    }
                }
                thread::sleep(Duration::from_millis(1));
            }
            loudest
        }

        fn outputs(&self) -> usize {
            self.opened.lock().unwrap().len()
        }
    }

    fn beep() -> Sound {
        Sound::read(include_bytes!("../tests/files/beep.wav").to_vec()).unwrap()
    }

    #[test]
    fn a_sound_is_heard_at_its_volume_and_is_over_at_its_end() {
        let bench = Bench::default();
        let speaker = bench.speaker();

        let whole = speaker.play(&beep(), 1.0);
        let loud = bench.hear_until(|| whole.is_over());
        let half = speaker.play(&beep(), 0.5);
        let softer = bench.hear_until(|| half.is_over());

        assert!(loud > 0.05, "{loud}");
        assert!(
            (softer * 2.0 - loud).abs() < 0.02,
            "{softer} is half {loud}"
        );
        assert_eq!((whole.failure(), half.failure()), (None, None));
        assert_eq!(bench.over.load(Ordering::Relaxed), 2);
        assert_eq!(bench.outputs(), 1, "it stays open between the two");
    }

    #[test]
    fn a_level_turned_down_and_up_while_a_sound_plays_is_heard_at_once_and_does_not_hold_it_up() {
        let bench = Bench::default();
        let speaker = bench.speaker();
        let level = Arc::new(Mutex::new(0.0));
        let now = Arc::clone(&level);
        let playback = speaker.play_at(&beep(), 1.0, move || *now.lock().unwrap());
        bench.hear_until(|| bench.outputs() == 1);
        let hear = |at: f32, samples: usize| {
            *level.lock().unwrap() = at;
            let mut opened = bench.opened.lock().unwrap();
            let source = &mut opened.last_mut().unwrap().0;
            // WHY: 5 ms at the 8 kHz of the bench, until the level is asked for again.
            source.by_ref().take(80).for_each(drop);
            source
                .take(samples)
                .fold(0.0_f32, |most, one| most.max(one.abs()))
        };

        assert_eq!(hear(0.0, 400), 0.0);
        let loud = hear(1.0, 400);
        assert!(loud > 0.05, "{loud}");
        let half = hear(0.5, 400);
        assert!((half * 2.0 - loud).abs() < 0.02, "{half} is half {loud}");
        assert_eq!(hear(0.0, 400), 0.0);
        assert_eq!(bench.hear_until(|| playback.is_over()), 0.0);
        assert_eq!(playback.failure(), None);
    }

    #[test]
    fn a_volume_that_is_no_number_is_silent() {
        let bench = Bench::default();
        let speaker = bench.speaker();
        let playback = speaker.play(&beep(), f32::NAN);
        assert_eq!(bench.hear_until(|| playback.is_over()), 0.0);
    }

    #[test]
    fn two_sounds_play_at_once_and_stopping_one_leaves_the_other() {
        let bench = Bench::default();
        let speaker = bench.speaker();
        let (one, other) = (speaker.play(&beep(), 1.0), speaker.play(&beep(), 1.0));
        one.stop();
        // WHY: nothing takes samples yet, so the other cannot have ended by itself.
        let gives_up = Instant::now() + Duration::from_secs(10);
        while !one.is_over() {
            assert!(Instant::now() < gives_up, "it never stopped");
            thread::sleep(Duration::from_millis(1));
        }
        assert!(!other.is_over());
        assert!(bench.hear_until(|| other.is_over()) > 0.05);
    }

    #[test]
    fn a_lost_output_ends_what_plays_and_the_next_sound_opens_another() {
        let bench = Bench::default();
        let speaker = bench.speaker();
        let cut_off = speaker.play(&beep(), 1.0);
        bench.hear_until(|| bench.outputs() == 1);
        bench.opened.lock().unwrap()[0]
            .1
            .store(true, Ordering::Relaxed);
        while !cut_off.is_over() {
            thread::sleep(Duration::from_millis(1));
        }
        assert!(cut_off.failure().unwrap().contains("went away"));

        let next = speaker.play(&beep(), 1.0);
        assert!(bench.hear_until(|| next.is_over()) > 0.05);
        assert_eq!((next.failure(), bench.outputs()), (None, 2));
    }

    #[test]
    fn without_an_output_a_sound_says_why_it_was_not_played() {
        let speaker = Speaker::on(|| Err("no output".to_owned()), || ()).unwrap();
        let playback = speaker.play(&beep(), 1.0);
        while !playback.is_over() {
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(playback.failure(), Some("no output"));
    }
}
