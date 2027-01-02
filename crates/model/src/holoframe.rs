//! A HoloFrame: a group of the user's Vizlets that are turned on and off together
//! (`docs/holoframes-and-persistence.md`, HoloFrames; D113). A Vizlet can be in any number of them.

use crate::{GraphPosition, HoloFrameId, ShowKind, ShowWhen, VizletId, WholeVizlet};

/// How far left of the HoloFrame's own node a Vizlet or plugin goes in the HoloFrame Editor, with room for the line
/// between them (D117).
const BESIDE: f32 = 280.0;
/// From one Vizlet or plugin to the next one under it: a node's height there, and a gap.
const NEXT: f32 = 230.0;

/// A named group of Vizlets. It holds nothing of the Vizlets themselves, such as where their windows are.
#[derive(Debug, Clone, PartialEq)]
pub struct HoloFrame {
    pub(crate) id: HoloFrameId,
    pub name: String,
    /// Its show/hide trigger. Its states are those of the plugins in it.
    pub show_when: ShowWhen,
    /// StarVizion turns it on whenever it starts (D120). The setting of a Vizlet that follows it does not count then.
    pub open_at_start: bool,
    /// Where its own node is in the HoloFrame Editor.
    place: GraphPosition,
    /// The plugins whose states can show and hide it, in the order they were put in, each once.
    plugins: Vec<Plugin>,
    /// In the order they were put in, each Vizlet once.
    members: Vec<Member>,
}

/// A Vizlet in a HoloFrame.
#[derive(Debug, Clone, PartialEq)]
struct Member {
    vizlet: VizletId,
    /// It is on while this HoloFrame is, and not by its own buttons (D125). The same in every HoloFrame it is in.
    follows: bool,
    /// Where its node is in the HoloFrame Editor.
    place: GraphPosition,
}

/// A plugin in a HoloFrame.
#[derive(Debug, Clone, PartialEq)]
struct Plugin {
    /// Its id, as its description gives it.
    id: String,
    /// Where its node is in the HoloFrame Editor.
    place: GraphPosition,
}

/// A HoloFrame with every Vizlet in it in full: what is saved to the User Library or a file, and used from there, as
/// one.
#[derive(Debug, Clone, PartialEq)]
pub struct WholeHoloFrame {
    pub holoframe: HoloFrame,
    /// Those in `holoframe`, in the same order.
    pub vizlets: Vec<WholeVizlet>,
}

/// A node in the HoloFrame Editor.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum HoloFrameNode {
    /// The HoloFrame's own.
    HoloFrame,
    /// That of the plugin with this id.
    Plugin(String),
    /// That of a Vizlet in it.
    Vizlet(VizletId),
}

impl HoloFrame {
    /// An empty one.
    pub fn new(name: &str) -> HoloFrame {
        HoloFrame {
            id: HoloFrameId::generate(),
            name: name.to_owned(),
            // WHY: a plugin put in hides the Vizlets while its state is on, as on the star map, and does nothing
            // while it gives no signal.
            show_when: ShowWhen::new(ShowKind::HideWhile),
            open_at_start: false,
            place: GraphPosition::default(),
            plugins: Vec::new(),
            members: Vec::new(),
        }
    }

    pub fn id(&self) -> HoloFrameId {
        self.id
    }

    /// The Vizlets in it, in the order they were put in.
    pub fn vizlets(&self) -> impl ExactSizeIterator<Item = VizletId> + '_ {
        self.members.iter().map(|member| member.vizlet)
    }

    pub fn has(&self, vizlet: VizletId) -> bool {
        self.vizlets().any(|other| other == vizlet)
    }

    /// The Vizlets in it that follow it, in the order they were put in: what it turns on and off, and hides (D125).
    pub fn followers(&self) -> impl Iterator<Item = VizletId> + '_ {
        let followers = self.members.iter().filter(|member| member.follows);
        followers.map(|member| member.vizlet)
    }

    /// Lets a Vizlet in it follow it, or not.
    pub fn set_follows(&mut self, vizlet: VizletId, follows: bool) {
        let mut members = self.members.iter_mut();
        if let Some(member) = members.find(|member| member.vizlet == vizlet) {
            member.follows = follows;
        }
    }

    /// Puts a Vizlet in, after the others, following it and with its node in the next free place. One that is in it
    /// already stays as it is.
    pub fn put_in(&mut self, vizlet: VizletId) {
        self.put_in_at(vizlet, self.next_place());
    }

    /// The place left of its own node for one more, under the lowest Vizlet or plugin, so it covers none.
    fn next_place(&self) -> GraphPosition {
        let members = self.members.iter().map(|member| member.place);
        let plugins = self.plugins.iter().map(|plugin| plugin.place);
        let lowest = members.chain(plugins).map(|place| place.y);
        GraphPosition {
            x: self.place.x - BESIDE,
            y: lowest
                .reduce(f32::max)
                .map_or(self.place.y, |lowest| lowest + NEXT),
        }
    }

    /// Puts a Vizlet in, after the others, following it and with its node at `place`. One that is in it already stays
    /// as it is.
    pub fn put_in_at(&mut self, vizlet: VizletId, place: GraphPosition) {
        if !self.has(vizlet) {
            self.members.push(Member {
                vizlet,
                follows: true,
                place,
            });
        }
    }

    /// Takes a Vizlet out.
    pub fn take_out(&mut self, vizlet: VizletId) {
        self.keep_only(|other| other != vizlet);
    }

    /// Takes out every Vizlet that `stays` is false for.
    pub fn keep_only(&mut self, stays: impl Fn(VizletId) -> bool) {
        self.members.retain(|member| stays(member.vizlet));
    }

    /// The ids of the plugins in it, in the order they were put in.
    pub fn plugins(&self) -> impl Iterator<Item = &str> {
        self.plugins.iter().map(|plugin| plugin.id.as_str())
    }

    /// Puts a plugin in, with its node at `place`, or in the next free place. One that is in it already stays
    /// where it is.
    pub fn put_plugin_in(&mut self, id: &str, place: Option<GraphPosition>) {
        if self.plugins().any(|other| other == id) {
            return;
        }
        let place = place.unwrap_or_else(|| self.next_place());
        let id = id.to_owned();
        self.plugins.push(Plugin { id, place });
    }

    /// Takes a plugin out, and its states with it.
    pub fn take_plugin_out(&mut self, id: &str) {
        self.plugins.retain(|plugin| plugin.id != id);
        self.show_when.keep_only(|state| state.plugin != id);
    }

    /// Its nodes in the HoloFrame Editor and where they are, its own first.
    pub fn nodes(&self) -> impl Iterator<Item = (HoloFrameNode, GraphPosition)> + '_ {
        let plugins = self.plugins.iter();
        let plugins = plugins.map(|it| (HoloFrameNode::Plugin(it.id.clone()), it.place));
        let members = self.members.iter();
        let vizlets = members.map(|member| (HoloFrameNode::Vizlet(member.vizlet), member.place));
        std::iter::once((HoloFrameNode::HoloFrame, self.place))
            .chain(plugins)
            .chain(vizlets)
    }

    /// Moves a node. What is not in it has none.
    pub fn move_node(&mut self, node: &HoloFrameNode, to: GraphPosition) {
        match node {
            HoloFrameNode::HoloFrame => self.place = to,
            HoloFrameNode::Plugin(id) => {
                let mut plugins = self.plugins.iter_mut();
                if let Some(plugin) = plugins.find(|plugin| plugin.id == *id) {
                    plugin.place = to;
                }
            }
            HoloFrameNode::Vizlet(vizlet) => {
                let mut members = self.members.iter_mut();
                if let Some(member) = members.find(|member| member.vizlet == *vizlet) {
                    member.place = to;
                }
            }
        }
    }
}

impl WholeHoloFrame {
    /// A separate one called `name` that is otherwise the same: it, its Vizlets and all their parts have ids of their
    /// own. The Vizlets keep their names, and follow it if they follow this one. It does not start with StarVizion,
    /// whatever this one does: the user says so for each.
    pub fn copy(&self, name: &str) -> WholeHoloFrame {
        let mut copy = self.clone();
        copy.holoframe.id = HoloFrameId::generate();
        name.clone_into(&mut copy.holoframe.name);
        copy.holoframe.open_at_start = false;
        for (member, whole) in copy.holoframe.members.iter_mut().zip(&mut copy.vizlets) {
            *whole = whole.copy(&whole.vizlet.name);
            member.vizlet = whole.vizlet.id();
        }
        copy
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PluginState;

    #[test]
    fn a_vizlet_is_in_a_holoframe_once_in_the_order_put_in() {
        let [stick, throttle, chat] = [(); 3].map(|()| VizletId::generate());
        let mut racing = HoloFrame::new("Racing");
        for vizlet in [stick, throttle, chat, stick] {
            racing.put_in(vizlet);
        }
        assert!(racing.vizlets().eq([stick, throttle, chat]));

        racing.take_out(throttle);
        assert!(racing.vizlets().eq([stick, chat]));
        assert!(!racing.has(throttle));
    }

    #[test]
    fn a_copy_does_not_start_with_starvizion() {
        let mut holoframe = HoloFrame::new("Racing");
        assert!(!holoframe.open_at_start);
        holoframe.open_at_start = true;
        let vizlets = Vec::new();
        let whole = WholeHoloFrame { holoframe, vizlets };
        assert!(!whole.copy("Racing 2").holoframe.open_at_start);
    }

    #[test]
    fn a_vizlet_goes_left_under_the_lowest_and_a_moved_node_stays_where_it_is() {
        let [stick, throttle, chat] = [(); 3].map(|()| VizletId::generate());
        let mut racing = HoloFrame::new("Racing");
        racing.put_in(stick);
        let at = GraphPosition { x: 500.0, y: 40.0 };
        racing.move_node(&HoloFrameNode::Vizlet(stick), at);
        racing.put_in(throttle);
        let dropped = GraphPosition { x: 50.0, y: -90.0 };
        racing.put_in_at(chat, dropped);
        racing.put_in_at(stick, dropped);
        racing.move_node(&HoloFrameNode::HoloFrame, dropped);

        let under = GraphPosition {
            x: -BESIDE,
            y: at.y + NEXT,
        };
        let expected = [
            (HoloFrameNode::HoloFrame, dropped),
            (HoloFrameNode::Vizlet(stick), at),
            (HoloFrameNode::Vizlet(throttle), under),
            (HoloFrameNode::Vizlet(chat), dropped),
        ];
        assert!(racing.nodes().eq(expected));
    }

    #[test]
    fn vizlets_and_plugins_go_in_one_column_left_of_it_wherever_it_is() {
        let [stick, throttle] = [(); 2].map(|()| VizletId::generate());
        let mut racing = HoloFrame::new("Racing");
        let own = GraphPosition { x: 1000.0, y: 50.0 };
        racing.move_node(&HoloFrameNode::HoloFrame, own);
        racing.put_in(stick);
        racing.put_plugin_in("game", None);
        racing.put_in(throttle);

        let at = |node: HoloFrameNode| racing.nodes().find(|(it, _)| *it == node).unwrap().1;
        let column = [
            at(HoloFrameNode::Vizlet(stick)),
            at(HoloFrameNode::Plugin("game".to_owned())),
            at(HoloFrameNode::Vizlet(throttle)),
        ];
        let expected = [0.0, 1.0, 2.0].map(|down| GraphPosition {
            x: own.x - BESIDE,
            y: own.y + down * NEXT,
        });
        assert_eq!(column, expected);
    }

    #[test]
    fn a_plugin_is_in_it_once_left_of_it_and_takes_its_states_with_it() {
        let state = |plugin: &str| PluginState {
            plugin: plugin.to_owned(),
            state: "map".to_owned(),
        };
        let mut racing = HoloFrame::new("Racing");
        let at = GraphPosition { x: -90.0, y: 40.0 };
        racing.put_plugin_in("game", None);
        racing.put_plugin_in("twitch", None);
        racing.put_plugin_in("game", Some(at));
        racing.show_when.set(&state("game"), true);
        racing.show_when.set(&state("twitch"), true);
        racing.move_node(&HoloFrameNode::Plugin("twitch".to_owned()), at);

        let places = racing.nodes().skip(1);
        let expected = [
            (
                HoloFrameNode::Plugin("game".to_owned()),
                GraphPosition { x: -BESIDE, y: 0.0 },
            ),
            (HoloFrameNode::Plugin("twitch".to_owned()), at),
        ];
        assert!(places.eq(expected));

        racing.take_plugin_out("game");
        assert!(racing.plugins().eq(["twitch"]));
        assert_eq!(racing.show_when.states(), [state("twitch")]);
    }
}
