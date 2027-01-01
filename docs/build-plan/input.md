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
| `crates/input/Cargo.toml` | Depends on `starvizion-model`, `sdl3-sys` (SDL3 built from source, joystick only), `tracing` | 1 |
| `crates/input/src/lib.rs` | `InputThread` (start with a wake callback, `events()`, stop on drop), `InputError` | 1 |
| `crates/input/src/signal.rs` | `DeviceKey`, `SignalId`, `SignalValue`, `DeviceInfo`, `InputEvent`; `SignalKind` moved to `model` in Model slice 1 and is re-exported from `input` | 1, Model 1 |
| `crates/input/src/device_state.rs` | Axis normalization, hat expansion, change-only publishing (plain data, tested) | 1 |
| `crates/input/src/sdl.rs` | The SDL3 backend; the input thread's loop. With `hid_serial.rs`, the only `unsafe` | 1 |
| `crates/input/src/usb_port.rs` | On Linux, the USB port a device is on, read from `/sys`; it is the path of its identity | Refactor 3b |
| `crates/input/src/unread.rs` | On Linux, the controllers udev does not mark as joysticks, which SDL leaves out, and the command for a rule | Refactor 53 |
| `crates/input/src/hid_serial.rs` | On Windows, a device's serial from SDL's HID list, matched by path | Render 13a |
| `crates/input/examples/signals.rs` | Prints every device and change, for checking real hardware | 1 |
| `crates/model/src/device.rs` | `DeviceIdentity` and its matching rule (D25) | 1 |

## Open questions

None open. Axis range, hats and the owner of the device identity type were settled in slice 1 (see its hand-off
note).

## Slices

Hand-off notes, newest first:

- 2026-12-24 (Refactor slice 1, docs only). The [refactor brief](refactor.md) comes first until 0.5. The plan does not
  mention slice 2 (keyboard and mouse), so it is no longer next. Whether it waits until after 0.5 is asked there.

- 2026-12-13 (Render slice 13a). Windows serials: `SDL_GetJoystickSerial` is null there for sticks read through
  DirectInput, so `hid_serial.rs` asks SDL's HID list. Both VIRPIL sticks report theirs through the `signals`
  example; the T-Rudder has none. No `hidapi` crate was needed.

- 2026-12-12 (code-integrity review of 94e7102, not a slice). For the slice that next touches these:
  `crates/input/src/sdl.rs:224-245` needs one `// SAFETY:` per `unsafe` block, not one for several; the README
  says the `sdl3` crate where the build uses `sdl3-sys`.

- 2026-12-06 (docs, not a slice): Alan confirmed `sdl3-sys` over the `sdl3` wrapper (build Pick 1); D20 now says so.

- 2026-12-04, slice 1 done (checked by Krondor with a Thrustmaster T.16000M, VKB Gladiator EVO R and VKB S-TECS on
  Linux).
  - Decided: axes map SDL's −32768..32767 to −1.0..1.0 one half at a time; a hat is four buttons (up, right, down,
    left) after the device's own buttons; `DeviceIdentity` lives in `model` (D25). All recorded in
    `signals-and-synapses.md` (Controller Signals, Device identity) and `starcalc-expression-engine.md` (Input
    Variables).
  - Found: the `sdl3` wrapper crate only runs on the main thread and exposes no vendor, product, serial or path, so
    the backend uses `sdl3-sys` directly; SDL's joystick subsystem runs fine on its own thread on Linux. SDL needs
    `sdl-unix-console-build` to build without X11/Wayland headers, `SDL_HINT_NO_SIGNAL_HANDLERS` or it swallows
    Ctrl+C, and one `SDL_UpdateJoysticks` before reading a new device's starting values or every axis reads −1.0.
    None of the three devices reports a serial. Build needs cmake and a C compiler (README, Building).
  - Still to check on **Windows** (Alan or Krondor): that the example builds, reads the devices on the input thread,
    and keeps reading while another window, such as a game, has focus.
  - For Render 2: `InputThread::start(wake)` with a wake that requests a repaint; drain `events()` at the start of
    each frame. `DeviceAdded` carries every current value; a replugged device arrives with a new `DeviceKey`, so the
    Signal table finds its old tab by `DeviceIdentity`.

- 2026-12-04: brief written from the aligned design docs (no code yet). Slice 1 is on the path to the 0.01 prototype
  (see the README's "Path to 0.01").

### 1. Signals from SDL3: **done** 2026-12-04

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

### 2. Keyboard and mouse: after 0.5

*Alan, 2026-12-24 ([D81](../DECISIONS.md#d81-alans-answers-on-the-05-plan)): first it has to be settled how StarVizion is not taken for a keylogger.*

Produces: mouse buttons and axes as Signals, and opt-in global keyboard capture (D5), with key events kept out of
logs. Not needed for 0.01.

Done when: tests on plain data; keyboard capture is off by default and nothing about keys reaches a log.

## Out of scope

- Plugin and provider Signals: the Plugins section.
- The Signals panel that shows these Signals: Render and editor, slice 2.
- The Signal Simulator (virtual axes and buttons): Render and editor, slice 8.
- `hidapi` fallback: only if a device turns up that SDL reads badly.
- Trackpads, and friendly names from BindForge: open in `signals-and-synapses.md`.
