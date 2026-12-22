# Alignment changes, 2026-12-04

*Done overnight for Alan's review. Docs only: no Rust code changed, nothing committed or pushed, branch
`v1.0-vizlet-graph-editor` unchanged. Nothing was brought in from outside the repo.*

**Rule applied:** Alan's decisions win where they conflict with Krondor's docs or answer a question Krondor left
open. Krondor's material that does not conflict stays as he wrote it. The definitive mockup is
`docs/mockups/StarVizion_Mockup_v2_Graph.html`.

## What now says the same thing everywhere

- **Device input:** SDL3 through the `sdl3` crate, joystick API only (never gamepad), generic devices (axis 1..N,
  button 1..N, hats as direction buttons), identity VID + PID + serial with the path as tie-break, event-driven
  hot-plug, hidapi only as a fallback. D13's per-OS backends are superseded (new **D20**).
- **UI and rendering:** egui via eframe, wgpu, egui-snarl for the graph; redraw a Vizlet only when something changed;
  cache Static layers (new **D21**).
- **The chain:** numbered Signals (button, axis −1..1) → Synapses in StarCalc (Sensory / Motor) → NeuroNodes (Live
  only when data reaches them) → Vizlets with their own live window; evaluated on change (new **D22**, new design doc
  `signals-and-synapses.md`).
- **Libraries:** Template Library + User Library in the first release; **CortexUnit dropped** everywhere (new **D23**).
- **Editor UI:** Library view + graph Editor, autosave, Undo/Redo, no menus, no Save, settings gear, Ctrl+F, bottom
  bar Library / Output Log / Problems, no Signal Inspector or Device Input Monitor (new **D24**, `ui-layout.md`
  rewritten to match the mockup).

## Files changed

| File | What changed and why |
|---|---|
| `README.md` | Plugin templates appear in the Template Library (not "the palette"); `crates/input` row names SDL3 and Signals; new "Built with" section (egui/eframe, wgpu, egui-snarl, SDL3) |
| `docs/DECISIONS.md` | D13 marked "backend superseded by D20". New D20 (SDL3), D21 (egui/wgpu/egui-snarl, redraw on change), D22 (the chain, change-driven), D23 (libraries, CortexUnit dropped), D24 (editor, autosave, no menus). Each says who decided and when, per CLAUDE.md |
| `docs/signals-and-synapses.md` | **New.** The Signals and Synapses design doc (from Synapse-Doc-Additions section A, corrected to Alan's later decisions: numbered Signals, two controller types, SDL3, libraries, CortexUnit gone). Slices point here |
| `docs/vizlet-and-node-system.md` | NeuroNode Modes: Live only when data reaches it (Sensory Synapse or Signal), Static otherwise, Motor Synapses, re-evaluate on change. Authoring Workflow: wiring in the graph. Binding table: Synapse or Signal. Input Capture: SDL3, generic, change events instead of frame-rate polling, VID/PID + serial identity, SDL hot-plug events. New "Redraw and Performance" subsection. Disconnect: Device missing + Problems |
| `docs/starcalc-expression-engine.md` | Used in Synapses and NeuroNode properties; "evaluated per frame" → on change; evaluation order reads bound Synapses/Signals; locals point to Synapses instead of Vizlet-wide locals; "Telemetry Expressions (Future)" → "Program Data" (plugin fields are Signals); hat expansion done once in the input layer |
| `docs/ui-layout.md` | Top half rewritten to match the v2 mockup: two views, top bar, Library view (Vizlets, HoloFrames, properties, import/export), Editor view (Signals panel, document tabs, graph, right panel, Vizlet Window panel), bottom bar. Kept Krondor's Live Vizlet Context Menu, Expression Editing Design (now applies to the Synapse script view), Global Settings (now behind the gear, plus keyboard opt-in and theme), Mode-Based Visibility unchanged |
| `docs/holoframes-and-persistence.md` | Membership also via "Member of" on the Vizlet Window panel; Vizlet file contents include the graph and window kinds; autosave + Undo; Synapses travel with an export; 0.01 stores a Vizlet's Synapses in its own file |
| `docs/vr-overlay.md` | Rendering Pipeline: egui viewport per Vizlet, change-driven, Static layers cached. Open: prove egui viewports as transparent/click-through windows |
| `docs/roadmap.md` | CortexUnit removed (new "Dropped or superseded" list); Vizlet-wide shared locals superseded by Synapses; editor interaction / expression panel / toolkit questions marked superseded |
| `docs/plugin-development.md` | Plugin fields are Signals in the plugin's Signals tab; templates appear in the Template Library; CortexUnit open question replaced |
| `docs/overview.md` | Document map: Signals and Synapses, Data Flow, build plan |
| `docs/build-plan/README.md` | New "Path to 0.01" table: which slices from which sections, in what order, which can run side by side; no cap on slice count; Input, Model and Render marked in progress |
| `docs/build-plan/input.md` | **New brief** (Krondor's format): 1 Signals from SDL3 (next), 2 keyboard and mouse |
| `docs/build-plan/model.md` | **New brief**: 1 types and graph rules (next), 2 files and autosave (one file per Synapse, NeuroNode, Vizlet), 3 HoloFrames, 4 export/import |
| `docs/build-plan/render.md` | **New brief**: 1 app shell (next), 2 Signals panel, 3 graph editor, 4 Vizlet windows, 5 live evaluation (0.01 runs), 6 Library view, 7 Undo/Redo |
| `docs/build-plan/starcalc.md` | Goal says "evaluate on change"; slice 2 gains a Synapse context; slice 5 reshaped to "Synapse and NeuroNode evaluation" (marked as Alan's proposal to agree with Krondor); hand-off note |
| `docs/mockups/StarVizion_Mockup.html` | **Deleted** (Alan, answer 10). Git history keeps it |
| `docs/StarVizion-Data-Flow.md` | Status note (decisions now in the design docs; this is the reasoning record); D13 conflict marked resolved; axis range picked −1..1 (to confirm); CortexUnit resolved and **C7 row removed**; HoloFrame UI question answered; build-first list points to SDL3 and the slices. *Also contains the uncommitted edits from 2026-12-03/04 that were already in the working tree* |
| `docs/Synapse-Doc-Additions.md` | **Deleted** (Alan, answer 16); its content lives in `signals-and-synapses.md` and the design docs |
| `docs/decisions/Socket-Questions-for-Krondor.md` | "named signal" → Signals are numbered for controllers, named by the app for app data |
| `docs/mockups/StarVizion_Mockup_v2_Graph.html` | Vizlet Window panel: "Output: Desktop / Desktop+" replaced by D18's two switches, **Overlay** and **Capture window**, with the capture background; size note now says windows have no OS resize handles. Checked in a browser: no errors. *Also contains the uncommitted mockup edits already in the working tree* |

## Alan's answers (2026-12-04, morning) and what was done

| # | Answer | Done |
|---|---|---|
| 1 | −1..1 works, but depends on how SDL3 reports | Recorded in `signals-and-synapses.md` and the Input brief: Input slice 1 checks real data |
| 2 | Follow Krondor's conventions | `docs/slices/` and `build-plan/prototype.md` removed. The work is now slices in Krondor's section briefs (`input.md`, `model.md`, `render.md`, `starcalc.md`) plus a "Path to 0.01" order in `build-plan/README.md`, so his `/next-slice input` etc. work unchanged |
| 3 | As many slices as it needs | No cap, no "stretch" labels; written into the build-plan README |
| 4 | Depends on what the hat reports as buttons | Recorded: plain buttons stay buttons; an SDL hat expands to 4 or 8, settled in Input slice 1 from real devices |
| 5 | Close | Krondor's "close the affected windows on unplug" stays as written |
| 7 | Separate files if no render cost | No render cost (files are read once, rendering uses memory). Written into `holoframes-and-persistence.md`, `signals-and-synapses.md` and Model slice 2: one file each per Synapse, NeuroNode and Vizlet |
| 7b | A NeuroNode is always the size of its Vizlet window and resizes with it | Rule written into `vizlet-and-node-system.md` (Node System), `holoframes-and-persistence.md`, `ui-layout.md`; Model brief question removed; mockup right panel "Placement in window" renamed "Shape" with the rule stated |
| 7c | Shapes keep their proportions (a circle stays a circle in a rectangular Vizlet) | Written into `vizlet-and-node-system.md`: sizes scale with the shorter side `min(width, height)`, positions follow the window, leftover space stays empty |
| 8 | Separate: locked is position, click-through is state | Written into `ui-layout.md` and `vr-overlay.md` (Krondor's merge proposal marked dropped) |
| 10 | Delete the old mockup | Deleted |
| 13 | Show D20–D24 as Alan's decisions | Already written that way in `DECISIONS.md` |
| 6 | OK (StarCalc slice 5 reshape) | Stays as Alan's proposal for Krondor |
| 9 | Keep the simulator, as a Signal input plugin; add placeholder Signals for sharing | New "Simulator Signals" and "Placeholder Signals" in `signals-and-synapses.md`; export/import in `holoframes-and-persistence.md` and Model slice 4 use placeholders, listed in Problems; Simulator is Render and editor slice 8; `ui-layout.md` Signals panel and Problems updated |
| 11 | Cards are Plex-style posters, already in the mockup | No real difference: the mockup's card *is* Krondor's poster with the three corner icons. `ui-layout.md` now describes it that way |
| 12 | Drop grid snapping and alignment guides | Dropped from Global Settings |
| 15 | Elite Intel 1.2 has shipped, 2.0 coming | Root `README.md` status line updated |
| 16 | Keep Data-Flow, delete Synapse-Doc-Additions | `Synapse-Doc-Additions.md` deleted; links in Data-Flow point to `signals-and-synapses.md` |
| 14 | Bring the coding-standard change to Krondor | My edit to `CODING_STANDARD.md` is reverted; the change is listed below for Krondor |

## Engrams and graph groups (2026-12-04, evening)

Alan reworked what a NeuroNode draws while answering Krondor's Model slice 1 questions. Built in the v2 mockup first,
then written up:

| Change | Where |
|---|---|
| New node kind **Engram**: a stored drawing (shape + base look), no input pins | D26; `vizlet-and-node-system.md` (Engrams replaces Primitives; Binding a NeuroNode rewritten); `ui-layout.md` |
| **Synapse slots**: position, size, colour, glow, opacity, rotation; blank keeps the Engram's value; optional script; Draw output; Synapses chain; one Engram feeds several Synapses | D26; `signals-and-synapses.md` (Engrams and slots) |
| **NeuroNode = blank pane** with one Draw pin; no primitive, property expressions or pin defaults | D26; `vizlet-and-node-system.md`; `holoframes-and-persistence.md` |
| Engram files (`.engram.json`); groups stored in the graph | `holoframes-and-persistence.md`; Model slices 1 and 2 |
| **Graph groups**: box, collapse, copy, save to Library; Groups filter | D27; `ui-layout.md` (Graph Groups) |
| Library drawer filters: All, Synapses, Engrams, Groups, Vizlets | `ui-layout.md`; mockup |
| Build briefs | `build-plan/model.md` slices 1 and 2 rewritten, with a note on question answers; `build-plan/render.md` note for slices 3 and 4 |
| Mockup | Engrams have no pins; Synapse panel "What it changes"; chains XY Position → Edge Warning and Throttle Position → Throttle Warning; Breathe feeds a Synapse glow slot |

New open items (in `signals-and-synapses.md`): how far the Parametric Engram goes, units in look slots, slot syntax
(`.` in names), and whether one NeuroNode can take several Draw inputs.

**Synapse input defaults** (Alan, later the same evening, Model slice 1 question 4): every number or on/off Synapse
input has a default the user sets (0 / off unless set). It is read when nothing is wired, and when a placeholder Signal
feeds the input, which is what an exported or shared item has until the receiver drops their own Signal on it.
Written into `signals-and-synapses.md` (Synapses, Placeholder Signals) and the Model brief.

**Signal kind type in `model`** (Alan, Model slice 1 question 6): yes, as Krondor recommends, like the device identity
(D25). Recorded in the Model brief. Alan's rule: never adopt Krondor's recommendation by default, even on small
coding details; always show Alan what Krondor suggests and why, so he can decide.

**Model slice 1 question 7** (Alan): pin defaults as StarCalc literals, yes. Dates are sortable UTC timestamps
(ISO 8601, year to second), not Unix seconds. A shared format version in every file, in 0.01 (open: whether it tracks
StarVizion's version). Per-Vizlet game-mode visibility checkboxes in 0.01, with a mode-assigned HoloFrame taking
over. New D28; Model slices 1 and 2 and `holoframes-and-persistence.md` updated. All seven questions are now
answered.

## Model slice 1 plan answers (2026-12-05)

Krondor sent a revised Model slice 1 plan with nine decisions. Alan accepted all nine and added four asks.
Recorded as D29; reply for Krondor in `Model-Slice-1-Plan-Answers-2026-12-05.md`.

| Decision | Where |
|---|---|
| Every wire, positions, layer order (ordered NeuroNode ids, first = top) and groups in the Vizlet graph; ids on every part | D29; `holoframes-and-persistence.md`; Model brief |
| Engram size = main measure; a Synapse can drive a Bar's fill | D29; `vizlet-and-node-system.md`; `signals-and-synapses.md` |
| `jiff` for dates; `#RRGGBBAA`; opaque mode ids; white / empty text defaults; groups don't nest | D29; Model brief |
| Script = locals; Synapse editor on double-click | D29; `signals-and-synapses.md`; `ui-layout.md` |
| Colour picker | D29; `ui-layout.md` (Colour Picker) |
| Wanted game-mode list | `ui-layout.md` (Elite Dangerous Modes) |

## To bring to Krondor

1. **CODING_STANDARD.md, Concurrency and the Render Loop:** "StarCalc expressions are parsed once and evaluated every
   frame; keep it that way" → "parsed once and evaluated when what they read changes (every frame only while they read
   time); keep it that way. Redraw a Vizlet only when something it shows changed (D21, D22)."
2. **StarCalc slice 5 reshaped** to evaluate any expression set (Synapse or NeuroNode), with "when to evaluate" in
   the app (`build-plan/starcalc.md`).
3. **D20 to D24** in `DECISIONS.md`, and the design-doc changes listed above (conflicts C1–C6, C9, C10 from
   `StarVizion-Data-Flow.md`).
4. **Who owns the device identity type**, `input` or `model`. *Settled 2026-12-04 in Input slice 1: `model` (D25).*
5. **D26 and D27 (Engrams, Synapse slots, graph groups).** They replace the primitive on each NeuroNode, which the
   proof of concept and Model slice 1 were built around.

## Still open

- From before: app data transport (Krondor's call); whether app Signals carry colour and text; trackpads; BindForge
  friendly names; locals vs Synapses; naming a Synapse output in an expression; first stateful helpers; script ↔
  graph round trip; performance warning thresholds; first Elite Intel / Frameshift Command replicas; user template
  sharing.
