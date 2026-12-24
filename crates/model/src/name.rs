//! The rules for names, in one place: what a typed name becomes, and what a new item is called.
//!
//! Names are unique per kind among the user's Vizlets and in the Library (D45). The caller hands
//! in the names of one kind, so two kinds never clash. A node inside a Vizlet is not checked: two
//! Vizlets can each have an "XY Position".

use std::fmt;

/// Why a typed name was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameError {
    Blank,
    /// Another item of the same kind has this name.
    Taken(String),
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
    std::iter::once(base.to_owned())
        .chain((2..).map(|number| format!("{base} {number}")))
        .find(|name| !taken.contains(name))
        .expect("an unbounded range always yields an unused name")
}

impl fmt::Display for NameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NameError::Blank => write!(f, "A name cannot be blank."),
            NameError::Taken(name) => write!(f, "The name \"{name}\" is already taken."),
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
