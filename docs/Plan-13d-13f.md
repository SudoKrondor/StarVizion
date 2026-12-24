# Plan: Render 13d to 13f (the Synapse node of Mockup E)

> **Closed, 2026-12-24.** 13d and 13e are built and are how the app works today. 13e gets no separate check, since slice 5
> of the [refactor brief](build-plan/refactor.md) replaces it. Do not build 13f from here: its parts are in slices 5, 7
> and 26a, and output flyouts are dropped.

*Claude, 2026-12-17. Kept up to date as the slices go.*

## Status
- Answers recorded: `decisions/Synapse-Answers-2026-12-17.md`, D48, notes in `ui-layout.md` and `signals-and-synapses.md`, the brief (`build-plan/render.md`). Mockup E copied to `mockups/Synapse-Mockup-E.html`.
- **13d, names: built and committed 2026-12-17.**
- **13e, the Engram properties box and the Outputs box: built 2026-12-17**, fmt, clippy and tests pass. Waiting for
  Alan's check and commit, and the answers in `decisions/Questions-for-Alan-13e.md`.
- 13f, pickers, outline and ants: after 13e.
- Undo (slice 7): proposed after 5b, question 4.

## 13d as built
- Kind tags after each title, small spaced capitals (Mockup E): SIGNAL, ENGRAM, SYNAPSE / MOTOR SYNAPSE / SENSORY SYNAPSE, NEURONODE, VIZLET. They replace PLAIN / MOTOR / SENSORY; a NeuroNode keeps LIVE / STATIC after its tag (question 1).
- + Synapse, + Engram, + NeuroNode open the new title for typing, name selected; Enter or a click away keeps it, Escape keeps the default.
- A click on a piece's name opens it in place; a drag still takes or pulls off the piece. Signal → its `.svdevice` (blank gives `Axis1` back); Engram, Synapse drawing, NeuroNode layer → that item; value output → a StarCalc name; a filled slot → the piece plugged in; an unwired input → the input and its formulas.
- The Vizlet's socket reads "drop a NeuroNode here".
- Code: `graph_view.rs` (`Kind`, `NameOf`, `GraphPin::name_of`), `pieces.rs` (`show_field`, stable piece ids), `graph_editor.rs` (`Naming`, `rename`, `kind_tag`), `node_panel::rename_input` made crate-visible, `app.rs` passes the device names mutably.
- Tests: kind per node, what each piece renames, Enter and Escape on a new title, a click opens a piece, a click against a drag on a filled slot, renaming items, outputs, inputs and Signals, blank and unchanged names.

## 13e as built
- The Synapse node is two halves of one width (330 px each). Left: the **Engram properties** box, one row per
  property of the Engrams plugged in (Position X, Position Y, Fill colour, then under "+ More" Glow, Opacity,
  Rotation, Text and each shape setting), "only" notes when not every Engram has it, the Engram notches with ×, then
  "drop an Engram here". Right: the **Outputs** box, then "+ output here" with #, on/off, colour wheel and A.
- *Alan, 2026-12-18:* "+ More" is split into two buttons of half the width. **More** shows every row (again: the
  usual ones). **Filled only** shows just the rows in use, with a Signal, a value or a typed formula on them
  (again: every row); a Signal or value let go on the Synapse off its rows then shows every row, so there is
  somewhere to drop it. Each Synapse node keeps its view in the graph (`Node::rows_view`: `usual`, `all`,
  `filled`), saved with the Vizlet.
- *Alan, 2026-12-18:* the halves are no longer the same width. "+ output here" is a narrow dashed column: "Output"
  at the top, then #, on/off, colour wheel and A stacked; a click adds the output row above it. The Outputs side is
  as wide as its widest output row or that column (`outputs_width`), and the Engram properties side gets the rest:
  `PROPERTIES_WIDTH` (330) until resized, down to `SMALLEST_PROPERTIES` (180).
- No Engram: no box and no draw piece, a short line saying so, "drop an Engram here" and the outputs.
- A row is a slot for one Signal or one Synapse value: dropped on, it becomes an input named after it, and the row's
  formula is made for it (`Axis1`, `-Axis1` inverted, `(Button1 ? 1 : 0)` on a number row, `Axis1 > 0` on an on/off
  row). Dropped on a row with something on it, it takes its place. The chip shows the piece: drag it off, × unplugs it
  (the row stays), click renames it. A row with a formula and no piece shows "ƒ" and the formula's start; otherwise
  "not wired" (Alan, 2026-12-18: now "No Signal Connected"). ƒ opens the formula under the row, typed on Enter or a click away; a typed formula keeps the Signal
  on the row ("changed by hand"). Wrong is red, and listed in Problems as before.
- An Engram leaving a Synapse (× on its notch, pulled off, its node deleted, or an edit in the Selected Node pane)
  takes off every row no Engram still reaching the Synapse has, with what was plugged onto it and its wire
  (`synapse_rows::drop_rows_without_engram`, run after every graph edit; Alan, 2026-12-18). A row another Engram still
  has keeps its Signal. The Signal nodes stay on the graph, unplugged.
- X and Y: the round button with the arrows inverts (dark when inverted); the square button beside ƒ switches Fit
  (8 arrows) and Pixels (4 × 4 dots), its tooltip naming the state. "Normalised" is "Fit" in the model and files.
- Outputs: type button (# number; the on/off button is the switch, click flips a literal `true`/`false`; colour shows
  a literal colour; A text), one text box `name = value or formula` committed on Enter or a click away, ƒ opens a
  bigger box, the pull-off piece with × inside on the left. × also unplugs every row the output fed. New outputs are
  Out1, Out2 and so on.
- Kinds: no Engram is SYNAPSE (even with a Signal), an Engram alone is MOTOR, an Engram and a Signal is SENSORY.
- The draw piece sits at the right of the title bar. The summary footer is gone from Synapses. The Signal socket
  ("drop a Signal or value here") is gone.
- Model: `Slots::rows` (`RowInput { field, input, inverted }`) remembers which input is on which row; `Units::Fit`.
  Old files with `normalised` or without `rows` do not load (no compatibility before release); the format-1 upgrade
  writes the new shape.
- Not in 13e (13f): pickers and flyouts (the Fill colour and type buttons only show their state), a button or axis on
  a colour row, the Outline row, ants, icons for the rows under "+ More" (they show their name).
- Code: `synapse_rows.rs` (rows, plugging, outputs), `graph_editor/synapse_node.rs` (drawing both halves),
  `graph_view.rs` (`SynapseView`, `PinRole::Row`/`Half`, `DropEdit::Row`, `Unwire::Row`), `pieces.rs`
  (`show_removable`, `paint_row`, hidden pins), `synapse_check.rs` (`formula_errors`, `ErrorCache`).
- Drawing: egui-snarl draws pins one by one, so input 0 draws the whole left half and output 0 the whole right half,
  noting where each row, notch and output piece is; the other pins hand those places back to egui-snarl for the
  wires. The draw piece is drawn with the title, after the pins, so its wire uses last frame's place (one frame late
  when the node moves).
- Tests: rows only for the two-axis dot, a Synapse's value on a row, refusals, a Signal replacing another and ×
  leaving the row, × on a notch, Out1 / Out2 and × on an output unplugging the row it fed, the chip's click against
  drag, the kinds, the row formulas, wrong formulas per Engram.

## Open questions (in `decisions/Questions-for-Alan-13e.md`)
- 1 How a constants Synapse feeds another. 2 Driven rows under "+ More". 3 Inputs on no row. 4 A Signal on a colour
  row before 13f.

## Open questions (in `decisions/Questions-for-Alan-13d.md`, "New questions")
- 1 NeuroNode tag. 2 A name the Library already has. 4 Where Undo goes.
- 3 Renaming a title after creation: Alan chose A, double-click (2026-12-18). Built: a double-click on any node's
  title opens it for typing, Enter or a click away keeps it, Escape drops it; a Signal's title renames the Signal on
  its device, the Vizlet node's title renames the Vizlet as its tab does. A drag on the title still moves the node.

## Next: 13f
- Starts after Alan has checked and committed 13e, and answered `decisions/Questions-for-Alan-13e.md`.
