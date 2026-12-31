//! One Synapse node of a running Vizlet: gathers its inputs and the Engrams on its Object pins,
//! runs its StarCalc when one of them changed or it ticks, and writes the changed Engrams for
//! whatever its Draw output feeds (`docs/signals-and-synapses.md`, Engrams and property rows; D22, D33).
//!
//! The same Synapse in two Vizlets is two steps, as each Vizlet wires it differently.

use std::borrow::Cow;
use std::ops::RangeInclusive;

use eframe::egui::pos2;
use starvizion_input::SignalValue;
use starvizion_model::{
    BlendMode, Engram, FIELD_BLEND_MODE, FIELD_BLUR, FIELD_CANVAS, FIELD_EDGE_FADE, FIELD_FLICKER,
    FIELD_GRADIENT, FIELD_INNER_GLOW, FIELD_INNER_GLOW_COLOUR, FIELD_INNER_GLOW_SIZE,
    FIELD_OPACITY, FIELD_OUTER_GLOW, FIELD_OUTER_GLOW_COLOUR, FIELD_OUTER_GLOW_SIZE,
    FIELD_PULSE_AMOUNT, FIELD_PULSE_SPEED, FIELD_SHADOW_ALPHA, FIELD_SHADOW_BLUR,
    FIELD_SHADOW_COLOUR, FIELD_SHADOW_X, FIELD_SHADOW_Y, FIELD_SLIDE_FROM, FIELD_TINT_AMOUNT,
    FIELD_TINT_COLOUR, Glia, Gradient, GradientProperty, Kinesis, PluginNode, Rgba, SettingValue,
    Shape, Signal, SlideFrom, Synapse, SynapseId, Text, Units,
};
use starvizion_render::{Cut, Shadow};
use starvizion_starcalc::{
    AreaPart, Clock, Color, CompiledSynapse, CopyOf, EngramValue, EvalError, Room, SynapseArea,
    SynapseBuilder, SynapseState, Value, ValueType, VizletSize,
};

use crate::area_rows;
use crate::custom_shape::CustomShape;
use crate::effects::{Dimming, Effects, Pulse};
use crate::engram_formulas::EngramFormulas;
use crate::glia_rows;
use crate::multiplier::{Block, Gives, Plan};
use crate::placement::{Laid, Moved, Placement};
use crate::plugins::{Plugins, ReadItem};
use crate::signal_table::{OnPort, SignalTable, TriedSignals};
use crate::synapse_area::PlacedArea;
use crate::synapse_check::{
    self, EngramField, FieldKind, PluggedNodes, PluginInput, SynapseCheck, filled_slots,
};
use crate::vizlet_picture::{self, DrawnEngram, Glow, InnerGlow, Soft, SoftEffects, Tint};

/// What inputs read: the devices' Signals and the plugins, as they are now.
#[derive(Debug, Clone, Copy)]
pub struct Readings<'a> {
    pub signals: &'a SignalTable,
    pub plugins: Plugins<'a>,
    /// The Signals held at a value in Try it, for a preview; `None` for a Vizlet's window.
    pub tried: Option<&'a TriedSignals>,
}

/// Where an Engram comes from.
#[derive(Debug, Clone)]
pub enum EngramSource {
    /// Wired in straight from an Engram node.
    Stored(Box<DrawnEngram>),
    /// As an earlier step left it.
    Step { step: usize, engram: usize },
}

/// Where a Synapse input's value comes from.
#[derive(Debug, Clone)]
pub enum InputSource {
    /// Nothing is wired in.
    Default,
    /// A device's Signal: 0 or off until its device was there, and its last value once it is
    /// gone (D65).
    Signal(Signal, OnPort),
    /// An old Signal still to match: 0 or off (D65).
    AtRest,
    /// An item of a plugin's node: read by name, as the node is plugged into the Synapse (D83), or a trigger wired
    /// in (D104).
    Plugin { node: PluginNode, item: String },
}

/// What a Synapse's Canvas row gives as it last ran: the words its Text canvas shows, and why
/// its formula gave nothing, when it did not (D72).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanvasNow {
    pub text: String,
    pub failure: Option<String>,
}

/// What a row gives one Engram, or what it leaves there: for the Synapse's editor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowNow<'a> {
    pub value: Value<'a>,
    /// Why its formula gave nothing when it last ran, so the value is an older one or not its own.
    pub failure: Option<EvalError>,
}

/// What a line of a Synapse gave when it last ran, or why it gave nothing.
pub type LineNow<'a> = Result<Value<'a>, EvalError>;

#[derive(Debug)]
pub struct Step {
    synapse: Synapse,
    /// The one plugged into it.
    kinesis: Option<Kinesis>,
    /// The one plugged into it.
    glia: Option<Glia>,
    fields: Vec<EngramField>,
    /// The items of its plugins it reads, after its own inputs.
    plugins: Vec<PluginInput>,
    check: SynapseCheck,
    compiled: CompiledSynapse,
    state: SynapseState,
    inputs: Vec<Input>,
    /// The Engrams that come in, the top one first, one drawn several times once for each copy.
    incoming: Vec<EngramSource>,
    /// For each field, the slot that drives it.
    slot_of_field: Vec<Option<usize>>,
    /// What the Multiplier box makes copies of (D73).
    plan: Plan,
    /// The part of the Vizlet it draws in, as it was last worked out.
    area: PlacedArea,
    /// For each of `incoming`, which copy it is.
    copies: Vec<Option<CopyOf>>,
    /// The Engrams as this Synapse leaves them, the top one first.
    outgoing: Vec<DrawnEngram>,
    /// The formulas of each of them on its own numbers, worked out again after what this Synapse
    /// drives, so `Width = Radius * 2` follows a driven Radius.
    formulas: Vec<EngramFormulas>,
    fresh: bool,
    drawn_changed: bool,
}

#[derive(Debug)]
struct Input {
    source: InputSource,
    default: HeldValue,
    current: HeldValue,
}

/// A StarCalc value that owns its text, so it outlives what it was read from.
#[derive(Debug, Clone, PartialEq)]
enum HeldValue {
    Number(f64),
    Boolean(bool),
    Color(Color),
    Text(String),
}

impl EngramSource {
    /// The Engram now. `done` holds every step before the one asking.
    pub fn engram<'a>(&'a self, done: &'a [Step]) -> &'a DrawnEngram {
        match self {
            EngramSource::Stored(engram) => engram,
            EngramSource::Step { step, engram } => &done[*step].outgoing[*engram],
        }
    }

    /// The Engram, if it is wired in straight.
    fn stored(&self) -> Option<&Engram> {
        match self {
            EngramSource::Stored(drawn) => Some(&drawn.engram),
            EngramSource::Step { .. } => None,
        }
    }

    /// Whether the latest run changed it.
    pub fn changed(&self, done: &[Step]) -> bool {
        match self {
            EngramSource::Stored(_) => false,
            EngramSource::Step { step, .. } => done[*step].drawn_changed,
        }
    }
}

impl Step {
    /// A step that has not run, of `synapse` with the Kinesis and Glia of `plugged` plugged in,
    /// reading the items `read` of its plugins. `sources` gives one source per input of `synapse`, `done` the steps before
    /// it. `previous` is the same node's step before an edit: if nothing it runs changed, what its
    /// formulas remember is kept.
    pub fn new(
        (synapse, plugged, read): (&Synapse, PluggedNodes, Vec<ReadItem>),
        sources: Vec<InputSource>,
        incoming: Vec<EngramSource>,
        done: &[Step],
        previous: Option<Step>,
    ) -> Step {
        let straight: Vec<&Engram> = incoming.iter().filter_map(EngramSource::stored).collect();
        let plan = Plan::of(&synapse.copies, &straight, plugged);
        let (incoming, copies) = with_copies(incoming, &plan);
        let outgoing: Vec<DrawnEngram> = incoming
            .iter()
            .map(|source| source.engram(done).clone())
            .collect();
        let engrams = outgoing.iter().map(|drawn| &drawn.engram);
        let fields = synapse_check::engram_fields(engrams, plugged);
        let mut inputs: Vec<Input> = synapse
            .inputs()
            .iter()
            .zip(sources)
            .map(|(input, source)| {
                let value_type = synapse_check::starcalc_type(input.value_type);
                let default = match source {
                    InputSource::Signal(..) | InputSource::AtRest => at_rest(value_type),
                    _ => default_value(&input.default, value_type),
                };
                Input {
                    source,
                    current: default.clone(),
                    default,
                }
            })
            .collect();
        let plugins: Vec<PluginInput> = read.iter().map(|read| read.input.clone()).collect();
        inputs.extend(read.into_iter().map(|read| {
            let default = default_value("", read.input.value_type);
            Input {
                source: InputSource::Plugin {
                    node: read.node,
                    item: read.item,
                },
                current: default.clone(),
                default,
            }
        }));
        let reusable = previous.filter(|previous| {
            // WHY: the size and place set on the Synapse are no formula, so changing them starts nothing again.
            let mut same = previous.synapse.clone();
            same.area = synapse.area;
            same == *synapse
                && previous.fields == fields
                && previous.plugins == plugins
                && previous.plan == plan
                && previous.copies == copies
                && same_engrams(&previous.outgoing, &outgoing)
        });
        let (compiled, check, state) = match reusable {
            Some(step) => (step.compiled, step.check, step.state),
            None => {
                let (compiled, check) =
                    synapse_check::build_with_copies(synapse, &fields, &plugins, &plan);
                let state = compiled.state_with_copies(&copies);
                (compiled, check, state)
            }
        };
        let slots = filled_slots(&synapse.slots);
        let slot_of_field = fields
            .iter()
            .map(|field| {
                slots
                    .iter()
                    .position(|(name, _)| *name == field.kind.name())
            })
            .collect();
        let formulas = outgoing.iter();
        let formulas = formulas.map(|drawn| EngramFormulas::new(&drawn.engram));
        let (kinesis, glia) = plugged.owned();
        Step {
            synapse: synapse.clone(),
            kinesis,
            glia,
            fields,
            plugins,
            check,
            compiled,
            state,
            inputs,
            incoming,
            plan,
            copies,
            // WHY: worked out by its first run, which is before anything reads it.
            area: PlacedArea::whole(VizletSize {
                width: 0.0,
                height: 0.0,
            }),
            slot_of_field,
            formulas: formulas.collect(),
            outgoing,
            fresh: true,
            drawn_changed: false,
        }
    }

    pub fn synapse(&self) -> &Synapse {
        &self.synapse
    }

    pub fn engram_count(&self) -> usize {
        self.outgoing.len()
    }

    /// The Audios on it as it leaves them, each once however many copies the Multiplier box makes.
    pub fn sounds(&self) -> impl Iterator<Item = &Engram> {
        let engrams = self.outgoing.iter().map(|drawn| &drawn.engram);
        engrams.enumerate().filter_map(|(at, engram)| {
            let mut before = self.outgoing[..at].iter();
            let is_first = before.all(|other| other.engram.id() != engram.id());
            (!engram.is_drawn() && is_first).then_some(engram)
        })
    }

    pub fn ticks(&self) -> bool {
        self.compiled.ticks()
    }

    /// Whether an input reads a plugin's item that changes with time alone, such as an age still
    /// counting: the step needs a frame to see it change.
    pub fn waits_on_time(&self, plugins: Plugins) -> bool {
        self.inputs.iter().any(|input| match &input.source {
            InputSource::Plugin { node, item } => plugins.is_changing(node, item),
            _ => false,
        })
    }

    /// Runs the Synapse if it is new, an input or an incoming Engram changed, or it ticks and
    /// this is a `tick`. Returns whether it ran.
    pub fn run(
        &mut self,
        done: &[Step],
        readings: Readings,
        size: VizletSize,
        clock: Clock,
        tick: bool,
    ) -> bool {
        self.drawn_changed = false;
        let mut due = self.fresh || (tick && self.ticks());
        for input in &mut self.inputs {
            due |= input.refresh(readings);
        }
        due |= self.incoming.iter().any(|source| source.changed(done));
        if !due {
            return false;
        }
        self.evaluate(done, size, clock);
        self.drawn_changed = self.write_outgoing(done, size) || self.fresh;
        self.fresh = false;
        true
    }

    // WHY: the two lists below are allocated on each run. They borrow from this step and the ones
    // before it, so they cannot be kept, and a Synapse that has nothing to do never gets here.
    fn evaluate(&mut self, done: &[Step], size: VizletSize, clock: Clock) {
        let inputs: Vec<Value<'_>> = self
            .inputs
            .iter()
            .map(|input| input.current.as_value())
            .collect();
        let mut engrams = Vec::with_capacity(self.incoming.len() * self.fields.len());
        for source in &self.incoming {
            let drawn = source.engram(done);
            engrams.extend(
                self.fields
                    .iter()
                    .map(|field| incoming_value(field, drawn, self.plugged())),
            );
        }
        let _span = tracing::warn_span!("Synapse", name = %self.synapse.name).entered();
        let area = self.synapse.area;
        let room = Room {
            vizlet: size,
            area: &|vizlet, numbers| PlacedArea::of(&area, numbers, vizlet).read(area.anchor),
        };
        self.compiled
            .evaluate(&inputs, &engrams, clock, room, &mut self.state);
        self.area = PlacedArea::of(&area, self.state.area_numbers(), size);
    }

    /// The part of the Vizlet it draws in, as this last ran.
    pub fn area(&self) -> PlacedArea {
        self.area
    }

    /// What formulas read of that.
    fn area_read(&self) -> SynapseArea {
        self.area.read(self.synapse.area.anchor)
    }

    /// Gives each outgoing Engram its slots' values, or the incoming Engram's where a slot leaves
    /// it alone or its In Synapse switch is off (D66). What the Multiplier box gives a copy goes
    /// before its slot. Returns whether anything changed.
    fn write_outgoing(&mut self, done: &[Step], vizlet: VizletSize) -> bool {
        let area = self.area;
        let mut changed = false;
        let formulas = self.outgoing.iter_mut().zip(&mut self.formulas);
        for (index, (source, (out, formulas))) in self.incoming.iter().zip(formulas).enumerate() {
            let incoming = source.engram(done);
            let plugged = PluggedNodes {
                kinesis: self.kinesis.as_ref(),
                glia: self.glia.as_ref(),
            };
            let copied = Copied {
                engram: index,
                block: self.copies[index].map(|copy| &self.plan.blocks[copy.block]),
                state: &self.state,
            };
            let fields = self.fields.iter().zip(&self.slot_of_field);
            let values = fields.map(|(field, slot)| {
                let takes =
                    synapse_check::engram_takes(field.kind.name(), &incoming.engram, plugged);
                let slot = slot.filter(|_| takes);
                let name = field.kind.name();
                let of_copy = copied
                    .value(|gives| matches!(gives, Gives::Property(property) if property == name));
                (
                    &field.kind,
                    of_copy.or_else(|| slot.and_then(|slot| self.state.slot(index, slot))),
                )
            });
            let mut rewritten = false;
            for (field, value) in values.clone() {
                rewritten |= write_field(field, value, incoming, out);
            }
            rewritten |= formulas.work_out(&mut out.engram, &incoming.engram);
            if let Some(custom) = out.custom.as_mut().filter(|_| rewritten) {
                custom.trace(&out.engram);
            }
            changed |= rewritten;
            let driven = |name: &str| {
                let mut values = values.clone();
                match values.find(|(field, _)| field.name() == name)?.1 {
                    Some(Value::Number(number)) => Some(number),
                    _ => None,
                }
            };
            let offset = match copied.block {
                Some(_) => [Gives::OffsetX, Gives::OffsetY].map(|offset| {
                    match copied.value(|gives| *gives == offset) {
                        Some(Value::Number(pixels)) => pixels,
                        _ => 0.0,
                    }
                }),
                None => incoming.offset,
            };
            changed |= assign(&mut out.offset, offset);
            let opacity = incoming.opacity * glia_opacity(plugged.glia, driven);
            changed |= assign(&mut out.opacity, opacity);
            let driven_colour = |name: &str| {
                let mut values = values.clone();
                match values.find(|(field, _)| field.name() == name)?.1 {
                    Some(Value::Color(Color { r, g, b, a })) => Some(Rgba { r, g, b, a }),
                    _ => None,
                }
            };
            let driven_option = |name: &str| {
                let mut values = values.clone();
                match values.find(|(field, _)| field.name() == name)?.1 {
                    Some(Value::Text(option)) => Some(option),
                    _ => None,
                }
            };
            let own_shadow =
                (plugged.glia).and_then(|glia| glia_shadow(glia, driven, driven_colour));
            let shadow = match plugged.glia {
                Some(glia) => {
                    // WHY: a shadow that is In Synapse is this Synapse's, also at 0 (D88).
                    let through = incoming
                        .shadow
                        .filter(|_| !glia.in_synapse(FIELD_SHADOW_ALPHA));
                    own_shadow.or(through)
                }
                None => incoming.shadow,
            };
            changed |= assign(&mut out.shadow, shadow);
            let soft = plugged.glia.map_or(incoming.soft, |glia| {
                let mut own = glia_soft_effects(glia, self.synapse.id(), driven, driven_colour);
                own.blend = driven_option(FIELD_BLEND_MODE)
                    .and_then(BlendMode::from_option)
                    .unwrap_or(glia.blend_mode);
                if own_shadow.is_none() {
                    own.shadow_blur = None;
                }
                let mut soft = nearest_soft_effects(glia, own, incoming.soft);
                // WHY: a shadow's blur goes with it, also when it has none (D88).
                if own_shadow.is_some() {
                    soft.shadow_blur = own.shadow_blur;
                }
                soft
            });
            changed |= assign(&mut out.soft, soft);
            let parts = values.clone().filter_map(|(field, value)| match field {
                FieldKind::Gradient(part, _) => Some((*part, value?)),
                _ => None,
            });
            let own = plugged.glia.map(|glia| glia_gradient(glia, parts));
            // WHY: a gradient that is In Synapse is this Synapse's, also at 0 (D88).
            let is_own = plugged
                .glia
                .is_some_and(|glia| glia.in_synapse(FIELD_GRADIENT));
            let own = own.as_deref();
            let gradient = own.filter(|gradient| gradient.amount > 0.0);
            let gradient = gradient.or(incoming.gradient.as_ref().filter(|_| !is_own));
            // WHY: its stops are a list, copied only when they changed.
            if out.gradient.as_ref() != gradient {
                out.gradient = gradient.cloned();
                changed = true;
            }
            let tint = plugged.glia.map_or(incoming.tint, |glia| {
                let own = glia_tint(glia, driven, driven_colour);
                nearest(glia, FIELD_TINT_AMOUNT, own, incoming.tint)
            });
            changed |= assign(&mut out.tint, tint);
            let dimming = plugged.glia.map_or(incoming.dimming, |glia| {
                let (own, incoming) = (glia_dimming(glia, driven), incoming.dimming);
                Dimming {
                    pulse: nearest(glia, FIELD_PULSE_AMOUNT, own.pulse, incoming.pulse),
                    flicker: nearest(glia, FIELD_FLICKER, own.flicker, incoming.flicker),
                }
            });
            changed |= assign(&mut out.dimming, dimming);
            let own_place =
                (plugged.kinesis).map(|kinesis| Placement::of(kinesis, area.size, driven));
            let own_effects = plugged.kinesis.map(|kinesis| {
                let from = driven_option(FIELD_SLIDE_FROM).and_then(SlideFrom::from_option);
                (kinesis, Effects::of(kinesis, driven, from))
            });
            let (place, own_move, effects) = match source {
                EngramSource::Stored(_) => (
                    own_place.unwrap_or(incoming.place),
                    None,
                    own_effects.map_or(incoming.effects, |(_, effects)| effects),
                ),
                EngramSource::Step { .. } => (
                    incoming.place,
                    own_place.map(|place| place.of_picture(area.size)),
                    own_effects.map_or(incoming.effects, |(kinesis, effects)| {
                        effects.over(incoming.effects, kinesis)
                    }),
                ),
            };
            changed |= assign(&mut out.place, place);
            changed |= assign(&mut out.effects, effects);
            let room = match source {
                EngramSource::Stored(_) => area.size,
                EngramSource::Step { .. } => vizlet,
            };
            let (moved, laid) = laid_out((place, incoming), own_move, (area, room));
            changed |= assign(&mut out.moved, moved);
            changed |= assign(&mut out.laid, laid);
            let cut = cut_at(incoming.cut.as_ref(), own_move, area);
            if out.cut != cut {
                out.cut = cut;
                changed = true;
            }
        }
        changed
    }

    /// What is wrong with this Synapse now: the parts that do not compile and the ones that
    /// failed when they last ran. Each says which part it is.
    pub fn problems(&self) -> Vec<String> {
        let synapse = &self.synapse;
        let mut problems = Vec::new();
        for (input, check) in synapse.inputs().iter().zip(&self.check.inputs) {
            if let Some(error) = &check.name {
                problems.push(format!("input {}: {error}", input.name));
            }
            if let Some(error) = &check.default {
                problems.push(format!("default of input {}: {error}", input.name));
            }
        }
        for (item, error) in self.plugins.iter().zip(&self.check.plugins) {
            if let Some(error) = error {
                problems.push(format!("plugin item {}: {error}", item.name));
            }
        }
        for (index, (local, check)) in synapse.locals.iter().zip(&self.check.locals).enumerate() {
            if let Some(error) = check {
                problems.push(format!("Variable {}: {error}", local.name));
            } else if let Some(error) = own_failure(self.state.local_failure(index)) {
                problems.push(format!("Variable {}: {error}", local.name));
            }
        }
        for (part, error) in &self.check.area {
            problems.push(format!("{}: {error}", part.name()));
        }
        for part in AreaPart::ALL {
            if let Some(error) = own_failure(self.state.area_failure(part)) {
                problems.push(format!("{}: {error}", part.name()));
            }
        }
        problems.extend(self.slot_problems());
        let of_box = self.check.copies.iter().map(ToString::to_string);
        let of_box = of_box.chain(self.copies_failures());
        problems.extend(of_box.map(|problem| format!("Multiplier box, {problem}")));
        problems
    }

    /// The lines of the Multiplier box that gave nothing when this last ran, each with the first
    /// copy it failed for.
    pub fn copies_failures(&self) -> Vec<String> {
        let mut failures = Vec::new();
        for (at, block) in self.plan.blocks.iter().enumerate() {
            for (line_at, line) in block.lines.iter().enumerate() {
                let copies = self.copies.iter().enumerate().filter_map(|(engram, copy)| {
                    let copy = copy.filter(|copy| copy.block == at)?;
                    let failure = self.state.copy_line_failure(engram, line_at);
                    Some((copy.index, own_failure(failure)?))
                });
                if let Some((copy, error)) = copies.min_by_key(|(copy, _)| *copy) {
                    let (line, copy) = (line.index + 1, copy + 1);
                    failures.push(format!("line {line}: {error} (copy {copy})"));
                }
            }
        }
        failures
    }

    /// What the Canvas row gives the first Text canvas it changes, as this last ran; `None` when
    /// no Text canvas here takes it.
    pub fn canvas(&self) -> Option<CanvasNow> {
        let (engram, drawn) = self.outgoing.iter().enumerate().find(|(_, drawn)| {
            matches!(drawn.engram.shape(), Shape::TextCanvas(_))
                && self.takes(FIELD_CANVAS, &drawn.engram)
        })?;
        let text = drawn.engram.shape().text().map(|text| text.content.clone());
        let slots = filled_slots(&self.synapse.slots);
        let slot = slots.iter().position(|(name, _)| *name == FIELD_CANVAS);
        let failure = slot.and_then(|slot| match &self.check.slots[slot] {
            Some(error) => Some(error.to_string()),
            None => own_failure(self.state.slot_failure(engram, slot)).map(|e| e.to_string()),
        });
        Some(CanvasNow {
            text: text.unwrap_or_default(),
            failure,
        })
    }

    /// What the row driving `field` gives the first Engram it changes, as this last ran: the value that
    /// Engram goes on with, or for a property of the Kinesis or the Glia the one used here. `None`
    /// when nothing here takes it.
    pub fn row(&self, field: &str) -> Option<RowNow<'_>> {
        if let Some(part) = AreaPart::named(field) {
            let (length, pixels) = (self.synapse.area.length(field)?, part.of(&self.area_read()));
            let shown = match length.units {
                Units::Fit => pixels / area_rows::fit_pixels(field, self.area.vizlet),
                Units::Pixels => pixels,
            };
            return Some(RowNow {
                value: Value::Number(shown),
                failure: own_failure(self.state.area_failure(part)),
            });
        }
        let at = (self.fields.iter()).position(|known| known.kind.name() == field)?;
        let kind = &self.fields[at].kind;
        let slot = self.slot_of_field[at];
        let of_node = matches!(
            kind,
            FieldKind::Kinesis(_) | FieldKind::Glia(_) | FieldKind::Gradient(..)
        );
        let taking = (self.outgoing.iter().enumerate())
            .filter(|(_, drawn)| self.takes(field, &drawn.engram));
        let mut values = taking.filter_map(|(engram, drawn)| {
            let given = of_node.then(|| self.given(engram, field, slot)).flatten();
            let value = given.or_else(|| {
                match incoming_value(&self.fields[at], drawn, self.plugged()) {
                    EngramValue::Value(value) => Some(value),
                    EngramValue::Missing => None,
                }
            })?;
            let failure = slot.and_then(|slot| self.state.slot_failure(engram, slot));
            Some(RowNow { value, failure })
        });
        values.next()
    }

    /// What the Variable called `name` gave when this last ran; `None` if there is none, or it does not
    /// compile.
    pub fn variable(&self, name: &str) -> Option<LineNow<'_>> {
        let mut locals = self.synapse.locals.iter();
        let index = locals.position(|local| local.name == name)?;
        let compiles = self.check.locals[index].is_none();
        compiles.then(|| self.state.local(index))
    }

    /// What the line `index` of the Multiplier box, from 0, gave the first copy when this last ran;
    /// `None` if it is no line that gives something.
    pub fn copy_line(&self, index: usize) -> Option<LineNow<'_>> {
        let mut blocks = self.plan.blocks.iter().enumerate();
        let (block, line) = blocks.find_map(|(at, block)| {
            let line = block.lines.iter().position(|line| line.index == index)?;
            Some((at, line))
        })?;
        let first = Some(CopyOf { block, index: 0 });
        let engram = self.copies.iter().position(|copy| *copy == first)?;
        match self.state.copy_line_failure(engram, line) {
            Some(failure) => Some(Err(failure)),
            None => self.state.copy_line(engram, line).map(Ok),
        }
    }

    /// The copies the Multiplier box makes, as this Synapse leaves them: what their Engram goes by in the box, and
    /// which of its copies each is, from 0.
    pub fn copies(&self) -> impl Iterator<Item = (&str, usize, &DrawnEngram)> {
        let copies = self.copies.iter().zip(&self.outgoing);
        copies.filter_map(|(copy, drawn)| {
            let copy = (*copy)?;
            let engram = &self.plan.blocks[copy.block].name;
            Some((engram.as_str(), copy.index as usize, drawn))
        })
    }

    /// What the Multiplier box, else the formula in `slot`, gives the property `field` of the Engram
    /// at `engram`.
    fn given(&self, engram: usize, field: &str, slot: Option<usize>) -> Option<Value<'_>> {
        let copied = Copied {
            engram,
            block: self.copies[engram].map(|copy| &self.plan.blocks[copy.block]),
            state: &self.state,
        };
        let of_copy =
            copied.value(|gives| matches!(gives, Gives::Property(property) if property == field));
        of_copy.or_else(|| slot.and_then(|slot| self.state.slot(engram, slot)))
    }

    /// The formulas of the Engrams, on their own numbers and of a custom shape, that gave nothing when
    /// this last ran, each with its Engram's name.
    pub fn engram_failures(&self) -> impl Iterator<Item = (&str, String)> {
        let engrams = self.outgoing.iter().zip(&self.formulas);
        engrams.flat_map(|(drawn, formulas)| {
            let failures = formulas.failures();
            let of_shape = drawn.custom.as_ref().and_then(CustomShape::failure);
            failures
                .map(|(number, error)| format!("{number}: {error}"))
                .chain(of_shape)
                .map(|failure| (drawn.engram.name.as_str(), failure))
        })
    }

    fn plugged(&self) -> PluggedNodes<'_> {
        PluggedNodes {
            kinesis: self.kinesis.as_ref(),
            glia: self.glia.as_ref(),
        }
    }

    /// Whether the Kinesis, the Glia or the Engrams here have the property called `name`, all with
    /// its In Synapse switch off.
    fn is_switched_off(&self, name: &str) -> bool {
        if let Some(on) = self.plugged().in_synapse(name) {
            return !on;
        }
        let mut having = (self.outgoing.iter())
            .map(|drawn| &drawn.engram)
            .filter(|engram| engram.has_property(name))
            .peekable();
        having.peek().is_some() && having.all(|engram| !self.takes(name, engram))
    }

    fn takes(&self, name: &str, engram: &Engram) -> bool {
        synapse_check::engram_takes(name, engram, self.plugged())
    }

    fn slot_problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let slots = filled_slots(&self.synapse.slots);
        for (slot, ((name, _), check)) in slots.into_iter().zip(&self.check.slots).enumerate() {
            // WHY: a Text canvas switched off keeps its formula, whose Signals are gone (D68).
            if self.is_switched_off(name) {
                continue;
            }
            if let Some(error) = check {
                problems.push(format!("{name}: {error}"));
                continue;
            }
            for (engram, drawn) in self.outgoing.iter().enumerate() {
                // WHY: a property switched off is not changed, whatever its formula does there.
                if !self.takes(name, &drawn.engram) {
                    continue;
                }
                if let Some(error) = own_failure(self.state.slot_failure(engram, slot)) {
                    let problem = format!("{name} of {}: {error}", drawn.engram.name);
                    // WHY: every copy of an Engram fails alike; it is said once.
                    if !problems.contains(&problem) {
                        problems.push(problem);
                    }
                }
            }
        }
        problems
    }
}

/// Where a drawing at `place` that comes in as `incoming` lies once a Synapse that draws in `area` has it: what was
/// done to it before any Synapse was smaller than the Vizlet, and what that Synapse and those after it did.
/// `own_move` is what the Kinesis there does to the picture that comes in, and `room` how large a room the
/// drawing was in until now.
fn laid_out(
    (place, incoming): (Placement, &DrawnEngram),
    own_move: Option<Moved>,
    (area, room): (PlacedArea, VizletSize),
) -> (Moved, Option<Laid>) {
    let own_move = own_move.unwrap_or(Moved::NOT);
    let (moved, laid) = match incoming.laid {
        Some(laid) => {
            let moved = own_move.after(&laid.moved);
            (incoming.moved, Some(Laid { moved, ..laid }))
        }
        None => (own_move.after(&incoming.moved), None),
    };
    if area.is_whole() {
        return (moved, laid);
    }
    let laid = laid.unwrap_or_else(|| {
        let [x, y] = moved.point([place.x, place.y]);
        let within = |at: f64, side: f64| at.clamp(-side / 2.0, side / 2.0);
        Laid {
            room,
            // WHY: a drawing stops at the edge of the Synapse as it does at the Vizlet's (D42).
            at: [within(x, area.size.width), within(y, area.size.height)],
            moved: Moved::NOT,
        }
    });
    let moved_there = area.moves().after(&laid.moved);
    let laid = Laid {
        moved: moved_there,
        ..laid
    };
    (moved, Some(laid))
}

/// What a drawing that was cut at `incoming` is cut at once a Synapse that draws in `area` has it, after its Kinesis
/// did `own_move` to the picture.
fn cut_at(incoming: Option<&Cut>, own_move: Option<Moved>, area: PlacedArea) -> Option<Cut> {
    let moved = area.moves().after(&own_move.unwrap_or(Moved::NOT));
    let incoming = incoming.map(|cut| {
        cut.moved(|corner| {
            let [x, y] = moved.point([corner.x.into(), corner.y.into()]);
            pos2(x as f32, y as f32)
        })
    });
    let own = (!area.is_whole()).then(|| area.cut());
    match (incoming, own) {
        (Some(incoming), Some(own)) => Some(incoming.and(&own)),
        (incoming, own) => incoming.or(own),
    }
}

/// What the Multiplier box gives one of the Engrams of a step.
struct Copied<'a> {
    engram: usize,
    /// The block it is a copy by; `None` for one drawn once.
    block: Option<&'a Block>,
    state: &'a SynapseState,
}

impl<'a> Copied<'a> {
    /// The value of the line that gives what `is` picks, if it gave one.
    fn value(&self, is: impl Fn(&Gives) -> bool) -> Option<Value<'a>> {
        let mut lines = self.block?.lines.iter().enumerate();
        lines.find_map(|(at, line)| {
            let value = || self.state.copy_line(self.engram, at);
            is(&line.gives).then(value).flatten()
        })
    }
}

/// `incoming` with each Engram that has a block in `plan` once for every copy, the last copy, which
/// is in front, first; and which copy each is.
fn with_copies(
    incoming: Vec<EngramSource>,
    plan: &Plan,
) -> (Vec<EngramSource>, Vec<Option<CopyOf>>) {
    let mut every = Vec::with_capacity(incoming.len());
    for source in incoming {
        let block = source
            .stored()
            .and_then(|engram| plan.block_of(engram.id()));
        let Some(block) = block else {
            every.push((source, None));
            continue;
        };
        let copies = (0..plan.blocks[block].count.total()).rev();
        every.extend(copies.map(|index| (source.clone(), Some(CopyOf { block, index }))));
    }
    every.into_iter().unzip()
}

/// A failure worth listing.
// WHY: an expression that reads a failed Variable fails with it; the Variable itself is listed.
fn own_failure(failure: Option<EvalError>) -> Option<EvalError> {
    failure.filter(|&failure| failure != EvalError::LocalFailed)
}

fn same_engrams(before: &[DrawnEngram], after: &[DrawnEngram]) -> bool {
    let ids = |engrams: &[DrawnEngram]| -> Vec<_> {
        engrams.iter().map(|drawn| drawn.engram.id()).collect()
    };
    ids(before) == ids(after)
}

impl Input {
    /// Reads the source again. Returns whether the value changed.
    fn refresh(&mut self, readings: Readings) -> bool {
        let value = match &self.source {
            InputSource::Default | InputSource::AtRest => None,
            InputSource::Plugin { node, item } => {
                let tried = readings.tried.and_then(|tried| tried.trigger(node, item));
                let real = || readings.plugins.value(node, item);
                tried.map(Value::Boolean).or_else(real)
            }
            InputSource::Signal(signal, port) => {
                let device = (&signal.device, *port);
                let tried = readings.tried.and_then(|tried| tried.value(signal));
                let real = || (readings.signals).value(device, signal.kind, signal.number);
                match tried.or_else(real) {
                    Some(SignalValue::Axis(value)) => Some(Value::Number(value)),
                    Some(SignalValue::Button(pressed)) => Some(Value::Boolean(pressed)),
                    // WHY: a stick back on another port may not be this one. Until the user
                    // says so, the drawing stays as it is.
                    None => return false,
                }
            }
        };
        // WHY: the graph refuses a wire of the wrong type, but a hand-edited file may hold one;
        // that input reads its default.
        match value.filter(|value| self.default.same_type(*value)) {
            Some(value) => self.current.store(value),
            None => {
                let changed = self.current != self.default;
                if changed {
                    self.current.clone_from(&self.default);
                }
                changed
            }
        }
    }
}

impl HeldValue {
    fn of(value: Value<'_>) -> HeldValue {
        match value {
            Value::Number(number) => HeldValue::Number(number),
            Value::Boolean(on) => HeldValue::Boolean(on),
            Value::Color(color) => HeldValue::Color(color),
            Value::Text(text) => HeldValue::Text(text.to_owned()),
        }
    }

    fn as_value(&self) -> Value<'_> {
        match self {
            HeldValue::Number(number) => Value::Number(*number),
            HeldValue::Boolean(on) => Value::Boolean(*on),
            HeldValue::Color(color) => Value::Color(*color),
            HeldValue::Text(text) => Value::Text(text),
        }
    }

    fn same_type(&self, value: Value<'_>) -> bool {
        matches!(
            (self, value),
            (HeldValue::Number(_), Value::Number(_))
                | (HeldValue::Boolean(_), Value::Boolean(_))
                | (HeldValue::Color(_), Value::Color(_))
                | (HeldValue::Text(_), Value::Text(_))
        )
    }

    fn store(&mut self, value: Value<'_>) -> bool {
        if self.as_value() == value {
            return false;
        }
        *self = HeldValue::of(value);
        true
    }
}

/// What a Signal reads without its device: 0 or off.
fn at_rest(value_type: ValueType) -> HeldValue {
    match value_type {
        ValueType::Boolean => HeldValue::Boolean(false),
        _ => HeldValue::Number(0.0),
    }
}

/// An input's default, worked out once; its type's own default if it does not compile or fails.
fn default_value(source: &str, value_type: ValueType) -> HeldValue {
    let mut builder = SynapseBuilder::new();
    // WHY: the error shows under the field and in Problems; the output then holds its type's
    // default, which is what the input should read.
    let _ = builder.add_output(source, value_type);
    let compiled = builder.build();
    let mut state = compiled.state(0);
    let start = Clock {
        time: 0.0,
        delta_time: 0.0,
    };
    // WHY: a default is a plain value, so no size is read.
    let size = VizletSize {
        width: 0.0,
        height: 0.0,
    };
    compiled.evaluate(&[], &[], start, size, &mut state);
    HeldValue::of(state.output(0))
}

/// How solid `glia` makes a drawing: its Opacity, `driven` if a formula gives one, else the number on
/// the Glia; solid without a Glia.
fn glia_opacity(glia: Option<&Glia>, driven: impl Fn(&str) -> Option<f64>) -> f64 {
    glia.map_or(1.0, |glia| {
        // WHY: an axis goes from -1 to 1; a drawing is no more solid than solid.
        driven(FIELD_OPACITY).map_or(glia.opacity, |opacity| opacity.clamp(0.0, 1.0))
    })
}

/// The drop shadow `glia` gives a drawing: each of its values `driven` (a number) or `driven_colour`
/// if a formula gives one, else the one on the Glia. A driven Alpha is kept between 0 and 1. `None`
/// with an Alpha of 0.
fn glia_shadow(
    glia: &Glia,
    driven: impl Fn(&str) -> Option<f64>,
    driven_colour: impl Fn(&str) -> Option<Rgba>,
) -> Option<Shadow> {
    // WHY: an axis goes from -1 to 1; a shadow is no darker than its colour.
    let alpha = driven(FIELD_SHADOW_ALPHA).map_or(glia.shadow_alpha, |alpha| alpha.clamp(0.0, 1.0));
    if alpha <= 0.0 {
        return None;
    }
    let x = driven(FIELD_SHADOW_X).unwrap_or(glia.shadow_x);
    let y = driven(FIELD_SHADOW_Y).unwrap_or(glia.shadow_y);
    let colour = driven_colour(FIELD_SHADOW_COLOUR).unwrap_or(glia.shadow_colour);
    Some(vizlet_picture::shadow(x, y, colour, alpha))
}

/// The tint `glia` gives a drawing, its values as [`glia_shadow`] takes them.
fn glia_tint(
    glia: &Glia,
    driven: impl Fn(&str) -> Option<f64>,
    driven_colour: impl Fn(&str) -> Option<Rgba>,
) -> Option<Tint> {
    let colour = driven_colour(FIELD_TINT_COLOUR).unwrap_or(glia.tint_colour);
    let amount =
        driven(FIELD_TINT_AMOUNT).map_or(glia.tint_amount, |amount| amount.clamp(0.0, 1.0));
    let amount = amount * f64::from(colour.a) / 255.0;
    (amount > 0.0).then_some(Tint { colour, amount })
}

/// The pulse and the flicker `glia` gives a drawing. Driven values are kept within what their boxes take.
fn glia_dimming(glia: &Glia, driven: impl Fn(&str) -> Option<f64>) -> Dimming {
    let part = |name, on_glia: f64| {
        let value = driven(name).map_or(on_glia, |value| value.clamp(0.0, 1.0));
        (value > 0.0).then_some(value)
    };
    let (slowest, fastest) = glia_rows::PULSE_SPEEDS.into_inner();
    let speed =
        driven(FIELD_PULSE_SPEED).map_or(glia.pulse_speed, |speed| speed.clamp(slowest, fastest));
    Dimming {
        pulse: part(FIELD_PULSE_AMOUNT, glia.pulse_amount).map(|amount| Pulse { amount, speed }),
        flicker: part(FIELD_FLICKER, glia.flicker),
    }
}

/// The effect called `name` that `glia` gives, `own`, or if it does not have it the one that came in.
// WHY: an effect that is In Synapse is this Synapse's, also at 0 (D88).
fn nearest<T>(glia: &Glia, name: &str, own: Option<T>, incoming: Option<T>) -> Option<T> {
    own.or(incoming.filter(|_| !glia.in_synapse(name)))
}

/// The soft effects `own`, given by `glia`, and for each it does not have the one that came in.
fn nearest_soft_effects(glia: &Glia, own: SoftEffects, incoming: SoftEffects) -> SoftEffects {
    let mixes = |blend: BlendMode| (blend != BlendMode::Normal).then_some(blend);
    let blend = nearest(
        glia,
        FIELD_BLEND_MODE,
        mixes(own.blend),
        mixes(incoming.blend),
    );
    SoftEffects {
        blend: blend.unwrap_or_default(),
        glow: nearest(glia, FIELD_OUTER_GLOW, own.glow, incoming.glow),
        inner_glow: nearest(glia, FIELD_INNER_GLOW, own.inner_glow, incoming.inner_glow),
        edge_fade: nearest(glia, FIELD_EDGE_FADE, own.edge_fade, incoming.edge_fade),
        blur: nearest(glia, FIELD_BLUR, own.blur, incoming.blur),
        shadow_blur: nearest(
            glia,
            FIELD_SHADOW_ALPHA,
            own.shadow_blur,
            incoming.shadow_blur,
        ),
    }
}

/// What a glow's light is multiplied by at 100%, its strongest (Alan, D89).
const STRONGEST_GLOW: f32 = 4.0;

/// The soft effects `glia` gives the drawings of the Synapse `from`, but for its blend mode, its values as
/// [`glia_shadow`] takes them. A driven amount and size are kept within what their boxes take. One at 0 is `None`.
fn glia_soft_effects(
    glia: &Glia,
    from: SynapseId,
    driven: impl Fn(&str) -> Option<f64>,
    driven_colour: impl Fn(&str) -> Option<Rgba>,
) -> SoftEffects {
    // WHY: an axis goes below 0, and a runaway size would cost the game its frames.
    let above_0 = |name, on_glia: f64, range: RangeInclusive<f64>| {
        let value = driven(name).map_or(on_glia, |value| value.clamp(*range.start(), *range.end()));
        (value > 0.0).then_some(value as f32)
    };
    let amount = |name, on_glia| {
        above_0(name, on_glia, glia_rows::GLOW_AMOUNTS).map(|amount| amount * STRONGEST_GLOW)
    };
    let size = |name, on_glia| above_0(name, on_glia, glia_rows::SOFT_SIZES);
    let soft = |name, on_glia| size(name, on_glia).map(|size| Soft { from, size });
    let glow = amount(FIELD_OUTER_GLOW, glia.outer_glow)
        .zip(size(FIELD_OUTER_GLOW_SIZE, glia.outer_glow_size));
    let inner_glow = amount(FIELD_INNER_GLOW, glia.inner_glow)
        .zip(size(FIELD_INNER_GLOW_SIZE, glia.inner_glow_size));
    SoftEffects {
        glow: glow.map(|(amount, size)| Glow {
            from,
            amount,
            size,
            colour: driven_colour(FIELD_OUTER_GLOW_COLOUR).or(glia.outer_glow_colour),
        }),
        inner_glow: inner_glow.map(|(amount, size)| InnerGlow {
            from,
            amount,
            size,
            colour: driven_colour(FIELD_INNER_GLOW_COLOUR).unwrap_or(glia.inner_glow_colour),
        }),
        edge_fade: soft(FIELD_EDGE_FADE, glia.edge_fade),
        blur: soft(FIELD_BLUR, glia.blur),
        shadow_blur: soft(FIELD_SHADOW_BLUR, glia.shadow_blur),
        blend: BlendMode::Normal,
    }
}

/// The gradient on `glia`, with each of `driven` in the place of its own. A driven amount and place are
/// kept within what their boxes take.
fn glia_gradient<'a>(
    glia: &'a Glia,
    driven: impl Iterator<Item = (GradientProperty, Value<'a>)>,
) -> Cow<'a, Gradient> {
    let mut gradient = Cow::Borrowed(&glia.gradient);
    for (part, value) in driven {
        match (part, value) {
            (_, Value::Number(number)) => gradient.to_mut().set_number(part, number),
            (GradientProperty::Colour(at), Value::Color(Color { r, g, b, a })) => {
                if let Some(colour) = gradient.to_mut().colour_mut(at) {
                    *colour = Rgba { r, g, b, a };
                }
            }
            (_, Value::Text(option)) => gradient.to_mut().set_option(part, option),
            // WHY: StarCalc gives a part a value of its own type only.
            _ => {}
        }
    }
    gradient
}

/// The value `drawn` comes in with, as a formula reads it; for a field of the Kinesis or the Glia,
/// the number on that node itself, in its own units, so `PositionX = kinesis.PositionX` never
/// moves anything.
fn incoming_value<'a>(
    field: &EngramField,
    drawn: &'a DrawnEngram,
    plugged: PluggedNodes,
) -> EngramValue<'a> {
    let engram = &drawn.engram;
    let look = &engram.look;
    let value = match &field.kind {
        FieldKind::Kinesis(name) | FieldKind::Glia(name) => {
            if let Some(number) = plugged.value(name) {
                Value::Number(number)
            } else if let Some(colour) = plugged.colour(name) {
                Value::Color(starcalc_colour(colour))
            } else if let Some(option) = plugged.option(name) {
                Value::Text(option)
            } else if *name == FIELD_OUTER_GLOW_COLOUR {
                // WHY: a glow without a colour of its own has that of what is drawn.
                Value::Color(starcalc_colour(look.color))
            } else {
                return EngramValue::Missing;
            }
        }
        FieldKind::Gradient(part, _) => {
            let Some(gradient) = plugged.glia.map(|glia| &glia.gradient) else {
                return EngramValue::Missing;
            };
            if let Some(option) = gradient.option(*part) {
                Value::Text(option)
            } else if let Some(number) = gradient.number(*part) {
                Value::Number(number)
            } else if let Some(colour) = gradient.colour(*part) {
                Value::Color(starcalc_colour(colour))
            } else {
                return EngramValue::Missing;
            }
        }
        FieldKind::Colour => Value::Color(starcalc_colour(look.color)),
        FieldKind::Text => match engram.shape() {
            Shape::TextBox(text) => Value::Text(&text.content),
            _ => return EngramValue::Missing,
        },
        FieldKind::Canvas => match engram.shape() {
            Shape::TextCanvas(text) => Value::Text(&text.content),
            _ => return EngramValue::Missing,
        },
        FieldKind::Visible => Value::Boolean(look.shown),
        FieldKind::Fill => Value::Boolean(look.fill),
        FieldKind::FillAlpha => Value::Number(look.fill_alpha),
        FieldKind::OutlineOn => Value::Boolean(look.outline),
        FieldKind::OutlineThickness => Value::Number(look.outline_thickness),
        FieldKind::DashSpacing => Value::Number(look.dash_spacing),
        // WHY: an outline without a colour of its own is drawn in the fill's.
        FieldKind::OutlineColour => {
            Value::Color(starcalc_colour(look.outline_color.unwrap_or(look.color)))
        }
        FieldKind::OutlineAlpha => Value::Number(look.outline_alpha),
        FieldKind::List(name) => match engram.option(name) {
            Some(option) => Value::Text(option),
            None => return EngramValue::Missing,
        },
        FieldKind::Setting(name) => match (engram.setting(name), field.value_type) {
            (Some(SettingValue::Number(number)), ValueType::Number) => Value::Number(number),
            (Some(SettingValue::OnOff(on)), ValueType::Boolean) => Value::Boolean(on),
            _ => return EngramValue::Missing,
        },
        FieldKind::Coordinate(name) => match engram.number(name) {
            Some(number) => Value::Number(number.value),
            None => return EngramValue::Missing,
        },
    };
    EngramValue::Value(value)
}

fn starcalc_colour(Rgba { r, g, b, a }: Rgba) -> Color {
    Color { r, g, b, a }
}

/// Sets one field of the Engram in `out` to the slot's `value`, or to the incoming one's where there
/// is none. Returns whether it changed.
fn write_field(
    field: &FieldKind,
    value: Option<Value<'_>>,
    incoming: &DrawnEngram,
    out: &mut DrawnEngram,
) -> bool {
    let number = match value {
        Some(Value::Number(number)) => Some(number),
        _ => None,
    };
    let on = match value {
        Some(Value::Boolean(on)) => Some(on),
        _ => None,
    };
    let colour = match value {
        Some(Value::Color(Color { r, g, b, a })) => Some(Rgba { r, g, b, a }),
        _ => None,
    };
    let (look, stored) = (&mut out.engram.look, &incoming.engram.look);
    match field {
        // WHY: they place and fade the drawing together, once all of them are known.
        FieldKind::Kinesis(_) | FieldKind::Glia(_) | FieldKind::Gradient(..) => false,
        FieldKind::Colour => assign(&mut look.color, colour.unwrap_or(stored.color)),
        FieldKind::Visible => assign(&mut look.shown, on.unwrap_or(stored.shown)),
        FieldKind::Fill => assign(&mut look.fill, on.unwrap_or(stored.fill)),
        FieldKind::FillAlpha => assign(&mut look.fill_alpha, number.unwrap_or(stored.fill_alpha)),
        FieldKind::OutlineOn => assign(&mut look.outline, on.unwrap_or(stored.outline)),
        // WHY: a line cannot be thinner than nothing, and an axis goes below 0.
        FieldKind::OutlineThickness => assign(
            &mut look.outline_thickness,
            number.map_or(stored.outline_thickness, |thickness| thickness.max(0.0)),
        ),
        // WHY: a gap cannot be shorter than nothing, and an axis goes below 0.
        FieldKind::DashSpacing => assign(
            &mut look.dash_spacing,
            number.map_or(stored.dash_spacing, |spacing| spacing.max(0.0)),
        ),
        FieldKind::OutlineColour => {
            assign(&mut look.outline_color, colour.or(stored.outline_color))
        }
        FieldKind::OutlineAlpha => assign(
            &mut look.outline_alpha,
            number.unwrap_or(stored.outline_alpha),
        ),
        FieldKind::Text => match incoming.engram.shape() {
            Shape::TextBox(stored) => write_words(value, stored, out),
            _ => false,
        },
        FieldKind::Canvas => match incoming.engram.shape() {
            Shape::TextCanvas(stored) => write_words(value, stored, out),
            _ => false,
        },
        // WHY: StarCalc lets only one of its options through; anything else keeps the incoming one.
        FieldKind::List(name) => match (value, incoming.engram.option(name)) {
            (Some(Value::Text(option)), _) => out.engram.drive_option(name, option),
            (_, Some(stored)) => out.engram.drive_option(name, stored),
            (_, None) => false,
        },
        FieldKind::Setting(name) | FieldKind::Coordinate(name) => match on {
            Some(on) => write_on_off(name, on, out),
            None => write_number(name, number, incoming, out),
        },
    }
}

fn write_words(value: Option<Value<'_>>, stored: &Text, out: &mut DrawnEngram) -> bool {
    let text = out
        .engram
        .text_mut()
        .expect("an outgoing Engram has the incoming one's shape");
    let words = match value {
        Some(Value::Text(words)) => words,
        _ => &stored.content,
    };
    let changed = text.content != words;
    if changed {
        words.clone_into(&mut text.content);
    }
    changed
}

/// Sets the number called `name`, or the on/off setting where the slot drives neither. A driven
/// number loses its formula until it is let go, so it is not worked out over what drives it, here
/// or in the Synapses after this one.
fn write_number(
    name: &str,
    driven: Option<f64>,
    incoming: &DrawnEngram,
    out: &mut DrawnEngram,
) -> bool {
    if let Some(number) = driven {
        return out.engram.set_number(name, number);
    }
    let Some(stored) = incoming.engram.number(name) else {
        return match incoming.engram.setting(name) {
            Some(SettingValue::OnOff(on)) => write_on_off(name, on, out),
            _ => false,
        };
    };
    let Some(formula) = stored.formula else {
        return out.engram.set_number(name, stored.value);
    };
    let has_formula = out
        .engram
        .number(name)
        .is_some_and(|now| now.formula.is_some());
    // WHY: a number with its formula is worked out once the others are written. Writing the
    // incoming one first would count as a change on every run.
    if has_formula {
        return false;
    }
    out.engram.set_formula(name, formula);
    out.engram.set_result(name, stored.value);
    true
}

fn write_on_off(name: &str, on: bool, out: &mut DrawnEngram) -> bool {
    let mut settings = out.engram.settings_mut().iter_mut();
    let Some(setting) = settings.find(|setting| setting.name() == name) else {
        return false;
    };
    let value = SettingValue::OnOff(on);
    setting.value() != value && setting.set(value).is_ok()
}

fn assign<T: PartialEq>(place: &mut T, value: T) -> bool {
    let changed = *place != value;
    if changed {
        *place = value;
    }
    changed
}
