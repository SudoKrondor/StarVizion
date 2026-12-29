# Effects trial

A throwaway program (Refactor slice 16, 2026-12-24): can glow, inner glow, blur, edge fade and blend modes be drawn in
a see-through Vizlet window, in every way to play? It is not part of StarVizion. Slices 18 and 19 are built; it is
deleted once Alan has measured the cost with Elite Dangerous running. The results are in [docs/glow-blur-trial.md](../../docs/glow-blur-trial.md).

## Run it

From this folder:

    cargo run --release

- A control window opens, and one see-through window that shows each effect in turn, four seconds each.
- Drag the see-through window with the left mouse button. Untick **Show each effect in turn** to use the sliders.
- **Click-through**, **Always on top**, the number of windows and their size are in the control window. On Linux, tick
  **Capture window** before looking for it in OBS.
- **Add these costs** writes what the control window shows to `effects-costs.txt` in this folder.

The automatic checks and the cost of every effect, which end up in the same file:

    cargo run --release -- --check

## What to look for

In every way to play: is there a box, a dark or a hard edge around a glow? Does the window keep moving while the game has
focus? Does the game stay smooth, also with 10 windows? The table to fill in is in the report.
