//! A Synapse's expressions as one set: its inputs, its locals in order and its typed outputs,
//! compiled once and evaluated together, following the design doc's Local Expressions and Error
//! Handling.
//!
//! [`SynapseBuilder`] compiles the parts one by one, as the editor lists them, and reports each
//! part's error without dropping the others. [`CompiledSynapse::evaluate`] runs the locals top to
//! bottom, then the outputs, into a [`SynapseState`] the caller owns, so evaluating again
//! allocates nothing. The caller always reads plain values: a failed output keeps its last good
//! value, or its type's default if it never succeeded. When to evaluate (which inputs changed,
//! which Synapse first) is the app's job, not StarCalc's.

use tracing::warn;

use crate::compile::{CompiledExpr, Expect, compile};
use crate::context::{Context, ValueType};
use crate::error::{CompileError, EvalError, LocalError, NameError};
use crate::evaluate::{Frame, Memory, Value};
use crate::kept::{Kept, OwnedValue};

/// Builds a [`CompiledSynapse`] from a Synapse's inputs, locals and outputs, added in the order
/// the Synapse lists them. A part that is refused keeps its place, so every part is found again
/// at the position the caller gave it.
#[derive(Debug)]
pub struct SynapseBuilder {
    context: Context,
    /// `None` where a local was left out.
    locals: Vec<Option<Local>>,
    outputs: Vec<Output>,
}

/// A compiled local, named so a failure can be logged by its name.
#[derive(Debug, Clone)]
struct Local {
    name: String,
    expression: CompiledExpr,
}

#[derive(Debug, Clone)]
struct Output {
    value_type: ValueType,
    /// `None` when the expression did not compile: the output keeps its default.
    expression: Option<CompiledExpr>,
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
                let name = name.to_owned();
                self.locals.push(Some(Local { name, expression }));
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

    pub fn build(self) -> CompiledSynapse {
        CompiledSynapse {
            input_count: self.context.input_count(),
            locals: self.locals,
            outputs: self.outputs,
        }
    }
}

/// A Synapse's expressions, compiled once and ready to evaluate. A changed Synapse is built again,
/// with a fresh [`SynapseState`].
#[derive(Debug, Clone)]
pub struct CompiledSynapse {
    input_count: usize,
    locals: Vec<Option<Local>>,
    outputs: Vec<Output>,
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
    /// A fresh state, as before the first evaluation: every output at its type's default, every
    /// `smooth()` and `rising()` on its first frame. This allocates, so make it once.
    pub fn state(&self) -> SynapseState {
        let memory = |expression: Option<&CompiledExpr>| {
            expression.map_or_else(|| Memory::new(0, 0), CompiledExpr::memory)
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
        }
    }

    /// Whether the Synapse is evaluated every frame, not only when an input changes (D22): one of
    /// its locals or outputs reads `time` or `deltaTime`, or calls `smooth()` or `rising()`.
    pub fn ticks(&self) -> bool {
        let locals = self.locals.iter().flatten().map(|local| &local.expression);
        let outputs = self
            .outputs
            .iter()
            .filter_map(|output| output.expression.as_ref());
        locals.chain(outputs).any(CompiledExpr::ticks)
    }

    /// Evaluates the locals top to bottom, each seeing the ones above it, then every output, and
    /// says whether any output's value changed. Allocates nothing, unless a text value grows
    /// longer than any before it.
    ///
    /// A local or output that fails is logged when it starts failing, not again while it keeps
    /// failing. A failed local fails each expression that reads it this time; a failed output
    /// keeps its last good value.
    ///
    /// # Panics
    ///
    /// If `inputs` does not hold one value of the declared type per input, or `state` was not
    /// made by this Synapse's [`CompiledSynapse::state`].
    pub fn evaluate(&self, inputs: &[Value<'_>], clock: Clock, state: &mut SynapseState) -> bool {
        assert_eq!(
            inputs.len(),
            self.input_count,
            "one value per declared input"
        );
        assert!(
            state.locals.len() == self.locals.len() && state.outputs.len() == self.outputs.len(),
            "the state was made by this Synapse's `state()`"
        );
        self.evaluate_locals(inputs, clock, state);
        self.evaluate_outputs(inputs, clock, state)
    }

    fn evaluate_locals(&self, inputs: &[Value<'_>], clock: Clock, state: &mut SynapseState) {
        let memories = state.local_memories.iter_mut();
        for (index, (local, memory)) in self.locals.iter().zip(memories).enumerate() {
            let Some(local) = local else { continue };
            let (above, from_here) = state.locals.split_at_mut(index);
            let result = local
                .expression
                .evaluate(&frame(inputs, above, clock), memory);
            let kept = &mut from_here[0];
            match result {
                Ok(value) => {
                    kept.value.store(value);
                    kept.failure = None;
                }
                Err(error) => {
                    if kept.failure.is_none() {
                        warn!(local = %local.name, %error, "a Synapse local failed");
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
        state: &mut SynapseState,
    ) -> bool {
        let SynapseState {
            locals,
            outputs,
            output_memories,
            ..
        } = state;
        let frame = frame(inputs, locals, clock);
        let mut changed = false;
        let parts = self.outputs.iter().zip(outputs).zip(output_memories);
        for (index, ((output, kept), memory)) in parts.enumerate() {
            let Some(expression) = &output.expression else {
                continue;
            };
            match expression.evaluate(&frame, memory) {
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
}

fn frame<'a>(inputs: &'a [Value<'a>], locals: &'a [Kept], clock: Clock) -> Frame<'a> {
    Frame {
        inputs,
        locals,
        // WHY: a Synapse has no window variables, so nothing compiled for one reads these.
        width: 0.0,
        height: 0.0,
        time: clock.time,
        delta_time: clock.delta_time,
        sweep_parameter: None,
    }
}

/// What a [`CompiledSynapse`] keeps between evaluations: its outputs' values, its locals and what
/// its `smooth()` and `rising()` calls remember. Owned by the caller, made once by
/// [`CompiledSynapse::state`].
#[derive(Debug, Clone)]
pub struct SynapseState {
    locals: Vec<Kept>,
    local_memories: Vec<Memory>,
    outputs: Vec<Kept>,
    output_memories: Vec<Memory>,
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
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tracing::span;

    use super::*;
    use crate::color::Color;
    use crate::error::CompileErrorKind;
    use ValueType::{Boolean, Number, Text};

    const STILL: Clock = Clock {
        time: 0.0,
        delta_time: 0.0,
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
        let mut state = synapse.state();

        assert!(synapse.evaluate(&inputs(1.0, 2.0, false), STILL, &mut state));

        assert_eq!(state.output(0), Value::Number(9.0));
        assert_eq!(state.output(1), Value::Boolean(true));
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
        let mut state = synapse.state();

        synapse.evaluate(&inputs(3.0, 0.0, false), STILL, &mut state);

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
        let mut state = synapse.state();

        synapse.evaluate(&[Value::Number(1.0), Value::Number(2.0)], STILL, &mut state);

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
        let mut state = synapse.state();

        synapse.evaluate(&inputs(4.0, 2.0, false), STILL, &mut state);
        synapse.evaluate(&inputs(5.0, 0.0, false), STILL, &mut state);

        assert_eq!(state.local_failure(0), Some(EvalError::DivisionByZero));
        assert_eq!(state.local_failure(1), Some(EvalError::LocalFailed));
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
        let mut state = synapse.state();
        let red = Value::Color(Color::from_hex("FF0000").unwrap());
        let white = Value::Color(Color::from_hex("FFFFFF").unwrap());

        assert!(!synapse.evaluate(&inputs(1.0, 0.0, false), STILL, &mut state));
        assert_eq!(state.output(0), Value::Number(0.0));
        assert_eq!(state.output(1), white);
        assert_eq!(state.output_failure(1), Some(EvalError::DivisionByZero));

        assert!(synapse.evaluate(&inputs(1.0, 4.0, false), STILL, &mut state));
        assert!(!synapse.evaluate(&inputs(1.0, 0.0, false), STILL, &mut state));
        assert_eq!(state.output(0), Value::Number(0.25));
        assert_eq!(state.output(1), red);

        synapse.evaluate(&inputs(1.0, 2.0, false), STILL, &mut state);
        assert_eq!(state.output(0), Value::Number(0.5));
        assert_eq!(state.output_failure(0), None);
    }

    #[test]
    fn reports_whether_an_output_changed() {
        let mut synapse = builder();
        synapse.add_output("a > 0", Boolean).unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state();

        assert!(synapse.evaluate(&inputs(1.0, 0.0, false), STILL, &mut state));
        assert!(!synapse.evaluate(&inputs(2.0, 0.0, false), STILL, &mut state));
        assert!(synapse.evaluate(&inputs(-1.0, 0.0, false), STILL, &mut state));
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
        let mut state = synapse.state();
        assert_eq!(state.output(0), Value::Text(""));

        let message = String::from("o7");
        synapse.evaluate(&[Value::Text(&message)], STILL, &mut state);
        drop(message);

        assert_eq!(state.output(0), Value::Text("o7"));
    }

    #[test]
    fn smooth_and_rising_remember_across_evaluations() {
        let mut synapse = builder();
        synapse.add_local("pressed", "rising(fire)").unwrap();
        synapse.add_output("pressed", Boolean).unwrap();
        synapse.add_output("smooth(a, 10)", Number).unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state();
        let tick = Clock {
            time: 0.1,
            delta_time: 0.1,
        };

        synapse.evaluate(&inputs(0.0, 0.0, false), STILL, &mut state);
        synapse.evaluate(&inputs(1.0, 0.0, true), tick, &mut state);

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

    #[test]
    fn a_failure_is_logged_when_it_starts_not_every_frame() {
        let mut synapse = builder();
        synapse.add_local("ratio", "a / b").unwrap();
        synapse.add_output("ratio", Number).unwrap();
        let synapse = synapse.build();
        let mut state = synapse.state();
        let warnings = Arc::new(AtomicUsize::new(0));
        let subscriber = CountWarnings(Arc::clone(&warnings));

        tracing::subscriber::with_default(subscriber, || {
            for b in [0.0, 0.0, 0.0, 1.0, 0.0, 0.0] {
                synapse.evaluate(&inputs(1.0, b, false), STILL, &mut state);
            }
        });

        // The local and the output each start failing twice.
        assert_eq!(warnings.load(Ordering::SeqCst), 4);
    }

    /// Counts the warnings logged while it is the default subscriber.
    struct CountWarnings(Arc<AtomicUsize>);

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
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }

        fn enter(&self, _: &span::Id) {}

        fn exit(&self, _: &span::Id) {}
    }
}
