//! What is on: the Vizlets that have a window, and the HoloFrames that are running
//! (`docs/holoframes-and-persistence.md`, HoloFrames; D113).
//!
//! A Vizlet is on because the user turned it on, or because a HoloFrame did. A HoloFrame turned off
//! turns off only what HoloFrames turned on, and only if no other HoloFrame that is on has it. A Vizlet
//! taken out of a HoloFrame stays on: OBS and Desktop+ lose a window that closes, and do not find it again.
//!
//! On is not shown: a Vizlet that is on can be hidden, which leaves its window where it is, completely transparent.
//! [`SwitchedOn::hidden`] says which are.

use std::collections::{HashMap, HashSet};

use crate::{HoloFrame, HoloFrameId, Library, VizletId};

/// Which Vizlets and HoloFrames are on. It is saved as one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SwitchedOn {
    /// In the order they were turned on.
    vizlets: Vec<VizletId>,
    /// Those of `vizlets` that the user turned on.
    by_the_user: HashSet<VizletId>,
    /// Those of `vizlets` that are on only since they were taken out of this HoloFrame. They count as the
    /// user's, until they are put back in.
    left_on: HashMap<VizletId, HoloFrameId>,
    holoframes: HashSet<HoloFrameId>,
}

/// Who turned a Vizlet on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnedOnBy {
    /// The user, on its card or in the Editor, by taking it out of the HoloFrame that did, or with its setting to
    /// open when StarVizion starts.
    User,
    /// A HoloFrame it is in.
    HoloFrame,
}

impl SwitchedOn {
    /// The Vizlets that are on, in the order they were turned on.
    pub fn vizlets(&self) -> &[VizletId] {
        &self.vizlets
    }

    /// Who turned a Vizlet on; `None` if it is off.
    pub fn turned_on_by(&self, vizlet: VizletId) -> Option<TurnedOnBy> {
        if self.by_the_user.contains(&vizlet) || self.left_on.contains_key(&vizlet) {
            return Some(TurnedOnBy::User);
        }
        self.vizlets
            .contains(&vizlet)
            .then_some(TurnedOnBy::HoloFrame)
    }

    /// The HoloFrames that are on, in no particular order.
    pub fn holoframes(&self) -> impl Iterator<Item = HoloFrameId> + '_ {
        self.holoframes.iter().copied()
    }

    pub fn has_holoframe(&self, id: HoloFrameId) -> bool {
        self.holoframes.contains(&id)
    }

    /// Turns a Vizlet on. One the user turned on stays the user's when a HoloFrame does it too.
    pub fn turn_on(&mut self, vizlet: VizletId, by: TurnedOnBy) {
        if !self.vizlets.contains(&vizlet) {
            self.vizlets.push(vizlet);
        }
        if by == TurnedOnBy::User {
            self.left_on.remove(&vizlet);
            self.by_the_user.insert(vizlet);
        }
    }

    /// Turns on a Vizlet that was put into `holoframe`, which is on. One that is on since it was taken out of the
    /// same HoloFrame is the HoloFrame's again.
    pub fn put_into(&mut self, vizlet: VizletId, holoframe: HoloFrameId) {
        if self.left_on.get(&vizlet) == Some(&holoframe) {
            self.left_on.remove(&vizlet);
        }
        self.turn_on(vizlet, TurnedOnBy::HoloFrame);
    }

    /// A Vizlet was taken out of `holoframe`. It stays on if it is, as the user's if nothing else keeps it on.
    pub fn taken_out_of(&mut self, vizlet: VizletId, holoframe: HoloFrameId, library: &Library) {
        if self.vizlets.contains(&vizlet) && !self.kept_on(library).contains(&vizlet) {
            self.left_on.insert(vizlet, holoframe);
        }
    }

    /// Turns a Vizlet off, whoever turned it on. The HoloFrames it is in stay as they are.
    pub fn turn_off(&mut self, vizlet: VizletId) {
        self.vizlets.retain(|&other| other != vizlet);
        self.by_the_user.remove(&vizlet);
        self.left_on.remove(&vizlet);
    }

    /// Turns a HoloFrame on, and every Vizlet in it.
    pub fn turn_holoframe_on(&mut self, holoframe: &HoloFrame) {
        self.mark_holoframe_on(holoframe.id());
        for vizlet in holoframe.vizlets() {
            self.turn_on(vizlet, TurnedOnBy::HoloFrame);
        }
    }

    /// Notes that a HoloFrame is on, and leaves its Vizlets as they are: they were read from the database too.
    pub(crate) fn mark_holoframe_on(&mut self, id: HoloFrameId) {
        self.holoframes.insert(id);
    }

    /// Turns a HoloFrame off, and the Vizlets that nothing keeps on then.
    pub fn turn_holoframe_off(&mut self, id: HoloFrameId, library: &Library) {
        self.holoframes.remove(&id);
        self.turn_off_what_nothing_keeps_on(library);
    }

    /// Turns off every Vizlet that is not the user's and that is in no HoloFrame that is on.
    pub fn turn_off_what_nothing_keeps_on(&mut self, library: &Library) {
        let kept = self.kept_on(library);
        self.vizlets.retain(|vizlet| kept.contains(vizlet));
    }

    /// The Vizlets that are on and hidden while the HoloFrames `hiding` say "hide": those that every HoloFrame that
    /// is on and has them hides, whoever turned them on. One that is in none is shown.
    pub fn hidden(&self, library: &Library, hiding: &HashSet<HoloFrameId>) -> HashSet<VizletId> {
        let (mut hidden, mut shown) = (HashSet::new(), HashSet::new());
        for id in self.holoframes() {
            let says = if hiding.contains(&id) {
                &mut hidden
            } else {
                &mut shown
            };
            says.extend(
                library
                    .holoframe(id)
                    .into_iter()
                    .flat_map(HoloFrame::vizlets),
            );
        }
        hidden.retain(|vizlet| self.vizlets.contains(vizlet) && !shown.contains(vizlet));
        hidden
    }

    /// The Vizlets that are the user's, or in a HoloFrame that is on.
    fn kept_on(&self, library: &Library) -> HashSet<VizletId> {
        library
            .holoframes()
            .filter(|holoframe| self.holoframes.contains(&holoframe.id()))
            .flat_map(HoloFrame::vizlets)
            .chain(self.by_the_user.iter().copied())
            .chain(self.left_on.keys().copied())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Racing" with the first and second Vizlet and "Flight" with the second and third, all off.
    struct Bench {
        library: Library,
        on: SwitchedOn,
        racing: HoloFrame,
        flight: HoloFrame,
        vizlets: [VizletId; 3],
    }

    impl Bench {
        fn new() -> Bench {
            let vizlets = [(); 3].map(|()| VizletId::generate());
            let mut racing = HoloFrame::new("Racing");
            racing.put_in(vizlets[0]);
            racing.put_in(vizlets[1]);
            let mut flight = HoloFrame::new("Flight");
            flight.put_in(vizlets[1]);
            flight.put_in(vizlets[2]);
            let mut library = Library::default();
            library.insert_holoframe(racing.clone());
            library.insert_holoframe(flight.clone());
            Bench {
                library,
                on: SwitchedOn::default(),
                racing,
                flight,
                vizlets,
            }
        }

        fn off(&mut self, holoframe: HoloFrameId) {
            self.on.turn_holoframe_off(holoframe, &self.library);
        }

        fn take_out_of_racing(&mut self, vizlet: VizletId) {
            self.racing.take_out(vizlet);
            self.library.insert_holoframe(self.racing.clone());
            let racing = self.racing.id();
            self.on.taken_out_of(vizlet, racing, &self.library);
        }
    }

    #[test]
    fn a_holoframe_turns_off_only_what_it_turned_on() {
        let mut bench = Bench::new();
        let [first, second, _] = bench.vizlets;
        bench.on.turn_on(first, TurnedOnBy::User);

        bench.on.turn_holoframe_on(&bench.racing);
        assert_eq!(bench.on.vizlets(), [first, second]);
        assert_eq!(bench.on.turned_on_by(first), Some(TurnedOnBy::User));
        assert_eq!(bench.on.turned_on_by(second), Some(TurnedOnBy::HoloFrame));

        bench.off(bench.racing.id());
        assert_eq!(bench.on.vizlets(), [first], "it was on before");
        assert!(!bench.on.has_holoframe(bench.racing.id()));
    }

    #[test]
    fn a_vizlet_in_two_holoframes_stays_on_until_the_last_is_off() {
        let mut bench = Bench::new();
        let [_, second, third] = bench.vizlets;
        bench.on.turn_holoframe_on(&bench.racing);
        bench.on.turn_holoframe_on(&bench.flight);
        assert_eq!(bench.on.vizlets(), bench.vizlets);

        bench.off(bench.racing.id());
        assert_eq!(bench.on.vizlets(), [second, third]);
        bench.off(bench.flight.id());
        assert_eq!(bench.on.vizlets(), []);
    }

    #[test]
    fn a_vizlet_turned_off_and_on_by_hand_is_the_users() {
        let mut bench = Bench::new();
        let [first, second, _] = bench.vizlets;
        bench.on.turn_holoframe_on(&bench.racing);

        bench.on.turn_off(first);
        assert!(bench.on.has_holoframe(bench.racing.id()));
        assert_eq!(bench.on.vizlets(), [second]);

        bench.on.turn_on(first, TurnedOnBy::User);
        bench.off(bench.racing.id());
        assert_eq!(bench.on.vizlets(), [first]);
    }

    #[test]
    fn a_vizlet_taken_out_stays_on_and_is_the_users_unless_another_holoframe_has_it() {
        let mut bench = Bench::new();
        let [first, second, third] = bench.vizlets;
        bench.on.turn_holoframe_on(&bench.racing);
        bench.on.turn_holoframe_on(&bench.flight);

        for vizlet in [first, second] {
            bench.take_out_of_racing(vizlet);
        }
        assert_eq!(bench.on.vizlets(), [first, second, third]);
        assert_eq!(bench.on.turned_on_by(first), Some(TurnedOnBy::User));
        let by = bench.on.turned_on_by(second);
        assert_eq!(by, Some(TurnedOnBy::HoloFrame), "Flight has it");

        bench.off(bench.racing.id());
        bench.off(bench.flight.id());
        assert_eq!(bench.on.vizlets(), [first]);
        bench.on.turn_off(first);
        assert_eq!(bench.on, SwitchedOn::default());
    }

    #[test]
    fn a_vizlet_put_back_is_the_holoframes_again_unless_the_user_turned_it_on() {
        let mut bench = Bench::new();
        let [first, second, _] = bench.vizlets;
        bench.on.turn_holoframe_on(&bench.racing);
        for vizlet in [first, second] {
            bench.take_out_of_racing(vizlet);
        }
        bench.on.turn_on(second, TurnedOnBy::User);

        for vizlet in [first, second] {
            bench.racing.put_in(vizlet);
            bench.on.put_into(vizlet, bench.racing.id());
        }
        bench.library.insert_holoframe(bench.racing.clone());
        bench.off(bench.racing.id());
        assert_eq!(bench.on.vizlets(), [second]);
    }

    #[test]
    fn a_vizlet_is_hidden_only_while_every_holoframe_that_is_on_and_has_it_hides_it() {
        let mut bench = Bench::new();
        let [first, second, third] = bench.vizlets;
        let (racing, flight) = (bench.racing.id(), bench.flight.id());
        bench.on.turn_on(first, TurnedOnBy::User);
        bench.on.turn_holoframe_on(&bench.racing);
        let hidden = |bench: &Bench, hiding: &[HoloFrameId]| {
            let hiding = hiding.iter().copied().collect();
            let hidden = bench.on.hidden(&bench.library, &hiding);
            bench.vizlets.map(|vizlet| hidden.contains(&vizlet))
        };

        assert_eq!(hidden(&bench, &[]), [false; 3]);
        assert_eq!(hidden(&bench, &[flight]), [false; 3], "Flight is off");
        let by_racing = hidden(&bench, &[racing]);
        assert_eq!(by_racing, [true, true, false], "the user's too");

        bench.on.turn_holoframe_on(&bench.flight);
        assert_eq!(hidden(&bench, &[racing]), [true, false, false]);
        assert_eq!(hidden(&bench, &[racing, flight]), [true; 3]);

        bench.on.turn_off(third);
        let without_third = hidden(&bench, &[racing, flight]);
        assert_eq!(without_third, [true, true, false], "it is off");
        bench.take_out_of_racing(first);
        assert_eq!(hidden(&bench, &[racing, flight]), [false, true, false]);
        assert!(bench.on.vizlets().contains(&second));
    }
}
