# Click-through Method 6: how to draw outside eframe's repaint cycle

*Written 2026-12-14 for discussion. Status: **solved**. Option A was built 2026-12-15 as Method 6, worked in Alan's
tests, and is now how every Vizlet window is drawn:
[D47](DECISIONS.md#d47-vizlet-windows-are-drawn-outside-eframe-on-starvizions-own-event-loop).
How it works: [click-through-problem.md](click-through-problem.md#method-6-our-own-window-on-our-own-timer). Follows
[click-through-problem.md](click-through-problem.md). Versions checked: eframe 0.37.0, winit 0.30.13.*

## The idea

Method 6 takes a Vizlet out of eframe and draws it in a window of our own (winit, a glow context through glutin,
egui's glow painter), on our own timer, swapping buffers ourselves and never waiting for `RedrawRequested` /
`WM_PAINT`. Two ways to host such a window were looked at.

## Ruled out: a second winit event loop on another thread

winit 0.30 allows **one event loop per process**. A second `EventLoop::build()`, on any thread, returns
`EventLoopError::RecreationAttempt` (`winit-0.30.13/src/event_loop.rs`, line 118). eframe has already made the
one, so this cannot work.

## Option A: StarVizion owns the event loop and runs eframe inside it (recommended)

### (a) The API exists in 0.37

`eframe::create_native(app_name, native_options, app_creator, &event_loop)` returns an `EframeWinitApplication`,
which implements winit's `ApplicationHandler<eframe::UserEvent>`. Its docs: it "can be run directly on your own
`EventLoop` by itself or with other windows you manage outside of eframe"; eframe ships an `external_eventloop`
example. StarVizion would build the event loop, pass every event for eframe's windows to it, and handle events for
its own Method 6 windows itself.

### (b) Our GL contexts and eframe's can take turns

- **Windows:** before drawing a viewport, eframe's `change_gl_context` (`native/glow_integration.rs`) checks that its
  context is still current, not only its own bookkeeping, and makes it current again if not. So if ours was current
  in between, eframe notices and switches back. To be safe we make ours not current after every frame we draw.
- **Linux:** the main window runs on wgpu (D32), so eframe has no GL context there; only Method 6 windows use GL
  (EGL on Wayland). Nothing to share. The `glow` feature is already compiled in on every platform.
- **Remaining risk:** an eframe GL call that does not go through `change_gl_context` first. None found, but not every
  path was read. It would show as a crash or a blank main window during testing.

### (c) Our timer and eframe's `ControlFlow` do not fight

In `about_to_wait`, eframe sets `ControlFlow::WaitUntil(next repaint)` or `Wait`. We read that and set
`WaitUntil` to the earlier of eframe's time and our next Method 6 frame. Woken early, eframe finds nothing due
(`check_redraw_requests` compares against its own times) and does nothing. Our windows draw and swap straight from
that wake-up.

**This also explains the freeze.** eframe 0.37 has `MISSED_REDRAW_TIMEOUT` = 250 ms (`native/run.rs`): when a
window's `RedrawRequested` does not come, it runs that window's logic **without painting**. A starved click-through
window keeps landing there.

### (d) Linux

The same event loop and code, with winit and glutin on EGL under Wayland. winit's click-through works on Wayland;
it is reported not to work on X11 ([winit issue 3509](https://github.com/rust-windowing/winit/issues/3509)).

### What it costs

- `main.rs` builds the event loop itself instead of calling `eframe::run_native`.
- One process; Method 6 windows read the same picture as the eframe windows, so the drawing code is shared directly,
  with no pipe and no serialising.
- ~~No `unsafe` needed for Method 6 itself.~~ *Corrected while building:* glutin's context and surface creation
  and glow's function loading are `unsafe`; they sit in `own_window.rs` with a `// SAFETY:` comment each.

## Option B: a helper process

StarVizion starts a copy of itself (`starvizion --vizlet-window <id>`) per Method 6 Vizlet, with its own event loop,
window and glow context. The main app sends each new picture over a pipe, only when it changes.

- **Better than A:** a hung window cannot touch the editor; no GL context sharing on Windows.
- **Worse than A:** the picture types must be serialised; the helper must be started, stopped and closed with
  StarVizion; more moving parts.

## A risk shared by both

Method 2 never showed a frame, which suggests a **layered** window (`WS_EX_LAYERED`, which Windows needs for clicks
to pass to another process) may not present OpenGL frames at all, however they are drawn. If Method 6 updates with
Click-through off but freezes with it on, that is this risk. The fix is then
[option 1 of the problem doc](click-through-problem.md#options): hand Windows finished pixels with
`UpdateLayeredWindow`, still on Option A's event loop; only how a frame reaches the screen changes.

## Recommendation

Option A. Less to build and keep up, shared drawing code without copying or serialising, little `unsafe`; the helper
process's advantages matter little when our timer never waits on Windows.
