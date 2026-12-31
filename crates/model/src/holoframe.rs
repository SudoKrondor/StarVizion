//! A HoloFrame: a group of the user's Vizlets that are turned on and off together
//! (`docs/holoframes-and-persistence.md`, HoloFrames; D113). A Vizlet can be in any number of them.

use crate::{GraphPosition, HoloFrameId, VizletId, WholeVizlet};

/// Where the first Vizlet goes in the HoloFrame Editor: beside the HoloFrame's own node, with room for the
/// line between them.
const FIRST: GraphPosition = GraphPosition { x: 280.0, y: 0.0 };
/// From one Vizlet to the next one under it: a node's height there, and a gap.
const NEXT: f32 = 200.0;

/// A named group of Vizlets. It holds nothing of the Vizlets themselves, such as where their windows are.
#[derive(Debug, Clone, PartialEq)]
pub struct HoloFrame {
    pub(crate) id: HoloFrameId,
    pub name: String,
    /// Where its own node is in the HoloFrame Editor.
    place: GraphPosition,
    /// In the order they were put in, each Vizlet once.
    members: Vec<Member>,
}

/// A Vizlet in a HoloFrame.
#[derive(Debug, Clone, PartialEq)]
struct Member {
    vizlet: VizletId,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HoloFrameNode {
    /// The HoloFrame's own.
    HoloFrame,
    /// That of a Vizlet in it.
    Vizlet(VizletId),
}

impl HoloFrame {
    /// An empty one.
    pub fn new(name: &str) -> HoloFrame {
        HoloFrame {
            id: HoloFrameId::generate(),
            name: name.to_owned(),
            place: GraphPosition::default(),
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

    /// Puts a Vizlet in, after the others and under the lowest of them. One that is in it already stays where it is.
    pub fn put_in(&mut self, vizlet: VizletId) {
        let places = self.members.iter().map(|member| member.place);
        let lowest = places.max_by(|a, b| a.y.total_cmp(&b.y));
        let place = lowest.map_or(FIRST, |lowest| GraphPosition {
            y: lowest.y + NEXT,
            ..lowest
        });
        self.put_in_at(vizlet, place);
    }

    /// Puts a Vizlet in, after the others, with its node at `place`. One that is in it already stays where it is.
    pub fn put_in_at(&mut self, vizlet: VizletId, place: GraphPosition) {
        if !self.has(vizlet) {
            self.members.push(Member { vizlet, place });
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

    /// Its nodes in the HoloFrame Editor and where they are, its own first.
    pub fn nodes(&self) -> impl Iterator<Item = (HoloFrameNode, GraphPosition)> + '_ {
        let members = self.members.iter();
        let vizlets = members.map(|member| (HoloFrameNode::Vizlet(member.vizlet), member.place));
        std::iter::once((HoloFrameNode::HoloFrame, self.place)).chain(vizlets)
    }

    /// Moves a node. That of a Vizlet that is not in it has none.
    pub fn move_node(&mut self, node: HoloFrameNode, to: GraphPosition) {
        match node {
            HoloFrameNode::HoloFrame => self.place = to,
            HoloFrameNode::Vizlet(vizlet) => {
                let mut members = self.members.iter_mut();
                if let Some(member) = members.find(|member| member.vizlet == vizlet) {
                    member.place = to;
                }
            }
        }
    }
}

impl WholeHoloFrame {
    /// A separate one called `name` that is otherwise the same: it, its Vizlets and all their parts have ids of their
    /// own. The Vizlets keep their names.
    pub fn copy(&self, name: &str) -> WholeHoloFrame {
        let mut copy = self.clone();
        copy.holoframe.id = HoloFrameId::generate();
        name.clone_into(&mut copy.holoframe.name);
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
    fn a_vizlet_goes_under_the_lowest_and_a_moved_node_stays_where_it_is() {
        let [stick, throttle, chat] = [(); 3].map(|()| VizletId::generate());
        let mut racing = HoloFrame::new("Racing");
        racing.put_in(stick);
        let at = GraphPosition { x: 500.0, y: 40.0 };
        racing.move_node(HoloFrameNode::Vizlet(stick), at);
        racing.put_in(throttle);
        let dropped = GraphPosition { x: 50.0, y: -90.0 };
        racing.put_in_at(chat, dropped);
        racing.put_in_at(stick, dropped);
        racing.move_node(HoloFrameNode::HoloFrame, dropped);

        let under = GraphPosition {
            y: at.y + NEXT,
            ..at
        };
        let expected = [
            (HoloFrameNode::HoloFrame, dropped),
            (HoloFrameNode::Vizlet(stick), at),
            (HoloFrameNode::Vizlet(throttle), under),
            (HoloFrameNode::Vizlet(chat), dropped),
        ];
        assert!(racing.nodes().eq(expected));
    }
}
