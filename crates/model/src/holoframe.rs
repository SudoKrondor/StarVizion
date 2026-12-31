//! A HoloFrame: a group of the user's Vizlets that are turned on and off together
//! (`docs/holoframes-and-persistence.md`, HoloFrames; D113). A Vizlet can be in any number of them.

use crate::{HoloFrameId, VizletId};

/// A named group of Vizlets. It holds nothing of the Vizlets themselves, such as where they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoloFrame {
    pub(crate) id: HoloFrameId,
    pub name: String,
    /// In the order they were put in, each once.
    vizlets: Vec<VizletId>,
}

impl HoloFrame {
    /// An empty one.
    pub fn new(name: &str) -> HoloFrame {
        HoloFrame {
            id: HoloFrameId::generate(),
            name: name.to_owned(),
            vizlets: Vec::new(),
        }
    }

    pub fn id(&self) -> HoloFrameId {
        self.id
    }

    /// The Vizlets in it, in the order they were put in.
    pub fn vizlets(&self) -> &[VizletId] {
        &self.vizlets
    }

    pub fn has(&self, vizlet: VizletId) -> bool {
        self.vizlets.contains(&vizlet)
    }

    /// Puts a Vizlet in, after the others. One that is in it already stays where it is.
    pub fn put_in(&mut self, vizlet: VizletId) {
        if !self.has(vizlet) {
            self.vizlets.push(vizlet);
        }
    }

    /// Takes a Vizlet out.
    pub fn take_out(&mut self, vizlet: VizletId) {
        self.keep_only(|other| other != vizlet);
    }

    /// Takes out every Vizlet that `stays` is false for.
    pub fn keep_only(&mut self, stays: impl Fn(VizletId) -> bool) {
        self.vizlets.retain(|&vizlet| stays(vizlet));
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
        assert_eq!(racing.vizlets(), [stick, throttle, chat]);

        racing.take_out(throttle);
        assert_eq!(racing.vizlets(), [stick, chat]);
        assert!(!racing.has(throttle));
    }
}
