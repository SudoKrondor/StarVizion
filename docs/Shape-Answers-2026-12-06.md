# Alan's answers to "Shapes: 9 small questions" + Synapse editor (2026-12-06)

For Krondor and his Claude. These are Alan's decisions. Companion to StarCalc-Slot-Answers-2026-12-06.md and Build-Pick-Answers-2026-12-06.md.

Short form: 1A 2A 3A (+ Path) 4A 5A 6A 7A 8A (+ two anchors) 9 = neither (see below).

## 1. Shape picker: A
The picker lists the shapes **and** familiar names as presets: Hexagon = Polygon with 6 sides, Circle = Ellipse with equal sides, Chevron = Arrow with no shaft, Ring = Arc, and so on.

## 2. Setting names in formulas: A
CapitalCase, one word, same rule as input variables: `OuterRadius`, `engram.OuterRadius`, `engram.Colour`.

## 3. Star's "Points": A, plus a new shape
- Star's setting is renamed **Point count**.
- **Line is strictly 2 points: Start and End.**
- New shape **Path** = a multi-point line (polyline): its own points, dots, Closed on/off, dashes, etc. The Engram editor gets a small area to draw/place its points.
- So the list is now **15 shapes** (the 14 in D33 + Path).

## 4. Angles: A
Degrees wherever a user types an angle (Engram settings and slots). 0 = right, 90 = down, 180 = left, 270 = up (clockwise). `sin()` etc. stay in radians; `deg()` / `rad()` convert.

## 5. On/off settings in slots: A
A Synapse can drive the on/off settings (Fill, Rounded corners, Dashed, Closed, Shaft, Centre dot), so shapes can animate. End caps is set on the Engram only.

## 6. Grid: A
Later, not in the first set. Paths placed by a Motor Synapse can stand in until then.

## 7. Opacity: A
Every Engram has Opacity as its resting value. The Synapse Opacity slot changes it live.

## 8. X and Y: A, plus two anchors
- X and Y place the anchor.
- **Every Engram has TWO anchors:**
  - **Size anchor**: where it grows from (Width/Height). X and Y place this one.
  - **Rotation pivot**: where it spins around (Rotation slot).
- Each is picked with the 9-dot grid (4 corners, 4 edge midpoints, centre), like GIMP.
- The pivot follows the Size anchor until the user changes it.

## 9. Gradient: neither A nor B
- The gradient lives **on the Engram only**. A Synapse **never** changes the gradient (no "Colour to" slot).
- A Synapse can still override with a plain colour (Colour slot).
- Gradient editor: a bar with up to 5 stops (start, end and 3 movable middle stops). Click a stop's arrow to pick its colour, drag to move it, delete to remove it.

## Synapse editor and panels (decided tonight)
- **Every panel can dock, tab, or tear off** as a floating window onto another monitor: Signals, Selected Node, Synapse editor, Output Log, Problems. The panel layout is remembered between sessions.
  - Likely egui_dock + egui multi-viewport. **Krondor: please confirm this works with OpenGL (glow) on Windows (D32).**
- **Synapse editor** opens on double-click. Script only (no Visual mode). It shows:
  - the inputs with their live values,
  - locals and slot formulas in big boxes, with colouring and error marks,
  - the live result per line,
  - a side list of **blocks** (functions and snippets with short descriptions). Double-click or drag-and-drop inserts one at the text cursor, with fill-in placeholders, e.g. `clamp(value, min, max)`.

## Bug for Krondor's Claude
In the PoC, changing these Engram effects does nothing: **Colour, Glow colour, Edge fade, Edge line, Edge colour.** May just be that drawing isn't built yet (slots/looks wait on StarCalc 5). Please check.
