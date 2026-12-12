# StarCalc

## Goal

`crates/starcalc` parses a NeuroNode's or Synapse's expressions once and evaluates them when what they read changes (every frame while they read time; D22) against input bindings, window
variables, time variables, locals and, for a Parametric primitive, the sweep parameter `t`. It reports invalid
expressions precisely enough for the editor to flag them inline. A failure in one expression never affects another.
StarCalc knows nothing about windows, devices, files or any game.

## Sources

- `docs/starcalc-expression-engine.md`, all of it: syntax, Language Rules (precedence, types, names, runtime
  failures), locals and evaluation order, Parametric evaluation, error handling, the variable contract, helper
  functions and `smooth()` behaviour, reserved names, constants, color values, text values.
- `docs/vizlet-and-node-system.md`: NeuroNode modes (Live and Static), Binding a NeuroNode, Parametric Primitive.
- `docs/ui-layout.md`, Vizlet Editor: every field is live, locals are listed above properties, and the expanded
  editor shows the available variables, functions and a live value.
- `docs/CODING_STANDARD.md`, Concurrency and the Render Loop: parse once, evaluate on change, no per-frame heap
  allocation or parsing.
- `docs/DECISIONS.md` D7 (StarCalc knows no game; provider fields are bound like any other input), D9 (no
  compatibility obligations before 1.0), D10 (no localization; numbers are formatted US-style).

## Built

| Path | What it is | Slice |
|---|---|---|
| `crates/starcalc/Cargo.toml` | Crate manifest; no dependencies, `allocation-counter` as a dev-dependency | scaffold, 3 |
| `crates/starcalc/src/lib.rs` | Crate doc, `#![forbid(unsafe_code)]`, public re-exports | 1, 2, 3, 4 |
| `crates/starcalc/src/color.rs` | `Color` (RGBA), read from `#RRGGBB`/`#RRGGBBAA`; `rgba()` channels and color `lerp` | 1, 3 |
| `crates/starcalc/src/error.rs` | `Span`, `ParseErrorKind`, crate-private `ParseError`; `CompileError`, `CompileErrorKind`, `NameError` and `EvalError` with editor messages | 1, 2, 3, 4 |
| `crates/starcalc/src/lexer.rs` | Tokens, `tokenize` and `is_name` (crate-private) | 1, 2 |
| `crates/starcalc/src/parser.rs` | `parse`, the `Expr` tree (`ExprKind`, `UnaryOp`, `BinaryOp`), the nesting limit; crate-private since slice 2 | 1 |
| `crates/starcalc/src/context.rs` | `ValueType`, `Context` (NeuroNode or Synapse; inputs and locals with the name rules), the reserved names, resolved `Variable` slots | 2 |
| `crates/starcalc/src/functions.rs` | The built-in function table: names, `Arity`, argument and result types, `Function`; `smooth` and `rising` have signatures of their own | 2, 4 |
| `crates/starcalc/src/compile.rs` | `compile`, `Expect`, `CompiledExpr` (with `memory`, `evaluate` and `ticks`) and its typed, name-resolved `Node` tree; numbers each `smooth()` and `rising()` call's memory slot | 2, 3, 4, Render 9 |
| `crates/starcalc/src/evaluate.rs` | `Value`, `Frame`, `Memory` and the evaluator: every operator and function but `format()`, runtime failures | 3, 4 |
| `crates/starcalc/tests/evaluation_does_not_allocate.rs` | Shows repeated evaluation, succeeding or failing, with or without `smooth()` and `rising()`, allocates nothing | 3, 4 |

## Open questions

Gaps the design doc still leaves. Each is settled in the slice named, and the answer goes into
`docs/starcalc-expression-engine.md` with its date before the question is removed here.

None at the moment. `rising()`'s first frame and branch rule, and `dark()`'s formula and range, were settled by Alan
on 2026-12-11 (D39) and are in the design doc.

Settled 2026-11-24 and recorded in the design doc: lexical rules and the nesting limit, precedence and associativity, case sensitivity, bare color
literals, strict typing, strict name rules, runtime failures, `%` and `round`, `smooth()` state, the fallback for
failed expressions, and text values.

Settled 2026-11-27 and recorded in the design doc: function arity (`min`/`max` take two or more), radians with
`deg()`/`rad()`, `atan2(y, x)`, `exp()` and `sign()`, `rgba()` and color `lerp`, no `smooth()` in Parametric
`x`/`y`, short-circuiting, exact number equality, `clamp` with min > max failing, the `smooth()` speed mapping,
`deltaTime` on the first frame, and `format()` decimals. The logging facade is D19 (`tracing`).

## Slices

Hand-off notes, newest first:

- 2026-12-11, slice 4 done.
  - Decided (Krondor, approving the plan; recorded in `docs/starcalc-expression-engine.md`, Parametric Evaluation and
    Helper Functions, and in `docs/signals-and-synapses.md`, When things run): `rising()` in a Parametric `x`/`y` is
    a compile error, like `smooth()` (`CompileErrorKind::SmoothInSweep` became `RemembersInSweep(function)`). An
    expression that calls `smooth()` or `rising()` ticks for as long as it holds the call: `rising()` must run again
    the frame after it fires to turn false, and "settled" for `smooth()` needs a threshold nobody has chosen yet.
    `CompiledExpr::reads_time()` is renamed `ticks()` and counts both calls.
  - API: `CompiledExpr::memory()` makes a `Memory` (allocates once); `evaluate(&frame, &mut memory)` reads and
    updates it, and panics on a memory made by an expression with a different number of calls. `Memory` keeps
    `smooth()` outputs and `rising()` last values in two lists, numbered by the `Checker` as calls are checked
    (`Node::Smooth { slot, .. }`, `Node::Rising { slot, .. }`). The evaluator is now an `Evaluation { frame, memory
    }` with methods. `Function::Smooth` is gone; `EvalError::NotYetSupported` covers only `format()` and joining
    text.
  - Found: short-circuiting reaches memory too. In `rising(fire) && rising(fire)` the second call does not see the
    frames where the first is false, so it can miss a press: D39's rule, as intended, and shown in the tests.
  - For slice 5: a Synapse or NeuroNode set keeps one `Memory` per compiled expression (or slice 5 merges them into
    one buffer per set); recompiling an expression means a fresh memory. The set's "ticks" report is the `ticks()`
    of its expressions. If the "until settled" refinement is wanted, `Memory` is where to look for it.
  - Not this slice: `engram` is reserved (D33) but is not in `RESERVED_NAMES` (`crates/starcalc/src/context.rs`);
    slice 5 adds it with `engram.<name>`.

- 2026-12-06 (docs, not a slice): **the slot questions are settled** in [D33](../DECISIONS.md#d33-engram-shapes-are-formulas-synapses-drive-their-settings) (Alan; his answers and the Matrix
  follow-ups are in `docs/StarCalc-Slot-Answers-2026-12-06.md` and `docs/StarCalc-Slot-Followups-2026-12-06.md`).
  Recorded in `starcalc-expression-engine.md` (Names are strict, Locals do not remember, Helper Functions, Reserved
  Names) and `signals-and-synapses.md` (Engrams and slots). What it means here:
  - Slot formulas read inputs by their variable, as plain names (`Axis1`). The only dotted name is `engram.<name>`,
    so the lexer allows `.` after `engram` only; `engram` is reserved. A slot runs once per Engram on the Synapse's
    Object pins, so `engram` is that Engram; locals run once per Synapse and cannot read it.
  - The slots are X, Y, Rotation, Colour, Glow, Opacity, Text, plus the settings of the shapes on the Object pins,
    by name. To StarCalc they are named, typed outputs; which slots exist is the app's and `model`'s business. A
    setting may share a name with a function (an Arrow's `Length` and `length()`): `engram.Length` is not a call, and a
    slot's name is never a variable, so nothing clashes.
  - No self-remembering locals: a local never reads its own last value.
  - Later the same night (`docs/Shape-Answers-2026-12-06.md`): names are one word with capitals (`engram.OuterRadius`,
    like input variables), and angles typed into slots are degrees; StarCalc's own functions stay in radians, so
    nothing changes in the evaluator.
  - New functions: `rising(onoff)` in slice 4 (it keeps state per call site, as `smooth()` does) and `length(x, y)`
    and `dark(colour, amount)` in slice 5.
  - Shapes are formulas now (D33): every preset is drawn by a StarCalc formula, which makes slice 6 (the sweep)
    matter for drawing at all. *Settled 2026-12-07 (D36):* 0.01's presets are drawn natively first; slice 6 joins
    the Path to 0.01 only if a preset cannot be drawn natively, and Alan is told first.

- 2026-12-05 (from Model slice 1, not a StarCalc slice): **Synapse slots (D26, D29) need StarCalc decisions** before
  slice 5 can run them. Alan wants to see each pick and its reason. From the v2 mockup:
  - Slot syntax. Krondor's recommendation: pins are plain names (`X`, not `in.X`); `engram.<property>` is the only
    dotted name, allowed by the lexer after `engram` only. Slots run once per Object, so `engram` is the Object being
    changed, unambiguous with two Objects.
  - Pairs: position and size are written `(in.X, in.Y)`, but StarCalc has no pair type: split slots, or a point type.
  - Functions the mockup uses that StarCalc lacks: `length()`, `rising()`, `dark()`.
  - A local that reads its own last value (the Toggle: `on = rising(in.Press) ? !on : on`).
  - Slot units (−1..1 from the centre, `signals-and-synapses.md`, Open).
  - The slots are stored in `starvizion_model::Slots` (seven, `fill` for Bars), the Script view as the Synapse's
    locals (`Synapse::locals`), and input defaults as literals (`ValueInput::default`).
  - 2026-12-06: Alan answered all five ([answers](../StarCalc-Slot-Answers-2026-12-06.md)).

- 2026-12-04 (Render and editor slice 9, not a StarCalc slice): `CompiledExpr::reads_time()` (now `ticks()`) was added for the
  proof-of-concept Vizlet: whether an expression reads `time` or `deltaTime`, counting branches not taken. Slice 5's
  "reads time" report can build on it.

- 2026-12-04, slice 3 done.
  - Decided (Krondor, recorded in `docs/starcalc-expression-engine.md`, Functions and evaluation): infinite and NaN
    are caught after every operator and function and on every variable read; division by zero (`0 / 0` and `map()`
    from an empty range included) is its own failure; `rgba()` and color `lerp` round to the nearest 8-bit step;
    number `lerp` does not clamp its factor.
  - API: `CompiledExpr::evaluate(&Frame) -> Result<Value, EvalError>`. `Frame` is plain data: `inputs` and
    `locals` as `&[Value]` in `Context` order, `width`, `height`, `time`, `delta_time`, and `sweep_parameter`
    (`Some(t)` only while sweeping). `Value::Text` borrows from the expression or the frame, so nothing allocates;
    `tests/evaluation_does_not_allocate.rs` shows it with the `allocation-counter` dev-dependency (approved this
    slice). A frame that does not match the expression's context (missing or wrongly typed value, no `t` in a
    sweep) is a caller bug and panics, as `evaluate`'s doc says.
  - Until their slices land, `smooth()` (slice 4), and `format()` and joining text with `+` (slice 7), evaluate to
    `EvalError::NotYetSupported`. Each of those slices removes its case, and slice 7 removes the variant.
  - For slice 4: `smooth()` needs a state slot per call site. `Node::Call` has no slot index yet, and `evaluate`
    takes `&self`, so the state lives outside `CompiledExpr` (a caller-owned buffer, which slice 5 will also need
    for outputs). `Frame::delta_time` is already there. A branch not taken is never evaluated, so it cannot advance.
  - For slice 7: joining text needs a buffer the NeuroNode owns; `Value::Text(&str)` can then borrow from it.
  - Not this section: the unused-dependency warnings in `crates/starvizion/Cargo.toml` and
    `plugins/elite-intel/Cargo.toml` are still there.

- 2026-12-04, slice 2 done.
  - Decided (Krondor, recorded in `docs/starcalc-expression-engine.md`, Names are strict, Input Variables and
    Reserved Names): "unbound" means not declared, so a declared pin with nothing wired still compiles (its pin
    default is the app's concern) and any other name is one "unknown name" error; reserved and function names are
    refused for locals as well as inputs; an input or local name must be a valid StarCalc name; a function name
    without a call has its own message; a window variable or `t` in a Synapse is "not available in a Synapse".
  - API: `compile(source, &Context, Expect) -> Result<CompiledExpr, CompileError>`. `Context::neuronode()` or
    `Context::synapse()`, then `add_input` / `add_local` (each returns a `NameError`). Locals are added after their
    own expression compiles, so a local naming a later one is "unknown name". `Expect::Any` for a local,
    `Expect::Type(t)` for a property or Synapse output, `Expect::SweepPoint` for a Parametric `x`/`y` (a number,
    `t` allowed, `smooth()` not). `parse`, `Expr` and `ParseError` are now crate-private; parse errors reach
    callers as `CompileErrorKind::Parse`.
  - For slice 3: evaluate `CompiledExpr`'s `root: Node` (`compile.rs`). Names are already resolved to
    `Variable::Input(i)` / `Local(i)` (positions in the `Context`), the five window variables, `Time`,
    `DeltaTime` and `SweepParameter`; `pi` and `e` are folded to numbers. `Node::Binary` carries `operand_type`
    so `+` and `==` know what they work on, and `lerp` is already split into `Function::LerpNumber` and
    `LerpColor`. Type checking is done: evaluation never needs to check a type. `smooth` and `format` compile but
    are evaluated in slices 4 and 7, so slice 3 needs a decision on what evaluating them does until then (the
    brief leaves them out). The frame of variable values that slice 3 evaluates against is still to design.
  - Not this section: the unused-dependency warnings in `crates/starvizion/Cargo.toml` and
    `plugins/elite-intel/Cargo.toml` are still there; they don't fail clippy.

- 2026-12-04 (docs, not a slice): Alan's decisions D21 and D22 change two things here. Expressions are evaluated
  when what they read changes, not every frame (every frame only while they read time or a `smooth()` is settling),
  and StarCalc is also the language of **Synapses** ([signals-and-synapses.md](../signals-and-synapses.md)). Slice 2
  gains a Synapse context and slice 5 is reshaped so Synapses and NeuroNodes share one evaluator; both are written into
  the slices below. Slices 2, 3 and 5 are on the path to the 0.01 prototype (see the README's "Path to 0.01"). The
  slice 5 change is a proposal from Alan to agree with Krondor before it is built.

- 2026-11-27: the user settled the remaining gaps for slices 2-7 (listed under Open questions) and the logging
  facade (D19). For slice 2: the function list grew (`exp`, `sign`, `deg`, `rad`, `rgba`), `min`/`max` are
  variadic with at least two arguments, `lerp` is overloaded for numbers and colors, and `smooth()` in a
  Parametric `x`/`y` is a compile error, so the context needs to know it is compiling one.

- 2026-11-24, slice 1 done.
  - Decided: the lexical rules and the 64-level nesting limit, in the design doc's Language Rules. CRLF is
    whitespace, a raw line break in text is an error, and `//` and `/*` are reserved with a "not supported"
    error.
  - Found: `parse`, `Expr`, `ExprKind`, `UnaryOp`, `BinaryOp`, `Span`, `ParseError`, `ParseErrorKind` and
    `Color` are `pub` so the lib build does not flag them as unused. Slice 2 can make `compile` the entry point
    and narrow the rest (D9 allows that before 1.0).
  - For slice 2: `pi`, `e`, window and time variables are plain `ExprKind::Name`s, so slice 2 resolves them.
    `ExprKind::Call` carries `name_span` for "unknown function" and arity errors. Comparisons chain
    syntactically (`a < b < c` parses), so slice 2's type check rejects them.
  - Not this section: cargo warns about unused workspace dependencies in `crates/starvizion/Cargo.toml` and
    `plugins/elite-intel/Cargo.toml` (scaffold). It doesn't fail clippy. They go away as those crates are built.

- 2026-11-24: the user settled the open questions on precedence, types, names, failures, `smooth()`, fallback and
  text. All are recorded in `docs/starcalc-expression-engine.md` (Language Rules, Error Handling, Helper
  Functions, Color Values, Text Values), along with D9 and D10. Slice 7 is no longer blocked.

### 1. Lexer and parser: **done** 2026-11-24

Produces: source text to a syntax tree. Covers number and boolean literals, bare color literals, quoted text
literals, identifiers, all operators from the doc, the ternary, parentheses and function calls, with the
precedence table in Language Rules. Parse errors carry a byte span and a message the editor can show inline.
Typed errors, `#![forbid(unsafe_code)]`.

Done when: unit tests cover every row of the precedence table, `-2^2`, every literal form and each kind of parse
error with its span. The lexical details are settled in the design doc.

### 2. Validation and compilation: **done** 2026-12-04

Produces: a syntax tree, checked against a context description, becomes a compiled expression with a known result
type (number, boolean, color, text). The context is the node's bindings with their kinds, the locals defined so
far, window and time variables, and `t` when the expression is a Parametric `x`/`y`. Errors with spans for the
type and name rules in Language Rules: unknown names, unbound variables, reserved or function names used as
binding names, duplicate names, wrong function arity and type mismatches. The context can also describe a
**Synapse** (2026-12-04, D22): its named, typed inputs, its locals so far, `time`, `deltaTime`, `pi` and `e`, but no
window variables and no `t` (using one is a "not available in a Synapse" error), and each output has a declared type
that its expression must produce.

Done when: tests cover each error kind, the reserved-name list, every built-in's arity (including `min`/`max`
with two or more), `lerp` on numbers and on colors, `smooth()` rejected in a Parametric `x`/`y`, and in a Synapse
context a window variable rejected and an output type mismatch reported.

### 3. Evaluation: **done** 2026-12-04

Produces: a compiled expression evaluated against a frame of variable values, with every built-in function and
constant from the doc except `smooth()` and `format()`. Evaluation does no heap allocation and no parsing. The
runtime failures in Language Rules (division by zero, `% 0`, infinite or NaN results) are a typed error, not a
panic.

Done when: tests cover every function and operator against known values, including `%` with negative operands and
`round` on halves, `rgba` and color `lerp` clamping, short-circuiting (`b != 0 ? a / b : 0` with `b` = 0), and each
runtime failure case. A test or benchmark shows repeated evaluation does not allocate.

### 4. `smooth()` and `rising()`: **done** 2026-12-11

Produces: `smooth(value, speed)` as the design doc's Helper Functions describe it: one state slot per call site,
fixed at compile time, driven by `deltaTime`. `rising(onoff)` (D33, 2026-12-06) uses the same state slots: true for
exactly the frame its value turns on.

Done when: tests feed known values over simulated frames and check speed 0.0 (no smoothing), a middle value and
10.0, the first-frame value, that 90 Hz and 144 Hz converge alike, that call sites are independent, and that a
branch not taken does not advance its state. For `rising()` (D39): true on the off-to-on frame only, false while held
and on release, false on its first frame even when the value is already on, and a branch not taken leaves its memory
as it was.

### 5. Synapse and NeuroNode evaluation: **next**

*Reshaped 2026-12-04 (Alan's proposal, D22; to agree with Krondor): one evaluator for any expression set, so a
Synapse and a NeuroNode share it. Deciding when to evaluate (changed inputs, order between Synapses) is the app's job
(Render and editor, slice 5), not StarCalc's.*

Produces: evaluating one expression set, a Synapse's (named inputs, locals, typed outputs) or a NeuroNode's (input
pins, locals, properties, window variables), compiled once, in the documented order: locals top to bottom (each sees
the ones above it), then outputs or property expressions. The caller owns the output buffer, so repeated evaluation
does not allocate, and the set reports whether it ticks (`CompiledExpr::ticks()`: it reads `time`/`deltaTime` or
calls `smooth()` or `rising()`). Synapse slots (D33): inputs
as plain names, `engram.<name>` (the lexer allows `.` after `engram` only), each slot run once per Engram on the
Object pins; and the functions `length(x, y)` and `dark(colour, amount)` (D39: a blend toward black keeping alpha,
`amount` clamped to 0 to 1). Failures follow Error Handling: last good value, else the fixed
default, dependents of a failed local fail too, the node is flagged, and the error is logged when it starts, not
on every frame. The caller always receives plain values.

Done when: tests cover ordering, a local referring to a later local (an error), a failing local and its
dependents, last-good-value and default fallback, failure isolation, a Synapse set and a NeuroNode set, the
"ticks" report, `dark()` at 0, 0.5, 1 and outside that range, and no allocation on repeated evaluation. Logs through `tracing` (D19), which this slice adds to `crates/starcalc` as its first
dependency.

### 6. Parametric sweep: todo

Produces: evaluating a Parametric primitive's `x(t)` and `y(t)` across a start value, an end value and a number
of evenly spaced steps, with all other variables held constant within the frame. Output goes into a caller-owned
point buffer, so the sweep does not allocate every frame.

Done when: tests check a known shape (a circle), the step count including both ends, and that input variables
stay fixed across steps.

### 7. Text values: todo

Produces: text values as the design doc's Text Values describes them: quoted literals, `+` joining two texts, and
`format(number, decimals)` with US formatting. Kept off the per-frame allocation path where possible, for example
by writing into a buffer the NeuroNode owns.

Done when: tests cover `format()` rounding and decimal places, joining, a text type mismatch (`"a" + 1`), and
the `""` fallback for a text property that has never succeeded.

## Out of scope

- **Storing expressions in Vizlet files.** That belongs to the Model and files section. StarCalc takes source text
  and returns compiled expressions and errors. It reads no files.
- **Provider fields as variables.** They arrive through bindings like any input (D7). Their value types come from
  the Plugins section. StarCalc handles them once they map to number, boolean, color or text.
- **Vizlet-wide shared locals.** On the roadmap, undecided (`docs/roadmap.md`).
- **Editor surfaces.** The inline error indicator, variable and function lists and live value readout belong to
  the Render and editor section. StarCalc gives them spans, errors and values. A catalogue of functions for the
  expanded editor is added when the editor needs it.
- **Hat expansion.** The input layer turns a hat into per-direction booleans. StarCalc only sees booleans.
- **Localization.** Not in the first release (D10).
