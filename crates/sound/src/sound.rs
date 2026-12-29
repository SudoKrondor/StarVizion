//! A sound that was checked, and what can be wrong with a file.

use std::fmt;
use std::io::Cursor;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::time::Duration;

use rodio::{Decoder, Source};

/// A sound file that can be played: it is one of the kinds StarVizion reads, and all of it was read
/// once. A copy shares the bytes.
#[derive(Clone)]
pub struct Sound {
    /// As it is on disk. It is decoded again as it plays.
    // WHY: ten minutes of MP3 are 10 MB, and 200 MB decoded.
    file: Arc<[u8]>,
    length: Duration,
}

/// Why a file is not a [`Sound`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundError {
    /// No bytes, or a sound file without any sound in it.
    Empty,
    /// More than [`Sound::LARGEST`] bytes.
    TooLarge,
    /// Not one of the kinds of file StarVizion reads, or so damaged that it does not look like one.
    NotASound,
    /// A sound file that is broken inside.
    Damaged,
    /// The file ends long before the sound it says it has.
    CutOff { has: Duration, should: Duration },
}

impl fmt::Display for SoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SoundError::Empty => f.write_str("has no sound in it"),
            SoundError::TooLarge => {
                write!(f, "is larger than {} MB", Sound::LARGEST / 1024 / 1024)
            }
            SoundError::NotASound => f.write_str("is not a WAV, MP3, Ogg Vorbis or FLAC file"),
            SoundError::Damaged => f.write_str("is damaged"),
            SoundError::CutOff { has, should } => write!(
                f,
                "is damaged: it stops after {:.1} of its {:.1} seconds",
                has.as_secs_f64(),
                should.as_secs_f64()
            ),
        }
    }
}

impl std::error::Error for SoundError {}

/// How much of the length a file claims must be there. The rest may be rounding.
const ENOUGH: f64 = 0.95;
/// The same for an MP3, most of which do not say how long they are: it is then guessed from the size.
const ENOUGH_OF_AN_MP3: f64 = 0.5;
/// A file that claims more samples than this does not know its length: a WAV written to a pipe
/// claims 4 GB. None this long fits in [`Sound::LARGEST`].
const MOST_SAMPLES: f64 = 500_000_000.0;

impl Sound {
    /// The largest file that is played, in bytes (Krondor, 2026-12-29).
    pub const LARGEST: usize = 10 * 1024 * 1024;

    /// What the names of the files it reads end in.
    pub const ENDINGS: [&str; 5] = ["wav", "mp3", "ogg", "oga", "flac"];

    /// Checks `file`, the bytes of a sound file, by decoding all of it. That can take a second, so
    /// not on a thread that draws.
    ///
    /// # Errors
    ///
    /// Why it cannot be played.
    pub fn read(file: Vec<u8>) -> Result<Sound, SoundError> {
        if file.is_empty() {
            return Err(SoundError::Empty);
        }
        if file.len() > Sound::LARGEST {
            return Err(SoundError::TooLarge);
        }
        let file: Arc<[u8]> = file.into();
        // WHY: the decoders panic on some damaged files, such as one with a sample rate of 0. The bytes
        // are only read, so nothing is left half done.
        let length = panic::catch_unwind(AssertUnwindSafe(|| length(&file)))
            .unwrap_or(Err(SoundError::Damaged))?;
        Ok(Sound { file, length })
    }

    /// How long it plays.
    pub fn length(&self) -> Duration {
        self.length
    }

    /// Its samples, decoded as they are asked for; `None` never happens, as it was decoded before.
    pub(crate) fn samples(&self) -> Option<Decoder<Cursor<Arc<[u8]>>>> {
        decoder(&self.file).ok()
    }
}

impl fmt::Debug for Sound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sound")
            .field("bytes", &self.file.len())
            .field("length", &self.length)
            .finish()
    }
}

/// Two are equal if their files are.
impl PartialEq for Sound {
    fn eq(&self, other: &Sound) -> bool {
        self.file == other.file
    }
}

fn decoder(file: &Arc<[u8]>) -> Result<Decoder<Cursor<Arc<[u8]>>>, SoundError> {
    let size = file.len() as u64;
    Decoder::builder()
        .with_data(Cursor::new(Arc::clone(file)))
        .with_byte_len(size)
        .build()
        .map_err(|_| SoundError::NotASound)
}

/// How long `file` plays, found by decoding all of it.
fn length(file: &Arc<[u8]>) -> Result<Duration, SoundError> {
    let samples = decoder(file)?;
    let per_second = f64::from(samples.sample_rate().get()) * f64::from(samples.channels().get());
    let claimed = samples.total_duration().unwrap_or_default().as_secs_f64();
    let mut count = 0_u64;
    for sample in samples {
        // WHY: a WAV of floating-point numbers can hold one that is not a number.
        if !sample.is_finite() {
            return Err(SoundError::Damaged);
        }
        count += 1;
    }
    if count == 0 {
        return Err(SoundError::Empty);
    }
    let has = count as f64 / per_second;
    let knows_its_length = claimed * per_second < MOST_SAMPLES;
    // WHY: the decoder leaves out what it cannot read without saying so; only the length tells.
    let enough = match file.get(..4) {
        Some(b"RIFF" | b"OggS" | b"fLaC") => ENOUGH,
        _ => ENOUGH_OF_AN_MP3,
    };
    if knows_its_length && has < claimed * enough {
        return Err(SoundError::CutOff {
            has: Duration::from_secs_f64(has),
            should: Duration::from_secs_f64(claimed),
        });
    }
    Ok(Duration::from_secs_f64(has))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAV: &[u8] = include_bytes!("../tests/files/beep.wav");
    const MP3: &[u8] = include_bytes!("../tests/files/beep.mp3");
    const OGG: &[u8] = include_bytes!("../tests/files/beep.ogg");
    const FLAC: &[u8] = include_bytes!("../tests/files/beep.flac");

    /// A WAV of one channel whose samples are floating-point numbers.
    fn wav(rate: u32, samples: &[f32], claims: u32) -> Vec<u8> {
        let mut file = Vec::new();
        file.extend(b"RIFF");
        file.extend(claims.saturating_add(36).to_le_bytes());
        file.extend(b"WAVEfmt ");
        file.extend(16_u32.to_le_bytes());
        file.extend(3_u16.to_le_bytes());
        file.extend(1_u16.to_le_bytes());
        file.extend(rate.to_le_bytes());
        file.extend((rate * 4).to_le_bytes());
        file.extend(4_u16.to_le_bytes());
        file.extend(32_u16.to_le_bytes());
        file.extend(b"data");
        file.extend(claims.to_le_bytes());
        file.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
        file
    }

    #[test]
    fn each_kind_of_file_is_read_to_its_end() {
        for (kind, file) in [("wav", WAV), ("mp3", MP3), ("ogg", OGG), ("flac", FLAC)] {
            let sound = Sound::read(file.to_vec()).expect(kind);
            let seconds = sound.length().as_secs_f64();
            assert!((0.45..0.62).contains(&seconds), "{kind}: {seconds}");
            assert!(sound.samples().is_some(), "{kind}");
        }
    }

    #[test]
    fn what_is_empty_or_no_sound_is_refused() {
        let refused = |file: &[u8]| Sound::read(file.to_vec()).unwrap_err();
        assert_eq!(refused(b""), SoundError::Empty);
        assert_eq!(refused(&wav(8000, &[], 0)), SoundError::Empty);
        assert_eq!(
            refused(&b"not a sound at all. ".repeat(500)),
            SoundError::NotASound
        );
        assert_eq!(refused(&[0; 5000]), SoundError::NotASound);
        assert_eq!(refused(&vec![0; Sound::LARGEST + 1]), SoundError::TooLarge);
    }

    #[test]
    fn a_file_cut_off_before_its_end_is_damaged() {
        for (kind, file) in [("wav", WAV), ("flac", FLAC)] {
            let cut = Sound::read(file[..file.len() - 1000].to_vec());
            assert!(
                matches!(cut, Err(SoundError::CutOff { .. })),
                "{kind}: {cut:?}"
            );
        }
    }

    #[test]
    fn a_file_broken_inside_is_refused_and_never_a_crash() {
        let not_a_number = wav(8000, &[0.1, f32::NAN, 0.1], 12);
        assert_eq!(Sound::read(not_a_number), Err(SoundError::Damaged));
        assert!(Sound::read(wav(0, &[0.1; 100], 400)).is_err());
        for file in [WAV, MP3, OGG, FLAC] {
            for at in (0..file.len()).step_by(file.len() / 60) {
                let mut broken = file.to_vec();
                let end = (at + 40).min(broken.len());
                broken[at..end].fill(0xFF);
                // Some still play, with a click: that they are read without a crash is the test.
                let _ = Sound::read(broken);
            }
        }
    }

    #[test]
    fn a_wav_written_to_a_pipe_does_not_know_its_length_and_is_read() {
        let sound = Sound::read(wav(8000, &[0.1; 4000], u32::MAX)).unwrap();
        assert_eq!(sound.length(), Duration::from_millis(500));
    }
}
