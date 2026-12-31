//! The name of a sound file in StarVizion's own `sounds` folder (D105).

use std::fmt;

use serde::{Deserialize, Serialize};

/// A file in the `sounds` folder, by its name in it (`airhorn.mp3`). Never a path: it cannot point
/// anywhere else, on Windows or on Linux.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SoundFile(String);

/// The name cannot be a file's in the `sounds` folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotAFileName(String);

impl SoundFile {
    /// The name for a copy of the file called `name`, with what Windows does not allow in a name
    /// replaced, so a Vizlet made on Linux works there. `number` tells apart two files of one name:
    /// from 2 on it is put before the ending (`airhorn (2).mp3`).
    pub fn for_copy_of(name: &str, number: usize) -> SoundFile {
        let name = with_allowed_letters(name);
        let (stem, ending) = match name.rsplit_once('.') {
            Some((stem, ending)) => (stem, format!(".{}", ending.trim())),
            None => (name.as_str(), String::new()),
        };
        // WHY: Windows drops dots and spaces at the end of a name.
        let stem = stem.trim().trim_end_matches(['.', ' ']);
        let stem = if stem.is_empty() { "sound" } else { stem };
        SoundFile(match number {
            0 | 1 => format!("{stem}{ending}"),
            _ => format!("{stem} ({number}){ending}"),
        })
    }

    pub fn name(&self) -> &str {
        &self.0
    }
}

/// `name` with `_` for every letter that Windows does not allow in the name of a file.
pub(crate) fn with_allowed_letters(name: &str) -> String {
    let allowed = |letter: char| if is_allowed(letter) { letter } else { '_' };
    name.chars().map(allowed).collect()
}

fn is_allowed(letter: char) -> bool {
    !letter.is_control() && !r#"<>:"/\|?*"#.contains(letter)
}

impl TryFrom<String> for SoundFile {
    type Error = NotAFileName;

    fn try_from(name: String) -> Result<SoundFile, NotAFileName> {
        let is_dots = name.chars().all(|letter| letter == '.');
        if is_dots || !name.chars().all(is_allowed) {
            return Err(NotAFileName(name));
        }
        Ok(SoundFile(name))
    }
}

impl From<SoundFile> for String {
    fn from(file: SoundFile) -> String {
        file.0
    }
}

impl fmt::Display for SoundFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for NotAFileName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}` is not the name of a sound file", self.0)
    }
}

impl std::error::Error for NotAFileName {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_or_nothing_is_not_a_name() {
        for name in [
            "", ".", "..", "../a.wav", "/a.wav", r"b\a.wav", "C:a.wav", "a\n.wav",
        ] {
            assert!(SoundFile::try_from(name.to_owned()).is_err(), "{name:?}");
        }
        assert!(SoundFile::try_from("Air horn (2).mp3".to_owned()).is_ok());
    }

    #[test]
    fn a_copys_name_is_one_both_systems_allow() {
        let name = |name, number| SoundFile::for_copy_of(name, number).to_string();
        assert_eq!(name("airhorn.mp3", 1), "airhorn.mp3");
        assert_eq!(name("airhorn.mp3", 2), "airhorn (2).mp3");
        assert_eq!(name("what? no: yes.wav", 1), "what_ no_ yes.wav");
        assert_eq!(name(" .ogg", 1), "sound.ogg");
        assert_eq!(name("wow....wav", 3), "wow (3).wav");
        assert_eq!(name("noending", 2), "noending (2)");
        for odd in ["", ".", "..", "...", "a.", "/", "\u{0}"] {
            let made = SoundFile::for_copy_of(odd, 1).to_string();
            assert!(
                SoundFile::try_from(made.clone()).is_ok(),
                "{odd:?} {made:?}"
            );
        }
    }
}
