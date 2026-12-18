# Plan: Render 13d to 13f (the Synapse node of Mockup E)

*Claude, 2026-12-17. Kept up to date as the slices go.*

## Status
- Answers recorded: `Synapse-Answers-2026-12-17.md`, D48, notes in `ui-layout.md` and `signals-and-synapses.md`, the brief (`build-plan/render.md`). Mockup E copied to `mockups/Synapse-Mockup-E.html`.
- **13d, names: built 2026-12-17**, fmt, clippy and tests pass. Waiting for Alan's check and commit.
- 13e, the Engram properties box and the Outputs box: next, not started.
- 13f, pickers, outline and ants: after 13e.
- Undo (slice 7): proposed after 5b, question 4.

## 13d as built
- Kind tags after each title, small spaced capitals (Mockup E): SIGNAL, ENGRAM, SYNAPSE / MOTOR SYNAPSE / SENSORY SYNAPSE, NEURONODE, VIZLET. They replace PLAIN / MOTOR / SENSORY; a NeuroNode keeps LIVE / STATIC after its tag (question 1).
- + Synapse, + Engram, + NeuroNode open the new title for typing, name selected; Enter or a click away keeps it, Escape keeps the default.
- A click on a piece's name opens it in place; a drag still takes or pulls off the piece. Signal → its `.svdevice` (blank gives `Axis1` back); Engram, Synapse drawing, NeuroNode layer → that item; value output → a StarCalc name; a filled slot → the piece plugged in; an unwired input → the input and its formulas.
- The Vizlet's socket reads "drop a NeuroNode here".
- Code: `graph_view.rs` (`Kind`, `NameOf`, `GraphPin::name_of`), `pieces.rs` (`show_field`, stable piece ids), `graph_editor.rs` (`Naming`, `rename`, `kind_tag`), `node_panel::rename_input` made crate-visible, `app.rs` passes the device names mutably.
- Tests: kind per node, what each piece renames, Enter and Escape on a new title, a click opens a piece, a click against a drag on a filled slot, renaming items, outputs, inputs and Signals, blank and unchanged names.

## Open questions (in `Questions-for-Alan-13d.md`, "New questions")
- 1 NeuroNode tag. 2 A name the Library already has. 3 Renaming a title after creation. 4 Where Undo goes.

## Next: 13e
- Starts after Alan has checked and committed 13d, and answered the questions that touch it (2 and 3 affect titles and outputs).
