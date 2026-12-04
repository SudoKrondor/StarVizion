# Input

## Goal

`crates/input` reads every attached controller through SDL3's joystick API on its own thread and publishes each
change as a numbered Signal: button (on/off) or axis (−1.0..1.0), with no meaning attached. It identifies each device
(VID + PID + serial, device path as the tie-break) and reports hot-plug. Nothing above this crate knows SDL is there.
StarVizion only reads: it never opens a device exclusively and never sends anything to one.

## Sources

- `docs/signals-and-synapses.md`: Signals, Controller Signals, Device identity, Publishing.
- `docs/vizlet-and-node-system.md`: Input Capture, Latency Requirement, Multi-Device Identity, Hot-Plug, Keyboard
  Capture.
- `docs/DECISIONS.md`: D5 (keyboard opt-in), D6 (udev rule), D13 (one interface), D19 (`tracing`), D20 (SDL3
  joystick API), D22 (numbered Signals, change-driven).
- `docs/CODING_STANDARD.md`: no SDL types in the public API, platform code behind one interface, render thread never
  blocked.

## Built

| Path | What it is | Slice |
|---|---|---|
| `crates/input/Cargo.toml`, `src/lib.rs` | Crate scaffold, no dependencies | scaffold |

## Open questions

- **Axis range.** −1.0..1.0 is agreed in principle (Alan, 2026-12-04), but it depends on what SDL3 actually reports
  for real devices. Slice 1 checks real data and records the result in `signals-and-synapses.md`.
- **Hats.** Depends on what each device reports (Alan, 2026-12-04). A device that reports its hat as plain buttons
  gives plain buttons. A device that reports a hat through SDL's hat API is expanded into one button per direction;
  whether that is 4 buttons (a diagonal presses two) or 8 (a diagonal is its own button, as
  `starcalc-expression-engine.md` says) is settled in slice 1 from real devices. Hat buttons are numbered after the
  device's own buttons.
- **Who owns the device identity type** (`input` or `model`). Settled with Krondor in slice 1 or Model slice 1,
  whichever runs first, keeping dependencies pointing towards `model`.

## Slices

Hand-off notes, newest first:

- 2026-12-04: brief written from the aligned design docs (no code yet). Slice 1 is on the path to the 0.01 prototype
  (see the README's "Path to 0.01").

### 1. Signals from SDL3: **next**

Produces: public domain types (device identity, device info with axis and button counts, Signal id = device + kind +
number from 1, Signal value, events: device added with its current values, device removed, Signal changed). An SDL3
backend on an input thread owned by the crate: joystick API only, the hint that keeps events coming while another
window has focus (`SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS`), every axis normalized to −1.0..1.0, hats expanded,
change-only events sent over a channel, plus a caller-supplied wake callback (`Fn() + Send`) so the app can repaint
without `input` depending on egui. Device added/removed logged through `tracing` with VID/PID/serial.

Also proves and records: whether SDL's joystick subsystem runs off the main thread on Windows and Linux (if not,
`SDL_UpdateJoysticks` and reading state on the input thread); how the `sdl3` crate gets SDL3 (build from source and
link statically, or ship `SDL3.dll`), noted in the README's Building section; which test devices report a serial;
what real devices report for axis ranges and hats (answers the two open questions).

Done when: unit tests on plain data for normalization (min, max, centre, clamping), hat expansion, identity matching
(two identical devices without serial; one device moved to another port with a serial) and change-only publishing.
The user confirms with a real stick, including unplug and replug, through an `examples/` program or log output.
New dependencies to approve: `sdl3` (joystick subsystem only, unused features off), `tracing`.

### 2. Keyboard and mouse: todo

Produces: mouse buttons and axes as Signals, and opt-in global keyboard capture (D5), with key events kept out of
logs. Not needed for 0.01.

Done when: tests on plain data; keyboard capture is off by default and nothing about keys reaches a log.

## Out of scope

- Plugin and provider Signals: the Plugins section.
- The Signals panel that shows these Signals: Render and editor, slice 2.
- The Signal Simulator (virtual axes and buttons): Render and editor, slice 8.
- `hidapi` fallback: only if a device turns up that SDL reads badly.
- Trackpads, and friendly names from BindForge: open in `signals-and-synapses.md`.
