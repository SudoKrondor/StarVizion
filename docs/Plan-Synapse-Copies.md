# Plan: Synapse copies

> **Dropped, 2026-12-24.** Never built. Do not build it: the Copies switch and the Multiplier box replace it ([D73](DECISIONS.md#d73-copies-and-the-multiplier), slice
> 20 of the [refactor brief](build-plan/refactor.md)).

*Asked by Alan, 2026-12-18. Plan only: nothing is built until the questions in
`docs/decisions/Questions-for-Alan-Copies.md` are answered. The answers go into a new D51 in `docs/DECISIONS.md`.*

## What it is

A Synapse sends each Engram plugged into it out a number of times, its **Copies** count, default 1. Its row formulas
can read `copy` (which copy this is) and `copies` (how many there are), so each copy can be placed, sized or coloured
differently. A radar is one ellipse Engram, one Synapse, Copies = 4, and the rows:

- Width: `VizletWidth * copy / copies`
- Height: `VizletHeight * copy / copies`

With `copy` counted from 1 (question 2), that draws rings at 1/4, 2/4, 3/4 and 4/4 of the window.

## Steps

1. **Model** (`crates/model/src/synapse.rs`): `Synapse` gains `copies`, a whole number of at least 1, saved in its
   file. It is left out of the file when it is 1, as `rows_view` is, so existing Synapse files load unchanged. A
   setter refuses 0 and anything over the limit (question 4).
2. **StarCalc** (`crates/starcalc`):
   - `copy` and `copies` become built-in names, like `time`: numbers, readable in row formulas.
   - Both join the reserved names, so no input, local or output can be called that.
   - In an output's formula or a local, `copy` is an error: "copy is only for rows; an output has one value for all
     copies". `copies` stays readable there (question 6).
   - Evaluation is told the copy number for each Engram it works out rows for.
3. **Runtime** (`crates/starvizion/src/synapse_step.rs`):
   - A step with Copies N works out its rows N times for each Engram plugged in, with `copy` 1 to N, and sends out N
     Engrams for each one.
   - Each copy keeps its own memory for `smooth()` and `rising()`.
   - The order the copies are sent out in, and so drawn in, follows question 5.
   - Nothing past the step changes: a NeuroNode or the next Synapse already takes a list of Engrams.
4. **Synapse node** (`crates/starvizion/src/graph_editor/synapse_node.rs`): a small **Copies** number box (question
   3 for where). It keeps what is typed on Enter or a click away, Escape puts it back, and 0 or a non-number is
   refused, as the Vizlet node's boxes do. A change is saved with the Synapse.
5. **Formula checks**: rows that read `copy` work with any count; the formula check knows both names, so the box
   turns red only for a real mistake.
6. **Panes**: the Selected Node and Vizlet Window panes stay as they are and do not show Copies.
7. **Docs**: D51 with Alan's answers; rows in `docs/build-plan/model.md` and `docs/build-plan/render.md`; the name
   list in the StarCalc doc gains `copy` and `copies`.

## Tests

- **Model:** Copies is saved and read back, left out of the file at 1, and 0 or over the limit refused.
- **StarCalc:** `copy` and `copies` are known in rows, `copy` is refused in outputs, and both are refused as names.
- **Runtime:** the radar, one ellipse with Copies 4 and Width `VizletWidth * copy / copies`, draws four ellipses at
  50, 100, 150 and 200 for a 200-wide Vizlet, and follows a resize. A second Synapse after it sees four Engrams.
  `smooth()` keeps separate memory per copy.
- **Editor:** typing 4 in the box changes the Synapse in the library; 0, -1 and text put the box back.

## Not in this plan

A count that changes while running (question 1), a per-notch count, and copies of a whole NeuroNode.
