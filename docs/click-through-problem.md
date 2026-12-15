# The click-through problem (Windows)

*Written 2026-12-14 for discussion. Status: **open**, nothing decided. See also
[vr-overlay.md](vr-overlay.md) (Overlay mode, egui viewports as Vizlet windows) and
[D32](DECISIONS.md#d32-opengl-on-windows-one-window-per-vizlet).*

## What should happen

A Vizlet window in Overlay mode sits over the game, transparent, always on top, and **click-through**: mouse clicks
pass to the game underneath. Its picture keeps updating as the sticks move.

## What happens

Tested by Alan on Windows 11, game in borderless mode, 2026-12-14:

- With **Click-through** ticked in the Vizlet Window tab, the Vizlet **stops updating**. Now and then a frame gets
  through; mostly the picture stays frozen.
- With **one** Vizlet click-through, **every** Vizlet window freezes, not only that one.
- Untick Click-through and drawing works again, in every variant tried.
- Everything else from Render slice 5a works: the dot follows the stick while the game has focus, the counters drop
  to 0 when idle, and a window covered by the game keeps moving in OBS and in Desktop+ in SteamVR.

So far no variant has given **both** a window that updates **and** clicks that pass through.

## How the windows are drawn now

- Each shown Vizlet is an egui **deferred viewport** in eframe 0.37 (winit 0.30.13), drawn with OpenGL (glow) on
  Windows because wgpu surfaces are opaque on the Windows desktop (D32).
- Click-through is winit's `with_mouse_passthrough(true)` / `set_cursor_hittest(false)`. On Windows winit sets the
  extended styles `WS_EX_TRANSPARENT | WS_EX_LAYERED` on the window (`winit` `window_state.rs`, around line 301).
- eframe/winit draw a window when Windows sends it `WM_PAINT` (winit's `RedrawRequested`).

## What was tried

A temporary switch in the Vizlet Window tab, "Test: click-through method", picked per Vizlet while StarVizion runs
(`crates/starvizion/src/click_through.rs`, with hooks in `vizlet_windows.rs`, `window_panel.rs`, `main.rs` and
the `windows-sys` dependency). Win32 calls use `FindWindowW` on the
window title.

| # | Method | Result |
|---|---|---|
| 1 | winit passthrough, as built (`WS_EX_TRANSPARENT \| WS_EX_LAYERED`) | Frozen |
| 2 | 1, then `SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA)` (theory: a layered window with no alpha set shows no new GL frames) | Frozen, not a single frame |
| 3 | No winit passthrough; StarVizion sets only `WS_EX_TRANSPARENT`, clears `WS_EX_LAYERED` | Frozen, a few fleeting frames |
| 4 | 2, plus `RedrawWindow(hwnd, NULL, NULL, RDW_INTERNALPAINT \| RDW_UPDATENOW)` every frame | Frozen |
| 5 | 3, plus the same forced repaint every frame | Frozen |
| 6 | The window taken out of eframe: our own winit window and OpenGL context, drawn on our own timer, click-through by winit's cursor hit-test off ([how it works](#method-6-our-own-window-on-our-own-timer)) | To be tested by Alan |

### Method 6: our own window on our own timer

*Built 2026-12-15 ([click-through-method-6.md](click-through-method-6.md), Option A).* StarVizion now owns the one
winit event loop and runs eframe inside it through `eframe::create_native` (`crates/starvizion/src/own_window.rs`,
`Host`). Every event for eframe's windows goes to eframe unchanged. A Vizlet switched to Method 6 is no longer an
eframe viewport: it gets a window of its own with its own OpenGL context (glutin) and its own egui context, painted
by egui's glow painter. After each batch of events, the host draws every Method 6 window that has something new and
swaps its buffers at once; it never waits for `RedrawRequested` / `WM_PAINT`. It draws at most 120 frames a second,
and nothing while nothing changes. The window is made from the same `ViewportBuilder` (title, frameless,
transparent, always on top, size, position) and draws with the same `vizlet_windows::draw` as the eframe windows,
so dragging, the right-click menu, Lock and moving the window work as before. The Vizlet Window tab shows each
window's frames per second and milliseconds per frame. Switching back to methods 1-5 closes the window and opens an
eframe viewport where it was.

## What we think is going on

1. **`WS_EX_TRANSPARENT` changes painting, not just hit-testing.** Windows paints a `WS_EX_TRANSPARENT` window only
   after the sibling windows beneath it that belong to the same thread have painted, and treats its `WM_PAINT` as
   low priority. A window drawn only on `WM_PAINT` therefore gets a frame only now and then, which matches "a frame
   occasionally". Methods 3 and 5 show the style alone is enough to freeze, without the layered style.
2. **One frozen window freezes them all.** eframe runs all viewports in one event loop on one thread, and its glow
   backend paints the viewports in one cycle. A viewport whose redraw never arrives holds back the cycle, so every
   Vizlet window stops. This is why no per-window setting has helped: the stall is in eframe's repaint cycle, not in
   OpenGL or the window style alone.
3. **Forcing a repaint does not get round it** (methods 4 and 5), presumably because the deferral and eframe's own
   waiting on `RedrawRequested` are not reached by `RedrawWindow` from inside the same pass.

These are explanations that fit the tests, not proven by a debugger or Windows documentation read line by line.
Things worth confirming: whether eframe really blocks on one viewport's `RedrawRequested` (read eframe 0.37
`native/glow_integration.rs` and `run.rs`), and whether winit emits `RedrawRequested` for a `WS_EX_TRANSPARENT`
window outside `WM_PAINT`.

## Options

From least to most work. None chosen.

1. **Draw click-through windows as a layered overlay with `UpdateLayeredWindow`** (the usual game-overlay way).
   Render the Vizlet with the same egui/glow painter into an offscreen framebuffer, read the pixels back, and hand
   them to Windows with `UpdateLayeredWindow` and per-pixel alpha. No `WM_PAINT` is needed, so nothing waits, and the
   window can be `WS_EX_TRANSPARENT | WS_EX_LAYERED` for full click-through. Costs: Windows-only code with `unsafe`
   in one module; a CPU copy each frame (small at 300 × 300); the window is created outside eframe, so it would not
   take part in eframe's repaint cycle (which is the point). Unknown: whether Desktop+ and OBS capture such a window
   as well as today's.
2. **Our own winit window plus glow context for click-through Vizlets**, outside eframe, drawn whenever StarVizion
   chooses rather than on eframe's cycle. Removes the "one freezes all" part. Unknown whether `WS_EX_TRANSPARENT`
   still starves its swaps; it may need option 1's approach anyway.
3. **Colour-key click-through** (`LWA_COLORKEY`, no `WS_EX_TRANSPARENT`): clicks pass only through the fully
   transparent pixels; clicks on the drawn shapes are caught. Cheapest, but not full click-through, and colour keys
   give hard edges.
4. **`WM_NCHITTEST` returning `HTTRANSPARENT`**: passes clicks only to windows of the same thread, so not to the
   game. Listed only to rule it out.

Earlier, rejected: DirectComposition (D32).

## Linux

Not tested. On KDE Plasma (Wayland) winit's passthrough sets an empty input region, which does not involve
`WM_PAINT`; it may simply work. To test before deciding anything that is Windows-only. Method 6 is written for
Linux too (EGL under Wayland) but has not been built or run there yet. winit's click-through is reported not to
work on X11 ([winit issue 3509](https://github.com/rust-windowing/winit/issues/3509)); Wayland is what matters.

## Constraints that apply

- Read-only towards games: a click-through window must only let input pass, never take or forward it.
- `#![forbid(unsafe_code)]` is the rule in the app crate; the experiment loosened it to `deny` with one exception.
  Any fix needing Win32 calls keeps `unsafe` in one module with a `// SAFETY:` comment per call.
- Locked and Click-through stay separate switches; a click-through window is moved by turning Click-through off from
  the main window (Alan, 2026-12-04).

## State of the code

- `crates/starvizion/src/click_through.rs` is committed, so the branch builds with the experiment in it.
- `windows-sys` 0.61 (already in the lock file through winit) is a direct dependency of `starvizion` for the
  experiment only.
- Method 6 (`own_window.rs`, uncommitted) adds `egui-winit`, `glutin`, `glutin-winit` and `raw-window-handle` as
  direct dependencies (all already in the lock file through eframe), turns on eframe's `glow` feature on Linux too,
  and replaces `eframe::run_native` in `main.rs` with StarVizion's own event loop. Its `unsafe` (glutin's context
  and surface creation, glow's function loading) is in that one module, with a `// SAFETY:` comment per call.
- When a method is chosen, the experiment is to be deleted and `#![forbid(unsafe_code)]` restored.
