# Build plan

How StarVizion gets built: in **sections** (one per area of the product), each split into **slices** small enough
for one session. Each section has a brief, `docs/build-plan/<section>.md`. The brief carries what a long session
would otherwise keep in its head: what exists, what is next and what the last slice found. So every session starts
fresh from the brief, not from conversation history.

Start a session with `/next-slice <section>`.

## Version numbers

*Alan, 2026-12-22.* StarVizion's version is now **0.5** (`0.5.0` in the workspace `Cargo.toml`). Older notes that call
it 0.01, here and in the other docs, are out of date. "v1.0" in a branch name means the release we are working
toward, not the app's current version.

## The routine

1. **Check the branch.** `git fetch` and `git status -sb`. If the branch is behind its remote, pull first
   (`git pull --ff-only`). If the working tree has uncommitted changes, settle them before starting.
2. **Read.** This README, the section's brief, the design doc sections the slice depends on (end to end, not a
   search result), `docs/DECISIONS.md` and `docs/CODING_STANDARD.md`.
3. **Take the slice marked next.** If it is blocked, say why, name a slice that could be done instead, and ask.
4. **Plan, then wait.** State which slice it is and what it will produce. Show the **sources table**: every field,
   behaviour or file the slice touches, and where each comes from:
   - an existing crate, module or type, with its path
   - a design doc section
   - an external crate (call out new dependencies)
   - "to build"

   Flag anything the docs disagree about, and anything the slice needs from another crate or would add to the
   public `starvizion-provider-api`. The user approves the sources, not the code.
5. **Build that slice and nothing else.** Out-of-scope findings go into the brief's hand-off notes, not the code.
6. **Check.** Run `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` and
   `cargo test --workspace`, and fix what they report. Anything needing hardware (a controller, a headset) or the
   other OS, the user checks and reports back.
7. **Close the slice.**
   - In the brief, mark it **done** with the date and add a hand-off note at the top of the slice list. The note
     says what was decided and where it is recorded, what was found, and what the next slice needs.
   - Mark the following slice **next**, and update the brief's "Built" table.
   - Check that no doc the slice touched names a crate, module, type or file that does not exist.
   - Run the `change-summary` skill. What it writes to `change-summary.txt` is the commit message.
8. **Stop.** Name the next slice and do not start it. The next session starts fresh.

## Rules every section inherits

- **Nothing that works today may break,** except what a slice removes on purpose. Follow "Protecting what already works" in
  section 2.2 of [the refactor plan](../StarVizion-Refactor-Plan.md), and keep every way to play in section 2.1 working.
- **Krondor decides the Linux side** (Alan, 2026-12-24, [D79](../DECISIONS.md#d79-krondor-decides-the-linux-side)). What Alan says about Vizlet windows is about Windows.
  Ask Krondor, not Alan, about anything that is only about Linux. A fix for Linux must not change Windows. When the two
  cannot both be right, stop: Krondor and Alan work it out together, and Claude does not pick one. A change in code both
  use is checked on both before it counts as done.
- `CLAUDE.md` and `docs/CODING_STANDARD.md` apply in full. `docs/DECISIONS.md` wins over any design doc that still
  assumes Elite Intel as the host.
- One slice per session.
- A decision made while building is recorded, with its date, in the **design doc it belongs to**, not only in the
  brief. An architectural decision also goes into `docs/DECISIONS.md` with who decided it. A gap the design doc
  leaves open is settled there, not silently in code.
- Tests never need a controller, a headset or a running game. Logic sits behind seams so it can be tested without
  them.
- A new dependency is proposed in the sources table and approved before it is added.
- Claude never commits, pushes or merges. The user does.
- Commit messages come from the `change-summary` skill, both parts: the dev summary and the Testers summary. Release
  notes, tutorials and video narration are made from them later. Lines are not hard-wrapped, and the message ends with
  the attribution line Claude's instructions specify.

## Sections

### The 0.5 refactor comes first

*Alan, 2026-12-24.* Until version 0.5, the slices are those of the [refactor brief](refactor.md): `/next-slice refactor`. It
takes over the open slices of the Model, Render and StarCalc briefs. Those briefs stay as the record of what is built.
"Path to 0.01" and "Proof of concept" below are history.

### The older sections

In build order. A section can start once what it depends on has the slices it needs, not necessarily all of them.

### Proof of concept (before 0.01)

*Done 2026-12-04; removed 2026-12-05 by Render and editor slice 4, whose Vizlet windows replaced it.*

*Krondor, 2026-12-04; to go over with Alan.* The quickest way to find out whether the theory holds and how the UI
feels, before building the graph editor, Synapses, files or the Library view: move a real stick, watch a layer react
in its own transparent window, change a StarCalc expression and see the change at once. It also tests the riskiest
technical piece early: an egui viewport as a frameless, transparent, always-on-top Vizlet window (D21's "still to
prove").

| Order | Slice | Waits for |
|---|---|---|
| 1 | Input 1, Signals from SDL3 | none |
| 1 | Render and editor 1, App shell | none |
| 1 | StarCalc 2, Validation and compilation | none |
| 2 | Render and editor 2, Signals panel | Render 1, Input 1 |
| 2 | StarCalc 3, Evaluation | StarCalc 2 |
| 3 | Render and editor 9, Proof-of-concept Vizlet | Render 2, StarCalc 3 |

What the proof of concept leaves out on purpose: the graph, Synapses (Signals bind straight to a layer, the
pass-through shortcut in D22), saving, Undo, the Library view. Those follow the Path to 0.01 below once Krondor and
Alan have tried it. Every slice above is also on the Path to 0.01, except Render 9, whose window code Render 4 takes
over.

**Questions it should help answer** (for the next Matrix call):

- **The starter kit.** Proposal: 2D, not meshes. Every output (desktop window, OBS source, VR overlay) is a flat
  image, and 3D models would need a 3D engine of their own. The kit is Template Library Vizlets that come with
  artwork (wheel and pedals, HOTAS, gamepad, gauges), wired to placeholder Signals; users drop in their own Signals and
  may swap the images. Art made in Blender can come in as pre-rendered images or sprite sheets (one frame per angle).
  Real 3D could be a plugin later.
- **What Bitmap would need** for that kit, beyond `vizlet-and-node-system.md` today: a pivot point for rotation, SVG
  next to PNG, clipping or revealing by a value (a pedal that fills), and a frame index for sprite sheets.
- **StarCalc in use.** Whether one expression per property (`rotation = wheel * 450`) feels right to type, and how
  much of it templates and the graph should hide.

### Path to 0.01

0.01 is the first build that runs end to end: a controller's Signals show live, the user wires two axes through a
Synapse into a Dot, and the Dot moves in its own transparent window. It takes these slices from four sections. Within
a section the brief's order holds; across sections, a slice waits only for the ones it names. There is no cap on the
number of slices: a slice that does not fit one session is split.

| Order | Slice | Waits for |
|---|---|---|
| 1 | Render and editor 1, App shell | none |
| 1 | Input 1, Signals from SDL3 | none |
| 1 | StarCalc 2, Validation and compilation | none |
| 1 | Model 1, Types and graph rules | none |
| 2 | Render and editor 2, Signals panel | Render 1, Input 1 |
| 2 | StarCalc 3, Evaluation | StarCalc 2 |
| 2 | Model 2, Files and autosave | Model 1 |
| 3 | StarCalc 5a, Synapse evaluation | StarCalc 3 (slice 4, `smooth()`, can wait) |
| 4 | StarCalc 5b, Engram slots | StarCalc 5a, and its open questions |
| 3 | Model 5, Engram shapes and Synapse slots (D33) | Model 2, and the Shape Presets questions |
| 3 | Render and editor 3, Graph canvas | Render 2, StarCalc 2, Model 2 |
| 4 | Render and editor 10, Selected Node panel | Render 3 |
| 4 | Render and editor 4, Vizlet windows | Render 3 |
| 4 | Render and editor 12, Native shapes (D37) | Render 4, Model 5 |
| 5 | Render and editor 5a, Live evaluation | Render 4, Render 10, Render 12, StarCalc 5b, Model 5 |
| 6 | Render and editor 5b, Unplugged devices (D42) | Render 5a |

*2026-12-07 (D36):* 0.01's presets are drawn natively in Rust, as long as rounded corners, star points and polygon
sides still work as settings, so StarCalc 6 (Parametric sweep) is not on this path. A preset that cannot be drawn
natively is drawn through its formula, which would put StarCalc 6 on this path before Render 5; Alan is told before
that happens. *2026-12-11 (D37):* Model 5 draws Ellipse, Rectangle and Text; Render 12 draws the other shapes.
*2026-12-12:* Render 12 drew every preset natively, so StarCalc 6 stays off this path.

Slices with the same order number can run in separate sessions on the same day.

| Section | Brief | Crate | Design doc | Depends on | Status |
|---|---|---|---|---|---|
| **Refactor to 0.5** | `refactor.md` | all | `StarVizion-Refactor-Plan.md`, D58 to D80 | the slices below, as built | **in progress** |
| StarCalc | `starcalc.md` | `crates/starcalc` | `starcalc-expression-engine.md` | none | paused for the refactor |
| Input | `input.md` | `crates/input` | `vizlet-and-node-system.md` (Input Capture), `signals-and-synapses.md` | none (backend decided: SDL3, D20) | paused for the refactor |
| Model and files | `model.md` | `crates/model` | `vizlet-and-node-system.md`, `holoframes-and-persistence.md`, `signals-and-synapses.md` | none for slice 1 | paused for the refactor |
| Render and editor | `render.md` | `crates/render`, `crates/starvizion` | `ui-layout.md`, `vizlet-and-node-system.md`, `vr-overlay.md` | Input, Model, StarCalc per slice (toolkit decided: egui/eframe, wgpu, egui-snarl, D21) | paused for the refactor |
| Plugins | `plugins.md` | `crates/provider-api` | `DECISIONS.md` D8, `plugin-development.md` | Model; starts with the D8 spike | not started |
| Elite Intel plugin | `elite-intel.md` | `plugins/elite-intel` | `DECISIONS.md` D4, D7 | Plugins, Elite Intel 2.0 instrumentation | not started |
| Packaging | none: slices 51 to 53 of `refactor.md` | `packaging`, `.github/workflows/release.yml` | `DECISIONS.md` D114, D6 | a runnable app | built; 51 and 52 to be checked with the next tags |

When a brief is written, set its status here to "in progress". When its last slice is done, set it to "done".

*For the packages (code-integrity review, 2026-12-12; done in slice 51 of `refactor.md`, by `packaging/notices.sh`):* the setup `.exe` and the AppImage must ship the
licence notices of third-party components, among them the bundled fonts (SIL Open Font License and the Ubuntu Font
Licence), `option-ext` and `symphonia` (MPL-2.0) and `aws-lc-sys`. On Linux StarVizion needs ALSA's library (`libasound2`, `alsa-lib`). See the README's Licence section.

*For the Plugins and Elite Intel plugin briefs (code-integrity review, 2026-12-12):* `crates/provider-api` gets
`#![forbid(unsafe_code)]`; `plugins/elite-intel/Cargo.toml` drops its unused `starvizion-provider-api` dependency
until it uses it.

*For the Render and editor brief (Alan, 2026-12-12; near release, after 0.01, not on the Path to 0.01):* an
Excel-style formula helper in the Synapse editor: autocomplete with argument hints, click a pin or Signal to insert
its name, an fx-style function wizard and friendly error hints; plus user documentation for StarCalc. Alan gives the
design details later; no slice is written or built yet.

## Writing a new brief

Writing a brief is a slice of its own: read the section's design doc end to end, write the brief and stop. Create
`docs/build-plan/<section>.md` with these parts, in this order:

1. **Goal.** What the section delivers, in a few lines, in the product's vocabulary.
2. **Sources.** The design doc sections and `DECISIONS.md` entries the section rests on.
3. **Built.** A table of what exists: path, what it is, and the slice that made it. It starts empty or lists the
   scaffold.
4. **Open questions.** Gaps or contradictions in the design docs that a slice must settle, each naming the slice
   that will settle it. Settled answers move into the design doc, and the question is removed here.
5. **Slices.** Numbered, in build order, with hand-off notes at the top, newest first. Each slice has:
   - a status: **next**, **todo**, **blocked** (with what blocks it) or **done** (with the date)
   - what it produces, in one or two lines
   - how it is known to be done: the tests or behaviour that show it
   - what it depends on, if anything beyond the previous slice

   A slice should fit one session. If it cannot be described in a few lines, split it. Exactly one slice is
   **next** at a time.
6. **Out of scope.** What belongs to another section or to the roadmap, so slices do not drift into it.

Then update the section's row in the table above.
