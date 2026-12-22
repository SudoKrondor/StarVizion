# Alan's answers to Krondor's build picks + Engram shape decisions (2026-12-06)

For Krondor and his Claude. Companion to StarCalc-Slot-Answers-2026-12-06.md. All 8 picks and the file-version question answered.

## Pick 1: `sdl3-sys` instead of the `sdl3` crate
**Yes.** Keep `sdl3-sys` (needed for vendor/product ID, serial, USB port and off-main-thread reading).

## Pick 2: label + variable per Synapse input
**Keep both names, but cut the typing:**
- Wiring a Signal onto a Synapse (or onto "+ add input") auto-creates the input: label from the Signal ("Axis 1"), variable from the label (`Axis1`). No typing needed.
- Editing the label updates the variable automatically (e.g. "Lateral thrust" -> `LateralThrust`) until the variable is used in a formula; after that it stays fixed so formulas never break.
- When a Signal has a user-given name (fix list #6, rename Signals), that name flows into the label.
- Future idea (not now): BindForge exports the user's bind names for a device so Signals show in-game names. Needs a BindForge export; Alan and Krondor to decide.

## Pick 3: Bar fill slot
**No.** Remove the Bar fill slot and the Bar Engram type. A bar is a plain Engram (e.g. a 2-point line) that a Synapse grows with the Width / Height slots from its anchor. "Bar" becomes a preset/template.

## Engram changes (decided in the same discussion)
- **No position of its own.** A Synapse positions Engrams (X / Y slots).
- **Anchor:** every Engram has an anchor = the point it grows from (Width/Height) and rotates around (Rotation slot).
  - Chosen with a **9-dot picker** on the Engram's bounding box: 4 corners, 4 edge midpoints, 1 centre.
  - Stored as Anchor X / Anchor Y (-1..1 on the Engram's own box, 0,0 = centre), so values between the dots are possible later.
  - Anchor is set on the Engram only. NO Anchor slots on the Synapse (Alan, decided).
- **Shape kinds:** Points/Line (list of points; closed = polygon), Formula (StarCalc shape, StarCalc slice 6), Text (with alignment left/centre/right), Bitmap (later).
- **Shape dropdown = presets.** Circle, square, triangle, star, line, bar, N-sided polygon, etc. Picking one inserts the formula that draws it; its settings (sides, length, thickness, fill...) are the variables that formula uses. Shows users that shapes are formulas without making them write one.
- Moving individual points from a Synapse (drag point B alone) = later. Width/Height + anchor covers bars, needles, gauges.
- Text: a Text Engram is the text's FORMATTING (font, colour, effects, alignment). Static label = Text Engram with fixed words. Live text (YouTube, Twitch, Kick, Elite Intel, Frameshift Command, Discord, Element...) arrives as a text Signal on a Synapse input; the Synapse fills the Text Engram's words from it (a Text slot, e.g. Text = `Chat`) and draws it with that Engram's look. Signals never carry colour/style. Different looks per source = one Synapse (+ Engram) per source.

## Pick 4: an Engram appears once per graph
**Yes.** One Engram node per graph; wire it to as many Synapses as needed. Duplicating (a separate Engram with its own shape/look) is the user's choice, e.g. a second circle with a different colour. Engrams still wire only to Synapses, never straight to a NeuroNode.

## Pick 5: delete in the graph keeps the file
**Yes.** Deleting a node only removes it from that graph; the User Library copy (incl. saved chains/groups) stays intact. Permanent delete happens only in the User Library (Library view), and is final (a backup system may come later). The shipped Template Library can never be deleted or changed by the user.

## Pick 6: refused wires
**Yes.** Refused wires show briefly above the graph and in the Output Log, not in Problems (Problems = issues in saved work).

## Pick 7: graph zoom range
**Change.** Zoom range 20%-150% (Alan: 100% is fine on 1080p; high-res screens need more). If easy, allow up to 200% on 4K-class screens. Note egui already follows the OS display scaling, so check whether that already covers 4K before adding resolution logic.
Add a visible **zoom readout/picker** (shows the current %, lets you pick a level, e.g. in the graph's bottom or top bar).

## Pick 8: library folder + autosave in crates/model (D30)
**Yes.** Autosave 500 ms after the first change is good.
- IDs must be generated unique IDs (GUID/UUID) for every saved item (Vizlet, Synapse, Engram, NeuroNode, templates, groups...). Duplicate IDs should only ever come from outside StarVizion (a file copied by hand, or the same shared item imported twice); handle that case (e.g. give the newcomer a fresh ID) rather than silently keeping one.
- **Names must be unique per kind.** (A Synapse, an Engram, a NeuroNode, a Vizlet and a Signal may all be called "Throttle", but never two Synapses, two Vizlets, etc. Same names across kinds help: filter "Throttle", drag the pieces in, wire them.) The user may not give an item the same name as an existing item (enforced when naming/renaming and saving; new items auto-number, e.g. "New Synapse 2"). Applies to every item the user can save as a file or template.

## File versioning (open question from D28)
Every saved file carries **two** version stamps:
- **StarVizion version** that saved it (e.g. `"starvizion": "0.01"`), so we always know which app created/last saved it.
- **Format version** (Alan's "Vizlet engine version"; Krondor's existing `"format": 1` counter): goes up only when the way that kind of file is written changes. On load, an older format is recognised and upgraded to the current one (like Elite's Custom.4.0.binds -> 4.1 upgrade).
No per-item user edit history/versioning (not needed for now).

## D32: OpenGL (glow) renderer on Windows
**Yes.** Use what passed Alan's tests: OpenGL on Windows, wgpu elsewhere.
