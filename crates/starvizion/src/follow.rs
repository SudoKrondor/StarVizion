//! What a Vizlet's Follow HoloFrame is now, and what its power and play say while its HoloFrames control it (D125).

use std::collections::HashMap;
use std::sync::Arc;

use starvizion_model::{HoloFrame, HoloFrameId, Library, VizletId};

/// Whether a Vizlet follows the HoloFrames it is in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Follow {
    /// The HoloFrames it is in, for a sentence: "HoloFrame "Racing"". `None` if it is in none.
    holoframes: Option<String>,
    /// It is in several.
    are_several: bool,
    is_on: bool,
    /// One of them starts with StarVizion.
    one_starts: bool,
}

impl Follow {
    pub fn of(library: &Library, vizlet: VizletId) -> Follow {
        let with_it = library.holoframes_with(vizlet);
        Follow {
            holoframes: named(&with_it),
            are_several: with_it.len() > 1,
            is_on: library.follows_holoframes(vizlet),
            one_starts: with_it.iter().any(|holoframe| holoframe.open_at_start),
        }
    }

    /// Its HoloFrames turn it on and off, and its own power and play cannot be used.
    pub fn is_on(&self) -> bool {
        self.is_on
    }

    /// It is in a HoloFrame, so there is something to follow.
    pub fn can_change(&self) -> bool {
        self.holoframes.is_some()
    }

    /// Whether it opens when StarVizion starts while it follows: its own setting does not count then.
    pub fn opens_at_start(&self) -> bool {
        self.one_starts
    }

    /// For the button itself, without its name.
    pub fn meaning(&self) -> String {
        let Some(holoframes) = &self.holoframes else {
            return "Add this Vizlet to a HoloFrame first.".to_owned();
        };
        if self.is_on {
            let (turns, hides) = if self.are_several {
                ("turn", "hide and show")
            } else {
                ("turns", "hides and shows")
            };
            format!("The {holoframes} {turns} this Vizlet on and off, and {hides} it.")
        } else {
            format!("This Vizlet's own buttons turn it on and off, and not the {holoframes}.")
        }
    }

    /// For the power button, and the other ways to turn the Vizlet off, while it follows.
    pub fn power_hint(&self, is_on: bool) -> String {
        let state = if is_on { "On" } else { "Off" };
        format!("{state}. {}", self.controlled())
    }

    /// For "Open when StarVizion starts" while it follows.
    pub fn start_hint(&self) -> String {
        let state = if self.one_starts { "on" } else { "off" };
        format!(
            "Open when StarVizion starts: {state}. {}",
            self.controlled()
        )
    }

    fn controlled(&self) -> String {
        let holoframes = self.holoframes.as_deref().unwrap_or_default();
        let control = if self.are_several {
            "control"
        } else {
            "controls"
        };
        format!("The {holoframes} {control} this. Turn off Follow HoloFrame to change it here.")
    }
}

/// `holoframes` for a sentence, such as "HoloFrames "Flight" and "Racing""; `None` without any.
pub fn named(holoframes: &[&HoloFrame]) -> Option<String> {
    let names = listed(holoframes.iter().map(|it| it.name.as_str()))?;
    let word = if holoframes.len() == 1 {
        "HoloFrame"
    } else {
        "HoloFrames"
    };
    Some(format!("{word} {names}"))
}

/// `names` for a sentence, such as ""Chat", "Flight" and "Racing""; `None` without any.
pub fn listed<'a>(names: impl Iterator<Item = &'a str>) -> Option<String> {
    let names: Vec<String> = names.map(|name| format!("\"{name}\"")).collect();
    let (last, others) = names.split_last()?;
    Some(if others.is_empty() {
        last.clone()
    } else {
        format!("{} and {last}", others.join(", "))
    })
}

/// Why the window of each Vizlet that follows its HoloFrames cannot be closed, for the menu of that window.
///
/// WHY: kept, as it is asked for on every update. It is made again when a HoloFrame is not as it was, which is seen
/// by comparing them, so no change can be missed.
#[derive(Default)]
pub struct StaysOpen {
    /// The HoloFrames `why` was made from.
    holoframes: HashMap<HoloFrameId, HoloFrame>,
    why: HashMap<VizletId, Arc<str>>,
}

impl StaysOpen {
    pub fn update(&mut self, library: &Library) {
        let mut now = library.holoframes();
        let are_the_same = library.holoframes().count() == self.holoframes.len()
            && now.all(|it| self.holoframes.get(&it.id()) == Some(it));
        if are_the_same {
            return;
        }
        let holoframes = library.holoframes().map(|it| (it.id(), it.clone()));
        self.holoframes = holoframes.collect();
        let followers = library.holoframes().flat_map(HoloFrame::followers);
        let why = followers.map(|id| (id, Follow::of(library, id).power_hint(true).into()));
        self.why = why.collect();
    }

    /// `None` for a Vizlet that does not follow any.
    pub fn why(&self, vizlet: VizletId) -> Option<&Arc<str>> {
        self.why.get(&vizlet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hints_name_every_holoframe_it_is_in() {
        let vizlet = VizletId::generate();
        let mut library = Library::default();
        let none = Follow::of(&library, vizlet);
        assert!(!none.can_change() && !none.is_on());
        assert_eq!(none.meaning(), "Add this Vizlet to a HoloFrame first.");

        let mut racing = HoloFrame::new("Racing");
        racing.put_in(vizlet);
        racing.open_at_start = true;
        library.insert_holoframe(racing.clone());
        let one = Follow::of(&library, vizlet);
        assert!(one.can_change() && one.is_on() && one.opens_at_start());
        assert_eq!(
            one.power_hint(true),
            "On. The HoloFrame \"Racing\" controls this. Turn off Follow HoloFrame to change it here."
        );

        let mut flight = HoloFrame::new("Flight");
        flight.put_in(vizlet);
        library.insert_holoframe(flight);
        let both = Follow::of(&library, vizlet);
        assert_eq!(
            both.start_hint(),
            "Open when StarVizion starts: on. The HoloFrames \"Flight\" and \"Racing\" control this. \
             Turn off Follow HoloFrame to change it here."
        );
    }
}
