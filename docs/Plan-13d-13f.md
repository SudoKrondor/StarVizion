# Render 13d: names (plus recording the 2026-12-17 answers)

## First: record the answers (docs only)
- `docs/Synapse-Answers-2026-12-17.md`: Alan's answers 1 to 11, ×, scope and the Undo gap, word for word.
- `docs/DECISIONS.md` D48 "The Synapse node: Engram properties box, Outputs box, Fit / Pixels", Alan, 2026-12-17; D43's "drag a pin into a slot box" and D33's slot list marked as replaced.
- `ui-layout.md` and `signals-and-synapses.md` get the parts that change them (kinds, constants Synapse, one Signal per row, colour Signals).
- `docs/build-plan/render.md`: the old 13d (drag a pin into a formula) is dropped; new 13d names, 13e box + Outputs, 13f pickers / outline / ants, all before 5b. Undo (slice 7) placed after 5b, before release, as it depends on nothing here.
- Copy Mockup E to `docs/mockups/Synapse-Mockup-E.html` and name it as the reference, Mockup C retired.

## 13d produces
- Kind tags after the title, small and spaced as in Mockup E: SIGNAL, ENGRAM, SYNAPSE / MOTOR SYNAPSE / SENSORY SYNAPSE, NEURONODE, VIZLET. They replace today's PLAIN / SENSORY / MOTOR / LIVE / STATIC badges.
- Name on creation: + Synapse, + Engram, + NeuroNode open the new node's title as a text field, text selected; Enter or a click away keeps it, Escape keeps the default.
- Rename on the piece: a click on a piece's name (a drag still pulls it off) opens it for typing. Signal → its `.svdevice` name; Engram, Synapse drawing, NeuroNode layer → that item's name; a Synapse output → the output's name and every formula reading it. A click on a filled slot renames the piece plugged in.
- The Vizlet node's socket reads "drop a NeuroNode here".

## Sources
- Title, badge: `graph_view.rs` (`Badge`, `Tint`), `graph_editor.rs` (`show_header`, `badge_look`) → kind tags, to build.
- Creation: `graph_editor.rs` `add_node`, toolbar → title editing state, to build.
- Click vs drag on a piece: `pieces.rs` `show` (senses both already, 13c) → to build.
- Signal names: `device_names.rs` `set_signal_name`; outputs: `pin_names::rename_in_formulas`, `pin_names::sync`; items: Library insert as the panel's `name_field` does.
- Socket text: `graph_view.rs` line 387. Look: Mockup E `.kind`. Rules: D43, D44, D45.
- No new dependency, nothing in `starvizion-provider-api`.
- Tests on the headless graph bench: click renames, drag pulls off, Escape keeps the default, a Signal rename reaches its `.svdevice`, an output rename reaches formulas, tag per kind.

## New questions (I'd write them to `docs/Questions-for-Alan-13d-names.md`, wait for you)
- Q1 NeuroNode tag: plain NEURONODE, or LIVE / STATIC NEURONODE? Rec: LIVE / STATIC NEURONODE, so nothing the badge showed is lost.
- Q2 A rename (or a new node) to a name the Library already has (D45): number it ("New Synapse 2"), refuse it, or allow it as the panel does today? Rec: number it.
- Q3 Renaming a title after creation: double-click the title (like a Vizlet tab), or only via the piece and the panel? Rec: double-click.
- Q4 A Signal piece's name cleared to empty: back to its default (Axis1)? Rec: yes.

## How I'll run it
- No commits by me (your rule and the routine): after 13d passes fmt, clippy and tests I hand you the commit message and stop.
- The routine says one slice per session; your message says 13d, 13e, 13f in a row. Rec: I go on to 13e once you've committed 13d and say so.
