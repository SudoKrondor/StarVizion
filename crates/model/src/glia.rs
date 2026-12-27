//! A Glia: the effects a Synapse gives its drawings (D70). It plugs into Synapses only, one into
//! each, and may be in several. The switch of an effect's main value turns the effect on; its
//! other values come from the Glia, and their own switches make them rows in the Synapse.
//!
//! *Refactor slice 15a* builds Opacity, *15b* the drop shadow. Glow, blur and the rest follow in
//! their slices.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{GliaId, Rgba};

/// The names formulas give a Glia's properties, as `glia.Opacity`.
pub const FIELD_OPACITY: &str = "Opacity";
/// How dark the drop shadow is, 0 to 1: its main value, whose switch turns the shadow on.
pub const FIELD_SHADOW_ALPHA: &str = "ShadowAlpha";
pub const FIELD_SHADOW_X: &str = "ShadowX";
pub const FIELD_SHADOW_Y: &str = "ShadowY";
pub const FIELD_SHADOW_COLOUR: &str = "ShadowColour";

/// Every property of a Glia, in the order its node shows them.
pub const GLIA_PROPERTIES: [&str; 5] = [
    FIELD_OPACITY,
    FIELD_SHADOW_ALPHA,
    FIELD_SHADOW_X,
    FIELD_SHADOW_Y,
    FIELD_SHADOW_COLOUR,
];

/// The effect a Glia property is a second value of, as Shadow X is the shadow's: its switch only
/// makes it a row in the Synapse, and works while the effect is on.
pub fn glia_effect_of_second(name: &str) -> Option<&'static str> {
    match name {
        FIELD_SHADOW_X | FIELD_SHADOW_Y | FIELD_SHADOW_COLOUR => Some(FIELD_SHADOW_ALPHA),
        _ => None,
    }
}

/// One Glia. It belongs to one Vizlet (D77).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Glia {
    pub(crate) id: GliaId,
    pub name: String,
    /// How solid the whole drawing is, 0 (see-through) to 1, while its switch is on.
    pub opacity: f64,
    /// How dark the drop shadow is, 0 to 1, while its switch is on: [`Glia::shadow_colour`]'s
    /// alpha is multiplied by it.
    pub shadow_alpha: f64,
    /// How far the shadow falls, right and down, in logical pixels.
    pub shadow_x: f64,
    pub shadow_y: f64,
    pub shadow_colour: Rgba,
    /// The properties whose In Synapse switch is on. For an effect's main value, that it is on.
    pub(crate) in_synapse: BTreeSet<String>,
}

impl Glia {
    /// A new Glia, which leaves a drawing as it is: every effect is off.
    // WHY: the plan switches Glow on in a new Glia; Glow comes with slice 18, and until then
    // nothing is (Krondor, 2026-12-26). The shadow starts as an Engram's did (D55).
    pub fn new(name: &str) -> Glia {
        Glia {
            id: GliaId::generate(),
            name: name.to_owned(),
            opacity: 1.0,
            shadow_alpha: 0.6,
            shadow_x: 2.0,
            shadow_y: 2.0,
            shadow_colour: Rgba::BLACK,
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

    /// Whether it has a property called `name`: a number or a colour.
    pub fn has(&self, name: &str) -> bool {
        GLIA_PROPERTIES.contains(&name)
    }

    /// The number of the property called `name`, as formulas read it, if it is a number.
    pub fn value(&self, name: &str) -> Option<f64> {
        match name {
            FIELD_OPACITY => Some(self.opacity),
            FIELD_SHADOW_ALPHA => Some(self.shadow_alpha),
            FIELD_SHADOW_X => Some(self.shadow_x),
            FIELD_SHADOW_Y => Some(self.shadow_y),
            _ => None,
        }
    }

    /// The number of the property called `name`, to be changed.
    pub fn value_mut(&mut self, name: &str) -> Option<&mut f64> {
        match name {
            FIELD_OPACITY => Some(&mut self.opacity),
            FIELD_SHADOW_ALPHA => Some(&mut self.shadow_alpha),
            FIELD_SHADOW_X => Some(&mut self.shadow_x),
            FIELD_SHADOW_Y => Some(&mut self.shadow_y),
            _ => None,
        }
    }

    /// The colour of the property called `name`, if it is a colour.
    pub fn colour(&self, name: &str) -> Option<Rgba> {
        (name == FIELD_SHADOW_COLOUR).then_some(self.shadow_colour)
    }

    /// The colour of the property called `name`, to be changed.
    pub fn colour_mut(&mut self, name: &str) -> Option<&mut Rgba> {
        (name == FIELD_SHADOW_COLOUR).then_some(&mut self.shadow_colour)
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
    /// property it does not have, nor for an effect's second value while the effect is off. An
    /// effect switched off takes its second values' switches with it.
    pub fn set_in_synapse(&mut self, name: &str, on: bool) {
        if !on {
            self.in_synapse.remove(name);
            let seconds = GLIA_PROPERTIES.into_iter();
            for second in seconds.filter(|second| glia_effect_of_second(second) == Some(name)) {
                self.in_synapse.remove(second);
            }
            return;
        }
        if self.has(name) && self.can_switch(name) {
            self.in_synapse.insert(name.to_owned());
        }
    }

    /// Whether the switch of the property `name` can be clicked: not an effect's second value while
    /// the effect is off.
    pub fn can_switch(&self, name: &str) -> bool {
        glia_effect_of_second(name).is_none_or(|effect| self.in_synapse(effect))
    }

    /// How solid it makes a drawing: its opacity while that is on, else 1.
    pub fn opacity_on(&self) -> f64 {
        if self.in_synapse(FIELD_OPACITY) {
            self.opacity
        } else {
            1.0
        }
    }

    /// Whether its drop shadow is switched on.
    pub fn shadow_on(&self) -> bool {
        self.in_synapse(FIELD_SHADOW_ALPHA)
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
        assert!(!glia.shadow_on());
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
    fn a_new_shadow_falls_2_right_and_down_in_black_at_60_percent() {
        let glia = Glia::new("Look");
        assert_eq!(glia.value("ShadowAlpha"), Some(0.6));
        assert_eq!(glia.value("ShadowX"), Some(2.0));
        assert_eq!(glia.value("ShadowY"), Some(2.0));
        assert_eq!(glia.colour("ShadowColour"), Some(Rgba::BLACK));
        assert_eq!(glia.value("ShadowColour"), None, "a colour, not a number");
        assert!(glia.has("ShadowColour"));
    }

    #[test]
    fn the_shadows_other_switches_work_only_while_alpha_is_on_and_go_off_with_it() {
        let mut glia = Glia::new("Look");
        for second in ["ShadowX", "ShadowY", "ShadowColour"] {
            assert!(!glia.can_switch(second));
            glia.set_in_synapse(second, true);
            assert!(!glia.in_synapse(second), "{second} before Alpha");
        }
        glia.set_in_synapse("ShadowAlpha", true);
        assert!(glia.shadow_on());
        for second in ["ShadowX", "ShadowY", "ShadowColour"] {
            assert!(glia.can_switch(second));
            glia.set_in_synapse(second, true);
            assert!(glia.in_synapse(second), "{second}");
        }
        glia.set_in_synapse("Opacity", true);

        glia.set_in_synapse("ShadowAlpha", false);

        let on: Vec<&str> = glia.properties_in_synapse().collect();
        assert_eq!(on, ["Opacity"]);
    }

    #[test]
    fn a_reset_keeps_the_name_and_the_switches() {
        let mut glia = Glia::new("Look");
        glia.opacity = 0.3;
        glia.shadow_x = -5.0;
        glia.shadow_colour = Rgba::WHITE;
        glia.set_in_synapse("Opacity", true);
        glia.set_in_synapse("ShadowAlpha", true);
        let id = glia.id();

        glia.reset();

        assert_eq!((glia.id(), glia.name.as_str()), (id, "Look"));
        assert_eq!(glia.opacity, 1.0);
        assert_eq!((glia.shadow_x, glia.shadow_colour), (2.0, Rgba::BLACK));
        assert!(glia.in_synapse("Opacity") && glia.in_synapse("ShadowAlpha"));
    }
}
