# Questions for Alan: Render 13e (the Engram properties box and the Outputs box)

*Claude, 2026-12-17, while building 13e from `Synapse-Answers-2026-12-17.md`, D48 and Mockup E.*

Answer like the other answer files, for example `1A 2B 3A`. 13e is built with the option marked **built**; if you
pick another, I change it before 13f. My recommendation is marked separately, and is not adopted until you answer.

---

## 1. How a constants Synapse feeds another

A constants Synapse (outputs only, no Engram) has no draw piece. Mockup E does not show it plugged into another
Synapse. Today each of its outputs is a piece of its own: drag `Throttle` from its Outputs box onto a row of another
Synapse, and that row reads `Throttle` (an input named after it, the row's formula `Throttle`).

- **A (built).** Only that: one output at a time, onto a row. To use an output in a typed formula, plug it onto a row
  first, or add an input for it in the Selected Node panel and wire it there.
- **B.** As A, and dropping an output piece on "drop an Engram here" brings all of that Synapse's outputs in at once,
  each as an input on no row, so any formula of the receiving Synapse can read them by name. No new nib.
- **C.** As A, and a constants Synapse gets a values piece in its title bar (a new nib shape) that does what B does.

Recommendation: **B**, because it keeps the nibs as they are and lets a constants Synapse feed several formulas
with one drop.

## 2. Rows under "+ More" that something drives

Mockup E hides every row after Position X, Position Y and Fill colour until "+ More" is clicked.

- **A (built).** A row under "+ More" that has a Signal on it or a formula stays shown while the box is closed, so
  nothing that changes the Engram is hidden. "+ More" lists only the rest.
- **B.** As the mockup: closed hides every row under "+ More", driven or not. "+ More" could show a count, such as
  "+ More (2 driven)".

Recommendation: **A**.

## 3. Inputs on no row

An input added in the Selected Node panel (or kept because a typed formula still reads it after its row was
unplugged) is on no row.

- **A (built).** Under the Engram notches, headed "Other inputs, read by formulas", each as the old slot: its name,
  a hole to plug into, × to remove it.
- **B.** Not on the node at all; only in the Selected Node panel.
- **C.** In the Outputs half, above "+ output here", as an "Inputs" box.

Recommendation: **A**.

## 4. A Signal on a colour or text row

13e plugs a number onto a number row, and an on/off onto an on/off row. An axis on an on/off row reads `Axis1 > 0`; a
button on a number row reads `(Button1 ? 1 : 0)`. A colour row and a text row take only a colour or a text output (a
Synapse's), and refuse a button or an axis until 13f's colour blend.

- **A (built).** As above until 13f.
- **B.** In 13e already, a button on Fill colour switches between the Engram's own colour and white; an axis fades
  between them.

Recommendation: **A**: 13f is where the colour picker decides what the two ends are.

## 5. One name for the pull-off puzzle pieces

The code, the docs and the tooltips use several words for the shape you drag off a node: "piece", "pin", "nib",
"slot", "output". You asked for one standard name.

- **A. Piece.** "Drag the piece", "the Throttle piece", "pull the piece off". D43 already calls them jigsaw pieces,
  and most tooltips say "piece". "Pin" stays a word inside the code (egui-snarl's and the model's), never shown.
- **B. Tab.** As on a real jigsaw. Short, but "tab" already means the Editor's document tabs.
- **C. Pin.** Matches the code and node editors elsewhere, but does not say you can pull it off.

Recommendation: **A, piece**. "Nib" stays the name of the shape on its end (its colour and form say what it carries),
and the hole a piece goes into stays a "slot" (on a row, the "row").
