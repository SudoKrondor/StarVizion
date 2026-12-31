//! Undo and Redo (D24; `docs/ui-layout.md`, Undo and Redo): one history for the whole app, in
//! memory, until StarVizion closes. It is plain data. The app tells it what changed, and carries
//! out what it gives back.
//!
//! A step holds each Vizlet it changed whole, as it was and as it became, so one Undo takes back
//! everything one action did. What the user did in one [`Gesture`] is one step.
//!
//! Not every change is a step. What StarVizion changes by itself, such as an input renamed after
//! its Signal, and where a window was dragged to are only taken in ([`History::seen`]). Folding a
//! part of a node is no step either, and neither Undo nor Redo folds or unfolds anything.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use eframe::egui::Id;
use starvizion_model::{
    DeviceNaming, HoloFrame, HoloFrameId, ItemId, Saved, VizletId, WholeVizlet,
};

/// How many steps are kept. The oldest go first.
const KEPT: usize = 500;

#[derive(Default)]
pub struct History {
    /// The latest last.
    undo: VecDeque<Step>,
    /// The one undone last, last.
    redo: Vec<Step>,
    /// The gesture that made the last step, which still grows while it goes on.
    growing: Option<Gesture>,
    /// Every Vizlet seen in full, as it is now.
    vizlets: HashMap<VizletId, Arc<WholeVizlet>>,
    /// The names of devices, as they are now.
    names: Arc<Vec<DeviceNaming>>,
}

/// One thing the user did.
#[derive(Default)]
struct Step {
    vizlets: Vec<Change<VizletId, WholeVizlet>>,
    saved: Vec<Change<ItemId, Saved>>,
    holoframes: Vec<Change<HoloFrameId, HoloFrame>>,
    names: Option<NamesChange>,
}

/// A Vizlet, a HoloFrame or something in the User Library before and after a step; `None` where there was
/// none.
struct Change<I, T> {
    id: I,
    before: Option<Arc<T>>,
    after: Option<Arc<T>>,
}

struct NamesChange {
    before: Arc<Vec<DeviceNaming>>,
    after: Arc<Vec<DeviceNaming>>,
}

/// What Undo or Redo makes of things.
#[derive(Debug, Default, PartialEq)]
pub struct Restored {
    /// Each Vizlet as it is to be; `None` for one that is to go.
    pub vizlets: Vec<(VizletId, Option<WholeVizlet>)>,
    /// The same of each thing in the User Library.
    pub saved: Vec<(ItemId, Option<Saved>)>,
    /// The same of each HoloFrame. A Vizlet in one that is to come back is among `vizlets`.
    pub holoframes: Vec<(HoloFrameId, Option<HoloFrame>)>,
    pub names: Option<Vec<DeviceNaming>>,
}

/// Which way to go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Undo,
    Redo,
}

impl History {
    /// Takes in a Vizlet that was loaded, or that changed without the user editing it.
    pub fn seen(&mut self, now: WholeVizlet) {
        self.vizlets.insert(now.vizlet.id(), Arc::new(now));
    }

    /// A Vizlet as it was last taken in.
    pub fn known(&self, id: VizletId) -> Option<&WholeVizlet> {
        self.vizlets.get(&id).map(Arc::as_ref)
    }

    /// The user changed a Vizlet, made it, or deleted it, which is `None`.
    pub fn changed(&mut self, id: VizletId, now: Option<WholeVizlet>, gesture: Gesture) {
        let now = now.map(Arc::new);
        let before = match &now {
            Some(now) => self.vizlets.insert(id, Arc::clone(now)),
            None => self.vizlets.remove(&id),
        };
        if same(before.as_deref(), now.as_deref()) {
            return;
        }
        take_in(&mut self.step(gesture).vizlets, id, before, now);
        self.drop_empty_step();
    }

    /// The user saved something to the User Library, renamed it there, or deleted it: `before` and
    /// `after` are the same thing, one of them `None` if it was not there.
    pub fn saved_changed(&mut self, before: Option<Saved>, after: Option<Saved>, gesture: Gesture) {
        let Some(id) = before.as_ref().or(after.as_ref()).map(Saved::id) else {
            return;
        };
        let (before, after) = (before.map(Arc::new), after.map(Arc::new));
        take_in(&mut self.step(gesture).saved, id, before, after);
        self.drop_empty_step();
    }

    /// The user made, changed or deleted a HoloFrame: `before` and `after` are the same one, one of them `None` if
    /// it was not there.
    pub fn holoframe_changed(
        &mut self,
        before: Option<HoloFrame>,
        after: Option<HoloFrame>,
        gesture: Gesture,
    ) {
        let Some(id) = before.as_ref().or(after.as_ref()).map(HoloFrame::id) else {
            return;
        };
        let (before, after) = (before.map(Arc::new), after.map(Arc::new));
        take_in(&mut self.step(gesture).holoframes, id, before, after);
        self.drop_empty_step();
    }

    /// Takes in the names of devices as they are, changed without the user naming anything.
    pub fn names_seen(&mut self, now: Vec<DeviceNaming>) {
        self.names = Arc::new(now);
    }

    /// The user named a device or a Signal, or picked an icon.
    pub fn names_changed(&mut self, now: Vec<DeviceNaming>, gesture: Gesture) {
        if *self.names == now {
            return;
        }
        let now = Arc::new(now);
        let before = std::mem::replace(&mut self.names, Arc::clone(&now));
        let step = self.step(gesture);
        match &mut step.names {
            Some(change) => change.after = now,
            None => step.names = Some(NamesChange { before, after: now }),
        }
        self.drop_empty_step();
    }

    /// The step `gesture` makes: the last one while it goes on, else a new one, after which there
    /// is nothing to redo.
    fn step(&mut self, gesture: Gesture) -> &mut Step {
        self.redo.clear();
        if self.growing != Some(gesture) || self.undo.is_empty() {
            self.growing = Some(gesture);
            self.undo.push_back(Step::default());
            if self.undo.len() > KEPT {
                self.undo.pop_front();
            }
        }
        self.undo.back_mut().expect("there is a step now")
    }

    /// Forgets what the last step changed and changed back, such as a node dragged back to where
    /// it was, and the step if that was all.
    fn drop_empty_step(&mut self) {
        let Some(step) = self.undo.back_mut() else {
            return;
        };
        step.vizlets
            .retain(|change| !same(change.before.as_deref(), change.after.as_deref()));
        step.saved.retain(|change| change.before != change.after);
        step.holoframes
            .retain(|change| change.before != change.after);
        step.names.take_if(|change| change.before == change.after);
        let is_empty = step.vizlets.is_empty()
            && step.saved.is_empty()
            && step.holoframes.is_empty()
            && step.names.is_none();
        if is_empty {
            self.undo.pop_back();
            self.growing = None;
        }
    }

    /// What Undo or Redo would change, for people; `None` if there is nothing to undo or redo.
    pub fn next(&self, way: Way) -> Option<String> {
        let step = match way {
            Way::Undo => self.undo.back(),
            Way::Redo => self.redo.last(),
        }?;
        let holoframe = |holoframe: &HoloFrame| format!("the HoloFrame \"{}\"", holoframe.name);
        // WHY: a HoloFrame from the Library or a file is made with its Vizlets, and is what the user asked for.
        let mut made = step.holoframes.iter();
        if let Some(made) = made.find_map(|change| match (&change.before, &change.after) {
            (None, Some(made)) => Some(made),
            _ => None,
        }) {
            return Some(holoframe(made));
        }
        // WHY: then a Vizlet, as deleting one also takes it out of its HoloFrames.
        Some(if let Some(whole) = named(&step.vizlets) {
            format!("\"{}\"", whole.vizlet.name)
        } else if let Some(saved) = named(&step.saved) {
            format!("\"{}\" in the Library", saved.name())
        } else if let Some(changed) = named(&step.holoframes) {
            holoframe(changed)
        } else {
            "the names of devices".to_owned()
        })
    }

    /// Goes one step back or forward. `None` if there is none.
    pub fn go(&mut self, way: Way) -> Option<Restored> {
        let step = match way {
            Way::Undo => self.undo.pop_back(),
            Way::Redo => self.redo.pop(),
        }?;
        self.growing = None;
        let mut restored = Restored::default();
        for change in &step.vizlets {
            let vizlet = change.towards(way, self.vizlets.get(&change.id).map(Arc::as_ref));
            match &vizlet {
                Some(vizlet) => self.seen(vizlet.clone()),
                None => {
                    self.vizlets.remove(&change.id);
                }
            }
            restored.vizlets.push((change.id, vizlet));
        }
        restored.saved = step.saved.iter().map(|change| change.to(way)).collect();
        let holoframes = step.holoframes.iter();
        restored.holoframes = holoframes.map(|change| change.to(way)).collect();
        if let Some(change) = &step.names {
            let names = match way {
                Way::Undo => &change.before,
                Way::Redo => &change.after,
            };
            self.names = Arc::clone(names);
            restored.names = Some(names.to_vec());
        }
        match way {
            Way::Undo => self.redo.push(step),
            Way::Redo => self.undo.push_back(step),
        }
        Some(restored)
    }
}

/// Adds that something went from `before` to `after` to the `changes` of a step.
fn take_in<I: PartialEq, T>(
    changes: &mut Vec<Change<I, T>>,
    id: I,
    before: Option<Arc<T>>,
    after: Option<Arc<T>>,
) {
    match changes.iter_mut().find(|change| change.id == id) {
        Some(change) => change.after = after,
        None => changes.push(Change { id, before, after }),
    }
}

/// The first thing `changes` are about, for its name: as it was left, or as it was if it went.
fn named<I, T>(changes: &[Change<I, T>]) -> Option<&T> {
    let change = changes.first()?;
    change.after.as_deref().or(change.before.as_deref())
}

impl<I: Copy, T: Clone> Change<I, T> {
    /// The thing as `way` leaves it.
    fn to(&self, way: Way) -> (I, Option<T>) {
        let to = match way {
            Way::Undo => &self.before,
            Way::Redo => &self.after,
        };
        (self.id, to.as_deref().cloned())
    }
}

impl Change<VizletId, WholeVizlet> {
    /// The Vizlet as `way` leaves it, `now` being how it is: folded as it is, and its window where
    /// it is unless this step moved it.
    fn towards(&self, way: Way, now: Option<&WholeVizlet>) -> Option<WholeVizlet> {
        let (from, to) = match way {
            Way::Undo => (&self.after, &self.before),
            Way::Redo => (&self.before, &self.after),
        };
        let mut to = to.as_deref()?.clone();
        let Some(now) = now else {
            return Some(to);
        };
        to.vizlet.graph.keep_folds_of(&now.vizlet.graph);
        let position = |whole: &WholeVizlet| whole.vizlet.window.position;
        if from.as_deref().map(position) == Some(position(&to)) {
            to.vizlet.window.position = position(now);
        }
        Some(to)
    }
}

/// Whether two states of a Vizlet differ in nothing but what is folded.
fn same(before: Option<&WholeVizlet>, after: Option<&WholeVizlet>) -> bool {
    match (before, after) {
        (Some(before), Some(after)) => {
            let mut folded_alike = after.clone();
            folded_alike
                .vizlet
                .graph
                .keep_folds_of(&before.vizlet.graph);
            folded_alike == *before
        }
        (None, None) => true,
        _ => false,
    }
}

/// One go of the user at something: a press of the mouse until it is let go, or the time the
/// cursor stays in one text field. Anything else is over in one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gesture(u64);

/// What the user is doing as a frame starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing {
    /// The cursor is in this text field.
    Typing(Id),
    /// A mouse button is down, or was let go just now. `new` if it went down just now.
    Pressing {
        new: bool,
    },
    Nothing,
}

/// Tells one gesture from the next.
#[derive(Debug)]
pub struct Gestures {
    now: Gesture,
    doing: Doing,
}

impl Default for Gestures {
    fn default() -> Gestures {
        Gestures {
            now: Gesture(0),
            doing: Doing::Nothing,
        }
    }
}

impl Gestures {
    /// A frame starts.
    pub fn frame(&mut self, doing: Doing) {
        let goes_on = match (self.doing, doing) {
            (Doing::Typing(before), Doing::Typing(now)) => before == now,
            (Doing::Pressing { .. }, Doing::Pressing { new }) => !new,
            _ => false,
        };
        if !goes_on {
            self.now.0 += 1;
        }
        self.doing = doing;
    }

    /// The gesture going on.
    pub fn now(&self) -> Gesture {
        self.now
    }

    /// A gesture of its own, for what does not come from the main window or was asked for earlier.
    pub fn single(&mut self) -> Gesture {
        self.frame(Doing::Nothing);
        self.now
    }
}

#[cfg(test)]
mod tests {
    use starvizion_model::{
        DeviceIdentity, DeviceNode, GraphPosition, Library, NodeKind, WindowPosition,
    };

    use super::*;
    use crate::graph_editor::GraphEditor;

    /// A Vizlet with one device on its graph, and the history that saw it.
    struct Bench {
        history: History,
        gestures: Gestures,
        whole: WholeVizlet,
    }

    impl Bench {
        fn new() -> Bench {
            let mut library = Library::default();
            let at = WindowPosition::default();
            let mut vizlet = GraphEditor::default().create_vizlet(&mut library, at);
            let stick = DeviceIdentity::new(0x3344, 0x83f4, None, "a");
            let node = NodeKind::Device(DeviceNode::new(stick, "Stick", 6, 32));
            let at = GraphPosition::default();
            vizlet.graph.add_node(node, at, &library).unwrap();
            library.insert_vizlet(vizlet.clone());
            let whole = library.whole_vizlet(vizlet.id()).unwrap();
            let mut history = History::default();
            history.seen(whole.clone());
            Bench {
                history,
                gestures: Gestures::default(),
                whole,
            }
        }

        fn id(&self) -> VizletId {
            self.whole.vizlet.id()
        }

        /// The user names the Vizlet, in the gesture going on.
        fn name(&mut self, name: &str) {
            self.whole.vizlet.name = name.to_owned();
            self.edited();
        }

        fn edited(&mut self) {
            let (id, gesture) = (self.id(), self.gestures.now());
            self.history.changed(id, Some(self.whole.clone()), gesture);
        }

        /// The user names the Vizlet, and that is all.
        fn name_once(&mut self, name: &str) {
            self.gestures.single();
            self.name(name);
        }

        /// Goes one step, and returns the Vizlet's name then; `None` if it is gone.
        fn go(&mut self, way: Way) -> Option<String> {
            let restored = self.history.go(way).expect("there is a step");
            let [(id, whole)] = <[_; 1]>::try_from(restored.vizlets).unwrap();
            assert_eq!(id, self.id());
            self.whole = whole?;
            Some(self.whole.vizlet.name.clone())
        }

        fn is_over(&self, way: Way) -> bool {
            self.history.next(way).is_none()
        }
    }

    #[test]
    fn steps_go_back_in_order_and_forward_again() {
        let mut bench = Bench::new();
        let first = bench.whole.vizlet.name.clone();
        assert!(bench.is_over(Way::Undo) && bench.is_over(Way::Redo));
        bench.name_once("A");
        bench.name_once("B");

        assert_eq!(bench.history.next(Way::Undo).unwrap(), "\"B\"");
        assert_eq!(bench.go(Way::Undo).unwrap(), "A");
        assert_eq!(bench.go(Way::Undo).unwrap(), first);
        assert!(bench.is_over(Way::Undo));
        assert_eq!(bench.go(Way::Redo).unwrap(), "A");
        assert_eq!(bench.go(Way::Redo).unwrap(), "B");
        assert!(bench.is_over(Way::Redo));
        assert_eq!(bench.go(Way::Undo).unwrap(), "A");
    }

    #[test]
    fn a_new_edit_clears_redo_and_what_happens_by_itself_does_not() {
        let mut bench = Bench::new();
        bench.name_once("A");
        bench.name_once("B");
        bench.go(Way::Undo);

        bench.whole.vizlet.author = "by itself".to_owned();
        bench.history.seen(bench.whole.clone());
        assert!(!bench.is_over(Way::Redo));
        bench.edited();
        assert!(!bench.is_over(Way::Redo), "nothing changed");

        bench.name_once("C");
        assert!(bench.is_over(Way::Redo));
        assert_eq!(bench.go(Way::Undo).unwrap(), "A");
        assert_eq!(bench.whole.vizlet.author, "by itself");
    }

    #[test]
    fn a_step_that_made_a_holoframe_with_its_vizlets_is_named_after_it() {
        let mut bench = Bench::new();
        let next = |bench: &Bench| bench.history.next(Way::Undo).unwrap();
        bench.gestures.single();
        bench.name("Stick 2");
        let racing = HoloFrame::new("Racing");
        let gesture = bench.gestures.now();
        let made = Some(racing.clone());
        bench.history.holoframe_changed(None, made, gesture);
        assert_eq!(next(&bench), "the HoloFrame \"Racing\"");

        // One that a deleted Vizlet was taken out of is not what the step is about.
        bench.gestures.single();
        bench.name("Stick 3");
        let mut without = racing.clone();
        without.put_in(bench.id());
        let gesture = bench.gestures.now();
        (bench.history).holoframe_changed(Some(racing), Some(without), gesture);
        assert_eq!(next(&bench), "\"Stick 3\"");
    }

    #[test]
    fn one_gesture_is_one_step_and_none_if_it_ends_where_it_began() {
        let mut bench = Bench::new();
        let first = bench.whole.vizlet.name.clone();
        bench.gestures.frame(Doing::Pressing { new: true });
        bench.name("A");
        bench.gestures.frame(Doing::Pressing { new: false });
        bench.name("B");
        bench.gestures.frame(Doing::Pressing { new: true });
        bench.name("C");
        assert_eq!(bench.go(Way::Undo).unwrap(), "B");
        assert_eq!(bench.go(Way::Undo).unwrap(), first);

        bench.gestures.frame(Doing::Pressing { new: true });
        bench.name("A");
        bench.name(&first);
        assert!(bench.is_over(Way::Undo));
    }

    #[test]
    fn a_gesture_lasts_a_press_or_a_stay_in_one_field() {
        let mut gestures = Gestures::default();
        let mut next = |doing| {
            let before = gestures.now();
            gestures.frame(doing);
            gestures.now() != before
        };
        let (one, other) = (Id::unique("one"), Id::unique("other"));

        assert!(next(Doing::Pressing { new: true }));
        assert!(!next(Doing::Pressing { new: false }));
        assert!(next(Doing::Typing(one)));
        assert!(!next(Doing::Typing(one)));
        assert!(next(Doing::Typing(other)));
        assert!(next(Doing::Pressing { new: false }));
        assert!(next(Doing::Nothing));
        assert!(next(Doing::Nothing));
    }

    #[test]
    fn a_deleted_vizlet_comes_back_whole_and_a_new_one_goes() {
        let mut bench = Bench::new();
        let (id, whole) = (bench.id(), bench.whole.clone());
        let gesture = bench.gestures.single();
        bench.history.changed(id, None, gesture);
        let restored = bench.history.go(Way::Undo).unwrap();
        assert_eq!(restored.vizlets, [(id, Some(whole.clone()))]);
        assert_eq!(bench.go(Way::Redo), None);

        let mut history = History::default();
        history.changed(id, Some(whole.clone()), gesture);
        assert_eq!(history.go(Way::Undo).unwrap().vizlets, [(id, None)]);
        let again = history.go(Way::Redo).unwrap();
        assert_eq!(again.vizlets, [(id, Some(whole))]);
    }

    #[test]
    fn a_deleted_vizlet_and_its_place_in_a_holoframe_are_one_step() {
        let mut bench = Bench::new();
        let id = bench.id();
        let empty = HoloFrame::new("Racing");
        let mut full = empty.clone();
        full.put_in(id);
        let mut in_one = |before: Option<&HoloFrame>, after: Option<&HoloFrame>| {
            let gesture = bench.gestures.single();
            let (before, after) = (before.cloned(), after.cloned());
            bench.history.holoframe_changed(before, after, gesture);
            gesture
        };
        in_one(None, Some(&empty));
        in_one(Some(&empty), Some(&full));
        in_one(Some(&full), Some(&full));
        let gesture = in_one(Some(&full), Some(&empty));
        bench.history.changed(id, None, gesture);

        let name = format!("\"{}\"", bench.whole.vizlet.name);
        assert_eq!(bench.history.next(Way::Undo), Some(name));
        let restored = bench.history.go(Way::Undo).unwrap();
        assert_eq!(restored.vizlets, [(id, Some(bench.whole.clone()))]);
        assert_eq!(restored.holoframes, [(full.id(), Some(full.clone()))]);
        let next = bench.history.next(Way::Undo);
        assert_eq!(next.as_deref(), Some("the HoloFrame \"Racing\""));
        let restored = bench.history.go(Way::Undo).unwrap();
        assert_eq!(restored.holoframes, [(full.id(), Some(empty))]);
        let restored = bench.history.go(Way::Undo).unwrap();
        assert_eq!(restored.holoframes, [(full.id(), None)]);
        assert!(bench.is_over(Way::Undo), "nothing changed is no step");
    }

    #[test]
    fn folding_is_no_step_and_stays_as_it_is() {
        let mut bench = Bench::new();
        let node = bench.whole.vizlet.graph.nodes()[0].id;
        bench.name_once("A");
        let device = bench.whole.vizlet.graph.device_mut(node).unwrap();
        device.in_use_only = true;
        device.toggle_group(2);
        bench.gestures.single();
        bench.edited();
        let folded = bench.whole.vizlet.graph.clone();

        assert_ne!(bench.go(Way::Undo).unwrap(), "A");

        assert_eq!(bench.whole.vizlet.graph, folded);
        assert!(bench.is_over(Way::Undo));
    }

    #[test]
    fn a_window_dragged_since_stays_and_a_position_typed_in_goes_back() {
        let mut bench = Bench::new();
        let at = |x| WindowPosition { x, y: 5.0 };
        bench.whole.vizlet.window.position = at(10.0);
        bench.gestures.single();
        bench.edited();
        bench.name_once("A");
        bench.whole.vizlet.window.position = at(300.0);
        bench.history.seen(bench.whole.clone());

        bench.go(Way::Undo);
        assert_eq!(bench.whole.vizlet.window.position, at(300.0));
        bench.go(Way::Undo);
        assert_ne!(bench.whole.vizlet.window.position, at(300.0));
        bench.go(Way::Redo);
        assert_eq!(bench.whole.vizlet.window.position, at(10.0));
    }

    #[test]
    fn a_device_and_its_names_change_in_one_step() {
        let mut bench = Bench::new();
        let named = vec![DeviceNaming {
            device: DeviceIdentity::new(0x3344, 0x83f4, None, "a"),
            model: "Stick".to_owned(),
            icon: None,
            name: "Left".to_owned(),
            signals: Vec::new(),
        }];
        bench.name_once("A");
        let gesture = bench.gestures.now();
        bench.history.names_changed(named.clone(), gesture);

        let undone = bench.history.go(Way::Undo).unwrap();
        assert_eq!((undone.vizlets.len(), undone.names), (1, Some(Vec::new())));
        let redone = bench.history.go(Way::Redo).unwrap();
        assert_eq!((redone.vizlets.len(), redone.names), (1, Some(named)));
    }

    #[test]
    fn only_the_oldest_steps_are_forgotten() {
        let mut bench = Bench::new();
        for step in 0..KEPT + 3 {
            bench.name_once(&step.to_string());
        }
        for _ in 1..KEPT {
            bench.go(Way::Undo);
        }
        assert_eq!(bench.go(Way::Undo).unwrap(), "2");
        assert!(bench.is_over(Way::Undo));
    }
}
