# Trial: glow, blur and blending in a see-through window

*Refactor slice 16, 2026-12-24. Program: `trials/effects`, thrown away once slices 18 and 19 are built. **Not finished:**
measured on one Linux computer only. Nobody has looked at it over a game, in OBS, in the headset or on Windows yet.*

## The answer so far

On Krondor's Linux computer every effect can be drawn see-through: glow, inner glow, blur, edge fade, and the blend modes
Add, Screen and Multiply. The pixel checks find no box and no dark or hard edge, and one window costs well under a
millisecond of the graphics card at 300 × 300. Whether that holds in the ways to play is for Alan and Krondor to see.

## How it draws

1. Each drawing goes into a picture off screen, with egui's own painter, in a window made as the app makes its own (D47).
2. The graphics card blurs that picture, across and then down. A large blur runs on a halved picture, so it costs about as
   much as a small one.
3. Glow goes under the drawing, inner glow and edge fade onto it.
4. The result is blended onto the Vizlet's own canvas, and the canvas goes into the window last.

## What the checks found

`cargo run --release -- --check` draws known shapes and reads the pixels back.

| Check | Result, Linux |
|---|---|
| Nothing brightens what is behind the window, also with Add | Passed |
| A white shape with each effect has no dark edge on white | Passed, off by at most 1 of 255 |
| No box: the window's border stays empty, with glows up to size 20 | Passed |
| A glow only fades outwards, without a visible step, sizes 3 to 35 | Passed |
| Add, Screen and Multiply give the right colour, and change nothing over an empty part | Passed |

## What it costs

NVIDIA RTX 3090, OpenGL, Linux. Milliseconds for one frame of one window, graphics card / processor, with the effect on
three drawings. At 120 frames a second a frame has 8.3 milliseconds, and the game needs most of them.

| Effect | 300 × 300 | 600 × 600 | 1000 × 1000 |
|---|---|---|---|
| None | 0.07 / 0.13 | 0.11 / 0.16 | 0.18 / 0.15 |
| Glow, small | 0.13 / 0.20 | 0.18 / 0.19 | 0.31 / 0.20 |
| Glow, large | 0.16 / 0.21 | 0.19 / 0.23 | 0.27 / 0.26 |
| Inner glow | 0.12 / 0.18 | 0.16 / 0.21 | 0.27 / 0.18 |
| Blur | 0.12 / 0.21 | 0.18 / 0.19 | 0.31 / 0.22 |
| Edge fade | 0.19 / 0.23 | 0.39 / 0.22 | 0.77 / 0.24 |
| A blend mode | 0.06 / 0.13 | 0.09 / 0.14 | 0.16 / 0.15 |
| All four effects | 0.29 / 0.35 | 0.52 / 0.36 | 1.07 / 0.37 |

This is a fast card with no game running. The numbers from Alan's computer, with Elite Dangerous on, decide.

## For slices 18 and 19

- **Edge fade is not done as in the mockup.** The mockup shrinks the shape and blurs it, which makes thin lines and text
  disappear. The trial compares each point with its surroundings instead, so a thin line keeps its middle. It costs about
  twice as much as the other effects on a large window.
- **Inner glow colours thin lines and text completely,** because all of a thin line is edge. The mockup's method does the
  same.
- **A glow that reaches the window's border is cut off there.** Nothing can be drawn outside the window, so the user has to
  leave room or make the window larger.
- **A size here is not a size in the mockup.** The mockup's Glow Size 8 is size 4 here: it blurs with half the number. The
  strengths differ too.
- A drawing without an effect does not need the extra picture. The trial uses it for all, so the row "None" above is not
  what the app costs today.

## To check on screen

Look for a box, a dark or a hard edge, a window that stops moving, and a game that stutters. Try 1 and 10 windows.

| | Windows | Linux |
|---|---|---|
| VR, Desktop+ (Alan) | not checked yet | not part of 0.5 |
| Borderless, also with click-through | not checked yet | not checked yet |
| Windowed | not checked yet | not checked yet |
| Exclusive fullscreen, window on a second monitor | not checked yet | not checked yet |
| OBS, also with the window covered | not checked yet | not checked yet |
| Costs with Elite Dangerous running | not measured yet | not measured yet |

An effect goes into slices 18 and 19 only if it passes every row for Windows. If one passes in some and not in others,
that goes to Alan. What Linux needs is Krondor's to decide (D79).
