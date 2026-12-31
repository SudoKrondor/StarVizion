# StarVizion — StarCalc Expression Engine

StarCalc is StarVizion's built-in expression evaluation system. It lets users write simple formulas that combine input values and constants to produce derived outputs — average two axes into a composite thrust level, compute a ratio, apply conditional logic, normalise or scale an axis range.

*(As first designed. NeuroNodes run no StarCalc since D40 and are gone since D109, and [StarCalc in the 0.5 Editors](#starcalc-in-the-05-editors) says where it is used now.)* It is used in two places: inside **Synapses**, where it filters, transforms and combines Signals, and in **NeuroNode properties**, where it turns Synapse outputs into position, size, colour and text ([Signals and Synapses](signals-and-synapses.md)). StarCalc is the only place behaviour lives; a Synapse built by drag-and-wire compiles to the same StarCalc.

## StarCalc in the 0.5 Editors

*Alan, 2026-12-22 and 2026-12-23 ([D76](DECISIONS.md#d76-starcalc-in-both-editors), [D66](DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box), [D72](DECISIONS.md#d72-one-kind-of-synapse-and-only-its-drawing-comes-out)); the full text is in
[the refactor plan](StarVizion-Refactor-Plan.md), sections 1.5 to 1.6. Built in slices 5, 6, 7, 9, 20 and 22 to 25 of the
[refactor brief](build-plan/refactor.md). The language rules below stand unless a section says otherwise.*

StarCalc is used in two places, a **Synapse** and an **Engram**:

| | Engram | Synapse |
|---|---|---|
| For | making shapes | changing things over time and from input |
| Its own properties | yes | yes, those of what is plugged in |
| `VizletWidth`, `VizletHeight` | no, with a message that says to use a Synapse (*Alan, 2026-12-27, [D86](DECISIONS.md#d86-the-engram-editor-previews-the-engram-alone-and-an-engram-does-not-read-the-vizlets-size)*) | yes |
| `SynapseWidth`, `SynapseHeight`, `SynapseX`, `SynapseY` (*Refactor slice 47, 2026-12-30, [D108](DECISIONS.md#d108-a-synapse-has-a-drawing-size-of-its-own)*) | no, with the same message | yes, but not in the formulas of those four rows |
| Signals and plugin items | no | yes, those plugged in |
| `time`, `smooth()`, `rising()`, `spin()` | no, with a message that says to use a Synapse | yes |
| Maths functions and signs, `? :` included | yes | yes |

- **A line sets a property:** `Width = Radius * 2`. In a Synapse, any other name makes a **Variable**, which is what the
  app calls a local today.
- **Values from nodes:** `engram.Width`, `kinesis.PositionX`, `glia.OuterGlow`.
- **Options of a list** are written by name, without quotation marks: `OutlineStyle = Fire ? Dashed : Solid`.
  *Built 2026-12-26, Refactor slice 7b ([D66](DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box)):*
  to StarCalc an option is text, and only the formula of its own row knows the names bare. An input or a Variable of the
  same name comes first. A name that is no option is refused with the options listed, and a text that is none of them fails
  when it runs (`EvalError::NotAnOption`). A Kinesis's `SlideFrom` is one too (*2026-12-27, Refactor slice 12*).
- **Copies:** `Dot * (5, 3)`, with `copy`, `copies`, `column`, `columns`, `row`, `rows`, `spread()`, `OffsetX` and
  `OffsetY`. *Built 2026-12-27, Refactor slice 20 ([D73](DECISIONS.md#d73-copies-and-the-multiplier)):* this text is in the
  Multiplier box and, since slice 25b, in the Synapse's StarCalc text. A count is a plain number or `(across, down)`, 1 to 100 copies
  in all. Under it each line runs once for every copy, with its own memory for `smooth()`, `rising()` and `spin()`, and reads what a
  property row does, the six words and the lines above it. The words count from 1, across and then down; in `Dot * 4` there
  is one row of four.
- **A Path's points** can be formulas: `P5 = (0, Thickness * 10)`.
- **The Synapse's StarCalc text** (*built 2026-12-27, Refactor slice 25b; D76, "How the Synapse's StarCalc text is built"*): Variables,
  properties and copies in one text. The lines for copies start further in than the others:

  ```text
  Half = Axis1 / 2
  Width = Half * 40
  Dot * 4
    OffsetX = spread(column, columns, SynapseWidth)
  ```
- **The Engram's StarCalc area** (*built 2026-12-26, Refactor slice 23b; D76, "How the StarCalc area is built"*): a line per
  property of the Engram, its look included (`OutlineStyle = Dashed`, `Colour = #4FB3FF`, `Text = "Speed"`), a Line's
  points as `Start = (x, y)`, and since slice 23c a Path's as `P5 = (x, y)`, one line per point in their order. Since slice 23d a Path's text also has `Bend3 = 10`, a plain number, and `Break` between two points. Only the shape's own numbers take a formula there. The functions it offers are StarCalc's
  `number_functions()`: those that give a number and remember nothing.

## Expression Syntax

StarCalc expressions are parsed once and evaluated when something they read has changed, or every frame while they read time or a `smooth()` has not settled ([D22](DECISIONS.md#d22-signal-synapse-neuronode-vizlet-one-chain-evaluated-on-change), replacing "evaluated per frame"). Supported constructs:

- **Arithmetic:** `+`, `-`, `*`, `/`, `%`, `^` (power)
- **Comparison:** `==`, `!=`, `<`, `<=`, `>`, `>=`
- **Logic:** `&&`, `||`, `!`
- **Ternary:** `condition ? valueIfTrue : valueIfFalse`
- **Built-in functions:** `sin()`, `cos()`, `tan()`, `abs()`, `min()`, `max()`, `clamp()`, `round()`, `floor()`, `ceiling()`, `sqrt()`, `ln()`, `log10()`, `exp()`, `sign()`, `atan2()`, `deg()`, `rad()`, `rgba()` (see [Functions](#functions-and-evaluation))
- **Input references:** user-named variables bound to device inputs (axes as floats −1.0 to 1.0, buttons as booleans)
- **Colors:** written bare, `#RRGGBB` or `#RRGGBBAA` (see [Color Values](#color-values-in-expressions))
- **Text:** string literals in double quotes, `"Speed: "` (see [Text Values](#text-values))

## Language Rules

*Settled by Krondor, 2026-11-24.*

**Style.** StarCalc follows the C family (C, Java, Kotlin, JavaScript, C#) wherever the syntax above does not say
otherwise, so people who already write code in one of those find nothing new. Names are case-sensitive: `Throttle`
and `throttle` are different variables.

**Lexical rules** (*settled by Krondor, 2026-11-24*):
- **Numbers:** `1`, `1.5`, `.5`, `1e3`, `1.5e-3`. Not `1.`, `1_000`, `1.5.2` or a number run into a name
  (`2pi`). A minus sign is an operator, not part of the number. A number too large to represent is an error.
- **Names:** an ASCII letter or `_`, then letters, digits or `_`. `true` and `false` are the boolean literals.
  `True` is just a name. A `.` may follow only `engram` or, since 2026-12-25 (Refactor slice 9), `kinesis`, with a name straight after it and no spaces:
  `engram.Width`. `a.b`, `engram.` and `engram.Width.x` are errors (*D33; settled by Krondor, 2026-12-12,
  StarCalc slice 5b*).
- **Colors:** `#` and exactly 6 or 8 hex digits, in either case.
- **Text:** double quotes, with the escapes `\"`, `\\` and `\n`. A raw line break inside quotes is an error that
  says to use `\n` instead, so a Windows `\r\n` pasted into text never hides in it.
- **Whitespace:** spaces, tabs and line breaks (`\n` and `\r`) separate tokens and are otherwise ignored, so
  expressions pasted from Windows parse the same.
- **Comments:** none yet. `//` and `/*` give a "comments are not supported" error, which keeps that syntax free
  for C-style comments if they are added.
- **Nesting:** expressions nest at most 64 levels deep (parentheses, calls, conditionals, unary operators and
  exponents each add one, and so does each further operator in a chain such as `1 + 1 + 1`). Deeper nesting is an
  error, not a crash, because Vizlet files can be imported from other people. *Chains counted since 2026-12-12
  (code-integrity review): a chain of about 500 operators overflowed the stack in a debug build.*
- Lone `&`, `|` and `=` are errors that suggest `&&`, `||` and `==`.

**Precedence**, tightest first:

| Level | Operators | Associativity |
|---|---|---|
| 1 | `^` (power) | right: `2^3^2` is `2^9` |
| 2 | unary `-`, `!` | right |
| 3 | `*`, `/`, `%` | left |
| 4 | `+`, `-` | left |
| 5 | `<`, `<=`, `>`, `>=` | left |
| 6 | `==`, `!=` | left |
| 7 | `&&` | left |
| 8 | `\|\|` | left |
| 9 | `? :` | right |

`^` binds tighter than unary minus, as in mathematics and Python: `-2^2` is `-4`. Parentheses override everything.

**Types must match.** StarCalc has four value types: number, boolean, color and text. Nothing converts
implicitly:
- `true + 1` is an error, and so is `"5" == 5`.
- Both branches of `? :` must have the same type, and the condition must be a boolean.
- Arithmetic takes numbers. `&&`, `||` and `!` take booleans. `<`, `<=`, `>` and `>=` compare numbers.
- `==` and `!=` compare two values of the same type.
- `+` also joins two texts. Converting a number to text is explicit: see [Text Values](#text-values).

Type errors are found as the expression is typed, not while it runs.

**Names are strict.**
- A binding or local cannot reuse a reserved name, a function name, or the name of another binding or local in
  the same NeuroNode.
- `t` exists only in the formula of a Custom formula shape.
- A binding or local name must itself be a StarCalc name (see Lexical rules), so `my axis` is refused: no
  expression could refer to it (*settled by Krondor, 2026-12-04, StarCalc slice 2*).
- A function's name used without a call (`sin + 1`) is an error that says to call it, not "unknown name"
  (*settled by Krondor, 2026-12-04, StarCalc slice 2*).
- In a Synapse, a window variable other than `VizletWidth`, `VizletHeight` and the Synapse's own four, or `t`, is a "not available in a Synapse"
  error. An Engram's box reads those two and the Engram's own settings, and
  the error says so and names a Synapse for the rest (*Refactor slice 22a, 2026-12-25*). The formula of a Custom formula shape reads the
  same and `t` (*Refactor slice 22b, 2026-12-26*).
- A NeuroNode property or Synapse output has a type, and its expression must produce that type. A local takes
  whatever type its expression produces.
- **In a Synapse slot** (*Alan, 2026-12-06,
  [D33](DECISIONS.md#d33-engram-shapes-are-formulas-synapses-drive-their-settings)*), an input is read by its
  variable name as a plain name (`Axis1`), with no `in.` or other prefix, and never by the Signal wired to it, so
  rewiring a pin never breaks a formula. *Since D43 (Render slice 13b, 2026-12-14):* that name is the input's one
  name, and a wired input takes it from its source (a Signal's user-given name, else `Axis1`); when the source is
  renamed or replaced, the input and the Synapse's formulas are renamed with it, so a formula still never breaks. The only dotted name is `engram.<name>`: that slot's or shape setting's
  value as it came in on the Engram the Synapse is changing (`engram.Colour`, `engram.Radius`). Names are one word with capitals, like input variables: a setting labelled "Outer radius" is `engram.OuterRadius` (*Alan, 2026-12-06*).
- *Settled by Krondor, 2026-12-12, StarCalc slice 5b:* `engram.<name>` exists only in a slot; in a local or an
  output it is an error, since those run once per Synapse. `engram` on its own is an error that asks for a name.
  `engram.<name>` must name something at least one Engram on the Object pins has (a common slot such as
  `Colour`, or a shape setting; the glow is `glia.OuterGlow` since Refactor slice 18d); otherwise it is an error. It may share a name with a function: `engram.Length`
  is not `length()`.
- *Refactor slice 9, 2026-12-25 ([D69](DECISIONS.md#d69-kinesis-placing-and-moving)):* `kinesis.<name>` is the number on the Kinesis of the Synapse:
  `PositionX`, `PositionY`, `Rotation`, `ScaleX`, `ScaleY`, `PivotX` or `PivotY`. The rules for `engram.<name>` hold for it. Without a Kinesis on the
  Synapse it is an error that says so. `engram.X`, `engram.Y` and `engram.Rotation` are gone.
- *Refactor slice 15a, 2026-12-26 ([D70](DECISIONS.md#d70-glia-effects)):* `glia.<name>` is the number on the Glia of the Synapse,
  read the same way: for now only `glia.Opacity`. Without a Glia it is an error, "`glia.Opacity` needs a Glia on this Synapse"
  (`CompileErrorKind::NoGlia`), and a name a Glia does not have is "a Glia has no `…`" (`UnknownGliaField`). `glia` is a
  reserved name. `engram.Opacity` is gone. *Since slice 15b:* also `glia.ShadowAlpha`, `glia.ShadowX` and `glia.ShadowY`, numbers,
  and `glia.ShadowColour`, a colour.
- *Alan, 2026-12-15:* when `engram.<name>` differs from an Engram field only by capitals, it is still an error
  (names stay case-sensitive), and the message names the field meant: "no Engram on this Synapse has `colour`; did
  you mean `engram.Colour`?" (`CompileErrorKind::EngramFieldCase`).

These rules are the strict starting point and may be relaxed before 1.0 (see
[Decisions — D9](DECISIONS.md#d9-no-compatibility-obligations-before-10)).

**Runtime failures.**
- Division by zero, an infinite result or a NaN result (for example `sqrt(-1)` or `ln(0)`) fails the expression.
  Nothing infinite or NaN ever reaches a NeuroNode property.
- `%` keeps the sign of the left operand, as in the C family: `-7 % 3` is `-1`. `x % 0` fails, like division
  by zero.
- `round` sends halves away from zero: `round(2.5)` is `3`, `round(-2.5)` is `-3`.
- `clamp(x, min, max)` with `min` greater than `max` fails.

### Functions and evaluation

*Settled by Krondor, 2026-11-27.*

- **Arity.** `min` and `max` take two or more numbers: `max(a, b, c)`. Every other function takes exactly the
  arguments shown in this document. A wrong count is an error found as the expression is typed.
- **Angles are radians**, as in the C family. `deg(x)` turns radians into degrees and `rad(x)` turns degrees into
  radians: `sin(rad(30))` is `0.5`. *Alan, 2026-12-06 (D33):* angles a user types into an Engram setting or a
  Synapse slot (Start angle, Sweep, Rotation) are degrees, clockwise from right, so `Rotation = deg(atan2(Y, X))`.
- **`atan2(y, x)`** takes `y` first, as in the C family, and returns radians.
- **`exp(x)`** is e to the power x. **`sign(x)`** is `-1`, `0` or `1`. There is no `pow()`: write `a ^ b`.
- **Short-circuiting.** `? :` evaluates only the branch it picks, and `&&` and `||` stop as soon as the result is
  known, as in the C family. So `b != 0 ? a / b : 0` never fails, and a `smooth()` in a branch that is not taken
  does not advance that frame.
- **Number equality is exact**, as in the C family: `0.1 + 0.2 == 0.3` is `false`. To compare with a tolerance,
  write it out: `abs(a - b) < 0.001`.

*Settled by Krondor, 2026-12-04, StarCalc slice 3:*

- **Infinite and NaN are caught at every step**, not only in the final value: after every operator and function,
  and on every variable read. So `1e308 * 10 > 0` fails instead of giving `true`, and an input, or `aspectRatio`
  in a window of zero height, that is not a finite number fails whatever reads it.
- **Division by zero is its own failure**, `0 / 0` included, separate from an infinite result. `map(v, inMin,
  inMax, outMin, outMax)` with `inMin` equal to `inMax` maps from an empty range, so it fails as a division by
  zero.
- **Colors are 8 bits a channel.** `rgba()` and color `lerp` round each channel to the nearest of the 256 steps:
  `rgba(0.5, 0, 0, 1)` is `#800000`. Number `lerp` does not clamp its factor: `lerp(0, 10, 1.5)` is `15`.

## Local (Intermediate) Expressions

*For 0.5 locals are called **Variables** (slice 5, [D72](DECISIONS.md#d72-one-kind-of-synapse-and-only-its-drawing-comes-out)). How they work does not change. What does: a Synapse has no outputs, so a calculation cannot be passed to another Synapse, and each Synapse that needs it has its own line.*

A Synapse can define **local expressions** — named computed values evaluated before its outputs and slots, and available within them exactly like variables. Locals let a complex calculation be written once and referenced multiple times, instead of repeating it in every output and slot that needs it.

**Evaluation order** (each time the Synapse re-evaluates; see [When things run](signals-and-synapses.md#when-things-run-change-driven-evaluation)):
1. Inputs are read from the Signals and Synapses wired into it
2. Time variables are updated
3. Locals are evaluated top to bottom — each local can reference locals defined above it
4. Outputs are evaluated, then each slot once per Engram, using all inputs and locals

*Alan, 2026-12-11 ([D40](DECISIONS.md#d40-neuronodes-run-no-starcalc-synapse-outputs-fall-back-to-their-types-default)):* since D26 a NeuroNode is a blank pane with no property expressions and no locals, so StarCalc runs only in Synapses. *Since Refactor slice 22b (2026-12-26)* it also runs for the formula of a Custom formula shape, and the NeuroNode context is gone.

**Scope:** locals are per [Synapse](signals-and-synapses.md#synapses). A local defined in one Synapse is not visible to others. A calculation that more than one needs belongs in a Synapse of its own, as an output wired to the others (this replaces the roadmap's Vizlet-wide shared locals). Of the window, a Synapse has only `VizletWidth` and `VizletHeight`.

**Locals do not remember** (*Alan, 2026-12-06, [D33](DECISIONS.md#d33-engram-shapes-are-formulas-synapses-drive-their-settings)*). A local is a pure calculation: it cannot read its own last value, so there is no user-written toggle (`on = rising(Press) ? !on : on` is not allowed). Controller buttons are momentary, and StarVizion shows the input rather than toggling things. Memory lives in the source (a chat Signal that keeps its last lines) or inside built-in functions (`smooth()`, `rising()`, `spin()`).

**In the editor:** locals appear as an editable list above the outputs in the Selected Node panel. Each row is a name and an expression field; rows can be added, removed, and reordered.

## Parametric Evaluation

*Built 2026-12-26 as the **Custom formula** shape (Refactor slice 22b, [D76](DECISIONS.md#d76-starcalc-in-both-editors)). It replaces what stood here: a shape's formula reads no inputs, no Variables and no time. Anything that moves goes through a Synapse.*

The formula is a text of lines, each `name = something`:

```
r = Size * (1 + Wobble * sin(t * Petals * 2 * pi))
x = cos(t * 2 * pi) * r
y = sin(t * 2 * pi) * r
```

- **`x` and `y`** are where the outline is, in logical pixels, for a `t` from 0 to 1. Both are needed. All lines run once for each of the `Steps`. A closed outline has `Steps` points and goes back to the first; an open one has `Steps` points with both ends included.
- **A line that names a setting sets it:** `Size = 40`, `Closed = false`, `Petals = Size / 5`. It is the same value as in the setting's box: changing one changes the other.
- **Any other line** is a value for the lines below it, a number or on/off. A name is used once.
- **It reads** the lines above, the shape's settings, the values the user added, `t`, `pi`, `e` and functions. `VizletWidth`, `VizletHeight` (*since 2026-12-27, D86*), `time`, `deltaTime`, `smooth()`, `rising()` and `spin()` are refused with a message that says to use a Synapse. *Krondor had settled this for `smooth()` (2026-11-27) and `rising()` (2026-12-11): each step would count as a frame.*
- **An error says which line it is on.** An empty line is skipped. There are no comments.
- **When it is wrong** nothing is drawn, and Problems lists it. When it fails only for what a Signal gives, the shape is drawn as it is without the Signal, and Problems lists it.

## Error Handling

An invalid expression is flagged in the editor with a visual indicator on the node. A failed expression on one node does not affect other nodes.

**At runtime** (*settled by Krondor, 2026-11-24*), a failure is handled once, where a Synapse is evaluated (since D40; the rules below first described NeuroNode properties). Whatever draws an Engram always receives a plain value and never checks for failure itself:
- A property whose expression fails keeps its **last good value**, so the overlay does not flicker.
- If the expression has never succeeded, the property takes its fixed default value. For a text property that is `""`.
- A local that fails fails every expression that uses it, and each of those falls back the same way.
- The Synapse is flagged for the editor, and the error is logged when it starts, not on every frame.

*Settled by Alan, 2026-12-11, StarCalc slice 5a ([D40](DECISIONS.md#d40-neuronodes-run-no-starcalc-synapse-outputs-fall-back-to-their-types-default)), for a Synapse's locals and outputs:*
- **"Uses" means reads.** An expression fails because of a failed local only when it reads that local on that evaluation, so `fire ? ratio : 0` with `fire` off does not fail while `ratio` does. This is the short-circuiting rule, and D39's branch rule, applied to locals.
- **An output's fixed default is its type's**, the same as an unwired input's (D29): `0`, off, white (`#FFFFFF`) or `""`.
- **A local or output that does not compile** never runs. The editor flags it; an output that does not compile holds its default, and an expression that names a local that does not compile fails to compile as an unknown name.
- A failure is logged again only if it stops and later starts again.

*Settled by Alan, 2026-12-11, StarCalc slice 5b ([D41](DECISIONS.md#d41-engram-slots-memory-per-engram-a-missing-setting-fails-one-engram-a-gradient-is-kept)), for a Synapse's slots, each run once for every Engram
on the Object pins:*
- **A slot that fails keeps its last good value for that Engram**, or else the Engram's own value, as a blank slot
  leaves it. Other Engrams and other slots are not affected.
- **Reading a setting the Engram does not have** (`engram.Width` on an Ellipse) fails the slot for that Engram
  only, and Problems shows a warning. A slot *driving* a setting the Engram does not have leaves it alone, with no
  warning (D33).
- **Reading `engram.Colour`** always gives a colour. *Until Refactor slice 17b (2026-12-27)* an Engram could have a gradient, and
  reading it kept the Engram's own value; the gradient is on the Glia now, laid over whatever colour the row gives.

## Program Data

Fields announced by providers and plugins arrive as [Signals](signals-and-synapses.md#plugin-signals) and are used the same way as a controller axis — for example ship status, cargo load or current game mode from the Elite Intel plugin, or any field a third-party provider offers for another game. Which fields exist depends entirely on which providers are running; StarCalc itself knows no game.

---

## Variable Contract

Every StarCalc expression evaluates inside a context — a set of named variables and functions available at evaluation time. The editor exposes all of these to the user; expressions can reference any variable or function listed here.

### Input Variables

*For 0.5: a Synapse's names come from the Signals on its property rows (slices 5 and 6, [D66](DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box)). It has no unwired inputs of its own and reads no other Synapse's outputs ([D72](DECISIONS.md#d72-one-kind-of-synapse-and-only-its-drawing-comes-out)). The rules for names stand.*

Inputs are named as [D43](DECISIONS.md#d43-graph-connections-are-puzzle-pieces-a-pins-name-is-its-formula-name) says. In a Synapse, an unwired input is named by the user; a wired input is named by what feeds it (a Signal by its user-given name, else `Axis1`; another Synapse's output by that output's name) and follows it, the Synapse's formulas with it. A name already taken gets `_2` and on (`Axis1_2`). In a NeuroNode, each input pin is wired to a Synapse output, or to a Signal directly when no processing is needed. Controller Signals are numbered and carry no meaning ([Signals](signals-and-synapses.md#controller-signals)); naming a Signal in the Signals panel is where the user gives one, and the inputs it feeds take that name. The expression references the input by that name.

| Input Kind | Value Type | Range |
|---|---|---|
| Axis | float | −1.0 to 1.0 |
| Button | boolean | true / false |
| Hat switch | boolean | true / false — each hat direction is a separate button |

Hat switches are treated as individual buttons regardless of how the hardware reports them: every hat exposes four boolean bindings, up, right, down and left, and a diagonal holds two of them (*settled 2026-12-04, Input slice 1; see [Signals](signals-and-synapses.md#controller-signals)*). StarVizion does not treat hat switches as axes or POV values.

**"Regardless of how the hardware reports them" is doing real work here.** Confirmed 2026-09-06: the hardware
reports a hat as a single 4-bit value (`0–7`, plus null for centred), never as booleans. The expansion into
per-direction booleans is StarVizion's translation to perform, done once in the input layer: each hat direction is published as its own button Signal.

StarVizion reads hats through SDL3, which reports a hat as four direction bits, a diagonal being two of them set, so
StarVizion and BindForge now share one hat model: four directions, a diagonal two held together. A Vizlet that wants
a diagonal as its own state writes it in a Synapse, for example `up && right`.

If an expression references a variable that has not been bound, it fails validation. An unbound variable is a hard error, not a silent default.

*Settled by Krondor, 2026-12-04, StarCalc slice 2:* "bound" here means **declared**: a NeuroNode's input pin or a Synapse's named input exists, whether or not anything is wired into it yet. A pin that is not wired uses its pin default ([D29](DECISIONS.md#d29-model-slice-1-plan-wires-in-the-vizlet-engram-size-script--locals-and-four-ui-asks)); wiring is the app's concern, not StarCalc's. A name that is not a declared input, a local above it, a constant or a window or time variable is one "unknown name" error.

### Window Variables

*Built 2026-12-25 (Refactor slice 6): `VizletWidth` and `VizletHeight` are readable in every Synapse, and since slice 23e (2026-12-27, [D86](DECISIONS.md#d86-the-engram-editor-previews-the-engram-alone-and-an-engram-does-not-read-the-vizlets-size)) nowhere else ([D66](DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box), [D67](DECISIONS.md#d67-an-engram-is-only-a-shape-and-its-look)).*

They are the only two. `width`, `height`, `centerX`, `centerY` and `aspectRatio` went with slice 22b; the names stay reserved.

### Time Variables

Time variables enable animation — behaviour that changes over time with no input required: total elapsed seconds since the Vizlet started (`time`), and elapsed seconds since the previous frame (`deltaTime`). Both are read-only and monotonic. On a Vizlet's first frame `time` and `deltaTime` are both `0` (*settled by Krondor, 2026-11-27*). Example: a dot that pulses in size using a sine wave of elapsed time.

### Helper Functions

In addition to the standard math functions above, StarCalc provides:

| Function | Description |
|---|---|
| `clamp(x, min, max)` | Restrict a value to a range |
| `lerp(a, b, factor)` | Linear interpolation from a to b by the given factor. `a` and `b` are two numbers or two colors (see [Color Values](#color-values-in-expressions)) |
| `map(v, inMin, inMax, outMin, outMax)` | Remap a value from one range to another — for example, translating a raw axis range into a pixel range in one call |
| `smooth(value, speed)` | Exponential smoothing that damps sudden changes over time; `speed` is a unitless strength value from 0.0 (no smoothing) to 10.0 (heavy, slow, floaty smoothing) |
| `format(number, decimals)` | Convert a number to text with a fixed number of decimal places: `format(0.756, 1)` is `"0.8"` (see [Text Values](#text-values)) |
| `rgba(r, g, b, a)` | Build a color from four numbers, each 0.0 to 1.0 (see [Color Values](#color-values-in-expressions)) |
| `length(x, y)` | Distance from the centre, `sqrt(x^2 + y^2)`: how far a stick is pushed in any direction |
| `rising(onoff)` | True only on the moment an on/off value goes from off to on (see below) |
| `dark(colour, amount)` | A darker shade of a color: `amount` 0 leaves it unchanged, 1 is black |
| `walkx(t, x1, y1, x2, y2, ...)` | The X of the place `t` of the way around these points, in straight lines and back to the first. Two or more points (*Refactor slice 22b, 2026-12-26*) |
| `walky(t, x1, y1, x2, y2, ...)` | The Y of the same place |
| `spread(which, how many, distance)` | An even space between things around the middle: `(which - (how many + 1) / 2) * distance / how many`. `spread(column, columns, SynapseWidth)` spaces columns over the Synapse (*Refactor slice 20, 2026-12-27*) |
| `pick(which, first, second, ...)` | The value at that place, from 1: `pick(copy, Button1, Button2)`. Numbers, on/off, colours or text, all of one type. Only the one picked is worked out. Any other `which`, 1.5 too, is an error while it runs (`EvalError::NothingToPick`) (*Refactor slice 40a, 2026-12-28*) |
| `spin(value, speed)` | An angle that keeps turning while `value` is not 0, `speed` degrees a second when `value` is 1 (see below) (*Refactor slice 22c, 2026-12-29*) |
| `deadzone(value, size)` | 0 while `value` is within `size` of 0, then growing evenly to 1 where `value` is 1: for a stick that does not rest at exactly 0 (see below) (*Refactor slice 22c, 2026-12-29*) |

*`length`, `rising` and `dark`: Alan, 2026-12-06 ([D33](DECISIONS.md#d33-engram-shapes-are-formulas-synapses-drive-their-settings)).*
`rising()` keeps state the way `smooth()` does: each call remembers whether its value was on last time, and a formula
can neither read nor set that memory. It is true for exactly one frame, the frame the value turns on.

*Settled by Alan, 2026-12-11 ([D39](DECISIONS.md#d39-rising-and-dark-the-details-starcalc-slices-4-and-5-needed)):*
- `rising()` is false on its first frame, even if the value is already on: opening a Vizlet with a button held is
  not a press.
- In a branch not taken, `rising()` stops watching, as `smooth()` does. If the value turned on meanwhile and is still
  on when the branch is taken again, it fires then.
- `dark(colour, amount)` multiplies red, green and blue by `1 - amount` and keeps alpha. `amount` is clamped to 0
  to 1, never an error.

**`smooth()` behaviour** (*settled by Krondor, 2026-11-24, leaning to performance*):
- Each `smooth()` call in an expression keeps its own state, in a slot fixed when the expression is compiled. Two calls in one expression never share it, and a frame costs no lookup.
- On its first frame it returns its input unchanged, so nothing slides in from 0.
- `speed` 0.0 returns the input unchanged. Higher values damp harder.
- The damping uses `deltaTime`, so it feels the same at 90 Hz and 144 Hz.
- **Mapping** (*settled by Krondor, 2026-11-27*): `speed` sets a time constant τ = `speed` × 0.1 seconds, so `10`
  covers 63% of a sudden change in about 1 second. Each frame the output moves toward the input by
  `1 - e^(-deltaTime / τ)` of the remaining gap. `speed` below 0 counts as 0 and above 10 as 10.
- On the first frame `deltaTime` is `0`, which fits: the first frame returns the input unchanged anyway.
- **In a slot, each Engram remembers separately** (*Alan, 2026-12-11, [D41](DECISIONS.md#d41-engram-slots-memory-per-engram-a-missing-setting-fails-one-engram-a-gradient-is-kept)*): a slot runs once per Engram on the
  Object pins, so `X = smooth(Axis1, 3)` keeps one memory per Engram and moves each the same, once a frame.
  `rising()` follows the same rule.

**`spin()` behaviour** (*Alan, 2026-12-28 and 2026-12-29, [D93](DECISIONS.md#d93-spin-adds-up-over-time); built in Refactor slice 22c*):
- It starts at 0, and each frame adds `value * speed * deltaTime` degrees, so it turns as fast at any frame rate. A negative value turns the other
  way, and at 0 the angle stays where it is.
- The number keeps counting past 360, and below 0. Who wants 0 to 360 writes `% 360`.
- It remembers as `smooth()` does: each call, each Engram and each copy has its own angle. In a branch not taken it stands still. When the Synapse is
  changed it starts again at 0.
- It works wherever `smooth()` does, in a Variable too **(ours)**. A Variable runs once for the Synapse, so Engrams that read it turn together.

**`deadzone()` behaviour** (*Alan, 2026-12-29, D93; full stick staying full: Krondor, 2026-12-29*):
- Past `size` it gives `(abs(value) - size) / (1 - size)` with the sign of `value`. So there is no step at the edge, and full stick still gives 1.
- It is meant for a value from −1 to 1. A `size` below 0 counts as 0, and with 1 or more it always gives 0 **(ours)**.
- It remembers nothing, so an Engram's formulas may use it too.

**Evaluated every frame** (*settled by Krondor, 2026-12-11, StarCalc slice 4; `spin()` too since 2026-12-29*). An expression that calls `smooth()`, `spin()`
or `rising()` is ticking, like one that reads `time`, for as long as it holds the call (D22 asks only "while a
`smooth()` has not settled"). `rising()` needs this to be true for one frame only: evaluated only when its value
changes, it would stay true until the button is released. Stopping once every `smooth()` has settled needs a
threshold for "settled" and is left for later; evaluating a few expressions a frame costs little, and only a value
that changed is redrawn (D21).

### Reserved Names

`width`, `height`, `centerX`, `centerY`, `aspectRatio`, `VizletWidth`, `VizletHeight`, `SynapseWidth`, `SynapseHeight`, `SynapseX`, `SynapseY`, `time`, `deltaTime`, `t`, `pi`, `e`, `true`, `false` cannot be used as input-binding or local names (locals too: *settled by Krondor, 2026-12-04, StarCalc slice 2*, following "Names are strict"). Function names cannot either. `t` is how far along the outline of a Custom formula shape a step is. `engram` is reserved too (*D33, 2026-12-06*): it starts the `engram.<name>` names in Synapse slots. So are `copy`, `copies`,
`column`, `columns`, `row` and `rows` (*Refactor slice 20, 2026-12-27*), which have a value only in the Multiplier box; elsewhere they
are an error that says so (`CompileErrorKind::OnlyInCopies`). So is `Pressed` (*Refactor slice 40a, 2026-12-28,
[D100](DECISIONS.md#d100-one-look-for-many-buttons)*): the line of that name in the Multiplier box, which a property row can read too. In a Variable it is an error
(`CompileErrorKind::PressedOutsideRow`).

### Built-in Constants

`pi` and `e` are available in all expressions with no setup required.

### Color Values in Expressions

Colors are their own value type, written bare with no quotes (*settled by Krondor, 2026-11-24*): `#FF8800` or `#FF880080`. `#RRGGBB` is fully opaque. Expressions can produce a color conditionally, for example `fire ? #FF0000 : #00FF00` for a color that switches with a button state. Colors can be compared with `==` and `!=` and chosen with `? :`. They take part in no arithmetic.

Colors can also be computed (*settled by Krondor, 2026-11-27*):
- **`rgba(r, g, b, a)`** builds a color from four numbers from 0.0 to 1.0. A channel outside that range is clamped
  to it, so `rgba(throttle, 0, 0, 1)` works with an axis's −1.0 to 1.0 range.
- **`lerp(colorA, colorB, factor)`** blends two colors channel by channel, alpha included:
  `lerp(#00FF00, #FF0000, heat)` fades from green to red. For colors the factor is clamped to 0.0 to 1.0.

### Text Values

*Settled by Krondor, 2026-11-24.*

Text properties, such as a Text primitive's content, take text values:
- **Literals** are written in double quotes: `"Speed: "`.
- **`+` joins** two texts: `"Speed: " + format(speed, 1)`.
- **Numbers become text only through `format()`.** `"Speed: " + speed` is a type error.
- **`format(number, decimals)`** takes a whole number of decimals from 0 to 10. Anything else (negative,
  fractional or larger) fails the expression (*settled by Krondor, 2026-11-27*).
- **Numbers are formatted US-style** whatever the operating system's locale: `.` for decimals and no thousands separator, so `format(1234.5, 2)` is `"1234.50"`. The first release is not localized (see [Decisions — D10](DECISIONS.md#d10-the-first-release-is-not-localized)).
- **A failed text expression** shows its last good text, or `""` if it has never had one (see [Error Handling](#error-handling)). StarCalc has no null.

*Settled by Krondor, 2026-12-21, StarCalc slice 7:*
- **`format()` sends halves away from zero**, as `round()` does: `format(2.5, 0)` is `"3"`, `format(-2.5, 0)` is
  `"-3"` and `format(0.15, 1)` is `"0.2"` (printing the binary number half to even would give `"2"` and `"0.1"`). It
  rounds the number as stored, so `format(1.005, 2)` is `"1.00"`: `1.005` is held as `1.00499…`.
- **`format()` never shows `-0`:** `format(-0.04, 1)` is `"0.0"`, so a value at rest that wobbles around zero does
  not flicker between `-0.0` and `0.0`.
- **Decimals outside 0 to 10, or not whole,** fail with "`format()` takes a whole number of decimals from 0 to 10".
- **Text is built without allocating on every frame.** Joining and `format()` write into buffers kept with each
  expression in its Synapse's state, so building text allocates only when it grows longer than any before it.
