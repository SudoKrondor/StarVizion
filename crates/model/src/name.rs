//! The rules for names, in one place: what a typed name becomes, and what a new item is called.
//!
//! Names are unique per kind among the user's Vizlets and in the Library (D45). The caller hands
//! in the names of one kind, so two kinds never clash. A node inside a Vizlet is not checked: two
//! Vizlets can each have an "XY Position".
//!
//! A Vizlet's name is also the title of its window, by which OBS and Desktop+ find it, so it has rules of its own
//! (D113): capitals do not count, and no Vizlet is called as StarVizion's main window is.

use std::fmt;

/// The title of the main window.
const MAIN_WINDOW: &str = "StarVizion";

/// Why a typed name was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameError {
    Blank,
    /// Another item of the same kind has this name.
    Taken(String),
    /// The main window has this title, so no Vizlet can.
    MainWindow,
}

/// The name `typed` gives an item: trimmed, and not one of `others`, the names of the other items
/// of its kind. Capitals count: "Throttle" and "throttle" are two names.
///
/// # Errors
///
/// A name that is blank or taken.
pub fn checked_name<'a>(
    typed: &str,
    others: impl IntoIterator<Item = &'a str>,
) -> Result<String, NameError> {
    let name = typed.trim();
    if name.is_empty() {
        return Err(NameError::Blank);
    }
    if others.into_iter().any(|other| other == name) {
        return Err(NameError::Taken(name.to_owned()));
    }
    Ok(name.to_owned())
}

/// What a new item is called: `base`, or "`base` 2" and on, the first that is not `taken`.
pub fn free_name(base: &str, taken: &[String]) -> String {
    numbered(base, |name| taken.iter().all(|taken| taken != name))
}

/// `base`, or "`base` 2" and on, the first that `is_free`.
pub(crate) fn numbered(base: &str, is_free: impl Fn(&str) -> bool) -> String {
    std::iter::once(base.to_owned())
        .chain((2..).map(|number| format!("{base} {number}")))
        .find(|name| is_free(name))
        .expect("an unbounded range always yields an unused name")
}

/// The name `typed` gives a Vizlet, as [`checked_name`], but "Throttle" and "throttle" are one name.
///
/// # Errors
///
/// A name that is blank, taken, or the main window's.
pub(crate) fn checked_title<'a>(
    typed: &str,
    others: impl IntoIterator<Item = &'a str>,
) -> Result<String, NameError> {
    let name = checked_name(typed, [])?;
    if same_title(&name, MAIN_WINDOW) {
        return Err(NameError::MainWindow);
    }
    match others.into_iter().find(|other| same_title(other, &name)) {
        Some(other) => Err(NameError::Taken(other.to_owned())),
        None => Ok(name),
    }
}

fn same_title(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

impl fmt::Display for NameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NameError::Blank => write!(f, "A name cannot be blank."),
            NameError::Taken(name) => write!(f, "The name \"{name}\" is already taken."),
            NameError::MainWindow => write!(
                f,
                "A Vizlet cannot be called \"{MAIN_WINDOW}\": that is the main window's title."
            ),
        }
    }
}

impl std::error::Error for NameError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_trimmed_and_refused_when_blank_or_taken() {
        let others = ["Throttle", "Left Stick"];

        assert_eq!(checked_name("  Gear ", others), Ok("Gear".to_owned()));
        assert_eq!(checked_name("throttle", others), Ok("throttle".to_owned()));
        assert_eq!(checked_name("  ", others), Err(NameError::Blank));
        assert_eq!(
            checked_name(" Throttle ", others),
            Err(NameError::Taken("Throttle".to_owned()))
        );
    }

    #[test]
    fn a_vizlets_name_differs_from_the_others_by_more_than_capitals_and_is_not_the_main_windows() {
        let others = ["Throttle", "Émilie"];

        assert_eq!(checked_title(" Gear ", others), Ok("Gear".to_owned()));
        assert_eq!(checked_title(" ", others), Err(NameError::Blank));
        for (typed, other) in [("throttle", "Throttle"), ("ÉMILIE", "Émilie")] {
            let taken = Err(NameError::Taken(other.to_owned()));
            assert_eq!(checked_title(typed, others), taken);
        }
        let refused = Err(NameError::MainWindow);
        assert_eq!(checked_title("starvizion", others), refused);
    }

    #[test]
    fn a_new_name_takes_the_lowest_free_number() {
        let taken = |names: &[&str]| {
            names
                .iter()
                .map(|&name| name.to_owned())
                .collect::<Vec<_>>()
        };

        assert_eq!(free_name("New Synapse", &[]), "New Synapse");
        assert_eq!(
            free_name("New Synapse", &taken(&["New Synapse"])),
            "New Synapse 2"
        );
        assert_eq!(
            free_name("New Synapse", &taken(&["New Synapse", "New Synapse 3"])),
            "New Synapse 2"
        );
    }
}
