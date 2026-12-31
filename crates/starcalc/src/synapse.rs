//! A Synapse's expressions as one set: its inputs, its locals in order, its typed outputs and the
//! slots that change the Engrams on its Object pins, compiled once and evaluated together,
//! following the design doc's Local Expressions and Error Handling.
//!
//! [`SynapseBuilder`] compiles the parts one by one, as the editor lists them, and reports each
//! part's error without dropping the others. [`CompiledSynapse::evaluate`] runs the locals top to
//! bottom, then the outputs, then the lines of the Multiplier box once for every copy, then each slot
//! once for every Engram, into a [`SynapseState`] the caller owns, so evaluating again allocates nothing. The caller always reads plain values: a
//! failed output keeps its last good value, or its type's default if it never succeeded; a slot
//! gives a value or leaves the Engram its own. When to evaluate (which inputs changed, which
//! Synapse first) is the app's job, not StarCalc's.

use tracing::warn;

use crate::compile::{CompiledExpr, Expect, ListSlot, compile, compile_with_options};
use crate::context::{AreaPart, Context, PRESSED, SynapseArea, ValueType, VizletSize};
use crate::copies::{CopyCount, CopyNumber};
use crate::error::{CompileError, EvalError, LocalError, NameError, SlotError};
use crate::evaluate::{CopyFrame, EngramValue, Frame, Halt, Memory, Value};
use crate::kept::{Kept, KeptSlot, OwnedValue};
use crate::lexer::FieldOwner;

/// Builds a [`CompiledSynapse`] from a Synapse's inputs, locals, outputs, Engram fields and
/// slots, added in the order the Synapse lists them. A part that is refused keeps its place, so
/// every part is found again at the position the caller gave it.
#[derive(Debug)]
pub struct SynapseBuilder {
    context: Context,
    /// `None` where a local was left out.
    locals: Vec<Option<Local>>,
    outputs: Vec<Output>,
    slots: Vec<Slot>,
    copies: Vec<(CompiledCopies, Context)>,
    area: [Slot; 4],
}

/// What the lines under an Engram of the Multiplier box work out for each of its copies (D73).
#[derive(Debug, Clone)]
struct CompiledCopies {
    count: CopyCount,
    lines: Vec<Slot>,
    /// The place of the line `Pressed`, if it compiled.
    pressed: Option<usize>,
}

/// What a line of the Multiplier box gives a copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyTarget<'a> {
    /// A field, in the place of the Engram's own value and of what its slot gives.
    Field(&'a str),
    /// A number the caller gives a meaning, such as `OffsetX`.
    Number(&'a str),
    /// Any value, for the lines below to read.
    Value(&'a str),
    /// Whether the copy's own button is pressed, on/off, which the slots read as `Pressed` too.
    Pressed,
}

/// Which copy an Engram handed to [`CompiledSynapse::evaluate`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyOf {
    /// The block of [`SynapseBuilder::add_copies`], in the order they were added.
    pub block: usize,
    /// Which copy, from 0.
    pub index: u32,
}

/// A compiled local, named so a failure can be logged by its name.
#[derive(Debug, Clone)]
struct Local {
    name: String,
    expression: CompiledExpr,
    /// It reads the Synapse's own size or place, so it is worked out after them.
    after_area: bool,
}

#[derive(Debug, Clone)]
struct Output {
    value_type: ValueType,
    /// `None` when the expression did not compile: the output keeps its default.
    expression: Option<CompiledExpr>,
}

/// A slot, named after what it drives so a failure can be logged by that name.
#[derive(Debug, Clone)]
struct Slot {
    name: String,
    /// `None` when it was left out: every Engram keeps its own value.
    compiled: Option<CompiledSlot>,
}

#[derive(Debug, Clone)]
struct CompiledSlot {
    /// The Engram field the slot drives: where an Engram without it is left alone (D33). `None` for
    /// a line of the Multiplier box that drives none.
    field: Option<usize>,
    expression: CompiledExpr,
    /// The options of a setting picked from a list, one of which it must give.
    options: Option<Vec<String>>,
}

impl<'a> CopyTarget<'a> {
    fn name(self) -> &'a str {
        match self {
            CopyTarget::Field(name) | CopyTarget::Number(name) | CopyTarget::Value(name) => name,
            CopyTarget::Pressed => PRESSED,
        }
    }
}

impl Default for SynapseBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl SynapseBuilder {
    pub fn new() -> SynapseBuilder {
        SynapseBuilder {
            context: Context::synapse(),
            locals: Vec::new(),
            outputs: Vec::new(),
            slots: Vec::new(),
            copies: Vec::new(),
            area: AreaPart::ALL.map(|part| Slot {
                name: part.name().to_owned(),
                compiled: None,
            }),
        }
    }

    /// Adds a named input. Its value is handed to every [`CompiledSynapse::evaluate`], at this
    /// position among the inputs.
    ///
    /// # Errors
    ///
    /// Returns a [`NameError`] if the name is refused; the input still keeps its position, and an
    /// expression that names it fails to compile.
    pub fn add_input(&mut self, name: &str, value_type: ValueType) -> Result<(), NameError> {
        let added = self.context.add_input(name, value_type);
        if added.is_err() {
            self.context.hold_input_place(value_type);
        }
        added
    }

    /// Adds a local below the ones already added. It may read the inputs and the locals above it.
    ///
    /// # Errors
    ///
    /// Returns a [`LocalError`] if its name is refused or its expression does not compile. The
    /// local is then left out: it is never evaluated, and expressions below it that name it fail
    /// to compile.
    pub fn add_local(&mut self, name: &str, source: &str) -> Result<(), LocalError> {
        match self.compile_local(name, source) {
            Ok(expression) => {
                let after_area = expression.is_after_area(&self.context);
                if after_area {
                    self.context.last_local_is_after_area();
                }
                self.locals.push(Some(Local {
                    name: name.to_owned(),
                    expression,
                    after_area,
                }));
                Ok(())
            }
            Err(error) => {
                self.context.hold_local_place();
                self.locals.push(None);
                Err(error)
            }
        }
    }

    fn compile_local(&mut self, name: &str, source: &str) -> Result<CompiledExpr, LocalError> {
        let expression =
            compile(source, &self.context, Expect::Any).map_err(LocalError::Compile)?;
        self.context
            .add_local(name, expression.result_type())
            .map_err(LocalError::Name)?;
        Ok(expression)
    }

    /// Adds an output of `value_type`, computed by `source`, which may read every input and local.
    ///
    /// # Errors
    ///
    /// Returns a [`CompileError`] if `source` does not compile or does not produce `value_type`.
    /// The output still keeps its position and holds its type's default.
    pub fn add_output(&mut self, source: &str, value_type: ValueType) -> Result<(), CompileError> {
        let compiled = compile(source, &self.context, Expect::Type(value_type));
        let (expression, result) = match compiled {
            Ok(expression) => (Some(expression), Ok(())),
            Err(error) => (None, Err(error)),
        };
        self.outputs.push(Output {
            value_type,
            expression,
        });
        result
    }

    /// Adds the formula of one number of the Synapse's own size and place, worked out once, before everything
    /// that reads it. It may read every input, the Vizlet's size, and every local that is not worked out from
    /// the Synapse's size and place. What the number means is up to the caller ([`Room`]).
    ///
    /// # Errors
    ///
    /// Returns a [`CompileError`] if `source` does not compile or gives no number. The caller then gets no
    /// number for `part`.
    pub fn add_area(&mut self, part: AreaPart, source: &str) -> Result<(), CompileError> {
        let context = self.context.of_area();
        let expression = compile(source, &context, Expect::Type(ValueType::Number))?;
        self.area[part as usize].compiled = Some(CompiledSlot {
            field: None,
            expression,
            options: None,
        });
        Ok(())
    }

    /// Adds a value slots read as `engram.<name>` or `kinesis.<name>` and may drive: what the
    /// Engrams on the Object pins come in with, a common slot's (`Colour`, `Fill`) or a shape
    /// setting's (`Width`), one for each name any of them has, and the Kinesis's (`PositionX`).
    /// Each Engram's values are handed to every [`CompiledSynapse::evaluate`], in the order the fields were added.
    ///
    /// # Errors
    ///
    /// Returns a [`NameError`] if the name is not a valid name or is already a field here. The
    /// field still keeps its position; no slot can read or drive it.
    ///
    /// # Panics
    ///
    /// If a slot has already been added: add every field first.
    pub fn add_field(
        &mut self,
        owner: FieldOwner,
        name: &str,
        value_type: ValueType,
    ) -> Result<(), NameError> {
        assert!(self.slots.is_empty(), "every field comes before the slots");
        let added = self.context.add_field(owner, name, value_type);
        if added.is_err() {
            self.context.hold_field_place(owner, value_type);
        }
        added
    }

    /// Adds a setting picked from a list, such as `OutlineStyle`, as [`SynapseBuilder::add_field`]
    /// adds one of text. The slot driving it may name `options` without quotation marks
    /// (`Fire ? Dashed : Solid`, D66), and a text it gives that is none of them fails.
    ///
    /// # Errors
    ///
    /// As [`SynapseBuilder::add_field`].
    ///
    /// # Panics
    ///
    /// As [`SynapseBuilder::add_field`].
    pub fn add_list_field(
        &mut self,
        owner: FieldOwner,
        name: &str,
        options: &[&str],
    ) -> Result<(), NameError> {
        assert!(self.slots.is_empty(), "every field comes before the slots");
        let added = self.context.add_list_field(owner, name, options);
        if added.is_err() {
            self.context.hold_field_place(owner, ValueType::Text);
        }
        added
    }

    /// Adds the slot driving the field `field`, computed by `source` once for each Engram.
    /// It produces the field's type and may read every input and local, `engram.<name>` for the
    /// Engram it runs for, `Pressed` for the button of its copy (without one, the Engram keeps its value), `time` and `deltaTime`. Its `smooth()`, `rising()` and `spin()` calls remember
    /// separately for each Engram (D41).
    ///
    /// # Errors
    ///
    /// Returns a [`SlotError`] if no field is called `field` or `source` does not compile. The
    /// slot still keeps its position, and every Engram keeps its own value.
    pub fn add_slot(&mut self, field: &str, source: &str) -> Result<(), SlotError> {
        let (compiled, result) = match compile_slot(&self.context, field, source) {
            Ok(compiled) => (Some(compiled), Ok(())),
            Err(error) => (None, Err(error)),
        };
        self.slots.push(Slot {
            name: field.to_owned(),
            compiled,
        });
        result
    }

    /// Adds a block of the Multiplier box, `count` copies of one Engram, whose lines follow
    /// ([`SynapseBuilder::add_copy_line`]). Returns its place, for [`CopyOf`]. Add every input,
    /// local and field first.
    pub fn add_copies(&mut self, count: CopyCount) -> usize {
        let lines = Vec::new();
        let copies = CompiledCopies {
            count,
            lines,
            pressed: None,
        };
        self.copies.push((copies, self.context.of_copies()));
        self.copies.len() - 1
    }

    /// Adds a line to the last block, computed by `source` once for each copy. It reads what a slot
    /// does, the words for copies (`copy`, `columns`) and the lines above it, and remembers
    /// separately for each copy.
    ///
    /// # Errors
    ///
    /// Returns a [`SlotError`] if its name is refused or `source` does not compile. The line still
    /// keeps its position and gives nothing.
    ///
    /// # Panics
    ///
    /// If there is no block.
    pub fn add_copy_line(&mut self, target: CopyTarget, source: &str) -> Result<(), SlotError> {
        let (copies, context) = self.copies.last_mut().expect("a block comes first");
        let name = target.name();
        let (compiled, result) = match compile_copy_line(context, target, source) {
            Ok(compiled) => (Some(compiled), Ok(())),
            Err(error) => (None, Err(error)),
        };
        match &compiled {
            Some(line) => context.add_copy_line(name, line.expression.result_type()),
            None => context.add_copy_line("", ValueType::Number),
        }
        if target == CopyTarget::Pressed && compiled.is_some() {
            copies.pressed = Some(copies.lines.len());
        }
        copies.lines.push(Slot {
            name: name.to_owned(),
            compiled,
        });
        result
    }

    pub fn build(self) -> CompiledSynapse {
        CompiledSynapse {
            input_count: self.context.input_count(),
            engram_field_count: self.context.field_count(),
            locals: self.locals,
            outputs: self.outputs,
            slots: self.slots,
            copies: self.copies.into_iter().map(|(copies, _)| copies).collect(),
            area: self.area,
        }
    }
}

fn compile_slot(context: &Context, field: &str, source: &str) -> Result<CompiledSlot, SlotError> {
    let (field_index, value_type) = context
        .find_driven_field(field)
        .ok_or_else(|| SlotError::UnknownField(field.to_owned()))?;
    let options = context.field_options(field_index);
    let list = options.map(|options| ListSlot { field, options });
    let expression = compile_with_options(source, context, Expect::Slot(value_type), list)
        .map_err(SlotError::Compile)?;
    Ok(CompiledSlot {
        field: Some(field_index),
        expression,
        options: options.map(<[String]>::to_vec),
    })
}

fn compile_copy_line(
    context: &Context,
    target: CopyTarget,
    source: &str,
) -> Result<CompiledSlot, SlotError> {
    let (name, expect) = match target {
        CopyTarget::Field(name) => (name, None),
        CopyTarget::Number(name) => (name, Some(Expect::Type(ValueType::Number))),
        CopyTarget::Value(name) => {
            context.check_new_name(name).map_err(SlotError::Name)?;
            (name, Some(Expect::Any))
        }
        CopyTarget::Pressed => (PRESSED, Some(Expect::Type(ValueType::Boolean))),
    };
    if context.find_copy_line(name).is_some() {
        return Err(SlotError::Name(NameError::Duplicate(name.to_owned())));
    }
    let Some(expect) = expect else {
        return compile_slot(context, name, source);
    };
    Ok(CompiledSlot {
        field: None,
        expression: compile(source, context, expect).map_err(SlotError::Compile)?,
        options: None,
    })
}

/// A Synapse's expressions, compiled once and ready to evaluate. A changed Synapse is built again,
/// with a fresh [`SynapseState`].
#[derive(Debug, Clone)]
pub struct CompiledSynapse {
    input_count: usize,
    engram_field_count: usize,
    locals: Vec<Option<Local>>,
    outputs: Vec<Output>,
    slots: Vec<Slot>,
    copies: Vec<CompiledCopies>,
    /// The formulas of the Synapse's own size and place, in the order of [`AreaPart::ALL`].
    area: [Slot; 4],
}

/// The Vizlet a Synapse is evaluated in, and how its own size and place in it follow from what their formulas
/// gave, in the order of [`AreaPart::ALL`]; `None` is a number without a formula, or whose formula never
/// succeeded. A [`VizletSize`] is one whose Synapse is as large as the Vizlet.
#[derive(Clone, Copy)]
pub struct Room<'a> {
    pub vizlet: VizletSize,
    pub area: &'a dyn Fn(VizletSize, [Option<f64>; 4]) -> SynapseArea,
}

impl From<VizletSize> for Room<'_> {
    fn from(vizlet: VizletSize) -> Self {
        Room {
            vizlet,
            area: &|vizlet, _| SynapseArea::whole(vizlet),
        }
    }
}

/// The sizes expressions read.
#[derive(Debug, Clone, Copy)]
struct Sizes {
    vizlet: VizletSize,
    area: SynapseArea,
}

/// `time` and `deltaTime` for one evaluation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clock {
    /// Seconds since the Vizlet started.
    pub time: f64,
    /// Seconds since the previous frame; `0` on the first.
    pub delta_time: f64,
}

impl CompiledSynapse {
    /// A fresh state for `engram_count` Engrams on the Object pins, as before the first
    /// evaluation: every output at its type's default, every slot leaving each Engram its own
    /// value, every `smooth()`, `rising()` and `spin()` on its first frame. This allocates, so make it once.
    pub fn state(&self, engram_count: usize) -> SynapseState {
        self.state_with_copies(&vec![None; engram_count])
    }

    /// As [`CompiledSynapse::state`], for one Engram for each of `engrams`, which says which copy
    /// it is, or `None` for one that is drawn once.
    ///
    /// # Panics
    ///
    /// If there is no such block, or it has fewer copies.
    pub fn state_with_copies(&self, engrams: &[Option<CopyOf>]) -> SynapseState {
        let engram_count = engrams.len();
        let memory = |expression: Option<&CompiledExpr>| {
            expression.map_or_else(|| Memory::new(0, 0, 0), CompiledExpr::memory)
        };
        SynapseState {
            locals: self
                .locals
                .iter()
                .map(|local| match local {
                    Some(local) => {
                        Kept::new(OwnedValue::default_of(local.expression.result_type()))
                    }
                    // WHY: a left-out local is never read; it holds a place only.
                    None => Kept::new(OwnedValue::Number(0.0)),
                })
                .collect(),
            local_memories: self
                .locals
                .iter()
                .map(|local| memory(local.as_ref().map(|local| &local.expression)))
                .collect(),
            outputs: self
                .outputs
                .iter()
                .map(|output| Kept::new(OwnedValue::default_of(output.value_type)))
                .collect(),
            output_memories: self
                .outputs
                .iter()
                .map(|output| memory(output.expression.as_ref()))
                .collect(),
            engram_count,
            slots_per_engram: self.slots.len(),
            slots: (0..engram_count)
                .flat_map(|_| self.slots.iter().map(Slot::kept))
                .collect(),
            slot_memories: (0..engram_count)
                .flat_map(|_| {
                    self.slots.iter().map(|slot| {
                        memory(slot.compiled.as_ref().map(|compiled| &compiled.expression))
                    })
                })
                .collect(),
            copies: engrams
                .iter()
                .map(|copy| copy.map(|copy| self.kept_copy(copy)))
                .collect(),
            area: self.area.each_ref().map(Slot::kept),
            area_memories: (self.area.each_ref())
                .map(|slot| memory(slot.compiled.as_ref().map(|slot| &slot.expression))),
        }
    }

    fn kept_copy(&self, copy: CopyOf) -> KeptCopy {
        let CompiledCopies { count, lines, .. } = &self.copies[copy.block];
        assert!(copy.index < count.total(), "one of the block's copies");
        let memory = |line: &Slot| {
            let expression = line.compiled.as_ref().map(|line| &line.expression);
            expression.map_or_else(|| Memory::new(0, 0, 0), CompiledExpr::memory)
        };
        KeptCopy {
            block: copy.block,
            number: CopyNumber {
                index: copy.index,
                count: *count,
            },
            lines: lines.iter().map(Slot::kept).collect(),
            memories: lines.iter().map(memory).collect(),
        }
    }

    /// Whether the Synapse is evaluated every frame, not only when an input changes (D22): one of
    /// its locals, outputs or slots reads `time` or `deltaTime`, or calls `smooth()`,
    /// `rising()` or `spin()`.
    pub fn ticks(&self) -> bool {
        let locals = self.locals.iter().flatten().map(|local| &local.expression);
        let outputs = self
            .outputs
            .iter()
            .filter_map(|output| output.expression.as_ref());
        let lines = self.copies.iter().flat_map(|copies| &copies.lines);
        let slots = self
            .slots
            .iter()
            .chain(lines)
            .chain(&self.area)
            .filter_map(|slot| slot.compiled.as_ref())
            .map(|compiled| &compiled.expression);
        locals.chain(outputs).chain(slots).any(CompiledExpr::ticks)
    }

    /// Evaluates the locals top to bottom, each seeing the ones above it, with the Synapse's own size and place
    /// between those they may read and those that read them, then every output, every line
    /// of the Multiplier box for each copy, then every slot once for each Engram, and says whether any output's value or slot's result
    /// changed. Allocates nothing, unless a text value grows longer than any before it.
    ///
    /// `engrams` holds, for each Engram on the Object pins in turn, one value per Engram field in
    /// the order the fields were added: `[field 0 of Engram 0, field 1 of Engram 0, ..., field 0
    /// of Engram 1, ...]`.
    ///
    /// A local, output or slot that fails is logged when it starts failing, not again while it
    /// keeps failing. A failed local fails each expression that reads it this time; a failed
    /// output keeps its last good value, and so does a failed slot for that Engram, or else the
    /// Engram keeps its own. A slot whose field the Engram does not have leaves that Engram alone
    /// (D33).
    ///
    /// # Panics
    ///
    /// If `inputs` does not hold one value of the declared type per input, `engrams` does not hold
    /// one value of the declared type per field for each Engram the state was made for, or `state`
    /// was not made by this Synapse's [`CompiledSynapse::state`].
    pub fn evaluate<'a>(
        &self,
        inputs: &[Value<'_>],
        engrams: &[EngramValue<'_>],
        clock: Clock,
        room: impl Into<Room<'a>>,
        state: &mut SynapseState,
    ) -> bool {
        let room = room.into();
        assert_eq!(
            inputs.len(),
            self.input_count,
            "one value per declared input"
        );
        assert!(
            state.locals.len() == self.locals.len()
                && state.outputs.len() == self.outputs.len()
                && state.slots_per_engram == self.slots.len(),
            "the state was made by this Synapse's `state()`"
        );
        assert_eq!(
            engrams.len(),
            state.engram_count * self.engram_field_count,
            "one value per Engram field for each Engram"
        );
        let mut size = Sizes {
            vizlet: room.vizlet,
            area: SynapseArea::whole(room.vizlet),
        };
        self.evaluate_locals(false, inputs, clock, size, state);
        let area_changed = self.evaluate_area(inputs, clock, size, state);
        size.area = (room.area)(room.vizlet, state.area_numbers());
        self.evaluate_locals(true, inputs, clock, size, state);
        let outputs_changed = self.evaluate_outputs(inputs, clock, size, state);
        // WHY: the slots read `Pressed`, which is a line of the box.
        let copies_changed = self.evaluate_copies(inputs, engrams, clock, size, state);
        let slots_changed = self.evaluate_slots(inputs, engrams, clock, size, state);
        outputs_changed || slots_changed || copies_changed || area_changed
    }

    /// The formulas of the Synapse's own size and place.
    fn evaluate_area(
        &self,
        inputs: &[Value<'_>],
        clock: Clock,
        size: Sizes,
        state: &mut SynapseState,
    ) -> bool {
        let frame = frame(inputs, &state.locals, clock, size);
        let kept = state.area.iter_mut().zip(&mut state.area_memories);
        let mut changed = false;
        for (slot, (kept, memory)) in self.area.iter().zip(kept) {
            changed |= slot.run(None, &frame, kept, memory);
        }
        changed
    }

    /// Every line of the Multiplier box, top to bottom, for each Engram that is a copy.
    fn evaluate_copies(
        &self,
        inputs: &[Value<'_>],
        engrams: &[EngramValue<'_>],
        clock: Clock,
        size: Sizes,
        state: &mut SynapseState,
    ) -> bool {
        let SynapseState { locals, copies, .. } = state;
        let field_count = self.engram_field_count;
        let mut changed = false;
        for (engram, copy) in copies.iter_mut().enumerate() {
            let Some(copy) = copy else { continue };
            let lines = &self.copies[copy.block].lines;
            for (at, (line, memory)) in lines.iter().zip(&mut copy.memories).enumerate() {
                let (above, from_here) = copy.lines.split_at_mut(at);
                let frame = Frame {
                    engram: &engrams[engram * field_count..(engram + 1) * field_count],
                    copy: Some(CopyFrame {
                        number: copy.number,
                        lines: above,
                    }),
                    ..frame(inputs, locals, clock, size)
                };
                changed |= line.run(Some(engram), &frame, &mut from_here[0], memory);
            }
        }
        changed
    }

    /// The locals that are worked out before the Synapse's own size and place, or those that are `after` them.
    fn evaluate_locals(
        &self,
        after: bool,
        inputs: &[Value<'_>],
        clock: Clock,
        size: Sizes,
        state: &mut SynapseState,
    ) {
        let memories = state.local_memories.iter_mut();
        for (index, (local, memory)) in self.locals.iter().zip(memories).enumerate() {
            let Some(local) = local.as_ref().filter(|local| local.after_area == after) else {
                continue;
            };
            let (above, from_here) = state.locals.split_at_mut(index);
            let result = local
                .expression
                .evaluate(&frame(inputs, above, clock, size), memory)
                .map_err(failure);
            let kept = &mut from_here[0];
            match result {
                Ok(value) => {
                    kept.value.store(value);
                    kept.failure = None;
                }
                Err(error) => {
                    if kept.failure.is_none() {
                        warn!(local = %local.name, %error, "a Synapse Variable failed");
                    }
                    kept.failure = Some(error);
                }
            }
        }
    }

    fn evaluate_outputs(
        &self,
        inputs: &[Value<'_>],
        clock: Clock,
        size: Sizes,
        state: &mut SynapseState,
    ) -> bool {
        let SynapseState {
            locals,
            outputs,
            output_memories,
            ..
        } = state;
        let frame = frame(inputs, locals, clock, size);
        let mut changed = false;
        let parts = self.outputs.iter().zip(outputs).zip(output_memories);
        for (index, ((output, kept), memory)) in parts.enumerate() {
            let Some(expression) = &output.expression else {
                continue;
            };
            match expression.evaluate(&frame, memory).map_err(failure) {
                Ok(value) => {
                    changed |= kept.value.store(value);
                    kept.failure = None;
                }
                Err(error) => {
                    if kept.failure.is_none() {
                        warn!(
                            output = index,
                            %error,
                            "a Synapse output failed; it keeps its last good value"
                        );
                    }
                    kept.failure = Some(error);
                }
            }
        }
        changed
    }

    fn evaluate_slots(
        &self,
        inputs: &[Value<'_>],
        engrams: &[EngramValue<'_>],
        clock: Clock,
        size: Sizes,
        state: &mut SynapseState,
    ) -> bool {
        let SynapseState {
            locals,
            slots,
            slot_memories,
            engram_count,
            copies,
            ..
        } = state;
        let field_count = self.engram_field_count;
        let slot_count = self.slots.len();
        let mut changed = false;
        for engram in 0..*engram_count {
            let pressed = copies[engram].as_ref().and_then(|copy| {
                let line = self.copies[copy.block].pressed?;
                Some(&copy.lines[line])
            });
            let frame = Frame {
                engram: &engrams[engram * field_count..(engram + 1) * field_count],
                pressed,
                ..frame(inputs, locals, clock, size)
            };
            let this_engram = engram * slot_count..(engram + 1) * slot_count;
            let kept = slots[this_engram.clone()].iter_mut();
            let memories = slot_memories[this_engram].iter_mut();
            for ((slot, kept), memory) in self.slots.iter().zip(kept).zip(memories) {
                changed |= slot.run(Some(engram), &frame, kept, memory);
            }
        }
        changed
    }
}

impl Slot {
    /// How the slot starts for each Engram: leaving it its own value.
    fn kept(&self) -> KeptSlot {
        match &self.compiled {
            Some(compiled) => KeptSlot::new(compiled.expression.result_type()),
            // WHY: a left-out slot never stores a value; its type is never looked at.
            None => KeptSlot::new(ValueType::Number),
        }
    }

    /// Runs the slot for the Engram at `engram`, whose fields `frame` holds, or once if it is for none, and
    /// says whether its result changed.
    fn run(
        &self,
        engram: Option<usize>,
        frame: &Frame<'_>,
        kept: &mut KeptSlot,
        memory: &mut Memory,
    ) -> bool {
        let Some(compiled) = &self.compiled else {
            return false;
        };
        // WHY: a slot driving a setting reaches only the Engrams whose shape has that setting;
        // the others ignore it (D33).
        let missing = |field: usize| frame.engram[field] == EngramValue::Missing;
        if compiled.field.is_some_and(missing) {
            return kept.keep_engram_value();
        }
        let given = compiled.expression.evaluate(frame, memory);
        let given = given.and_then(|value| match (&compiled.options, value) {
            (Some(options), Value::Text(text)) if !options.iter().any(|option| option == text) => {
                Err(Halt::Failed(EvalError::NotAnOption))
            }
            _ => Ok(value),
        });
        match given {
            Ok(value) => kept.store(value),
            // WHY: what it reads is not there for this Engram, which is no failure (D33).
            Err(Halt::KeepEngramValue) => kept.keep_engram_value(),
            Err(Halt::Failed(error)) => {
                if kept.failure.is_none() {
                    warn!(
                        slot = %self.name,
                        engram,
                        %error,
                        "a Synapse slot failed; it keeps its last good value"
                    );
                }
                kept.failure = Some(error);
                false
            }
        }
    }
}

/// Why a local or an output failed. Only a slot reads `engram`, so nothing else stops them.
fn failure(halt: Halt) -> EvalError {
    match halt {
        Halt::Failed(error) => error,
        Halt::KeepEngramValue => unreachable!("only a slot reads `engram`"),
    }
}

fn frame<'a>(inputs: &'a [Value<'a>], locals: &'a [Kept], clock: Clock, size: Sizes) -> Frame<'a> {
    Frame {
        inputs,
        locals,
        engram: &[],
        width: size.vizlet.width,
        height: size.vizlet.height,
        area: size.area,
        time: clock.time,
        delta_time: clock.delta_time,
        sweep_parameter: None,
        copy: None,
        pressed: None,
    }
}

/// What a [`CompiledSynapse`] keeps between evaluations: its outputs' values, its locals, its
/// slots' results for each Engram and what its `smooth()`, `rising()` and `spin()` calls remember. Owned by
/// the caller, made once by [`CompiledSynapse::state`].
#[derive(Debug, Clone)]
pub struct SynapseState {
    locals: Vec<Kept>,
    local_memories: Vec<Memory>,
    outputs: Vec<Kept>,
    output_memories: Vec<Memory>,
    engram_count: usize,
    slots_per_engram: usize,
    /// Engram 0's slots in order, then Engram 1's, and so on.
    slots: Vec<KeptSlot>,
    /// Laid out as `slots`: each Engram's slots remember separately (D41).
    slot_memories: Vec<Memory>,
    /// For each Engram, which copy it is and what the lines of the Multiplier box gave it.
    copies: Vec<Option<KeptCopy>>,
    area: [KeptSlot; 4],
    area_memories: [Memory; 4],
}

/// What is kept for one copy of an Engram.
#[derive(Debug, Clone)]
struct KeptCopy {
    block: usize,
    number: CopyNumber,
    lines: Vec<KeptSlot>,
    memories: Vec<Memory>,
}

impl SynapseState {
    /// The output at `index`, in the order outputs were added: its latest value, its last good
    /// value while it fails, or its type's default if it has never succeeded.
    ///
    /// # Panics
    ///
    /// If there is no output at `index`.
    pub fn output(&self, index: usize) -> Value<'_> {
        self.outputs[index].value.as_value()
    }

    /// Why the output at `index` failed its latest evaluation, if it did. An output that did not
    /// compile never runs, so it has no failure here: its error came from
    /// [`SynapseBuilder::add_output`].
    ///
    /// # Panics
    ///
    /// If there is no output at `index`.
    pub fn output_failure(&self, index: usize) -> Option<EvalError> {
        self.outputs[index].failure
    }

    /// Why the local at `index`, in the order locals were added, failed its latest evaluation, if
    /// it did. A local that was left out never runs, so it has no failure here.
    ///
    /// # Panics
    ///
    /// If there is no local at `index`.
    pub fn local_failure(&self, index: usize) -> Option<EvalError> {
        self.locals[index].failure
    }

    /// The local at `index`, in the order locals were added, as its latest evaluation gave it, or why
    /// that failed. One that was left out never runs, and gives nothing worth reading.
    ///
    /// # Panics
    ///
    /// If there is no local at `index`.
    pub fn local(&self, index: usize) -> Result<Value<'_>, EvalError> {
        let kept = &self.locals[index];
        match kept.failure {
            Some(failure) => Err(failure),
            None => Ok(kept.value.as_value()),
        }
    }

    /// The slot at `slot`, in the order slots were added, for the Engram at `engram`: its latest
    /// value, its last good value while it fails, or `None` where the Engram keeps its own value,
    /// as a blank slot leaves it. That is until the slot first succeeds for that Engram, while it
    /// reads a gradient colour, when the Engram has no field the slot drives, and always for a
    /// slot that was left out.
    ///
    /// # Panics
    ///
    /// If there is no such Engram or slot.
    pub fn slot(&self, engram: usize, slot: usize) -> Option<Value<'_>> {
        self.kept_slot(engram, slot).result()
    }

    /// The line at `line` of its block, for the Engram at `engram`, which is a copy: as
    /// [`SynapseState::slot`], with `None` where the line gives nothing.
    ///
    /// # Panics
    ///
    /// If there is no such Engram or line, or the Engram is not a copy.
    pub fn copy_line(&self, engram: usize, line: usize) -> Option<Value<'_>> {
        self.kept_copy(engram).lines[line].result()
    }

    /// Why the line at `line` failed its latest evaluation for the Engram at `engram`, if it did.
    ///
    /// # Panics
    ///
    /// As [`SynapseState::copy_line`].
    pub fn copy_line_failure(&self, engram: usize, line: usize) -> Option<EvalError> {
        self.kept_copy(engram).lines[line].failure
    }

    fn kept_copy(&self, engram: usize) -> &KeptCopy {
        self.copies[engram].as_ref().expect("the Engram is a copy")
    }

    /// What the formulas of the Synapse's own size and place gave, in the order of [`AreaPart::ALL`]: the
    /// latest number, the last good one while it fails, or `None` without a formula or until it succeeds.
    pub fn area_numbers(&self) -> [Option<f64>; 4] {
        self.area.each_ref().map(|kept| match kept.result() {
            Some(Value::Number(number)) => Some(number),
            _ => None,
        })
    }

    /// Why the formula of `part` failed its latest evaluation, if it did.
    pub fn area_failure(&self, part: AreaPart) -> Option<EvalError> {
        self.area[part as usize].failure
    }

    /// Why the slot at `slot` failed its latest evaluation for the Engram at `engram`, if it did:
    /// for the app's Problems panel. Reading a gradient colour is not a failure.
    ///
    /// # Panics
    ///
    /// If there is no such Engram or slot.
    pub fn slot_failure(&self, engram: usize, slot: usize) -> Option<EvalError> {
        self.kept_slot(engram, slot).failure
    }

    fn kept_slot(&self, engram: usize, slot: usize) -> &KeptSlot {
        assert!(
            engram < self.engram_count && slot < self.slots_per_engram,
            "no slot {slot} for Engram {engram}"
        );
        &self.slots[engram * self.slots_per_engram + slot]
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::Once;

    use tracing::span;

    use super::*;
    use crate::color::Color;
    use crate::error::CompileErrorKind;
    use crate::error::SlotError;
    use ValueType::{Boolean, Number, Text};

    const STILL: Clock = Clock {
        time: 0.0,
        delta_time: 0.0,
    };

    const SIZE: VizletSize = VizletSize {
        width: 300.0,
        height: 200.0,
    };

    /// The inputs `a`, `b` and `fire`, in that order.
    fn builder() -> SynapseBuilder {
        let mut synapse = SynapseBuilder::new();
        synapse.add_input("a", Number).unwrap();
        synapse.add_input("b", Number).unwrap();
        synapse.add_input("fire", Boolean).unwrap();
        synapse
    }

    fn inputs(a: f64, b: f64, fire: bool) -> [Value<'static>; 3] {
        [Value::Number(a), Value::Number(b), Value::Boolean(fire)]
    }

    #[test]
    fn locals_run_top_to_bottom_before_the_outputs() {
        let mut synapse = builder();
        synapse.add_local("sum", "a + b").unwrap();
        synapse.add_local("twice", "sum * 2").unwrap();
        synapse.add_output("twice + sum", Number).unwrap();
        synapse.add_output("twice > 5", Boolean).unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(0);

        assert!(synapse.evaluate(&inputs(1.0, 2.0, false), &[], STILL, SIZE, &mut state));

        assert_eq!(state.output(0), Value::Number(9.0));
        assert_eq!(state.output(1), Value::Boolean(true));
    }

    #[test]
    fn locals_and_slots_read_the_vizlets_size_and_nothing_ticks_for_it() {
        let mut synapse = builder();
        synapse
            .add_field(FieldOwner::Engram, "Rotation", Number)
            .unwrap();
        synapse
            .add_local("wide", "VizletWidth > VizletHeight")
            .unwrap();
        synapse.add_slot("Rotation", "wide ? 90 : 0").unwrap();
        let synapse = synapse.build();
        assert!(!synapse.ticks());
        let mut state = synapse.state(1);
        let rotation = [EngramValue::Value(Value::Number(0.0))];
        let tall = VizletSize {
            width: 100.0,
            ..SIZE
        };

        for (size, turned) in [(SIZE, 90.0), (tall, 0.0)] {
            let inputs = inputs(0.0, 0.0, false);
            assert!(synapse.evaluate(&inputs, &rotation, STILL, size, &mut state));
            assert_eq!(state.slot(0, 0), Some(Value::Number(turned)));
        }
    }

    const STYLES: [&str; 3] = ["Solid", "Dashed", "Dotted"];

    /// `builder()`'s inputs, then the text input `said`, and the setting `OutlineStyle`.
    fn styled() -> SynapseBuilder {
        let mut synapse = builder();
        synapse.add_input("said", Text).unwrap();
        synapse
            .add_list_field(FieldOwner::Engram, "OutlineStyle", &STYLES)
            .unwrap();
        synapse
    }

    fn styled_inputs(fire: bool, said: &str) -> [Value<'_>; 4] {
        let [a, b, fire] = inputs(0.0, 0.0, fire);
        [a, b, fire, Value::Text(said)]
    }

    #[test]
    fn a_slot_of_a_setting_picked_from_a_list_names_its_options_bare() {
        let mut synapse = styled();
        synapse
            .add_slot("OutlineStyle", "fire ? Dashed : Solid")
            .unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(1);
        let own = [EngramValue::Value(Value::Text("Dotted"))];

        for (fire, style) in [(true, "Dashed"), (false, "Solid")] {
            synapse.evaluate(&styled_inputs(fire, ""), &own, STILL, SIZE, &mut state);
            assert_eq!(state.slot(0, 0), Some(Value::Text(style)));
        }
    }

    #[test]
    fn a_mistyped_option_says_which_there_are() {
        let mut synapse = styled();
        let error = synapse
            .add_slot("OutlineStyle", "fire ? Dashd : Solid")
            .unwrap_err();
        let SlotError::Compile(error) = error else {
            panic!("{error:?}")
        };
        assert_eq!(
            error.to_string(),
            "`Dashd` is not an option of OutlineStyle; write Solid, Dashed or Dotted"
        );
        assert_eq!(error.span(), crate::Span::new(7, 12));
    }

    #[test]
    fn an_option_is_a_name_only_in_its_own_slot_and_an_input_comes_first() {
        let mut synapse = builder();
        synapse.add_input("Solid", Text).unwrap();
        synapse
            .add_list_field(FieldOwner::Engram, "OutlineStyle", &STYLES)
            .unwrap();
        synapse.add_field(FieldOwner::Engram, "Text", Text).unwrap();
        let LocalError::Compile(error) = synapse.add_local("style", "Dashed").unwrap_err() else {
            panic!("a Variable is no list's")
        };
        assert_eq!(
            error.kind(),
            &CompileErrorKind::UnknownName("Dashed".to_owned())
        );
        assert!(
            synapse.add_slot("Text", "Dashed").is_err(),
            "nor a text row's"
        );
        synapse.add_slot("OutlineStyle", "Solid").unwrap();
        synapse
            .add_slot(
                "Text",
                "engram.OutlineStyle == \"Dotted\" ? \"dots\" : \"\"",
            )
            .unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(1);
        let own = [
            EngramValue::Value(Value::Text("Dotted")),
            EngramValue::Value(Value::Text("")),
        ];

        let [a, b, fire] = inputs(0.0, 0.0, false);
        synapse.evaluate(
            &[a, b, fire, Value::Text("Dashed")],
            &own,
            STILL,
            SIZE,
            &mut state,
        );

        // WHY: the refused slot keeps its place, first.
        assert_eq!(state.slot(0, 1), Some(Value::Text("Dashed")), "the input");
        assert_eq!(state.slot(0, 2), Some(Value::Text("dots")), "read as text");
    }

    #[test]
    fn a_text_that_is_no_option_fails_and_the_last_good_one_stays() {
        let mut synapse = styled();
        synapse.add_slot("OutlineStyle", "said").unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(1);
        let own = [EngramValue::Value(Value::Text("Solid"))];

        synapse.evaluate(
            &styled_inputs(false, "Dotted"),
            &own,
            STILL,
            SIZE,
            &mut state,
        );
        assert_eq!(state.slot(0, 0), Some(Value::Text("Dotted")));
        synapse.evaluate(&styled_inputs(false, "Wavy"), &own, STILL, SIZE, &mut state);

        assert_eq!(state.slot(0, 0), Some(Value::Text("Dotted")));
        assert_eq!(state.slot_failure(0, 0), Some(EvalError::NotAnOption));
    }

    #[test]
    fn a_local_naming_a_later_local_is_left_out() {
        let mut synapse = builder();
        let early = synapse.add_local("early", "later + 1").unwrap_err();
        let LocalError::Compile(error) = early else {
            panic!("{early:?}")
        };
        assert_eq!(
            error.kind(),
            &CompileErrorKind::UnknownName("later".to_owned())
        );
        synapse.add_local("later", "a").unwrap();
        synapse.add_output("later", Number).unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(0);

        synapse.evaluate(&inputs(3.0, 0.0, false), &[], STILL, SIZE, &mut state);

        assert_eq!(
            state.output(0),
            Value::Number(3.0),
            "the later local keeps its place"
        );
        assert_eq!(state.local_failure(0), None);
    }

    #[test]
    fn a_refused_name_keeps_its_place() {
        let mut synapse = SynapseBuilder::new();
        assert!(synapse.add_input("width", Number).is_err());
        synapse.add_input("b", Number).unwrap();
        assert!(matches!(
            synapse.add_local("b", "1"),
            Err(LocalError::Name(NameError::Duplicate(_)))
        ));
        synapse.add_local("c", "b * 10").unwrap();
        assert!(synapse.add_output("b +", Number).is_err());
        synapse.add_output("c", Number).unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(0);

        synapse.evaluate(
            &[Value::Number(1.0), Value::Number(2.0)],
            &[],
            STILL,
            SIZE,
            &mut state,
        );

        assert_eq!(
            state.output(0),
            Value::Number(0.0),
            "never compiled: its default"
        );
        assert_eq!(state.output(1), Value::Number(20.0));
    }

    #[test]
    fn a_failed_local_fails_what_reads_it_and_nothing_else() {
        let mut synapse = builder();
        synapse.add_local("ratio", "a / b").unwrap();
        synapse.add_local("doubled", "ratio * 2").unwrap();
        synapse.add_output("doubled", Number).unwrap();
        synapse.add_output("fire ? ratio : a", Number).unwrap();
        synapse.add_output("a + 1", Number).unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(0);

        synapse.evaluate(&inputs(4.0, 2.0, false), &[], STILL, SIZE, &mut state);
        synapse.evaluate(&inputs(5.0, 0.0, false), &[], STILL, SIZE, &mut state);

        assert_eq!(state.local_failure(0), Some(EvalError::DivisionByZero));
        assert_eq!(state.local_failure(1), Some(EvalError::LocalFailed));
        assert_eq!(state.local(0), Err(EvalError::DivisionByZero));
        assert_eq!(state.output_failure(0), Some(EvalError::LocalFailed));
        assert_eq!(state.output(0), Value::Number(4.0), "its last good value");
        assert_eq!(state.output_failure(1), None, "it did not read `ratio`");
        assert_eq!(state.output(1), Value::Number(5.0));
        assert_eq!(state.output(2), Value::Number(6.0));
    }

    #[test]
    fn a_failed_output_keeps_its_last_good_value_or_its_default() {
        let mut synapse = builder();
        synapse.add_output("a / b", Number).unwrap();
        synapse
            .add_output("b != 0 ? #FF0000 : rgba(a / b, 0, 0, 1)", ValueType::Color)
            .unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(0);
        let red = Value::Color(Color::from_hex("FF0000").unwrap());
        let white = Value::Color(Color::from_hex("FFFFFF").unwrap());

        assert!(!synapse.evaluate(&inputs(1.0, 0.0, false), &[], STILL, SIZE, &mut state));
        assert_eq!(state.output(0), Value::Number(0.0));
        assert_eq!(state.output(1), white);
        assert_eq!(state.output_failure(1), Some(EvalError::DivisionByZero));

        assert!(synapse.evaluate(&inputs(1.0, 4.0, false), &[], STILL, SIZE, &mut state));
        assert!(!synapse.evaluate(&inputs(1.0, 0.0, false), &[], STILL, SIZE, &mut state));
        assert_eq!(state.output(0), Value::Number(0.25));
        assert_eq!(state.output(1), red);

        synapse.evaluate(&inputs(1.0, 2.0, false), &[], STILL, SIZE, &mut state);
        assert_eq!(state.output(0), Value::Number(0.5));
        assert_eq!(state.output_failure(0), None);
    }

    #[test]
    fn reports_whether_an_output_changed() {
        let mut synapse = builder();
        synapse.add_output("a > 0", Boolean).unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(0);

        assert!(synapse.evaluate(&inputs(1.0, 0.0, false), &[], STILL, SIZE, &mut state));
        assert!(!synapse.evaluate(&inputs(2.0, 0.0, false), &[], STILL, SIZE, &mut state));
        assert!(synapse.evaluate(&inputs(-1.0, 0.0, false), &[], STILL, SIZE, &mut state));
    }

    #[test]
    fn text_is_kept_after_the_input_it_came_from() {
        let mut synapse = SynapseBuilder::new();
        synapse.add_input("chat", Text).unwrap();
        synapse.add_local("line", "chat").unwrap();
        synapse
            .add_output("line == \"\" ? \"(quiet)\" : line", Text)
            .unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(0);
        assert_eq!(state.output(0), Value::Text(""));

        let message = String::from("o7");
        synapse.evaluate(&[Value::Text(&message)], &[], STILL, SIZE, &mut state);
        drop(message);

        assert_eq!(state.output(0), Value::Text("o7"));
    }

    #[test]
    fn a_text_output_that_never_succeeded_is_empty_then_keeps_its_last_good_text() {
        let mut synapse = builder();
        synapse
            .add_output("\"Speed: \" + format(a / b, 1)", Text)
            .unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(0);

        synapse.evaluate(&inputs(1.0, 0.0, false), &[], STILL, SIZE, &mut state);
        assert_eq!(state.output(0), Value::Text(""));
        assert_eq!(state.output_failure(0), Some(EvalError::DivisionByZero));

        synapse.evaluate(&inputs(1.0, 4.0, false), &[], STILL, SIZE, &mut state);
        synapse.evaluate(&inputs(1.0, 0.0, false), &[], STILL, SIZE, &mut state);
        assert_eq!(state.output(0), Value::Text("Speed: 0.3"));
    }

    #[test]
    fn a_text_local_built_with_plus_is_read_by_what_comes_after_it() {
        let mut synapse = SynapseBuilder::new();
        synapse.add_input("author", Text).unwrap();
        synapse.add_input("message", Text).unwrap();
        synapse
            .add_local("line", "author + \": \" + message")
            .unwrap();
        synapse.add_output("line + \"!\"", Text).unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(0);

        let texts = [Value::Text("NightOwl"), Value::Text("o7")];
        synapse.evaluate(&texts, &[], STILL, SIZE, &mut state);

        assert_eq!(state.output(0), Value::Text("NightOwl: o7!"));
    }

    #[test]
    fn smooth_and_rising_remember_across_evaluations() {
        let mut synapse = builder();
        synapse.add_local("pressed", "rising(fire)").unwrap();
        synapse.add_output("pressed", Boolean).unwrap();
        synapse.add_output("smooth(a, 10)", Number).unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(0);
        let tick = Clock {
            time: 0.1,
            delta_time: 0.1,
        };

        synapse.evaluate(&inputs(0.0, 0.0, false), &[], STILL, SIZE, &mut state);
        synapse.evaluate(&inputs(1.0, 0.0, true), &[], tick, SIZE, &mut state);

        assert_eq!(state.output(0), Value::Boolean(true));
        let Value::Number(smoothed) = state.output(1) else {
            panic!("{:?}", state.output(1))
        };
        assert!((smoothed - (1.0 - (-0.1_f64).exp())).abs() < 1e-12);
    }

    #[test]
    fn ticks_when_any_part_ticks() {
        let ticks = |local: &str, output: &str| {
            let mut synapse = builder();
            synapse.add_local("l", local).unwrap();
            synapse.add_output(output, Number).unwrap();
            synapse.build().ticks()
        };
        assert!(!ticks("a", "l + b"));
        assert!(ticks("sin(time)", "a"));
        assert!(ticks("a", "fire ? 0 : smooth(a, 2)"));
        assert!(ticks("rising(fire) ? 1 : 0", "l"));
    }

    const RED: Color = Color {
        r: 0xFF,
        g: 0,
        b: 0,
        a: 0xFF,
    };

    /// The inputs `a`, `b` and `fire`, the local `half`, and the Engram fields `X`, `Width` and
    /// `Colour`, in that order.
    fn with_engram_fields() -> SynapseBuilder {
        let mut synapse = builder();
        synapse.add_local("half", "a / 2").unwrap();
        synapse.add_field(FieldOwner::Engram, "X", Number).unwrap();
        synapse
            .add_field(FieldOwner::Engram, "Width", Number)
            .unwrap();
        synapse
            .add_field(FieldOwner::Engram, "Colour", ValueType::Color)
            .unwrap();
        synapse
    }

    /// An Engram's `X`, `Width` (`None` for a shape without one) and solid `Colour`.
    fn engram(x: f64, width: Option<f64>, colour: Color) -> [EngramValue<'static>; 3] {
        [
            EngramValue::Value(Value::Number(x)),
            width.map_or(EngramValue::Missing, |width| {
                EngramValue::Value(Value::Number(width))
            }),
            EngramValue::Value(Value::Color(colour)),
        ]
    }

    #[test]
    fn a_slot_runs_once_for_each_engram_after_the_outputs() {
        let mut synapse = with_engram_fields();
        synapse.add_output("half + 1", Number).unwrap();
        synapse.add_slot("X", "engram.X + half + b").unwrap();
        synapse.add_slot("Width", "engram.Width * 2").unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(2);
        let engrams = [engram(1.0, Some(10.0), RED), engram(5.0, Some(20.0), RED)].concat();

        assert!(synapse.evaluate(&inputs(4.0, 0.5, false), &engrams, STILL, SIZE, &mut state));

        assert_eq!(state.output(0), Value::Number(3.0));
        assert_eq!(state.slot(0, 0), Some(Value::Number(3.5)));
        assert_eq!(state.slot(1, 0), Some(Value::Number(7.5)));
        assert_eq!(state.slot(0, 1), Some(Value::Number(20.0)));
        assert_eq!(state.slot(1, 1), Some(Value::Number(40.0)));
        assert!(
            !synapse.evaluate(&inputs(4.0, 0.5, false), &engrams, STILL, SIZE, &mut state),
            "nothing changed"
        );
    }

    #[test]
    fn each_engram_has_its_own_smooth_and_rising_memory() {
        let mut synapse = with_engram_fields();
        synapse.add_slot("X", "smooth(engram.X, 10)").unwrap();
        synapse
            .add_slot("Width", "rising(engram.Width > 0) ? 1 : 0")
            .unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(2);
        let tick = Clock {
            time: 0.1,
            delta_time: 0.1,
        };
        let first = [engram(0.0, Some(0.0), RED), engram(0.0, Some(0.0), RED)].concat();
        let second = [engram(1.0, Some(1.0), RED), engram(1.0, Some(1.0), RED)].concat();

        synapse.evaluate(&inputs(0.0, 0.0, false), &first, STILL, SIZE, &mut state);
        synapse.evaluate(&inputs(0.0, 0.0, false), &second, tick, SIZE, &mut state);

        let once = 1.0 - (-0.1_f64).exp();
        for engram in 0..2 {
            let Some(Value::Number(x)) = state.slot(engram, 0) else {
                panic!("{:?}", state.slot(engram, 0))
            };
            assert!(
                (x - once).abs() < 1e-12,
                "Engram {engram} moved once, not twice: {x}"
            );
            assert_eq!(state.slot(engram, 1), Some(Value::Number(1.0)), "fired");
        }
    }

    #[test]
    fn each_engram_and_each_copy_turns_by_itself() {
        let tick = Clock {
            time: 0.5,
            delta_time: 0.5,
        };
        let mut synapse = with_engram_fields();
        synapse.add_slot("X", "spin(engram.X, 180)").unwrap();
        let synapse = synapse.build();
        assert!(synapse.ticks());
        let mut state = synapse.state(2);
        let engrams = [engram(1.0, None, RED), engram(-0.5, None, RED)].concat();
        for clock in [STILL, tick, tick] {
            synapse.evaluate(&inputs(0.0, 0.0, false), &engrams, clock, SIZE, &mut state);
        }
        assert_eq!(state.slot(0, 0), Some(Value::Number(180.0)));
        assert_eq!(state.slot(1, 0), Some(Value::Number(-90.0)));

        let count = CopyCount::new(3, 1).unwrap();
        let line = "spin(deadzone(a, 0.05) * copy, 180)";
        let synapse = copied(count, &[(CopyTarget::Number("OffsetX"), line)]);
        let mut state = synapse.state_with_copies(&all_copies(count));
        let engrams = [EngramValue::Missing; 3];
        for clock in [STILL, tick, tick] {
            synapse.evaluate(&inputs(1.0, 0.0, false), &engrams, clock, SIZE, &mut state);
        }
        assert_eq!(numbers_of(&state, 3, 0), [180.0, 360.0, 540.0]);
    }

    #[test]
    fn a_slot_driving_a_setting_leaves_an_engram_without_it_alone() {
        let mut synapse = with_engram_fields();
        synapse.add_slot("Width", "a * 100").unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(2);
        let engrams = [engram(0.0, Some(10.0), RED), engram(0.0, None, RED)].concat();

        synapse.evaluate(&inputs(0.5, 0.0, false), &engrams, STILL, SIZE, &mut state);

        assert_eq!(state.slot(0, 0), Some(Value::Number(50.0)));
        assert_eq!(state.slot(1, 0), None);
        assert_eq!(state.slot_failure(1, 0), None, "not a failure");
    }

    #[test]
    fn reading_a_setting_the_engram_lacks_fails_that_slot_for_that_engram_only() {
        let mut synapse = with_engram_fields();
        synapse.add_slot("X", "fire ? engram.Width : a").unwrap();
        synapse.add_slot("Colour", "#FF0000").unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(2);
        let engrams = [engram(0.0, Some(10.0), RED), engram(0.0, None, RED)].concat();

        synapse.evaluate(&inputs(3.0, 0.0, false), &engrams, STILL, SIZE, &mut state);
        synapse.evaluate(&inputs(3.0, 0.0, true), &engrams, STILL, SIZE, &mut state);

        assert_eq!(state.slot(0, 0), Some(Value::Number(10.0)));
        assert_eq!(state.slot_failure(0, 0), None);
        assert_eq!(
            state.slot(1, 0),
            Some(Value::Number(3.0)),
            "its last good value"
        );
        assert_eq!(
            state.slot_failure(1, 0),
            Some(EvalError::MissingEngramSetting)
        );
        assert_eq!(state.slot(1, 1), Some(Value::Color(RED)), "other slots run");

        let mut fresh = synapse.state(2);
        synapse.evaluate(&inputs(3.0, 0.0, true), &engrams, STILL, SIZE, &mut fresh);
        assert_eq!(fresh.slot(1, 0), None, "never succeeded: its own value");
        assert_eq!(
            fresh.slot_failure(1, 0),
            Some(EvalError::MissingEngramSetting)
        );
    }

    #[test]
    fn a_slot_that_is_left_out_keeps_its_place() {
        let mut synapse = with_engram_fields();
        assert_eq!(
            synapse.add_slot("Radius", "1"),
            Err(SlotError::UnknownField("Radius".to_owned()))
        );
        assert!(matches!(
            synapse.add_slot("X", "engram.Radius"),
            Err(SlotError::Compile(_))
        ));
        synapse.add_slot("Width", "a").unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(1);

        synapse.evaluate(
            &inputs(2.0, 0.0, false),
            &engram(0.0, Some(1.0), RED),
            STILL,
            SIZE,
            &mut state,
        );

        assert_eq!(state.slot(0, 0), None);
        assert_eq!(state.slot(0, 1), None);
        assert_eq!(state.slot(0, 2), Some(Value::Number(2.0)));
    }

    #[test]
    fn a_refused_engram_field_keeps_its_place() {
        let mut synapse = builder();
        synapse.add_field(FieldOwner::Engram, "X", Number).unwrap();
        assert!(synapse.add_field(FieldOwner::Engram, "X", Number).is_err());
        synapse
            .add_field(FieldOwner::Engram, "Width", Number)
            .unwrap();
        synapse.add_slot("Width", "engram.Width + 1").unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(1);
        let fields = [1.0, 2.0, 3.0].map(|n| EngramValue::Value(Value::Number(n)));

        synapse.evaluate(&inputs(0.0, 0.0, false), &fields, STILL, SIZE, &mut state);

        assert_eq!(state.slot(0, 0), Some(Value::Number(4.0)));
    }

    #[test]
    fn a_slot_makes_the_synapse_tick() {
        let mut synapse = with_engram_fields();
        synapse.add_slot("X", "a").unwrap();
        assert!(!synapse.build().ticks());
        let mut synapse = with_engram_fields();
        synapse.add_slot("X", "sin(time)").unwrap();
        assert!(synapse.build().ticks());
    }

    #[test]
    fn a_slot_failure_is_logged_when_it_starts_for_each_engram() {
        let mut synapse = with_engram_fields();
        synapse.add_slot("X", "engram.Width / b").unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(2);
        let engrams = [engram(0.0, Some(1.0), RED), engram(0.0, None, RED)].concat();
        let warnings = count_warnings(|| {
            for b in [0.0, 0.0, 1.0] {
                synapse.evaluate(&inputs(0.0, b, false), &engrams, STILL, SIZE, &mut state);
            }
        });

        // Engram 0 starts failing once (division by zero); Engram 1 once, for its missing Width.
        assert_eq!(warnings, 2);
    }

    #[test]
    fn a_failure_is_logged_when_it_starts_not_every_frame() {
        let mut synapse = builder();
        synapse.add_local("ratio", "a / b").unwrap();
        synapse.add_output("ratio", Number).unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state(0);
        let warnings = count_warnings(|| {
            for b in [0.0, 0.0, 0.0, 1.0, 0.0, 0.0] {
                synapse.evaluate(&inputs(1.0, b, false), &[], STILL, SIZE, &mut state);
            }
        });

        // The local and the output each start failing twice.
        assert_eq!(warnings, 4);
    }

    thread_local! {
        static WARNINGS: Cell<usize> = const { Cell::new(0) };
    }

    /// The warnings logged on this thread while `run` runs.
    fn count_warnings(run: impl FnOnce()) -> usize {
        // WHY: a subscriber set only for one test (`with_default`) races with the other tests
        // running in parallel: a log line first reached on another thread while it is being
        // installed caches "nobody listens" and its warnings are lost. One global subscriber,
        // counting per thread (each test runs on its own), leaves nothing to race.
        static INSTALL: Once = Once::new();
        INSTALL.call_once(|| {
            tracing::subscriber::set_global_default(CountWarnings)
                .expect("no other global subscriber in StarCalc's tests");
        });
        WARNINGS.with(|count| count.set(0));
        run();
        WARNINGS.with(Cell::get)
    }

    /// Counts the warnings logged on each thread, in `WARNINGS`.
    struct CountWarnings;

    impl tracing::Subscriber for CountWarnings {
        fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
            true
        }

        fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
            span::Id::from_u64(1)
        }

        fn record(&self, _: &span::Id, _: &span::Record<'_>) {}

        fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}

        fn event(&self, event: &tracing::Event<'_>) {
            if *event.metadata().level() == tracing::Level::WARN {
                WARNINGS.with(|count| count.set(count.get() + 1));
            }
        }

        fn enter(&self, _: &span::Id) {}

        fn exit(&self, _: &span::Id) {}
    }

    /// `builder()` with an Engram that has a Width, and one block of `count` copies with `lines`.
    fn copied(count: CopyCount, lines: &[(CopyTarget, &str)]) -> CompiledSynapse {
        let mut synapse = builder();
        synapse
            .add_field(FieldOwner::Engram, "Width", Number)
            .unwrap();
        synapse.add_copies(count);
        for (target, source) in lines {
            synapse.add_copy_line(*target, source).unwrap();
        }
        synapse.build()
    }

    fn all_copies(count: CopyCount) -> Vec<Option<CopyOf>> {
        (0..count.total())
            .map(|index| Some(CopyOf { block: 0, index }))
            .collect()
    }

    fn numbers_of(state: &SynapseState, copies: usize, line: usize) -> Vec<f64> {
        (0..copies)
            .map(|copy| match state.copy_line(copy, line) {
                Some(Value::Number(number)) => number,
                other => panic!("{other:?} is no number"),
            })
            .collect()
    }

    #[test]
    fn a_line_of_the_box_runs_once_for_each_copy_and_reads_the_lines_above() {
        let count = CopyCount::new(4, 1).unwrap();
        let synapse = copied(
            count,
            &[
                (CopyTarget::Value("Part"), "copy / copies"),
                (CopyTarget::Field("Width"), "VizletWidth * Part"),
                (CopyTarget::Number("OffsetX"), "engram.Width + Width"),
            ],
        );
        let mut state = synapse.state_with_copies(&all_copies(count));
        let engrams = [EngramValue::Value(Value::Number(10.0)); 4];

        assert!(synapse.evaluate(&inputs(0.0, 0.0, false), &engrams, STILL, SIZE, &mut state));

        assert_eq!(numbers_of(&state, 4, 1), [75.0, 150.0, 225.0, 300.0]);
        assert_eq!(numbers_of(&state, 4, 2), [85.0, 160.0, 235.0, 310.0]);
        assert!(!synapse.evaluate(&inputs(0.0, 0.0, false), &engrams, STILL, SIZE, &mut state));
    }

    #[test]
    fn a_grid_is_spread_evenly_around_the_middle() {
        let count = CopyCount::new(3, 2).unwrap();
        let synapse = copied(
            count,
            &[
                (
                    CopyTarget::Number("OffsetX"),
                    "spread(column, columns, VizletWidth)",
                ),
                (
                    CopyTarget::Number("OffsetY"),
                    "spread(row, rows, VizletHeight)",
                ),
            ],
        );
        let mut state = synapse.state_with_copies(&all_copies(count));
        let engrams = [EngramValue::Missing; 6];
        synapse.evaluate(&inputs(0.0, 0.0, false), &engrams, STILL, SIZE, &mut state);
        assert_eq!(
            numbers_of(&state, 6, 0),
            [-100.0, 0.0, 100.0, -100.0, 0.0, 100.0]
        );
        assert_eq!(
            numbers_of(&state, 6, 1),
            [-50.0, -50.0, -50.0, 50.0, 50.0, 50.0]
        );
    }

    #[test]
    fn each_copy_remembers_on_its_own_and_one_failing_leaves_the_others() {
        let count = CopyCount::new(2, 1).unwrap();
        let synapse = copied(
            count,
            &[
                (CopyTarget::Number("OffsetX"), "smooth(a * copy, 1)"),
                (CopyTarget::Number("OffsetY"), "1 / (copy - b)"),
            ],
        );
        assert!(synapse.ticks());
        let mut state = synapse.state_with_copies(&all_copies(count));
        let engrams = [EngramValue::Missing; 2];
        let clock = Clock {
            time: 0.0,
            delta_time: 0.1,
        };
        synapse.evaluate(&inputs(1.0, 0.0, false), &engrams, clock, SIZE, &mut state);
        synapse.evaluate(&inputs(2.0, 1.0, false), &engrams, clock, SIZE, &mut state);

        let smoothed = numbers_of(&state, 2, 0);
        assert!((smoothed[1] - 2.0 * smoothed[0]).abs() < 1e-9);
        assert!(smoothed[0] > 1.0 && smoothed[0] < 2.0);
        assert_eq!(
            state.copy_line_failure(0, 1),
            Some(EvalError::DivisionByZero)
        );
        assert_eq!(state.copy_line_failure(1, 1), None);
        assert_eq!(numbers_of(&state, 2, 1), [1.0, 1.0], "the last good one");
    }

    #[test]
    fn words_for_copies_work_only_in_the_box() {
        let mut synapse = builder();
        let error = synapse.add_local("part", "copy / 2").unwrap_err();
        assert!(error.to_string().contains("only in the Multiplier box"));
        let error = synapse.add_input("rows", Number).unwrap_err();
        assert_eq!(error, NameError::Reserved("rows".to_owned()));
        assert!(synapse.add_local("even", "spread(1, 2, 100)").is_ok());
    }

    #[test]
    fn a_line_is_refused_when_its_name_is_taken_and_a_later_one_is_not_known_yet() {
        let mut synapse = builder();
        synapse.add_copies(CopyCount::new(2, 1).unwrap());
        let refused = [
            (CopyTarget::Value("a"), "1"),
            (CopyTarget::Value("copy"), "1"),
            (CopyTarget::Field("Width"), "1"),
            (CopyTarget::Number("OffsetX"), "later"),
        ];
        for (target, source) in refused {
            assert!(synapse.add_copy_line(target, source).is_err(), "{target:?}");
        }
        assert!(
            synapse
                .add_copy_line(CopyTarget::Value("later"), "1")
                .is_ok()
        );
        assert!(
            synapse
                .add_copy_line(CopyTarget::Value("later"), "1")
                .is_err()
        );
        assert!(
            synapse
                .add_copy_line(CopyTarget::Number("OffsetX"), "later")
                .is_ok()
        );
    }

    /// `builder()` with a Fill that is `Pressed` and a block of 3 copies with a button each.
    fn buttons() -> CompiledSynapse {
        let mut synapse = SynapseBuilder::new();
        for name in ["One", "Two", "Three"] {
            synapse.add_input(name, Boolean).unwrap();
        }
        synapse
            .add_field(FieldOwner::Engram, "Fill", Boolean)
            .unwrap();
        synapse
            .add_field(FieldOwner::Engram, "Width", Number)
            .unwrap();
        synapse.add_slot("Fill", "Pressed").unwrap();
        synapse
            .add_slot("Width", "Pressed ? 20 : engram.Width")
            .unwrap();
        synapse.add_copies(CopyCount::new(3, 1).unwrap());
        synapse
            .add_copy_line(CopyTarget::Pressed, "pick(copy, One, Two, Three)")
            .unwrap();
        synapse.build()
    }

    #[test]
    fn each_copy_follows_its_own_button_on_every_row_that_reads_pressed() {
        let synapse = buttons();
        let copies = all_copies(CopyCount::new(3, 1).unwrap());
        let mut state = synapse.state_with_copies(&copies);
        let engram = [
            EngramValue::Value(Value::Boolean(false)),
            EngramValue::Value(Value::Number(10.0)),
        ];
        let engrams = engram.repeat(3);
        for held in 0..3 {
            let inputs: [Value; 3] = std::array::from_fn(|at| Value::Boolean(at == held));
            assert!(synapse.evaluate(&inputs, &engrams, STILL, SIZE, &mut state));
            for copy in 0..3 {
                let is_on = copy == held;
                assert_eq!(state.slot(copy, 0), Some(Value::Boolean(is_on)));
                let width = if is_on { 20.0 } else { 10.0 };
                assert_eq!(state.slot(copy, 1), Some(Value::Number(width)));
            }
        }
    }

    #[test]
    fn an_engram_without_a_button_of_its_own_keeps_its_value_and_nothing_failed() {
        let synapse = buttons();
        let mut state = synapse.state(1);
        let engrams = [
            EngramValue::Value(Value::Boolean(true)),
            EngramValue::Value(Value::Number(10.0)),
        ];
        let pressed = [Value::Boolean(true); 3];
        synapse.evaluate(&pressed, &engrams, STILL, SIZE, &mut state);
        assert_eq!((state.slot(0, 0), state.slot_failure(0, 0)), (None, None));
        assert_eq!((state.slot(0, 1), state.slot_failure(0, 1)), (None, None));
    }

    #[test]
    fn a_copy_without_a_button_fails_and_its_line_says_so() {
        let mut synapse = builder();
        synapse
            .add_field(FieldOwner::Engram, "Fill", Boolean)
            .unwrap();
        synapse.add_slot("Fill", "Pressed").unwrap();
        let count = CopyCount::new(2, 1).unwrap();
        synapse.add_copies(count);
        synapse
            .add_copy_line(CopyTarget::Pressed, "pick(copy, fire)")
            .unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state_with_copies(&all_copies(count));
        let engrams = [EngramValue::Value(Value::Boolean(false)); 2];
        synapse.evaluate(&inputs(0.0, 0.0, true), &engrams, STILL, SIZE, &mut state);
        assert_eq!(state.slot(0, 0), Some(Value::Boolean(true)));
        let failure = state.copy_line_failure(1, 0);
        assert_eq!(failure, Some(EvalError::NothingToPick));
        assert_eq!(state.slot(1, 0), None);
    }

    #[test]
    fn pressed_is_for_rows_and_the_box_and_is_on_or_off() {
        let mut synapse = builder();
        let error = synapse.add_local("part", "Pressed ? 1 : 0").unwrap_err();
        assert!(error.to_string().contains("about one copy"), "{error}");
        let error = synapse.add_input("Pressed", Boolean).unwrap_err();
        assert_eq!(error, NameError::Reserved("Pressed".to_owned()));
        synapse.add_copies(CopyCount::new(2, 1).unwrap());
        let above = synapse.add_copy_line(CopyTarget::Number("OffsetX"), "Pressed ? 1 : 0");
        assert!(above.is_err(), "it is not a line above");
        assert!(synapse.add_copy_line(CopyTarget::Pressed, "copy").is_err());
    }

    /// Half the Vizlet's width where no formula gives one, and the rest as their formulas say.
    fn half_wide(vizlet: VizletSize, [width, height, x, y]: [Option<f64>; 4]) -> SynapseArea {
        SynapseArea {
            width: width.unwrap_or(vizlet.width / 2.0),
            height: height.unwrap_or(vizlet.height),
            x: x.unwrap_or_default(),
            y: y.unwrap_or_default(),
        }
    }

    #[test]
    fn the_size_of_the_synapse_is_worked_out_before_what_reads_it() {
        let mut builder = SynapseBuilder::new();
        builder.add_input("wheel", ValueType::Number).unwrap();
        // WHY: in between the two others, so the order of the Variables is not that of the work.
        builder.add_local("third", "SynapseWidth / 3").unwrap();
        builder.add_local("grown", "wheel * 40").unwrap();
        builder.add_local("ninth", "third / 3 + grown").unwrap();
        builder
            .add_area(AreaPart::Width, "VizletWidth / 4 + grown")
            .unwrap();
        builder.add_output("ninth", ValueType::Number).unwrap();
        builder
            .add_output("SynapseHeight", ValueType::Number)
            .unwrap();
        let synapse = builder.build();
        let mut state = synapse.state(0);
        let vizlet = VizletSize {
            width: 200.0,
            height: 90.0,
        };
        let room = Room {
            vizlet,
            area: &half_wide,
        };

        assert!(synapse.evaluate(&[Value::Number(1.0)], &[], STILL, room, &mut state));

        assert_eq!(state.area_numbers(), [Some(90.0), None, None, None]);
        assert_eq!(state.output(0), Value::Number(50.0));
        assert_eq!(state.output(1), Value::Number(90.0));
        assert!(!synapse.evaluate(&[Value::Number(1.0)], &[], STILL, room, &mut state));
        assert!(!synapse.ticks());
    }

    #[test]
    fn a_size_of_the_synapse_cannot_read_itself_not_even_through_a_variable() {
        let mut builder = SynapseBuilder::new();
        builder.add_local("half", "SynapseWidth / 2").unwrap();
        builder.add_local("quarter", "half / 2").unwrap();
        builder.add_local("free", "VizletWidth / 2").unwrap();
        for name in ["SynapseWidth", "SynapseX", "half", "quarter"] {
            let error = builder.add_area(AreaPart::Height, name).unwrap_err();
            let expected = CompileErrorKind::AreaReadsItself(name.to_owned());
            assert_eq!(*error.kind(), expected);
        }
        builder.add_area(AreaPart::Height, "free").unwrap();
        builder.add_area(AreaPart::X, "true").unwrap_err();
    }

    #[test]
    fn a_size_that_fails_keeps_its_last_number_and_one_that_moves_ticks() {
        let mut builder = SynapseBuilder::new();
        builder.add_input("wheel", ValueType::Number).unwrap();
        builder.add_area(AreaPart::Y, "10 / wheel").unwrap();
        let synapse = builder.build();
        let mut state = synapse.state(0);
        let mut run = |wheel| {
            synapse.evaluate(&[Value::Number(wheel)], &[], STILL, SIZE, &mut state);
            (state.area_numbers()[3], state.area_failure(AreaPart::Y))
        };
        assert_eq!(run(0.0), (None, Some(EvalError::DivisionByZero)));
        assert_eq!(run(5.0), (Some(2.0), None));
        assert_eq!(run(0.0), (Some(2.0), Some(EvalError::DivisionByZero)));

        let mut builder = SynapseBuilder::new();
        builder.add_area(AreaPart::X, "sin(time)").unwrap();
        assert!(builder.build().ticks());
    }
}
