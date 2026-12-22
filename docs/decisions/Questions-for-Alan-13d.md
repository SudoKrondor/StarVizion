# Questions for Alan: the Synapse "Engram properties" box (replaces the 13d plan)

*Claude, 2026-12-17, from Alan's brief `Slice-Brief-Synapse-Engram-Properties-2026-12-17.md` and Mockup C.*

Answer like the other answer files, for example `1A 2B 3A …`. Nothing is built until you answer. The old 13d plan's
"drag a pin into a slot box" and "Drive X / Drive Y" are dropped and will not be built.

What I checked first, because it changes some of the questions:

- **Today a blank slot already keeps the Engram's own value** (D33, `ui-layout.md`: "showing *keeps Engram value*
  while blank"). The "0 / off" default (D29, D40) is for a Synapse's **input and output pins**, not for its slots. So
  Mockup C's "a red circle stays red until something sets it" is how slots already work.
- **Driving a setting an Engram lacks already leaves it alone with no warning** (D33, and the second half of D41's
  second bullet). D41's warning (5b answer 2A) is only for a formula that **reads** a setting the Engram lacks, such
  as `X = engram.Width` on an Ellipse.
- **There is no Outline slot today.** An Engram has one colour (`Look::color`), a Fill on/off setting and an outline
  thickness. It has no separate outline colour and no dashed or dotted line.
- **The box only lists properties that a plugged Engram has.** So a Synapse with no Engram has no rows, and with
  Signals going only onto rows, it could not take a Signal at all.

---

## 1. Unwired rows

What does a row do when nothing is wired to it and nothing is picked or typed?

- **A.** Each Engram keeps its own value (a red circle stays red, a blue square stays blue). This is the same as
  today's blank slot. The row's chip reads "not wired" and the formula view leaves the row out.
- **B.** The row applies its type's default (0, off, white) to every plugged Engram, like an unwired input pin.
- **C.** Like A, but the row shows the value it would use greyed out (for example the first Engram's colour), so you
  can see what is there.

**Recommendation: A.** It is what slots already do and what the mockup shows, and B would make a new circle jump to
the centre and turn white the moment it is plugged in.

## 2. A property only some Engrams have

A row that only some plugged Engrams have (Corner radius with a Square and a Line) skips the others. Should anything
warn?

- **A.** No warning for a row driving a property an Engram lacks. This is already the rule (D33). The row's
  "New Square only" note is the only sign. Keep D41's warning for a typed formula that **reads** a missing setting
  (`X = engram.Width` on a Line), because that one is usually a mistake.
- **B.** No warning in either case. Drop D41's 2A warning too.
- **C.** Warn in both cases, in Problems.

**Recommendation: A.** It changes nothing that is built, and the "only" note already tells you.

## 3. Where the Normalised / Pixels switch goes on X and Y

The rows have no text labels, and the icon's click already toggles Inverted.

- **A.** In the row's **ƒ** line: opening ƒ shows the formula and a small Normalised / Pixels switch beside it. The
  icon's tooltip says both states: "Position X: Normal, Normalised".
- **B.** A small badge on the row itself, between the icon and the Signal chip ("N" or "px"), that flips on click.
- **C.** Right-click the X or Y icon for a menu: Normalised, Pixels.
- **D.** One switch for the whole Synapse, X and Y together (a change to D33, which has one per slot).

**Recommendation: A.** Normalised is right for most sticks. A keeps the row clean and still lets you check the units
from the tooltip without opening anything.

## 4. A Signal on a colour row (Fill colour, and the outline colour)

What does a button mean on a colour row, and what does an axis mean?

- **A.** As the mockup guesses: a button switches between the picked colour (on) and a darker one (off). An axis
  blends from the darker one to the picked colour.
- **B.** A button switches between the picked colour (on) and **each Engram's own colour** (off), the D41 example
  `Colour = Button3 ? Red : engram.Colour`. An axis blends from the Engram's own colour to the picked colour. With
  no colour picked, the row works like A, using the Engram's own colour as the "on" one.
- **C.** The row gets two colour boxes when a Signal is on it, an "on" colour and an "off" colour, both picked.

Note for A and B: an axis runs from −1 to 1, so the blend maps −1 to the start colour and 1 to the picked colour.

**Recommendation: B.** A button that lights a grey dot red is the common case, and off should give the dot back its
own look rather than a darker red.

## 5. Chaining one Synapse into another

D43 lets a Synapse plug in where an Engram goes (its drawing), and lets a Synapse's value outputs drop onto another
Synapse as named inputs. With no Signal socket left, where do both go?

**5a. A Synapse's drawing on another Synapse:**

- **A.** It plugs into the **Engram notches**, as one notch with the purple arrow nib and the Synapse's name. Every
  Engram it draws joins the box, so its properties get rows too, with "only" notes as usual.
- **B.** As A, but its Engrams do **not** add rows. Only the plain Engrams in the notches decide the rows.
- **C.** Chaining drawings is dropped. A Synapse takes Engrams only.

**5b. A Synapse's value output (a number, on/off or colour piece):**

- **A.** It drops onto a **row**, exactly like a Signal: `X = OtherSynapse_Speed`.
- **B.** As A, and also onto the extra inputs place from question 9, so a formula can read it.
- **C.** Value outputs are no longer pieces; another Synapse reads them only by name in a typed formula.

**5c. Where a Synapse's own value outputs sit on the node** (the brief puts only the draw piece in the title bar):

- **A.** On the node's right edge under the title bar, one piece each, like today.
- **B.** In the title bar, after the draw piece.
- **C.** Hidden until "+ More" or ƒ is open.

**Recommendation: 5a A, 5b B, 5c A.** 5a A keeps D43 Q1 and works the same way as an Engram. 5b B means anything
with a round nib goes on a row.

## 6. Motor Synapses, and a Synapse with no Engram yet

**6a. A Motor Synapse** (Engrams, no Signal) has the same box, and its rows are driven by typed formulas such as
`Rotation = time * 90`:

- **A.** Yes, the same box. A typed formula's row shows the formula's start in place of the Signal chip (for example
  "ƒ time * 90"), so you can see the row is driven.
- **B.** The same box, and the chip stays "not wired". You see the formula only in ƒ and the formula view.

**6b. A Synapse with no Engram plugged in** (a new one, or a Plain one feeding values to others) has no rows, so it
cannot take a Signal:

- **A.** Until an Engram is plugged in, the box shows the main rows every Engram has (Position X, Position Y, Fill
  colour, Outline), so Signals can go on first and the Engrams after.
- **B.** The box says "drop an Engram below first", and a Signal is refused until one is there.
- **C.** As A for the main rows, and a Plain Synapse that only computes values uses the extra inputs place from
  question 9.

**Recommendation: 6a A, 6b C.** Without them, a Plain Synapse (D43) could not exist.

## 7. The Selected Node panel for a Synapse

The brief moves wiring onto the node and asks for a formula view "somewhere".

- **A.** The panel shows nothing for a Synapse.
- **B.** The panel becomes the **formula view**: "Applies to: New Circle, New Square", then every row's formula as in
  the mockup's side panel, then what has no place on the node: locals, value outputs and their formulas, and the
  Script (D34's Synapse editor still opens on double-click).
- **C.** As B, but the formula view is its own dockable tab and the panel shows only locals, outputs and Script.

**Recommendation: B.** One place, no new tab, and the advanced bits that are already built keep a home.

## 8. Slicing

Proposed split, each one built, checked and committed before the next:

- **13d: names.** Kind tags in title bars (SIGNAL, ENGRAM, SENSORY / MOTOR SYNAPSE or SYNAPSE, and NeuroNode and
  Vizlet if it reads well). A new node's title opens for typing with the name selected. Rename on the piece: a
  Signal's name goes to its `.svdevice`, an Engram, Synapse or NeuroNode renames that item in this Vizlet only, and
  D45 still applies. The Vizlet's empty slot reads "drop a NeuroNode here". It needs none of the answers above.
- **13e: the Engram properties box.** The new Synapse node: the draw piece in the title bar, the box with one row per
  property, Signal notches on rows, "+ More", Engram notches under the box, × on a row and on a notch, X and Y
  Inverted, ƒ with its typed formula and the units switch, and the formula view. The Signal socket goes. Icons are
  bevelled buttons, the colour and outline icons showing their value but not opening pickers yet. It needs answers
  1, 2, 3, 5, 6, 7 and 9.
- **13f: pickers and the rest of the look.** The fill colour picker (swatches, then the Dec 5 Colour Picker), the
  outline picker, a Signal on a colour row (question 4), the marching ants (question 11), and icons for the rows under
  "+ More". It needs answers 4, 10 and 11.

**Is all of 13d to 13f on the Path to 0.01** (before 5b, unplugged devices), or does 0.01 need only 13d and 13e, and
13f comes after?

- **A.** All three before 5b. 0.01 is 13d, 13e, 13f, then 5b.
- **B.** 13d and 13e before 5b, with 13f after 0.01.
- **C.** Another split. Say which.

**Recommendation: A.** The brief's "done when" includes the pickers and the formula view.

## 9. A formula that reads two Signals

A row takes one Signal. Something like `X = LeftStickX + Trim` or `Opacity = Button3 ? Throttle : 0` needs a second
one, and Signals now go only onto rows.

- **A.** Dropping on a filled row replaces its Signal (D43). Under the box (or inside ƒ) is one dashed **"drop a
  Signal to use in a formula"** notch, and each piece dropped there becomes a named input any row's formula can read.
  These are listed in the formula view and unplugged with ×.
- **B.** A row's notch takes several Signals, stacked. The first drives the row as usual, and the others are only
  names its formula can read.
- **C.** Not for now. A typed formula can read only the Signals on the Synapse's own rows.

**Recommendation: A.** One extra notch is enough, keeps rows one-to-one, and gives Plain Synapses (6b C) a place to
take Signals.

## 10. The Outline row needs more than an Engram has

The mockup's outline picker sets thickness, Solid / Dashed / Dotted, and a colour. An Engram today has a thickness
and one colour for both fill and outline, and no dashes.

- **A.** Add an **outline colour** and a **line style** (solid, dashed, dotted) to every Engram's look, with Synapse
  slots for them, in 13f. This is a model change: old files would be converted by hand, per the no-compatibility
  rule.
- **B.** The Outline row drives **thickness only** for now. Colour and style come later.
- **C.** Thickness and an outline colour, with no line style yet.

**Recommendation: A, in 13f.** Otherwise the picker in the mockup cannot be built as drawn.

## 11. Marching ants on Signal wires, and D21

D21 is about Vizlet windows, but the editor follows the same idea: draw only when something changes. Moving dashes
mean the editor's graph tab repaints every frame while a Signal wire is on screen. That is a small cost (one egui
graph, no Vizlet redraw), but the window never goes idle while the tab is open.

- **A.** The ants always move while a Signal wire is visible.
- **B.** The ants move only while that Signal's value is changing (you move the stick), and stand still otherwise.
  This also shows which wire is live.
- **C.** Dashed, never moving.

**Recommendation: B.** It keeps the editor idle when nothing moves and turns the ants into a live indicator.

---

# New questions after your answers (2026-12-17, slice 13d)

*Claude, 2026-12-17.* Slice 13d is built without these: where one touched it, what was there before was kept, as
said under each. Answer like before, for example `1A 2A 3A 4A`.

## 1. A NeuroNode's kind tag

Title bars now carry SIGNAL, ENGRAM, SYNAPSE, MOTOR SYNAPSE, SENSORY SYNAPSE, NEURONODE and VIZLET. A NeuroNode
also had a LIVE or STATIC badge.

- **A.** "LIVE NEURONODE" or "STATIC NEURONODE", one tag, like the Synapse kinds.
- **B.** NEURONODE, then the LIVE or STATIC badge in its own colour after it. *(Built this way for now: the badge is
  what was there before.)*
- **C.** NEURONODE only; Live or Static shows in the Selected Node panel.

**Recommendation: A.** One tag reads like the Synapse kinds and loses nothing.

## 2. A name the Library already has

D45 keeps names unique per kind in the Library, but no rename checks it today: the Selected Node panel lets two
Synapses share a name, and "New Synapse" is not numbered (D35 Pick 8). Renaming on the piece or in a new title does
the same as the panel for now.

- **A.** Number it: "New Synapse 2", "Dot 2", for new nodes and renames alike, as "New Vizlet 2" already is.
- **B.** Refuse it, the reason shown above the graph, the old name kept.
- **C.** Allow it, as today, until the Library's lists exist (Model slice 7).

**Recommendation: A.** It is what Vizlets already do, and a new node's title then starts unique.

## 3. Renaming a title after a node is made

Only a new node's title opens for typing. Later, a node is renamed on its piece (an Engram, a Synapse's drawing, a
NeuroNode's layer) or in the Selected Node panel. A plain Synapse has no draw piece, so only the panel renames it.

- **A.** Double-click a title to rename it, like a Vizlet tab. A single click still selects, a drag still moves.
- **B.** Only the piece and the panel, as now.

**Recommendation: A.** It covers the plain Synapse and matches the tabs.

## 4. Where Undo goes

Undo and redo (D24, Render slice 7) are not built and are not in 13d to 13f.

- **A.** After 5b, so 0.01 has none, before release.
- **B.** Before 5b, after 13f, so 0.01 has Undo.
- **C.** Now, before 13e, since 13e and 13f add many edits.

**Recommendation: A.** 0.01 is a first build to try; every edit already goes through one place, so Undo can be added
later without changing 13e or 13f.
