//! A Glia: the effects a Synapse gives its drawings (D70). It plugs into Synapses only, one into
//! each, and may be in several. The switch of an effect's main value turns the effect on; its
//! other values come from the Glia.
//!
//! *Refactor slice 15a* builds Opacity. The drop shadow, glow, blur and the rest follow in their
//! slices.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::GliaId;

/// The names formulas give a Glia's properties, as `glia.Opacity`.
pub const FIELD_OPACITY: &str = "Opacity";

/// Every property of a Glia, in the order its node shows them.
pub const GLIA_PROPERTIES: [&str; 1] = [FIELD_OPACITY];

/// One Glia. It belongs to one Vizlet (D77).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Glia {
    pub(crate) id: GliaId,
    pub name: String,
    /// How solid the whole drawing is, 0 (see-through) to 1, while its switch is on.
    pub opacity: f64,
    /// The properties whose In Synapse switch is on. For an effect's main value, that it is on.
    pub(crate) in_synapse: BTreeSet<String>,
}

impl Glia {
    /// A new Glia, which leaves a drawing as it is: every effect is off.
    // WHY: the plan switches Glow on in a new Glia; Glow comes with slice 18, and until then
    // nothing is (Krondor, 2026-12-26).
    pub fn new(name: &str) -> Glia {
        Glia {
            id: GliaId::generate(),
            name: name.to_owned(),
            opacity: 1.0,
            in_synapse: BTreeSet::new(),
        }
    }

    pub fn id(&self) -> GliaId {
        self.id
    }

    /// Puts its numbers back to how a new one starts. Its name, its switches and so what is wired
    /// onto its rows stay.
    pub fn reset(&mut self) {
        *self = Glia {
            id: self.id,
            in_synapse: std::mem::take(&mut self.in_synapse),
            ..Glia::new(&self.name)
        };
    }

    /// The number of the property called `name`, as formulas read it, if it has it.
    pub fn value(&self, name: &str) -> Option<f64> {
        match name {
            FIELD_OPACITY => Some(self.opacity),
            _ => None,
        }
    }

    /// The number of the property called `name`, to be changed.
    pub fn value_mut(&mut self, name: &str) -> Option<&mut f64> {
        match name {
            FIELD_OPACITY => Some(&mut self.opacity),
            _ => None,
        }
    }

    /// Whether the In Synapse switch of the property called `name` is on: the effect works, and
    /// the Synapses it is plugged into have a row for it.
    pub fn in_synapse(&self, name: &str) -> bool {
        self.in_synapse.contains(name)
    }

    /// The properties whose In Synapse switch is on.
    pub fn properties_in_synapse(&self) -> impl Iterator<Item = &str> {
        self.in_synapse.iter().map(String::as_str)
    }

    /// Turns the In Synapse switch of the property called `name` on or off. Nothing happens for a
    /// property it does not have.
    pub fn set_in_synapse(&mut self, name: &str, on: bool) {
        if !on {
            self.in_synapse.remove(name);
        } else if self.value(name).is_some() {
            self.in_synapse.insert(name.to_owned());
        }
    }

    /// How solid it makes a drawing: its opacity while that is on, else 1.
    pub fn opacity_on(&self) -> f64 {
        if self.in_synapse(FIELD_OPACITY) {
            self.opacity
        } else {
            1.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_glia_has_every_effect_off_and_leaves_a_drawing_solid() {
        let glia = Glia::new("Look");
        assert_eq!(glia.value("Opacity"), Some(1.0));
        assert_eq!(glia.properties_in_synapse().count(), 0);
        assert_eq!(glia.opacity_on(), 1.0);
    }

    #[test]
    fn opacity_counts_only_while_its_switch_is_on() {
        let mut glia = Glia::new("Look");
        *glia.value_mut("Opacity").unwrap() = 0.25;
        assert_eq!(glia.opacity_on(), 1.0);
        glia.set_in_synapse("Opacity", true);
        assert_eq!(glia.opacity_on(), 0.25);
        glia.set_in_synapse("Width", true);
        assert!(!glia.in_synapse("Width"), "a property it does not have");
        assert!(glia.value_mut("Glow").is_none());
    }

    #[test]
    fn a_reset_keeps_the_name_and_the_switches() {
        let mut glia = Glia::new("Look");
        glia.opacity = 0.3;
        glia.set_in_synapse("Opacity", true);
        let id = glia.id();

        glia.reset();

        assert_eq!((glia.id(), glia.name.as_str()), (id, "Look"));
        assert_eq!(glia.opacity, 1.0);
        assert!(glia.in_synapse("Opacity"));
    }
}
