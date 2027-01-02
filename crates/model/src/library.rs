//! What the user made, in memory, by id. Only the Vizlets in use are here in full, with the
//! Synapses, Engrams, Kineses and Glias their graphs refer to; of the others there is only a
//! [`VizletSummary`] (D77). The HoloFrames are all here.

use std::collections::HashMap;

use jiff::Timestamp;

use crate::{
    Engram, EngramId, Glia, GliaId, HoloFrame, HoloFrameId, Kinesis, KinesisId, NameError, Node,
    NodeKind, Part, SavedPlugin, Synapse, SynapseId, Vizlet, VizletId, WholeHoloFrame,
    checked_name, checked_title, free_name, numbered,
};

/// Every Vizlet and HoloFrame there is, and everything the graphs of the loaded ones can refer to. Nothing here
/// touches the database.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Library {
    synapses: HashMap<SynapseId, Synapse>,
    engrams: HashMap<EngramId, Engram>,
    kineses: HashMap<KinesisId, Kinesis>,
    glias: HashMap<GliaId, Glia>,
    /// The loaded ones.
    vizlets: HashMap<VizletId, Vizlet>,
    /// The ones that are only in the database.
    not_loaded: HashMap<VizletId, VizletSummary>,
    holoframes: HashMap<HoloFrameId, HoloFrame>,
}

/// One thing the user builds.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Synapse(Synapse),
    Engram(Engram),
    Kinesis(Kinesis),
    Glia(Glia),
    Vizlet(Vizlet),
}

/// What is known of a Vizlet that is not loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VizletSummary {
    pub id: VizletId,
    pub name: String,
    /// Its window opens by itself when StarVizion starts (D49).
    pub open_at_start: bool,
}

/// A Vizlet with the Synapses, Engrams, Kineses and Glias of its graph: what is saved, and read back,
/// as one.
#[derive(Debug, Clone, PartialEq)]
pub struct WholeVizlet {
    pub vizlet: Vizlet,
    pub synapses: Vec<Synapse>,
    pub engrams: Vec<Engram>,
    pub kineses: Vec<Kinesis>,
    pub glias: Vec<Glia>,
}

impl WholeVizlet {
    /// A separate Vizlet called `name`, made now, that is otherwise the same: it and every part
    /// get an id of their own, so changing one never changes the other (D44).
    pub fn copy(&self, name: &str) -> WholeVizlet {
        let mut copy = self.clone();
        copy.vizlet.id = VizletId::generate();
        copy.vizlet.created = Timestamp::from_second(Timestamp::now().as_second())
            .expect("a time already on the clock, cut to the second, is in range");
        copy.vizlet.name = name.to_owned();
        let mut new_ids = HashMap::new();
        for synapse in &mut copy.synapses {
            let old = NodeKind::Synapse(synapse.id);
            synapse.id = SynapseId::generate();
            new_ids.insert(old, NodeKind::Synapse(synapse.id));
        }
        for engram in &mut copy.engrams {
            let old = NodeKind::Engram(engram.id());
            engram.renew_id();
            new_ids.insert(old, NodeKind::Engram(engram.id()));
        }
        for kinesis in &mut copy.kineses {
            let old = NodeKind::Kinesis(kinesis.id);
            kinesis.id = KinesisId::generate();
            new_ids.insert(old, NodeKind::Kinesis(kinesis.id));
        }
        for glia in &mut copy.glias {
            let old = NodeKind::Glia(glia.id);
            glia.id = GliaId::generate();
            new_ids.insert(old, NodeKind::Glia(glia.id));
        }
        for node in &mut copy.vizlet.graph.nodes {
            if let Some(new) = new_ids.remove(&node.kind) {
                node.kind = new;
            }
        }
        copy
    }
}

impl Library {
    /// A library with none of its Vizlets loaded.
    pub fn of(vizlets: Vec<VizletSummary>) -> Library {
        Library {
            not_loaded: vizlets
                .into_iter()
                .map(|summary| (summary.id, summary))
                .collect(),
            ..Library::default()
        }
    }

    /// Adds a Synapse, replacing one with the same id.
    pub fn insert_synapse(&mut self, synapse: Synapse) {
        self.synapses.insert(synapse.id(), synapse);
    }

    /// Adds an Engram, replacing one with the same id.
    pub fn insert_engram(&mut self, engram: Engram) {
        self.engrams.insert(engram.id(), engram);
    }

    /// Adds a Kinesis, replacing one with the same id.
    pub fn insert_kinesis(&mut self, kinesis: Kinesis) {
        self.kineses.insert(kinesis.id(), kinesis);
    }

    /// Adds a Glia, replacing one with the same id.
    pub fn insert_glia(&mut self, glia: Glia) {
        self.glias.insert(glia.id(), glia);
    }

    /// Adds a Vizlet, replacing one with the same id.
    pub fn insert_vizlet(&mut self, vizlet: Vizlet) {
        self.not_loaded.remove(&vizlet.id());
        self.vizlets.insert(vizlet.id(), vizlet);
    }

    /// Adds a Vizlet as read from the database, with all its parts.
    pub fn load(&mut self, whole: WholeVizlet) {
        for synapse in whole.synapses {
            self.insert_synapse(synapse);
        }
        for engram in whole.engrams {
            self.insert_engram(engram);
        }
        for kinesis in whole.kineses {
            self.insert_kinesis(kinesis);
        }
        for glia in whole.glias {
            self.insert_glia(glia);
        }
        self.insert_vizlet(whole.vizlet);
    }

    /// Takes a Vizlet that is no longer in use out of memory, with its parts. It stays known by
    /// its name.
    pub fn unload(&mut self, id: VizletId) {
        let Some(vizlet) = self.vizlets.remove(&id) else {
            return;
        };
        self.remove_parts(&vizlet);
        let summary = VizletSummary {
            id,
            name: vizlet.name,
            open_at_start: vizlet.window.open_at_start,
        };
        self.not_loaded.insert(id, summary);
    }

    /// Deletes a Vizlet, with the Synapses, Engrams, Kineses and Glias of its graph. Returns whether
    /// it was here.
    pub fn remove_vizlet(&mut self, id: VizletId) -> bool {
        if self.not_loaded.remove(&id).is_some() {
            return true;
        }
        let Some(vizlet) = self.vizlets.remove(&id) else {
            return false;
        };
        self.remove_parts(&vizlet);
        true
    }

    fn remove_parts(&mut self, vizlet: &Vizlet) {
        for node in vizlet.graph.nodes() {
            match &node.kind {
                NodeKind::Device(_) | NodeKind::Plugin(_) => {}
                NodeKind::Synapse(id) => {
                    self.synapses.remove(id);
                }
                NodeKind::Engram(id) => {
                    self.engrams.remove(id);
                }
                NodeKind::Kinesis(id) => {
                    self.kineses.remove(id);
                }
                NodeKind::Glia(id) => {
                    self.glias.remove(id);
                }
            }
        }
    }

    pub fn synapse(&self, id: SynapseId) -> Option<&Synapse> {
        self.synapses.get(&id)
    }

    pub fn engram(&self, id: EngramId) -> Option<&Engram> {
        self.engrams.get(&id)
    }

    pub fn kinesis(&self, id: KinesisId) -> Option<&Kinesis> {
        self.kineses.get(&id)
    }

    pub fn glia(&self, id: GliaId) -> Option<&Glia> {
        self.glias.get(&id)
    }

    /// A loaded Vizlet.
    pub fn vizlet(&self, id: VizletId) -> Option<&Vizlet> {
        self.vizlets.get(&id)
    }

    /// A loaded Vizlet with a copy of all its parts, to be saved.
    pub fn whole_vizlet(&self, id: VizletId) -> Option<WholeVizlet> {
        let vizlet = self.vizlet(id)?.clone();
        let mut whole = WholeVizlet {
            vizlet,
            synapses: Vec::new(),
            engrams: Vec::new(),
            kineses: Vec::new(),
            glias: Vec::new(),
        };
        for node in whole.vizlet.graph.nodes() {
            match &node.kind {
                NodeKind::Device(_) | NodeKind::Plugin(_) => {}
                NodeKind::Synapse(id) => whole.synapses.extend(self.synapse(*id).cloned()),
                NodeKind::Engram(id) => whole.engrams.extend(self.engram(*id).cloned()),
                NodeKind::Kinesis(id) => whole.kineses.extend(self.kinesis(*id).cloned()),
                NodeKind::Glia(id) => whole.glias.extend(self.glia(*id).cloned()),
            }
        }
        Some(whole)
    }

    /// Adds a copy of a loaded Vizlet, "`its name` 2" or the next number that is free. Returns
    /// it, to be saved; `None` if the Vizlet is not loaded.
    pub fn duplicate_vizlet(&mut self, id: VizletId) -> Option<Vizlet> {
        let whole = self.whole_vizlet(id)?;
        Some(self.add_copy(&whole))
    }

    /// Adds a copy of `whole`, called as it is or with the next number that is free. Returns it,
    /// to be saved.
    pub fn add_copy(&mut self, whole: &WholeVizlet) -> Vizlet {
        let copy = whole.copy(&self.free_name_of_vizlet(&whole.vizlet.name));
        let vizlet = copy.vizlet.clone();
        self.load(copy);
        vizlet
    }

    /// Adds a Vizlet as it once was, out of a backup (D78), and changes none that is here: a deleted one is there
    /// again as itself, and one that is still here gets a copy beside it. A name that is taken gets a number.
    /// Returns it, to be saved.
    pub fn add_old(&mut self, mut whole: WholeVizlet) -> Vizlet {
        if self.has_vizlet(whole.vizlet.id()) {
            return self.add_copy(&whole);
        }
        whole.vizlet.name = self.free_name_of_vizlet(&whole.vizlet.name);
        let vizlet = whole.vizlet.clone();
        self.load(whole);
        vizlet
    }

    fn free_name_of_vizlet(&self, base: &str) -> String {
        numbered(base, |name| self.is_free_for_a_vizlet(name))
    }

    /// Whether a new Vizlet can be called `name`: no other is, whatever the capitals, nor is the main window.
    pub fn is_free_for_a_vizlet(&self, name: &str) -> bool {
        checked_title(name, self.vizlet_names().map(|(_, name)| name)).is_ok()
    }

    /// The Synapse, Engram, Kinesis, Glia or plugin's node a node is, as it would be saved by
    /// itself; `None` for a device's.
    pub fn part(&self, node: &NodeKind) -> Option<Part> {
        match node {
            NodeKind::Device(_) => None,
            NodeKind::Plugin(plugin) => {
                Some(Part::Plugin(SavedPlugin::new(&plugin.name, plugin.clone())))
            }
            NodeKind::Synapse(id) => self.synapse(*id).cloned().map(Part::Synapse),
            NodeKind::Engram(id) => self.engram(*id).cloned().map(Part::Engram),
            NodeKind::Kinesis(id) => self.kinesis(*id).cloned().map(Part::Kinesis),
            NodeKind::Glia(id) => self.glia(*id).cloned().map(Part::Glia),
        }
    }

    /// Only what `nodes` refer to, without any Vizlet.
    pub(crate) fn only(&self, nodes: &[Node]) -> Library {
        let mut only = Library::default();
        for node in nodes {
            // WHY: a device's node holds all of it.
            if let Some(part) = self.part(&node.kind) {
                only.insert_part(part);
            }
        }
        only
    }

    /// Adds what a node refers to, replacing one with the same id.
    pub(crate) fn insert_part(&mut self, part: Part) {
        match part {
            Part::Synapse(synapse) => self.insert_synapse(synapse),
            Part::Engram(engram) => self.insert_engram(engram),
            Part::Kinesis(kinesis) => self.insert_kinesis(kinesis),
            Part::Glia(glia) => self.insert_glia(glia),
            // WHY: a plugin's node holds all of it.
            Part::Plugin(_) => {}
        }
    }

    pub(crate) fn engrams_mut(&mut self) -> impl Iterator<Item = &mut Engram> {
        self.engrams.values_mut()
    }

    /// The loaded Vizlet `item` belongs to; `None` for a part no graph uses, such as one whose
    /// node was removed.
    pub fn vizlet_of(&self, item: &Item) -> Option<VizletId> {
        let kind = match item {
            Item::Vizlet(vizlet) => return Some(vizlet.id()),
            Item::Synapse(synapse) => NodeKind::Synapse(synapse.id()),
            Item::Engram(engram) => NodeKind::Engram(engram.id()),
            Item::Kinesis(kinesis) => NodeKind::Kinesis(kinesis.id()),
            Item::Glia(glia) => NodeKind::Glia(glia.id()),
        };
        self.vizlets
            .values()
            .find(|vizlet| vizlet.graph.nodes().iter().any(|node| node.kind == kind))
            .map(Vizlet::id)
    }

    /// The Vizlets that are loaded, in no particular order.
    pub fn loaded_vizlets(&self) -> impl Iterator<Item = VizletId> + '_ {
        self.vizlets.keys().copied()
    }

    /// Every Vizlet's name, loaded or not, in no particular order.
    pub fn vizlet_names(&self) -> impl Iterator<Item = (VizletId, &str)> {
        let loaded = self
            .vizlets
            .values()
            .map(|vizlet| (vizlet.id(), vizlet.name.as_str()));
        let not_loaded = self
            .not_loaded
            .values()
            .map(|summary| (summary.id, summary.name.as_str()));
        loaded.chain(not_loaded)
    }

    /// A Vizlet's name, loaded or not.
    pub fn vizlet_name(&self, id: VizletId) -> Option<&str> {
        let loaded = self.vizlets.get(&id).map(|vizlet| &vizlet.name);
        let not_loaded = || self.not_loaded.get(&id).map(|summary| &summary.name);
        loaded.or_else(not_loaded).map(String::as_str)
    }

    /// Whether there is such a Vizlet, loaded or not.
    pub fn has_vizlet(&self, id: VizletId) -> bool {
        self.vizlets.contains_key(&id) || self.not_loaded.contains_key(&id)
    }

    /// The name `typed` gives the Vizlet `id`, or `None` if that is its name already.
    ///
    /// # Errors
    ///
    /// A name that is blank, that another Vizlet has, whatever the capitals, or that is the main window's.
    pub fn new_name_of_vizlet(
        &self,
        id: VizletId,
        typed: &str,
    ) -> Result<Option<String>, NameError> {
        let unchanged = self
            .vizlet_names()
            .any(|(other, name)| other == id && name == typed.trim());
        if unchanged {
            return Ok(None);
        }
        let others = self
            .vizlet_names()
            .filter(|&(other, _)| other != id)
            .map(|(_, name)| name);
        checked_title(typed, others).map(Some)
    }

    /// Every HoloFrame, in no particular order.
    pub fn holoframes(&self) -> impl Iterator<Item = &HoloFrame> {
        self.holoframes.values()
    }

    pub fn holoframe(&self, id: HoloFrameId) -> Option<&HoloFrame> {
        self.holoframes.get(&id)
    }

    /// The HoloFrames a Vizlet is in, by name.
    pub fn holoframes_with(&self, vizlet: VizletId) -> Vec<&HoloFrame> {
        let mut with_it: Vec<&HoloFrame> = self.holoframes().filter(|it| it.has(vizlet)).collect();
        with_it.sort_unstable_by_key(|holoframe| &holoframe.name);
        with_it
    }

    /// Whether a Vizlet follows the HoloFrames it is in (D125). One that is in none does not.
    pub fn follows_holoframes(&self, vizlet: VizletId) -> bool {
        let mut holoframes = self.holoframes();
        holoframes.any(|holoframe| holoframe.followers().any(|other| other == vizlet))
    }

    /// Adds a HoloFrame, replacing one with the same id.
    pub fn insert_holoframe(&mut self, holoframe: HoloFrame) {
        self.holoframes.insert(holoframe.id(), holoframe);
    }

    /// Deletes a HoloFrame. Its Vizlets stay.
    pub fn remove_holoframe(&mut self, id: HoloFrameId) {
        self.holoframes.remove(&id);
    }

    /// An empty HoloFrame that is not here yet, called `base` or with the next number that is free.
    pub fn new_holoframe(&self, base: &str) -> HoloFrame {
        HoloFrame::new(&self.free_name_of_holoframe(base))
    }

    /// `old`, out of a backup (D78), as it can be added without changing one that is here: as itself if it was
    /// deleted, else as another one. A name that is taken gets a number.
    pub fn holoframe_as_new(&self, mut old: HoloFrame) -> HoloFrame {
        old.name = self.free_name_of_holoframe(&old.name);
        if self.holoframes.contains_key(&old.id) {
            old.id = HoloFrameId::generate();
        }
        old
    }

    /// A HoloFrame with a copy of every Vizlet in it, to be saved or exported; `None` if one of them is not loaded.
    pub fn whole_holoframe(&self, id: HoloFrameId) -> Option<WholeHoloFrame> {
        let holoframe = self.holoframe(id)?.clone();
        let vizlets = holoframe.vizlets().map(|vizlet| self.whole_vizlet(vizlet));
        Some(WholeHoloFrame {
            vizlets: vizlets.collect::<Option<_>>()?,
            holoframe,
        })
    }

    /// Adds copies of the Vizlets in `whole`. Returns them with the copy of the HoloFrame they are in, which is not
    /// here yet. Each is called as it is or with the next number that is free.
    pub fn add_vizlets_of(&mut self, whole: &WholeHoloFrame) -> (HoloFrame, Vec<Vizlet>) {
        let copy = whole.copy(&self.free_name_of_holoframe(&whole.holoframe.name));
        // WHY: a copy's ids are new, so each goes in as itself.
        let vizlets = copy.vizlets.into_iter();
        let vizlets = vizlets.map(|vizlet| self.add_old(vizlet)).collect();
        (copy.holoframe, vizlets)
    }

    fn free_name_of_holoframe(&self, base: &str) -> String {
        let taken: Vec<String> = self.holoframes().map(|other| other.name.clone()).collect();
        free_name(base, &taken)
    }

    /// The name `typed` gives `holoframe`, or `None` if that is its name already.
    ///
    /// # Errors
    ///
    /// A name that is blank, or that another HoloFrame has.
    pub fn new_name_of_holoframe(
        &self,
        holoframe: &HoloFrame,
        typed: &str,
    ) -> Result<Option<String>, NameError> {
        if typed.trim() == holoframe.name {
            return Ok(None);
        }
        let others = self.holoframes().filter(|other| other.id != holoframe.id);
        checked_name(typed, others.map(|other| other.name.as_str())).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CaptureBackground, Transition, WindowPosition, WindowSettings, WindowSize};

    fn vizlet(name: &str) -> Vizlet {
        let window = WindowSettings {
            size: WindowSize::new(100.0, 100.0).unwrap(),
            position: WindowPosition { x: 0.0, y: 0.0 },
            always_on_top: true,
            click_through: false,
            locked: false,
            overlay: true,
            capture_window: false,
            capture_background: CaptureBackground::Transparent,
            open_at_start: false,
            outline: false,
            transition: Transition::default(),
        };
        Vizlet::new(name, "", window)
    }

    #[test]
    fn a_vizlet_takes_a_trimmed_name_that_no_other_vizlet_has() {
        let throttle = vizlet("Throttle");
        let mut library = Library::of(vec![VizletSummary {
            id: throttle.id(),
            name: throttle.name.clone(),
            open_at_start: false,
        }]);
        let stick = vizlet("Stick");
        let id = stick.id();
        library.insert_vizlet(stick);
        library.insert_synapse(Synapse::new("Gear"));

        let named = |typed| library.new_name_of_vizlet(id, typed);

        assert_eq!(named("  Gear "), Ok(Some("Gear".to_owned())), "a Synapse's");
        assert_eq!(named(" Stick "), Ok(None), "its own");
        assert_eq!(named("   "), Err(NameError::Blank));
        assert_eq!(
            named("Throttle"),
            Err(NameError::Taken("Throttle".to_owned())),
            "one that is not loaded"
        );
        let taken = Err(NameError::Taken("Throttle".to_owned()));
        assert_eq!(named("throttle"), taken, "capitals do not count");
        assert_eq!(named("StarVizion"), Err(NameError::MainWindow));
        assert_eq!(named("STICK"), Ok(Some("STICK".to_owned())), "its own");
    }

    #[test]
    fn a_copy_and_an_old_vizlet_get_a_number_though_the_capitals_differ() {
        let mut library = Library::default();
        let throttle = vizlet("throttle");
        library.insert_vizlet(vizlet("THROTTLE 2"));
        library.insert_vizlet(throttle.clone());
        let mut old = library.whole_vizlet(throttle.id()).unwrap();

        assert_eq!(library.add_copy(&old).name, "throttle 3");
        library.remove_vizlet(throttle.id());
        old.vizlet.name = "Throttle 3".to_owned();
        assert_eq!(library.add_old(old).name, "Throttle 3 2");
    }

    #[test]
    fn a_holoframe_takes_a_name_that_no_other_holoframe_has() {
        let mut library = Library::default();
        library.insert_vizlet(vizlet("Stick"));
        let racing = library.new_holoframe("Racing");
        library.insert_holoframe(racing.clone());
        let second = library.new_holoframe("Racing");
        assert_eq!(second.name, "Racing 2");
        library.insert_holoframe(second);

        let named = |typed| library.new_name_of_holoframe(&racing, typed);

        assert_eq!(named(" Stick "), Ok(Some("Stick".to_owned())), "a Vizlet's");
        assert_eq!(named(" Racing "), Ok(None), "its own");
        assert_eq!(named(" "), Err(NameError::Blank));
        let taken = NameError::Taken("Racing 2".to_owned());
        assert_eq!(named("Racing 2"), Err(taken));
    }

    #[test]
    fn a_holoframe_used_twice_makes_vizlets_of_its_own_each_time() {
        let mut library = Library::default();
        let (stick, throttle) = (vizlet("Stick"), vizlet("Throttle"));
        let mut racing = HoloFrame::new("Racing");
        for one in [&stick, &throttle] {
            racing.put_in(one.id());
        }
        library.insert_vizlet(stick.clone());
        library.insert_holoframe(racing.clone());
        assert_eq!(library.whole_holoframe(racing.id()), None, "one is missing");
        library.insert_vizlet(throttle);
        let whole = library.whole_holoframe(racing.id()).unwrap();

        for number in [2, 3] {
            let (holoframe, vizlets) = library.add_vizlets_of(&whole);

            assert_eq!(holoframe.name, format!("Racing {number}"));
            let names = vizlets.iter().map(|vizlet| vizlet.name.clone());
            assert!(names.eq([format!("Stick {number}"), format!("Throttle {number}")]));
            assert!(holoframe.vizlets().eq(vizlets.iter().map(Vizlet::id)));
            assert!(library.holoframe(holoframe.id()).is_none(), "not here yet");
            library.insert_holoframe(holoframe);
        }
        assert_eq!(library.vizlet_names().count(), 6);
        assert_eq!(library.vizlet(stick.id()), Some(&stick));
    }

    #[test]
    fn an_unloaded_vizlet_is_known_by_its_name_only() {
        let mut library = Library::default();
        let stick = vizlet("Stick");
        let id = stick.id();
        library.insert_vizlet(stick);

        library.unload(id);

        assert_eq!(library.vizlet(id), None);
        assert!(library.has_vizlet(id));
        assert_eq!(library.vizlet_names().collect::<Vec<_>>(), [(id, "Stick")]);
        assert_eq!(library.vizlet_name(id), Some("Stick"));
        assert!(library.remove_vizlet(id));
        assert!(!library.has_vizlet(id));
    }
}
