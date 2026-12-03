# Proposed Synapse additions to Krondor's docs

*Draft for Alan, 2026-12-03. A proposal to discuss with Krondor; none of it is applied to his docs yet.*

## How to read this

Each item names the doc and the section it belongs in, then gives the proposed text or change. Items marked
**⚠ Conflict** change something Krondor has already written or settled. Items marked **Open** need a decision from
Alan and Krondor before the text can be final.

Docs reviewed (on `main`): `docs/starcalc-expression-engine.md`, `docs/vizlet-and-node-system.md`, and for
context `docs/build-plan/starcalc.md` and `docs/roadmap.md`.

## What we agreed, in one picture

```
Input layer (controllers, provider/plugin data, local socket)
   │  publishes named Signals
   ▼
Synapses (written in StarCalc, or built by drag-and-wire; Synapses can feed Synapses)
   │  named outputs
   ▼
NeuroNodes (canvas layers; take data from one or more Synapses; redraw only when an input changes)
   │
   ▼
Vizlet (a window holding one or more NeuroNodes)
```

No hard limits for now: a performance readout plus soft warnings.

## The big picture for Krondor

Krondor's design has no layer between inputs and NeuroNodes. Inputs bind straight onto a NeuroNode, and all
processing lives in that node's own formulas and private "locals". Synapses add that missing middle layer. The good
news is that StarCalc itself barely changes: the language, types, functions, error rules and `smooth()` all carry
over. What changes is **where** formulas live (in shareable Synapses, not only inside one node) and **when** they run
(when something changes, not every frame).

Summary of conflicts with Krondor's current text:

| # | Krondor's current design | Our design | Where |
|---|---|---|---|
| C1 | StarCalc expressions are "evaluated per frame"; Live NeuroNodes "update every frame" | Change-driven: re-evaluate and redraw only when an input changes | StarCalc intro and evaluation order; NeuroNode Modes |
| C2 | Bindings go straight from a device input or provider field to a NeuroNode | Inputs publish Signals; NeuroNodes take data from Synapses (a direct binding can stay as a shortcut) | Binding a NeuroNode; Input Variables |
| C3 | Locals are the only place for reusable intermediate maths, scoped to one NeuroNode | Synapses are the reusable processing unit, shared across nodes and Vizlets | Local Expressions; roadmap "Vizlet-wide shared locals" |
| C4 | Provider fields are "Future" telemetry expressions | Provider data is just another Signal, same as a controller axis | Telemetry Expressions (Future) |
| C5 | Hat switches and inputs are bound per NeuroNode | Same expansion, but it happens once in the input layer and is published as Signals | Input Variables |

---

## A. New doc: `docs/synapse-system.md`

Recommended: give Synapses their own doc rather than spreading the concept across the StarCalc and Vizlet docs.
The other docs then link to it. Proposed text:

> # StarVizion — Signals and Synapses
>
> ## Signals
>
> The input layer turns every source of data into **Signals**: named values that change over time. A controller
> axis, a button, each direction of a hat switch, a keyboard key, and every field a provider or plugin announces
> (for example ship status from Elite Intel, or data another program pushes over the local socket) is a Signal.
> A Signal has a name, a source, and one of StarCalc's four types: number, boolean, color or text. Axes are numbers
> from −1.0 to 1.0. Buttons and hat directions are booleans.
>
> Signals carry no processing. They are the raw, live values exactly as the source reports them.
>
> ## Synapses
>
> A **Synapse** is a processing piece. It takes one or more inputs, filters, transforms or combines them, and
> publishes one or more named outputs. Examples: a deadband on a twitchy axis, a jitter stabilizer, averaging two
> throttles, turning a button into a toggle, or converting fuel percent into a warning color.
>
> - **Inputs** are Signals or the outputs of other Synapses. Each input is given a variable name inside the Synapse,
>   the same way a NeuroNode names its bindings today.
> - **Outputs** are named StarCalc expressions. Each output has a fixed type (number, boolean, color or text).
> - **State.** A Synapse may remember past values through stateful functions such as `smooth()` (see the StarCalc
>   doc). Each use of a Synapse keeps its own state.
> - **Synapses feed Synapses.** A Synapse's output can be another Synapse's input, so processing can be built up in
>   steps. A loop (a Synapse that feeds back into itself, directly or through others) is an error found in the
>   editor, not while running.
> - **Window-independent.** A Synapse does not belong to a window, so window variables (`width`, `height`,
>   `centerX`, `centerY`, `aspectRatio`) are not available inside it. `time` and `deltaTime` are.
>
> ## Building a Synapse
>
> A Synapse can be built two ways, and both produce the same thing:
>
> - **Scripting.** The user writes the Synapse's outputs as StarCalc expressions, with locals for in-between steps.
> - **Visual.** The user drags function and operator blocks onto a canvas and wires them together, like Unreal
>   Blueprints. Each block is a StarCalc function or operator, so a visual Synapse compiles to the same engine as a
>   typed one.
>
> A user can switch a Synapse between the two views. *(Open: whether every typed Synapse can always be shown as a
> graph and back without loss.)*
>
> ## Where Synapses live
>
> *(Decided by Alan, 2026-12-03.)* Synapses live in StarVizion-wide libraries, not inside a Vizlet, so one "Stabilized
> Pitch" Synapse can feed NeuroNodes in many Vizlets. The user's own Synapses live in the User Library, and shipped ones in
> the Template Library (see [Libraries](#e-templates-for-everything-a-user-builds)). A Vizlet that uses a Synapse carries a copy of it when exported, so a shared Vizlet
> still works on someone else's machine.
>
> ## When things run: change-driven evaluation
>
> StarVizion does not recalculate everything every frame. Each frame:
>
> 1. The input layer publishes the Signals that changed.
> 2. Synapses that depend on a changed Signal, or on a changed Synapse output, re-evaluate, in dependency order.
>    A Synapse whose output comes out the same as last time does not pass the change on.
> 3. NeuroNodes whose inputs changed re-evaluate their property expressions and are redrawn.
> 4. Everything else keeps its last result and is not redrawn.
>
> Some things change on their own over time: anything that reads `time` or `deltaTime`, and a `smooth()` that has
> not yet settled. These are **ticking** and are evaluated every frame while they tick. A `smooth()` stops ticking
> once its output reaches its input.
>
> ## Performance
>
> There are no hard limits on the number of Synapses, how deeply they chain, or how many NeuroNodes use them. The
> editor shows a performance readout (for example evaluation time per Synapse and per Vizlet, and how many things
> are ticking) and gives soft warnings when something is expensive. *(Open: the warning thresholds.)*
>
> ## Failures
>
> A Synapse output that fails keeps its last good value, or its type's default if it never succeeded, exactly like
> a NeuroNode property today. Everything downstream keeps working with that value. The Synapse is flagged in the
> editor, and every NeuroNode that depends on it shows a warning, so the user can trace a problem back up the chain.

---

## B. Changes to `docs/starcalc-expression-engine.md`

### B1. Opening paragraph (top of doc) — ⚠ Conflict C1

Current: "StarCalc is StarVizion's built-in expression evaluation system ... evaluated per frame."

Proposed:

> StarCalc is StarVizion's built-in expression language. It is used in two places: inside **Synapses**, where it
> filters, transforms and combines Signals (see "Signals and Synapses" in `synapse-system.md`, the new doc proposed in section A), and in **NeuroNode
> properties**, where it turns Synapse outputs into position, size, color and text. Expressions are parsed once and
> re-evaluated only when something they read has changed (see "When things run" in `synapse-system.md`, the new doc proposed in section A).

And in Expression Syntax, change "StarCalc expressions are evaluated per frame" to "StarCalc expressions are
evaluated when their inputs change, or every frame while they read time."

### B2. Expression Syntax, "Input references" bullet — ⚠ Conflict C2

Proposed: "**Input references:** user-named variables bound to a Signal or a Synapse output (numbers, booleans,
colors or text)."

### B3. Local Expressions — ⚠ Conflict C3

Keep locals, but reposition them. Proposed addition at the end of the section:

> Locals are for in-between steps that belong to one expression set. A calculation that more than one NeuroNode
> needs, or that cleans up an input (deadband, smoothing, combining), belongs in a Synapse instead, where every
> NeuroNode and Vizlet can use it. Synapses have locals too, with the same rules.

Replace the 4-step "Evaluation order within a frame" with:

> **Evaluation order.** When a NeuroNode re-evaluates (see "When things run" in `synapse-system.md`, the new doc proposed in section A):
> 1. Its bound values are read from the Synapses and Signals it uses
> 2. Window and time variables are updated
> 3. Locals are evaluated top to bottom; each local can reference locals defined above it
> 4. Property expressions are evaluated using all variables and locals
>
> A Synapse evaluates the same way, without step 2's window variables.

The scope paragraph's link to "Vizlet-wide shared locals" should point to Synapses instead (see D1).

### B4. New section after Local Expressions: "StarCalc in Synapses"

> ## StarCalc in Synapses
>
> A Synapse's outputs are StarCalc expressions, written and checked exactly like NeuroNode properties. The
> differences:
> - A Synapse's variables are its named inputs (Signals or other Synapse outputs), its locals, `time`,
>   `deltaTime`, `pi` and `e`. Window variables and `t` are not available.
> - Each output has a declared type, and its expression must produce that type. This is checked as it is typed.
> - Stateful functions such as `smooth()` keep their state per Synapse.

### B5. Parametric Evaluation

Add one sentence: "The sweep runs when the NeuroNode re-evaluates, not every frame. A Parametric shape that does
not read time or a changing input is swept once and then reused."

### B6. Error Handling

Add: "A Synapse output that fails behaves like a property that fails: it keeps its last good value, or its fixed
default. NeuroNodes that use it are flagged with a warning that names the Synapse."

### B7. Telemetry Expressions (Future) — ⚠ Conflict C4

Replace the section (no longer "future" in our model) with:

> ## Program Data
>
> Data from other programs (provider plugins such as Elite Intel, or programs that push data over the local
> socket) arrives as Signals, the same as a controller axis. Synapses and NeuroNodes use it the same way. StarCalc
> itself knows no game.

This keeps Krondor's D7 rule ("StarCalc knows no game") intact.

### B8. Variable Contract → Input Variables — ⚠ Conflicts C2, C5

Current: "Input variables are per-NeuroNode and user-named — the user ... maps it to a physical device input."

Proposed:

> Input variables are user-named. In a Synapse, each named input is bound to a Signal or another Synapse's
> output. In a NeuroNode, each binding names a Synapse output, or a Signal directly when no processing is needed.

Keep Krondor's hat-switch text, but say that the expansion happens once in the input layer: "Each hat direction is
published as its own boolean Signal."

Keep "an unbound variable is a hard error." Add: "Removing or renaming a Synapse output that something uses is
flagged in every place that uses it."

### B9. Helper Functions — new stateful processing functions (Open)

To make Synapses useful for the cleanup jobs we described, propose adding these. Each keeps its own state like
`smooth()`. Names and exact behaviour are for Alan and Krondor to settle.

| Function | What it does |
|---|---|
| `deadband(v, width)` | Returns 0 while `abs(v)` is under `width`, and rescales the rest so the output still reaches ±1 |
| `hysteresis(v, low, high)` | Boolean that turns on above `high` and only turns off below `low`, so a value near a threshold doesn't flicker |
| `toggle(button)` | Flips between true and false each time `button` goes from false to true |
| `rising(b)` / `falling(b)` | True only on the change where `b` turns on (or off) |
| `hold(b, seconds)` | Stays true for `seconds` after `b` was last true |
| `rate(v)` | How fast `v` is changing, per second |
| `average(v, seconds)` | Moving average over the last `seconds` |

Note: `deadband` without state is already possible with today's functions; the table puts it here because users
will look for it by name.

### B10. Reserved Names

No new reserved names are needed if Synapse outputs reach a NeuroNode through bindings (as proposed in C1 below).
**Open (Q3):** whether expressions may refer to `SynapseName.output` directly. That would need `.` in names,
which Krondor's finished lexer does not allow.

---

## C. Changes to `docs/vizlet-and-node-system.md`

### C1. Binding a NeuroNode — ⚠ Conflict C2

Replace the source-type table with:

| Source Type | Description |
|---|---|
| Synapse | A named output of a Synapse from the User Library (see "Signals and Synapses" in `synapse-system.md`, the new doc proposed in section A) |
| Signal | A raw Signal from the input layer: a controller axis, button or hat direction, a keyboard key, or a field from a provider, plugin or the local socket. Use this when the value needs no processing |

Add:

> Binding a Signal directly is a shortcut for the simple case. It is the same as a Synapse that passes the value
> through unchanged, and the editor offers to turn it into a Synapse when the user wants to add processing.

This keeps Krondor's quick "bind-on-demand" workflow intact.

### C2. NeuroNode Modes — ⚠ Conflict C1 (the two modes themselves agree)

*Alan, 2026-12-03:* a NeuroNode does not need inputs. With none it is a **static** layer: a background, a picture,
or any fixed artwork in the Vizlet that never reacts to input. The moment an input is attached, it becomes an
**active** NeuroNode.

**This matches Krondor's design.** He already has exactly two modes, **Static** (no bindings) and **Live** (one or
more bindings), inferred from whether the node has bindings, with no mode switch to set. So the doc only needs the
words "Synapse" and "redraw" worked in. *Decided by Alan, 2026-12-03:* the input-driven mode is named **Live**,
matching Krondor.

*Decided by Alan, 2026-12-03:* **StarCalc is the single place all NeuroNode behaviour lives.** A layer gets no
animation settings outside StarCalc. A glow that pulses, a "breathing" effect or a brightness wash across a
background is done in StarCalc, from an expression or Synapse that runs on `time` alone and needs no data. This
agrees with Krondor's design, where every primitive property is already a StarCalc expression and a Static node may
read `time` and window size.

Proposed text for the section's opening:

> A NeuroNode has two modes, set only by whether it has inputs:
>
> - **Static:** no inputs. The layer is fixed artwork: a background, a bitmap, a grid, tick marks, a frame. It is
>   drawn once and redrawn only when the Vizlet is resized. It does not take data from any Synapse or Signal.
> - **Live:** one or more inputs, each bound to a Synapse output or a Signal. Attaching the first input makes the
>   node Live, and removing the last one makes it Static again. A Live node re-evaluates and redraws only when one of
>   its bound values changes.

Live mode, current: "The node updates every frame." That is the part that conflicts (C1) and is replaced by the
text above.

Add to the Static bullet:

> A Static layer can still animate, but only through StarCalc: its properties may read `time` and window size
> (for example a glow whose brightness follows a sine of `time`), or it may use a time-only Synapse such as a
> "Breathe" or "Pulse" template. A Static layer that reads no time is drawn once. One that reads time is redrawn
> every frame while it animates. There are no animation settings outside StarCalc.

*Decided by Alan, 2026-12-03:* **only real data makes a NeuroNode Live.** There is a firm wall between the two
modes: a picture, a grid, or a time-only script such as a pulsing glow keeps a layer Static. A layer becomes Live
only when something it uses traces back to a Signal (controller or program data). The editor works this out by
following the Synapse chain. Data-free scripts can be used on Live layers too, so a Live throttle bar can also
pulse.

Two kinds of Synapse follow from this (*names decided by Alan, 2026-12-03*):

- **Sensory Synapse**: reads at least one Signal, directly or through another Synapse. Using one
  makes a NeuroNode Live.
- **Motor Synapse**: reads no data, only `time` and constants (Pulse, Breathe, Brightness Wash).
  It can be used on Static and Live layers and never changes a layer's mode.

The kind is never set by hand. StarVizion works it out from what the Synapse reads.

Proposed replacement for Krondor's sentence "The mode is not an explicit setting — it is inferred from whether the
node has any input bindings":

> The mode is not an explicit setting. A NeuroNode is Live if any value it uses comes from data, meaning a Signal,
> or a Synapse that reads a Signal anywhere up its chain. Otherwise it is Static, even if it animates with time or
> uses data-free Synapses.

⚠ This changes Krondor's rule ("any binding makes it Live") and should be agreed with him.

### C3. Authoring Workflow: NeuroNode-First, Bind-on-Demand

Add one paragraph:

> When a layer needs to react, the user picks a Synapse from their User Library, copies one from the Template Library, builds a new one, or binds a raw Signal.
> Processing (smoothing, deadbands, combining inputs) belongs in Synapses, so several layers and Vizlets can share
> one cleaned-up value instead of each repeating the same maths.
>
> *UI (Alan, 2026-12-03):* a node-graph editor. A Signals panel has one tab per device and per input plugin
> (for example Elite Intel). The user wires Signals into Synapses, Synapses into NeuroNodes, and NeuroNodes into the
> Vizlet, all inside StarVizion. See [StarVizion-Data-Flow.md section 9](StarVizion-Data-Flow.md#9-ui-building-it-inside-starvizion)
> and the mockup [mockups/StarVizion_Mockup_v2_Graph.html](mockups/StarVizion_Mockup_v2_Graph.html).

### C4. Primitives → common properties

Change "In Live mode, any property can be expression-driven against live input" to "against bound Synapse outputs
and Signals".

### C5. Device Disconnect Behaviour

Add: "The Synapses that use a disconnected device's Signals are flagged, and StarVizion follows them downstream to
find the affected Vizlets." Krondor's close-and-soft-save behaviour can otherwise stay as written.

### C6. New subsection "Redraw and performance" under Node System

> Each NeuroNode is its own canvas and is redrawn only when its own inputs change, so a busy layer does not force
> quiet layers to redraw. The Vizlet combines its layers in Z-order. There is no hard cap on NeuroNodes per Vizlet;
> the editor shows a performance readout and soft warnings instead.

---

## E. Templates for everything a user builds

*Decided by Alan, 2026-12-03:* everything a user would otherwise have to build from scratch comes with templates,
so a brand-new user never has to learn the bottom layer first. That includes starter templates that recreate what
Elite Intel and Frameshift Command show, so StarVizion becomes the visualizer for both (transport is Krondor's call: plugin, socket or file-watch).

**What Krondor has today:**
- Plugins can ship **Vizlet templates** that appear in the Vizlet palette, bound to the plugin's fields and using
  theme colour roles (`plugin-development.md` "Vizlet templates", D11).
- **CortexUnit** (`roadmap.md`): reusable, shareable Vizlet templates. Its design has not started and he marks it
  *low priority*. Its open question is what gets templated: a Vizlet, a NeuroNode, a group of nodes, or a HoloFrame.

**⚠ Conflict:** Alan wants templates to be a first-release feature covering every level, while Krondor has
general templates as low-priority roadmap work. Plugin-shipped Vizlet templates already fit Alan's idea and can
stay as they are.

**Proposed: new section in `docs/synapse-system.md`, or a new `docs/templates.md`** (and CortexUnit in
`roadmap.md` is either folded into it or pointed at it):

> ## Libraries
>
> *Decided by Alan, 2026-12-03.* The chain is:
>
> ```
> Incoming data (Signals) → StarCalc / Synapses → NeuroNodes → Vizlets
> ```
>
> StarVizion has two libraries:
>
> | Library | What it is |
> |---|---|
> | **Template Library** | Ships with StarVizion. Read-only. Holds template Synapses (Sensory and Motor), NeuroNodes (mostly Live, some Static) and Vizlets |
> | **User Library** | The user's own Synapses, NeuroNodes and Vizlets: everything they have made or copied |
>
> **Using a template makes a copy.** When the user picks a template, StarVizion copies it into the User Library.
> The user then tweaks the copy or wires it up, and the template itself never changes. Copying a Vizlet template
> also copies the NeuroNodes and Synapses inside it, so the whole thing can be adjusted.
>
> **The usual path.** Most users will start from a Vizlet template, tweak a few of its NeuroNodes and the
> Synapses feeding them, and end up with something like what shipped but their own.
>
> **One store, filtered by type.** Both libraries can be stored in one place. The editor filters by what fits
> where the user is working: when editing a NeuroNode it shows Synapses they can drag in, and when editing a Vizlet
> it shows NeuroNodes they can drag in.
>
> ## Templates
>
> StarVizion ships templates for everything a user builds, so nobody starts from an empty canvas. A template is a
> ready-made, working piece the user drops in and then adjusts. Placing a template makes the user's own copy, which
> they can edit freely without changing the template.
>
> | Level | Examples |
> |---|---|
> | **Synapse templates** | Deadband, jitter stabilizer, smooth, average two axes, button to toggle, threshold warning, and time-only effects such as Pulse, Breathe and Brightness Wash |
> | **NeuroNode templates** | Throttle bar, stick position dot, radial gauge, heading ring, numeric readout, button indicator, background grid, cockpit frame |
> | **Vizlet templates** | Complete windows built from NeuroNode and Synapse templates, such as a HOTAS input display or a ship status panel |
>
> **Starter sets.** StarVizion ships starter templates that recreate what Elite Intel and Frameshift Command
> display, fed by their data, so StarVizion works as the visualizer for both on day one.
>
> **Template inputs.** A template names the inputs it needs (for example "a throttle axis") rather than a
> specific device. When the user places it, the editor asks them to pick a Signal or Synapse for each input.
>
> **Who builds them.** The shipped templates are built by the StarVizion team (Alan, Krondor and Dominic) as they
> work on and test StarVizion, so the first set reflects what the team actually uses.
>
> **Templates live in the Template Library.** Placing one copies it into the User Library (see
> [Libraries](#e-templates-for-everything-a-user-builds)).
>
> **Where templates come from:** shipped with StarVizion, shipped by plugins (Krondor's existing Vizlet
> templates), or saved by the user from something they built. *(Open: whether users can share their own
> templates, which overlaps CortexUnit.)*

Open questions added: Q9 to Q11 below.

---

## D. Other docs that will need a line or two

These were not part of the review, so they are pointers, not finished text.

- **D1. `docs/roadmap.md`, "Vizlet-wide shared locals":** mark as superseded by Synapses.
- **D2. `docs/DECISIONS.md`:** add a decision recording the Signal → Synapse → NeuroNode → Vizlet chain,
  change-driven redraw, and no hard limits. Krondor numbers his decisions (D1–D19 at last check).
- **D3. `docs/build-plan/starcalc.md`:** slices 1 to 4 and 7 are unaffected. Slice 5 ("NeuroNode evaluation")
  should become "Synapse and NeuroNode evaluation" with change-driven evaluation and dependency order. This is the
  slice to agree on with Krondor before he builds it. Slice 2 (compile) needs a context that knows it is compiling
  a Synapse (no window variables).
- **D4. `docs/ui-layout.md`:** needs the graph editor layout from [StarVizion-Data-Flow.md section 9](StarVizion-Data-Flow.md#9-ui-building-it-inside-starvizion) (Signals panel, document tab per Vizlet, Selected Node and Vizlet Window panels, live window per Vizlet), a library panel (Template Library and User Library, filtered by type) and the Synapse editor (script view and graph view).
  Not reviewed yet.
- **D5. `docs/holoframes-and-persistence.md`:** where the User Library is saved and how Synapses travel with an
  exported Vizlet or HoloFrame. Not reviewed yet.

---

## Open questions for Alan and Krondor

- ~~Q1. Where do Synapses live?~~ *Decided 2026-12-03: StarVizion-wide. A read-only Template Library ships with
  StarVizion; the user's own Synapses, NeuroNodes and Vizlets live in a User Library (see Libraries).*
- **Q2.** Should locals stay alongside Synapses, or should all reusable maths move into Synapses?
- **Q3.** Can an expression name a Synapse output directly (`StabilizedPitch.value`), or only through a binding?
  The first needs a lexer change.
- **Q4.** Which stateful functions ship first (B9 list)?
- **Q5.** Must every typed Synapse convert to a visual graph and back without loss?
- **Q6.** What triggers the performance soft warnings?
- ~~Q7. Static/Live or "Active"?~~ *Decided 2026-12-03: Live.*
- ~~Q8. Time-only Synapse: Static or Live?~~ *Decided 2026-12-03: Static. Only real data makes a layer Live.*
- ~~Q12. Names for the two Synapse kinds~~ *Decided 2026-12-03: Sensory Synapse (reads data) and Motor Synapse
  (script only, no data).*
- **Q9.** Are templates a first-release feature at every level (Alan's direction), and does that replace
  Krondor's low-priority CortexUnit item?
- **Q10.** Which Elite Intel and Frameshift Command displays should the starter templates recreate first?
- **Q11.** Can users save and share their own templates in the first release?
