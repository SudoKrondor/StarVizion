//! A Glia: the effects a Synapse gives its drawings (D70). It plugs into Synapses only, one into
//! each, and may be in several. An effect works by its value, 0 being off (100% for Opacity), and an
//! In Synapse switch only makes a value a row in the Synapse (D88).
//!
//! *Refactor slice 15a* builds Opacity, *15b* the drop shadow, *17b* the gradient, *17c*
//! its one In Synapse switch, *18a* the glow, and *18b* the inner glow, the edge fade, the blur and the
//! shadow's blur, *18d* makes the amounts of the glows a percentage and orders the groups, and *19* adds the blend
//! mode, the tint, the pulse and the flicker.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{FIELD_GRADIENT, GliaId, Gradient, GradientProperty, Rgba, Section, engram::options};

/// The names formulas give a Glia's properties, as `glia.Opacity`.
///
/// How strong the light around the drawing is, 0 (none) to 1 (the strongest there is): its main value.
pub const FIELD_OUTER_GLOW: &str = "OuterGlow";
pub const FIELD_OUTER_GLOW_COLOUR: &str = "OuterGlowColour";
pub const FIELD_OUTER_GLOW_SIZE: &str = "OuterGlowSize";
pub const FIELD_OPACITY: &str = "Opacity";
/// How the drawing mixes with what is behind it in its Vizlet: a [`BlendMode`].
pub const FIELD_BLEND_MODE: &str = "BlendMode";
/// How far the drawing fades out towards its edges, in logical pixels; 0 is not.
pub const FIELD_EDGE_FADE: &str = "EdgeFade";
/// How strong the light along the inside of the edges is, 0 (none) to 1 (the strongest there is): its main value.
pub const FIELD_INNER_GLOW: &str = "InnerGlow";
pub const FIELD_INNER_GLOW_COLOUR: &str = "InnerGlowColour";
pub const FIELD_INNER_GLOW_SIZE: &str = "InnerGlowSize";
/// How dark the drop shadow is, 0 to 1: its main value. At 0 there is none.
pub const FIELD_SHADOW_ALPHA: &str = "ShadowAlpha";
pub const FIELD_SHADOW_X: &str = "ShadowX";
pub const FIELD_SHADOW_Y: &str = "ShadowY";
pub const FIELD_SHADOW_BLUR: &str = "ShadowBlur";
pub const FIELD_SHADOW_COLOUR: &str = "ShadowColour";
/// How blurred the whole drawing is, in logical pixels; 0 is sharp.
pub const FIELD_BLUR: &str = "Blur";
/// How far every colour goes towards the tint's, 0 (not) to 1 (all of it): its main value.
pub const FIELD_TINT_AMOUNT: &str = "TintAmount";
pub const FIELD_TINT_COLOUR: &str = "TintColour";
/// How much of the drawing goes at the faintest of each pulse, 0 (nothing) to 1 (all of it): its main value.
pub const FIELD_PULSE_AMOUNT: &str = "PulseAmount";
/// Pulses a second.
pub const FIELD_PULSE_SPEED: &str = "PulseSpeed";
/// How much of the drawing goes at most, at random, 0 (nothing) to 1 (all of it).
pub const FIELD_FLICKER: &str = "Flicker";

/// The groups of a Glia with the properties in each, in the one order its node, the Selected Node panel, a
/// Synapse's rows and formulas all have them (Alan, D89). [`Section::Gradient`] has none here: its
/// parts depend on its stops, and are [`GradientProperty`]s.
pub const GLIA_GROUPS: [(Section, &[&str]); 9] = [
    (Section::Blending, &[FIELD_OPACITY, FIELD_BLEND_MODE]),
    (
        Section::OuterGlow,
        &[
            FIELD_OUTER_GLOW,
            FIELD_OUTER_GLOW_COLOUR,
            FIELD_OUTER_GLOW_SIZE,
        ],
    ),
    (
        Section::InnerGlow,
        &[
            FIELD_INNER_GLOW,
            FIELD_INNER_GLOW_COLOUR,
            FIELD_INNER_GLOW_SIZE,
        ],
    ),
    (
        Section::Shadow,
        &[
            FIELD_SHADOW_ALPHA,
            FIELD_SHADOW_X,
            FIELD_SHADOW_Y,
            FIELD_SHADOW_BLUR,
            FIELD_SHADOW_COLOUR,
        ],
    ),
    (Section::Blur, &[FIELD_BLUR]),
    (Section::Gradient, &[]),
    (Section::EdgeFade, &[FIELD_EDGE_FADE]),
    (Section::Tint, &[FIELD_TINT_AMOUNT, FIELD_TINT_COLOUR]),
    (
        Section::Pulse,
        &[FIELD_PULSE_AMOUNT, FIELD_PULSE_SPEED, FIELD_FLICKER],
    ),
];

/// How a drawing mixes with what is behind it in its Vizlet, never with what is behind the window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    /// It covers what is behind it.
    #[default]
    Normal,
    /// Its light is added to it.
    Add,
    /// As [`BlendMode::Add`], but never brighter than white.
    Screen,
    /// It darkens it, as a coloured glass does.
    Multiply,
}

options!(BlendMode {
    Normal = "Normal",
    Add = "Add",
    Screen = "Screen",
    Multiply = "Multiply",
});

/// A property a Synapse can change on a Glia.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GliaProperty {
    /// One with an In Synapse switch of its own.
    Own(&'static str),
    /// A part of the gradient, which share one.
    Gradient(GradientProperty),
}

impl GliaProperty {
    /// The name formulas give it.
    pub fn name(self) -> String {
        match self {
            GliaProperty::Own(name) => name.to_owned(),
            GliaProperty::Gradient(part) => part.name(),
        }
    }
}

/// The name of every property with an In Synapse switch of its own, in the order of [`GLIA_GROUPS`].
pub fn glia_properties() -> impl Iterator<Item = &'static str> {
    GLIA_GROUPS
        .into_iter()
        .flat_map(|(_, properties)| properties.iter().copied())
}

/// Whether a Glia can have a property called `name`, one of its gradient's too.
pub fn is_glia_property(name: &str) -> bool {
    is_own_property(name) || GradientProperty::named(name).is_some()
}

fn is_own_property(name: &str) -> bool {
    glia_properties().any(|own| own == name)
}

/// One Glia. It belongs to one Vizlet (D77).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Glia {
    pub(crate) id: GliaId,
    pub name: String,
    /// How strong the light around the drawing is, 0 (none) to 1.
    pub outer_glow: f64,
    /// `None` while the glow has the colour of what is drawn, whatever changes that (D88).
    pub outer_glow_colour: Option<Rgba>,
    /// How far the glow reaches, in logical pixels.
    pub outer_glow_size: f64,
    /// How solid the whole drawing is, 0 (see-through) to 1.
    pub opacity: f64,
    pub blend_mode: BlendMode,
    /// How far the drawing fades out towards its edges, in logical pixels; 0 is not.
    pub edge_fade: f64,
    /// How strong the light along the inside of the edges is, 0 (none) to 1.
    pub inner_glow: f64,
    pub inner_glow_colour: Rgba,
    /// How far that light reaches in, in logical pixels.
    pub inner_glow_size: f64,
    /// How dark the drop shadow is, 0 (none) to 1: [`Glia::shadow_colour`]'s
    /// alpha is multiplied by it.
    pub shadow_alpha: f64,
    /// How far the shadow falls, right and down, in logical pixels.
    pub shadow_x: f64,
    pub shadow_y: f64,
    /// How blurred the shadow is, in logical pixels; 0 is sharp.
    pub shadow_blur: f64,
    pub shadow_colour: Rgba,
    /// How blurred the whole drawing is, in logical pixels; 0 is sharp.
    pub blur: f64,
    pub gradient: Gradient,
    /// How far every colour goes towards [`Glia::tint_colour`], 0 (not) to 1.
    pub tint_amount: f64,
    pub tint_colour: Rgba,
    /// How much of the drawing goes at the faintest of each pulse, 0 (nothing) to 1.
    pub pulse_amount: f64,
    /// Pulses a second.
    pub pulse_speed: f64,
    /// How much of the drawing goes at most, at random, 0 (nothing) to 1.
    pub flicker: f64,
    /// The properties whose In Synapse switch is on, [`FIELD_GRADIENT`] for the whole gradient.
    pub(crate) in_synapse: BTreeSet<String>,
}

impl Glia {
    /// A new Glia, which leaves a drawing as it is: every effect is at no effect (D88).
    // WHY: the shadow's offsets start as an Engram's did (D55), and both glows have a size, so each shows
    // once its main value is raised.
    pub fn new(name: &str) -> Glia {
        Glia {
            id: GliaId::generate(),
            name: name.to_owned(),
            outer_glow: 0.0,
            outer_glow_colour: None,
            outer_glow_size: 8.0,
            opacity: 1.0,
            blend_mode: BlendMode::Normal,
            edge_fade: 0.0,
            inner_glow: 0.0,
            inner_glow_colour: Rgba::WHITE,
            inner_glow_size: 8.0,
            shadow_alpha: 0.0,
            shadow_x: 2.0,
            shadow_y: 2.0,
            shadow_blur: 4.0,
            shadow_colour: Rgba::BLACK,
            blur: 0.0,
            gradient: Gradient::new(),
            tint_amount: 0.0,
            tint_colour: Rgba::opaque(0xFF, 0x7F, 0x6B),
            pulse_amount: 0.0,
            pulse_speed: 1.0,
            flicker: 0.0,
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

    /// Whether it has a property called `name`: a number, a colour or one picked from a list. The stops of
    /// its gradient say which of theirs it has.
    pub fn has(&self, name: &str) -> bool {
        is_own_property(name)
            || GradientProperty::named(name).is_some_and(|part| self.gradient.has(part))
    }

    /// Every property it has, in the order of [`GLIA_GROUPS`].
    pub fn properties(&self) -> impl Iterator<Item = GliaProperty> {
        GLIA_GROUPS.into_iter().flat_map(|(group, own)| {
            let gradient = match group {
                Section::Gradient => self.gradient.properties(),
                _ => Vec::new(),
            };
            let own = own.iter().copied().map(GliaProperty::Own);
            own.chain(gradient.into_iter().map(GliaProperty::Gradient))
        })
    }

    /// The number of the property called `name`, as formulas read it, if it is a number.
    pub fn value(&self, name: &str) -> Option<f64> {
        match name {
            FIELD_OUTER_GLOW => Some(self.outer_glow),
            FIELD_OUTER_GLOW_SIZE => Some(self.outer_glow_size),
            FIELD_OPACITY => Some(self.opacity),
            FIELD_EDGE_FADE => Some(self.edge_fade),
            FIELD_INNER_GLOW => Some(self.inner_glow),
            FIELD_INNER_GLOW_SIZE => Some(self.inner_glow_size),
            FIELD_SHADOW_ALPHA => Some(self.shadow_alpha),
            FIELD_SHADOW_X => Some(self.shadow_x),
            FIELD_SHADOW_Y => Some(self.shadow_y),
            FIELD_SHADOW_BLUR => Some(self.shadow_blur),
            FIELD_BLUR => Some(self.blur),
            FIELD_TINT_AMOUNT => Some(self.tint_amount),
            FIELD_PULSE_AMOUNT => Some(self.pulse_amount),
            FIELD_PULSE_SPEED => Some(self.pulse_speed),
            FIELD_FLICKER => Some(self.flicker),
            _ => self.gradient.number(GradientProperty::named(name)?),
        }
    }

    /// The number of the property called `name`, to be changed; not one of its gradient's.
    pub fn value_mut(&mut self, name: &str) -> Option<&mut f64> {
        match name {
            FIELD_OUTER_GLOW => Some(&mut self.outer_glow),
            FIELD_OUTER_GLOW_SIZE => Some(&mut self.outer_glow_size),
            FIELD_OPACITY => Some(&mut self.opacity),
            FIELD_EDGE_FADE => Some(&mut self.edge_fade),
            FIELD_INNER_GLOW => Some(&mut self.inner_glow),
            FIELD_INNER_GLOW_SIZE => Some(&mut self.inner_glow_size),
            FIELD_SHADOW_ALPHA => Some(&mut self.shadow_alpha),
            FIELD_SHADOW_X => Some(&mut self.shadow_x),
            FIELD_SHADOW_Y => Some(&mut self.shadow_y),
            FIELD_SHADOW_BLUR => Some(&mut self.shadow_blur),
            FIELD_BLUR => Some(&mut self.blur),
            FIELD_TINT_AMOUNT => Some(&mut self.tint_amount),
            FIELD_PULSE_AMOUNT => Some(&mut self.pulse_amount),
            FIELD_PULSE_SPEED => Some(&mut self.pulse_speed),
            FIELD_FLICKER => Some(&mut self.flicker),
            _ => None,
        }
    }

    /// The colour of the property called `name`, if it is a colour; `None` too for a glow's that is the
    /// drawing's own.
    pub fn colour(&self, name: &str) -> Option<Rgba> {
        match name {
            FIELD_OUTER_GLOW_COLOUR => self.outer_glow_colour,
            FIELD_INNER_GLOW_COLOUR => Some(self.inner_glow_colour),
            FIELD_SHADOW_COLOUR => Some(self.shadow_colour),
            FIELD_TINT_COLOUR => Some(self.tint_colour),
            _ => self.gradient.colour(GradientProperty::named(name)?),
        }
    }

    /// The option of the property called `name`, as formulas name it, if it is picked from a list: the
    /// blend mode, or the gradient's type and what it is stretched over.
    pub fn option(&self, name: &str) -> Option<&'static str> {
        match name {
            FIELD_BLEND_MODE => Some(self.blend_mode.option_name()),
            _ => self.gradient.option(GradientProperty::named(name)?),
        }
    }

    /// The colour of the property called `name`, to be changed; not one of its gradient's, nor
    /// the glow's, which may be none ([`Glia::outer_glow_colour`]).
    pub fn colour_mut(&mut self, name: &str) -> Option<&mut Rgba> {
        match name {
            FIELD_INNER_GLOW_COLOUR => Some(&mut self.inner_glow_colour),
            FIELD_SHADOW_COLOUR => Some(&mut self.shadow_colour),
            FIELD_TINT_COLOUR => Some(&mut self.tint_colour),
            _ => None,
        }
    }

    /// Whether the In Synapse switch of the property called `name` is on: the
    /// Synapses it is plugged into have a row for it, and may change it. The parts of the gradient
    /// have one switch, [`FIELD_GRADIENT`].
    pub fn in_synapse(&self, name: &str) -> bool {
        match GradientProperty::named(name) {
            Some(part) => self.gradient.has(part) && self.in_synapse.contains(FIELD_GRADIENT),
            None => self.in_synapse.contains(name),
        }
    }

    /// The properties whose In Synapse switch is on, [`FIELD_GRADIENT`] for the whole gradient.
    pub fn properties_in_synapse(&self) -> impl Iterator<Item = &str> {
        self.in_synapse.iter().map(String::as_str)
    }

    /// Turns the In Synapse switch called `name` on or off: a property's, or [`FIELD_GRADIENT`]. Nothing
    /// happens for one it does not have.
    pub fn set_in_synapse(&mut self, name: &str, on: bool) {
        if !on {
            self.in_synapse.remove(name);
        } else if is_own_property(name) || name == FIELD_GRADIENT {
            self.in_synapse.insert(name.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_glia_has_no_effect_and_nothing_in_the_synapse() {
        let glia = Glia::new("Look");
        assert_eq!(glia.value("OuterGlow"), Some(0.0));
        assert_eq!(glia.value("OuterGlowSize"), Some(8.0));
        assert_eq!(glia.colour("OuterGlowColour"), None, "the drawing's own");
        assert_eq!(glia.value("Opacity"), Some(1.0));
        assert_eq!(glia.value("ShadowAlpha"), Some(0.0));
        assert_eq!(glia.value("ShadowX"), Some(2.0));
        assert_eq!(glia.value("ShadowY"), Some(2.0));
        assert_eq!(glia.colour("ShadowColour"), Some(Rgba::BLACK));
        assert_eq!(glia.value("ShadowColour"), None, "a colour, not a number");
        assert_eq!(glia.value("InnerGlow"), Some(0.0));
        assert_eq!(glia.value("InnerGlowSize"), Some(8.0));
        assert_eq!(glia.value("ShadowBlur"), Some(4.0));
        assert_eq!(glia.colour("InnerGlowColour"), Some(Rgba::WHITE));
        assert_eq!(
            (glia.value("EdgeFade"), glia.value("Blur")),
            (Some(0.0), Some(0.0))
        );
        assert_eq!(glia.gradient.amount, 0.0);
        assert_eq!(glia.option("BlendMode"), Some("Normal"));
        for off in ["TintAmount", "PulseAmount", "Flicker"] {
            assert_eq!(glia.value(off), Some(0.0), "{off}");
        }
        assert_eq!(glia.value("PulseSpeed"), Some(1.0));
        assert_eq!(glia.properties_in_synapse().count(), 0);
    }

    #[test]
    fn its_properties_are_in_alans_order_with_the_gradients_among_them() {
        let glia = Glia::new("Look");
        let names: Vec<String> = glia.properties().map(GliaProperty::name).collect();
        let place = |name: &str| names.iter().position(|own| own == name).unwrap();
        let mains = [
            "Opacity",
            "BlendMode",
            "OuterGlow",
            "InnerGlow",
            "ShadowAlpha",
            "Blur",
            "GradientAmount",
            "GradientEndColour",
            "EdgeFade",
            "TintAmount",
            "PulseAmount",
            "Flicker",
        ];
        assert!(mains.map(place).is_sorted(), "{names:?}");
        assert!(names.iter().all(|name| glia.has(name)));
        assert!(!is_glia_property("Glow"), "its name before");
    }

    #[test]
    fn the_shadows_other_switches_do_not_wait_for_alphas_nor_go_off_with_it() {
        let mut glia = Glia::new("Look");
        for second in ["ShadowX", "ShadowY", "ShadowColour"] {
            glia.set_in_synapse(second, true);
            assert!(glia.in_synapse(second), "{second}");
        }
        glia.set_in_synapse("ShadowAlpha", true);
        glia.set_in_synapse("ShadowAlpha", false);
        let on: Vec<&str> = glia.properties_in_synapse().collect();
        assert_eq!(on, ["ShadowColour", "ShadowX", "ShadowY"]);
        glia.set_in_synapse("Width", true);
        assert!(!glia.in_synapse("Width"), "a property it does not have");
    }

    #[test]
    fn the_whole_gradient_has_one_switch() {
        let mut glia = Glia::new("Look");
        glia.set_in_synapse("GradientAngle", true);
        assert_eq!(
            glia.properties_in_synapse().count(),
            0,
            "no switch of its own"
        );
        glia.set_in_synapse(FIELD_GRADIENT, true);
        for part in glia.gradient.properties() {
            assert!(glia.in_synapse(&part.name()), "{part:?}");
        }
        assert!(!glia.in_synapse("GradientStop3Place"), "a stop it lacks");
        assert!(!glia.in_synapse("Opacity"));
        assert_eq!(glia.option("GradientType"), Some("Linear"));
        assert_eq!(glia.option("GradientOver"), Some("Shape"));
        assert_eq!(glia.value("GradientStop2Place"), Some(0.65));
        assert_eq!(glia.colour("GradientEndColour"), Some(glia.gradient.end));
    }

    #[test]
    fn a_reset_keeps_the_name_and_the_switches() {
        let mut glia = Glia::new("Look");
        glia.opacity = 0.3;
        glia.shadow_x = -5.0;
        glia.shadow_colour = Rgba::WHITE;
        glia.gradient.amount = 1.0;
        glia.gradient.add_stop(0.5);
        glia.set_in_synapse("Opacity", true);
        glia.set_in_synapse("ShadowAlpha", true);
        let id = glia.id();

        glia.reset();

        assert_eq!((glia.id(), glia.name.as_str()), (id, "Look"));
        assert_eq!(glia.opacity, 1.0);
        assert_eq!((glia.shadow_x, glia.shadow_colour), (2.0, Rgba::BLACK));
        assert_eq!(glia.gradient, Gradient::new());
        assert!(glia.in_synapse("Opacity") && glia.in_synapse("ShadowAlpha"));
    }
}
