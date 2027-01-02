//! What is on: the Vizlets that have a window, and the HoloFrames that are running
//! (`docs/holoframes-and-persistence.md`, HoloFrames; D113).
//!
//! A Vizlet that follows its HoloFrames is on exactly while one of them is (D125). Any other is on or off by its own
//! buttons, also if it is in a HoloFrame. One taken out of its last HoloFrame stays as it is: OBS and Desktop+ lose a
//! window that closes, and do not find it again.
//!
//! On is not shown: a Vizlet that is on can be hidden, which leaves its window where it is, completely transparent.
//! [`SwitchedOn::hidden`] says which are.

use std::collections::HashSet;

use crate::{HoloFrame, HoloFrameId, Library, VizletId};

/// Which Vizlets and HoloFrames are on. It is saved as one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SwitchedOn {
    /// In the order they were turned on.
    vizlets: Vec<VizletId>,
    holoframes: HashSet<HoloFrameId>,
}

impl SwitchedOn {
    /// The Vizlets that are on, in the order they were turned on.
    pub fn vizlets(&self) -> &[VizletId] {
        &self.vizlets
    }

    /// The HoloFrames that are on, in no particular order.
    pub fn holoframes(&self) -> impl Iterator<Item = HoloFrameId> + '_ {
        self.holoframes.iter().copied()
    }

    pub fn has_holoframe(&self, id: HoloFrameId) -> bool {
        self.holoframes.contains(&id)
    }

    /// Turns a Vizlet on. One that follows its HoloFrames is as they are again after [`SwitchedOn::follow`].
    pub fn turn_on(&mut self, vizlet: VizletId) {
        if !self.vizlets.contains(&vizlet) {
            self.vizlets.push(vizlet);
        }
    }

    /// Turns a Vizlet off. One that follows its HoloFrames is as they are again after [`SwitchedOn::follow`].
    pub fn turn_off(&mut self, vizlet: VizletId) {
        self.vizlets.retain(|&other| other != vizlet);
    }

    /// Turns a HoloFrame on, and every Vizlet that follows it.
    pub fn turn_holoframe_on(&mut self, holoframe: &HoloFrame) {
        self.mark_holoframe_on(holoframe.id());
        for vizlet in holoframe.followers() {
            self.turn_on(vizlet);
        }
    }

    /// Notes that a HoloFrame is on. Its Vizlets stay as they are until [`SwitchedOn::follow`].
    pub fn mark_holoframe_on(&mut self, id: HoloFrameId) {
        self.holoframes.insert(id);
    }

    /// Turns a HoloFrame off, and the Vizlets that follow it and no other that is on.
    pub fn turn_holoframe_off(&mut self, id: HoloFrameId, library: &Library) {
        self.holoframes.remove(&id);
        self.follow(library);
    }

    /// Makes every Vizlet that follows its HoloFrames as they are, on while one of them is, and leaves the others.
    pub fn follow(&mut self, library: &Library) {
        let mut on: Vec<&HoloFrame> = library
            .holoframes()
            .filter(|holoframe| self.holoframes.contains(&holoframe.id()))
            .collect();
        on.sort_unstable_by_key(|holoframe| &holoframe.name);
        let on: Vec<VizletId> = on.into_iter().flat_map(HoloFrame::followers).collect();
        self.vizlets
            .retain(|vizlet| on.contains(vizlet) || !library.follows_holoframes(*vizlet));
        for vizlet in on {
            self.turn_on(vizlet);
        }
    }

    /// Those of `vizlets` that are on and would go off if they were put into one more HoloFrame, which is off: they
    /// follow every HoloFrame they are in then.
    pub fn would_go_off(
        &self,
        vizlets: impl Iterator<Item = VizletId>,
        library: &Library,
    ) -> Vec<VizletId> {
        let is_kept = |vizlet| {
            let with_it = library.holoframes_with(vizlet);
            with_it.iter().any(|it| self.has_holoframe(it.id()))
        };
        vizlets
            .filter(|&vizlet| self.vizlets.contains(&vizlet) && !is_kept(vizlet))
            .collect()
    }

    /// The Vizlets that are on and hidden while the HoloFrames `hiding` say "hide": those that every HoloFrame that
    /// is on and that they follow hides. One that follows none is shown.
    pub fn hidden(&self, library: &Library, hiding: &HashSet<HoloFrameId>) -> HashSet<VizletId> {
        let (mut hidden, mut shown) = (HashSet::new(), HashSet::new());
        for id in self.holoframes() {
            let says = if hiding.contains(&id) {
                &mut hidden
            } else {
                &mut shown
            };
            let holoframe = library.holoframe(id).into_iter();
            says.extend(holoframe.flat_map(HoloFrame::followers));
        }
        hidden.retain(|vizlet| self.vizlets.contains(vizlet) && !shown.contains(vizlet));
        hidden
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Racing" with the first and second Vizlet and "Flight" with the second and third, all off. All follow.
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

        /// Changes Racing as the user does.
        fn edit_racing(&mut self, edit: impl FnOnce(&mut HoloFrame)) {
            edit(&mut self.racing);
            self.library.insert_holoframe(self.racing.clone());
            self.on.follow(&self.library);
        }
    }

    #[test]
    fn a_holoframe_turns_off_every_vizlet_that_follows_it_however_it_was_turned_on() {
        let mut bench = Bench::new();
        let [first, second, _] = bench.vizlets;
        bench.on.turn_on(first);

        bench.on.turn_holoframe_on(&bench.racing);
        assert_eq!(bench.on.vizlets(), [first, second]);
        bench.off(bench.racing.id());
        assert_eq!(bench.on, SwitchedOn::default());
    }

    #[test]
    fn a_vizlet_that_does_not_follow_is_left_as_it_is_and_never_hidden() {
        let mut bench = Bench::new();
        let [first, second, _] = bench.vizlets;
        bench.edit_racing(|racing| racing.set_follows(first, false));
        bench.on.turn_holoframe_on(&bench.racing);
        assert_eq!(bench.on.vizlets(), [second], "it stays off");

        bench.on.turn_on(first);
        bench.on.follow(&bench.library);
        let hiding = HashSet::from([bench.racing.id()]);
        let hidden = bench.on.hidden(&bench.library, &hiding);
        assert_eq!(hidden, HashSet::from([second]));
        bench.off(bench.racing.id());
        assert_eq!(bench.on.vizlets(), [first], "it stays on");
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
    fn one_that_begins_to_follow_is_as_its_holoframe_is_and_one_that_stops_stays() {
        let mut bench = Bench::new();
        let [first, _, _] = bench.vizlets;
        for holoframe_is_on in [true, false] {
            bench.edit_racing(|racing| racing.set_follows(first, false));
            if holoframe_is_on {
                bench.on.turn_holoframe_on(&bench.racing);
                bench.on.turn_off(first);
            } else {
                bench.off(bench.racing.id());
                assert!(bench.on.vizlets().contains(&first), "it stayed on");
            }
            bench.edit_racing(|racing| racing.set_follows(first, true));
            assert_eq!(bench.on.vizlets().contains(&first), holoframe_is_on);
        }
    }

    #[test]
    fn a_vizlet_taken_out_stays_as_it_is_or_follows_the_other_it_is_in() {
        let mut bench = Bench::new();
        let [first, second, _] = bench.vizlets;
        bench.on.turn_holoframe_on(&bench.racing);

        bench.edit_racing(|racing| racing.take_out(first));
        assert_eq!(bench.on.vizlets(), [first, second], "it is in no other");
        bench.edit_racing(|racing| racing.take_out(second));
        assert_eq!(bench.on.vizlets(), [first], "Flight is off");
        bench.off(bench.racing.id());
        assert_eq!(bench.on.vizlets(), [first]);
    }

    #[test]
    fn what_was_on_when_it_was_saved_is_put_right() {
        let mut bench = Bench::new();
        let [first, second, third] = bench.vizlets;
        let alone = VizletId::generate();
        for vizlet in [alone, first, third] {
            bench.on.turn_on(vizlet);
        }
        bench.on.mark_holoframe_on(bench.flight.id());
        bench.on.follow(&bench.library);
        assert_eq!(bench.on.vizlets(), [alone, third, second]);
    }

    #[test]
    fn what_would_go_off_in_one_more_holoframe_is_on_and_in_none_that_is_on() {
        let mut bench = Bench::new();
        let [first, second, third] = bench.vizlets;
        let alone = VizletId::generate();
        bench.edit_racing(|racing| racing.set_follows(first, false));
        bench.on.turn_on(first);
        bench.on.turn_on(alone);
        bench.on.turn_holoframe_on(&bench.flight);
        let asked = [first, second, third, alone, VizletId::generate()];
        let would = bench.on.would_go_off(asked.into_iter(), &bench.library);
        assert_eq!(would, [first, alone]);
    }

    #[test]
    fn a_vizlet_is_hidden_only_while_every_holoframe_that_is_on_and_has_it_hides_it() {
        let mut bench = Bench::new();
        let [first, second, third] = bench.vizlets;
        let (racing, flight) = (bench.racing.id(), bench.flight.id());
        bench.on.turn_holoframe_on(&bench.racing);
        let hidden = |bench: &Bench, hiding: &[HoloFrameId]| {
            let hiding = hiding.iter().copied().collect();
            let hidden = bench.on.hidden(&bench.library, &hiding);
            bench.vizlets.map(|vizlet| hidden.contains(&vizlet))
        };

        assert_eq!(hidden(&bench, &[]), [false; 3]);
        assert_eq!(hidden(&bench, &[flight]), [false; 3], "Flight is off");
        assert_eq!(hidden(&bench, &[racing]), [true, true, false]);

        bench.on.turn_holoframe_on(&bench.flight);
        assert_eq!(hidden(&bench, &[racing]), [true, false, false]);
        assert_eq!(hidden(&bench, &[racing, flight]), [true; 3]);

        bench.on.turn_off(third);
        let without_third = hidden(&bench, &[racing, flight]);
        assert_eq!(without_third, [true, true, false], "it is off");
        bench.edit_racing(|racing| racing.take_out(first));
        assert_eq!(hidden(&bench, &[racing, flight]), [false, true, true]);
        assert!(bench.on.vizlets().contains(&second));
    }
}
