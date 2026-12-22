# StarCalc slots: follow-ups with Alan (2026-12-06)

Krondor asked these in Matrix after [StarCalc-Slot-Answers-2026-12-06.md](StarCalc-Slot-Answers-2026-12-06.md) and
[Build-Pick-Answers-2026-12-06.md](Build-Pick-Answers-2026-12-06.md); Alan answered the same evening. Recorded in
[D33](../DECISIONS.md#d33-engram-shapes-are-formulas-synapses-drive-their-settings).

## Round 1

1. **How dark is `dark()`?** A: a fixed shade halfway to black. B: `dark(colour, amount)`, 0 = unchanged, 1 = black.
   **Alan: B.**
2. **Units switch: one for the X/Y pair, or one per slot?** **Alan: B,** X and Y each get their own Units dropdown.
3. **What do Width and Height mean for each shape?** See rounds 2 to 4.
4. **"Pixels" and display scaling.** A: logical pixels, which follow the OS display scaling (what Render 4 built).
   B: real screen pixels. **Alan: A.**
5. **`rising()`** remembers the previous frame like `smooth()` does, and is true for exactly one frame. Alan asked
   whether that is the Synapse "memory" he ruled out. Krondor: no, it is the built-in-function kind of memory his
   answer 4 kept; a formula can neither read nor set it. Not disputed.

## Rounds 2 to 4: Width, Height and shapes

Alan, in his own words:

- "I don't want an engram to be a 'box', so forget width and height for it. But in places like the Vizlet window we
  do need a separate width from the height."
- "Engram holds a shape. A shape is defined more like a path rather than a static object. Example: a horizontal bar.
  It has 10 pt height and 0 points width. The user attaches an axis to it. As the values come in from the axis the
  bar extends relative to the input. The color could be supplied as a single color or as from/to for a smooth
  gradient. Furthermore, selecting a starting shape would also put its expression into the properties, and an
  advanced user could change the shape by changing the formula of its expression. Think Adobe After Effects
  expressions. We would have a library of shapes for the users to choose from. Therefore there is really no static
  width or height. It is an expression parameter that is driven by the data input."
- "Not necessarily width/height (circle?), more the coordinates of that shape. A rectangle (basic example) would have
  an H and W and the path is 4 lines. But a star or triangle would have a different number of paths (later 3D meshes
  will have more)."
- **One Synapse, two shapes:** a setting drives every Engram on the Synapse whose shape has a setting of that name;
  the others ignore it. **Alan: yes.**
- **From/to colour:** a gradient along the shape, or a colour changing with the value? **Alan: both,** "so the user
  can choose either a left/right gradient or a colour change on input, hot/cold."
- The Engram is a library of shapes, each with its own properties, for example:
  - Circle: radius; is outline (outline width)
  - Rectangle: W, H
  - Text: font (font attributes); type-writer effect yes/no (speed)
  - Polygon: N sides; and so on

  **Alan will work out the library of shapes and their properties.**

## The shape library (Alan, later the same evening)

Alan's list of shapes for the preset library, in his order. Each shape's settings are still to come.

Circle, Ellipse, Square, Rectangle, Rounded rectangle, Triangle, Right triangle, Diamond, Polygon, Star, Hexagon,
Trapezoid, Parallelogram, Capsule, Line, Dashed line, Polyline, Arc, Curve, Ring, Arc band, Pie wedge, Half circle,
Cross, X, Arrow, Chevron, Crosshair, Tick marks, Bracket corners, Heart.

## Each shape's settings (Alan, later still)

Alan first gave settings for each of the 31 shapes, then folded them into 14 shapes whose settings cover the rest
("Ellipse: Width, Height (equal = circle)", "Polygon: ... (4 sides = diamond, 6 = hexagon)", "Arrow: ... Shaft on/off
(off = chevron)"). Every shape still gets: Fill on/off, Outline thickness, Colour, Glow, Anchor X/Y. The 14 shapes and
their settings are in the [Shape Presets](../vizlet-and-node-system.md#shape-presets) table, as Alan listed them.

## The shape questions

Krondor's nine questions on these shapes, and Alan's answers (with Path split from Line, two anchors, a 5-stop
gradient on the Engram only, and the Synapse editor and docking panels), are in
[Shape-Answers-2026-12-06.md](Shape-Answers-2026-12-06.md).
