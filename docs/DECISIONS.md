# Decisions

Decisions about StarVizion as a standalone project. Newest at the bottom. Each records who decided and when, and why.

## D1. StarVizion is its own project, not an Elite Intel feature

*Krondor, 2026-11-17, following a preliminary agreement with Alan.*

StarVizion leaves Elite Intel and becomes its own application and repository (`SudoKrondor/StarVizion`).
Elite Intel and StarVizion are independent: either installs and works without the other.

**Why:** pilots of other simulators share the same problem (springless sticks in VR), and would never find
StarVizion inside an Elite Dangerous voice assistant. A 90-144 Hz render loop, VR submission every frame and global
input hooks are also poor work for the JVM: Elite Intel's own HUD overlay is already a native child process for
that reason.

**What it supersedes in the Elite Intel spec:** anything that makes Elite Intel the host: Swing UI, `AppPaths`,
`elite.intel.devices` as the input source, and the Device Service owning frame-rate polling. StarVizion owns its
own input, paths, and UI.

## D2. Rust

*Krondor, 2026-11-17.*

Native code for the render loop, VR and input hooks, with memory safety and one cargo build for Windows and Linux.
Python was ruled out (thread model, installers). C++ works, but Rust removes the class of bugs that manual memory
management brings to Win32, X11 and OpenVR code.

## D3. Usable on its own; extended through providers

*Krondor, 2026-11-17.*

Straight after install, with no other software, StarVizion shows live controller state on the desktop and in VR.
Everything else arrives through providers (`starvizion-provider-api`), which any developer can write.

**Why:** EDO StellarCore stalled because a plugin host gives players nothing until its plugins exist. StarVizion's
first release must not need a plugin to be worth installing.

## D4. Elite Intel is a bundled plugin; Elite Intel 2.0 integrates

*Krondor, 2026-11-17.*

The Elite Intel integration ships with StarVizion and stays idle until it finds Elite Intel running, then needs no
setup. StarVizion is a candidate to display Elite Intel's overlays in VR. The Elite Intel side of the integration
lands in Elite Intel 2.0.

## D5. Keyboard capture is opt-in

*Krondor, 2026-11-17.*

Global keyboard capture is off until the user turns it on. On Linux it needs evdev access the user must grant, and
it is keylogger-shaped access that should be explained, not assumed. Many users will only want controller state
and game data in VR, where a keyboard is of little use anyway.

## D6. Native installers only

*Krondor, 2026-11-17. Changed on 2026-12-31 ([D114](#d114-packages-releases-and-updates)): an AppImage on Linux, with `.deb` and `.rpm` perhaps later. No sandbox still stands.*

A setup `.exe` on Windows; `.deb` and `.rpm` on Linux (gamers mostly run Fedora- or Debian-derived distributions).
No Flatpak, no Snap, no storefront: a sandbox breaks global input hooks, desktop overlays and talking to other
local apps such as Elite Intel. Leading candidate tool: `cargo-packager` (NSIS on Windows), built per OS in GitHub
Actions. *2026-12-31: `cargo-packager` is not used, see [How the packages are made](#d114-packages-releases-and-updates) in
D114.*

## D7. Game-agnostic: anything game-specific comes from a provider

*Krondor, 2026-11-22.*

StarVizion is not specific to Elite Dangerous. It is hardware visual feedback for any game. StarVizion itself knows
no game: game data, and the game modes that show and hide Vizlets and HoloFrames, come only from
providers and plugins. The first release ships Elite Dangerous mode detection through the bundled Elite Intel plugin.
*Changed by [D113](#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them) (Krondor and Alan, 2026-12-31): the plugins that send it come after the refactoring, a small one for Elite Dangerous among them.*
Other developers can write Vizlets and providers for other games against `starvizion-provider-api`.

**Why:** the problem StarVizion solves (seeing your controls when you cannot see your hands) is the same in every
simulator. Keeping the game out of the core is what lets third-party plugins cover other games without changing
StarVizion.

**What it supersedes in the carried-over design:** mode detection as a built-in journal parser, and journal and CAPI
telemetry as StarVizion subsystems.

## D8. Third-party plugins are WebAssembly components; StarVizion renders their cards

*Krondor, 2026-11-24.*

A third-party plugin is a `.svplugin` file: a zip holding `manifest.toml` (id, name, version, author, provider API
version, requested permissions), `plugin.wasm` (a WebAssembly component) and `assets/`. StarVizion runs it in an
embedded WebAssembly runtime (`wasmtime`). The contract is a versioned WIT interface (`starvizion:provider@1.0.0`),
which is what `starvizion-provider-api` publishes. A plugin describes the fields it offers, streams their values and
emits cards. Rust is the first-class plugin language. Any language that builds a WebAssembly component (JavaScript,
Python, Go, C/C++, C#) can also be used.

The user picks a `.svplugin` file from the StarVizion UI, sees what it asks to access (files, local network ports)
and approves it. Its Vizlet templates then appear in the Vizlet palette and are placed on the canvas like any other
Vizlet. The plugin sends data and declarative cards (text, gauges, lists, images). StarVizion's Vizlets render them,
so no plugin touches the GPU or the render thread.

Plugins StarVizion bundles and whose other side we own, such as Elite Intel (D4), are first-party Rust built into
StarVizion *(superseded by D12: bundled plugins are `.svplugin` files too)*. They connect to their application themselves. Running applications that feed StarVizion directly over a
local socket, using the same field and card model, may become a second tier later. That is not decided yet.

**Why:**
- Rust has no stable ABI, so native Rust plugins would only load safely when built with StarVizion's exact compiler
  and crate versions.
- Native plugins need a separate build for each OS. They also run in-process, where a panic or a blocking call
  freezes the render loop and the VR overlay.
- StarVizion cannot make downloaded native code honour "read-only towards games". A sandbox that grants only declared
  permissions can.
- Python or JavaScript run as a plain script would make users install a runtime. A component bundles it, so one file
  works on Windows and Linux.

**Risks to prove before the API is published:**
- WASI sockets and file access are newer parts of the standard. Prototype one Rust plugin and one Python plugin that
  read a game file and talk to a local port.
- Python plugins bundle an interpreter (tens of MB), and most packages with C extensions will not work in them.
  *(D15 drops Python and the Python half of the spike.)*

**What it supersedes:** "any language" in `README.md`, which assumed an interface that no language-neutral
mechanism backed.

## D9. No compatibility obligations before 1.0

*Amended (Krondor, 2026-12-24):* the database of the 0.5 design is the exception. Nothing stored before it is kept, but from Refactor slice 3 on, a version that changes the database's layout converts it, after making a copy ([D77](#d77-everything-the-user-makes-is-in-one-database)). Formats and the language may otherwise still change freely before 1.0.

*Krondor, 2026-11-24.*

Until StarVizion 1.0 (the first public release) ships, everything is in-house. The StarCalc language, the Vizlet and HoloFrame file
formats and other user-facing formats may change without migrations or backward compatibility. From 1.0 on, the
compatibility rules in `docs/CODING_STANDARD.md` (API & Compatibility) apply in full. `starvizion-provider-api`
keeps the rule in `CLAUDE.md`.

**Why:** nobody outside the project has files or habits to break yet. Settling the language and formats by use,
before 1.0, beats carrying early guesses forever.

## D10. The first release is not localized

*Krondor, 2026-11-24.*

The first release is in English and formats numbers US-style (`.` for decimals) whatever the operating system's
locale.

**Why:** Rust's standard library cannot format by locale, and doing it properly needs large dependencies (ICU4X).
Nothing compelling justifies that cost before the product exists.

## D11. StarVizion owns colour; plugins name colour roles

*Krondor, 2026-11-26.*

> **Replaced** by [D81](#d81-alans-answers-on-the-05-plan) (Alan, 2026-12-25): a plugin's Vizlets keep the colours they come with.

Every colour a plugin's content shows comes from the pilot's theme. A plugin never chooses colours. A card names a
colour role (such as `primary`, `accent`, `warning`, `danger` or `muted`), and StarVizion fills it in from the active
theme. The card contract has no way to send a literal colour. The Vizlet templates a plugin ships use theme roles for
their colours. They contain no colour literals.

A pilot's own Vizlets can still use literal colours, because the pilot is choosing them. A plugin may still offer
`color` fields, such as a star's class colour or the game's HUD colours. These are data, and a pilot decides whether
to bind them.

**Why:** a pilot runs Vizlets from several plugins at once, next to their own. They should look like one cockpit,
matched to the game's HUD or to an OBS scene, whoever wrote the plugin. `starvizion-provider-api` is public and can
only change compatibly. Literal colours in cards would have to be supported for good once third-party plugins ship,
so the contract has to leave them out from the start.

**Still open:** the full set of roles, how a pilot edits a theme, theme overrides per HoloFrame, how StarCalc
refers to a role, and whether card images are tinted by the theme (see
[Roadmap — Theme and Skin System](roadmap.md#post-first-release-roadmap)).

## D12. Our game-data overlays are plugins; hardware visualization is built in

*Krondor, 2026-11-26.*

StarVizion has two kinds of Vizlet content:

- **Hardware visualization** is part of StarVizion. It shows the pilot's controllers from StarVizion's own input
  capture, works with no plugin installed (D3), and is optional: the pilot configures it and shows or hides it like
  any other Vizlet. The plugin architecture does not handle it, and no plugin ever sees controller input.
- **Data-driven overlays** come from plugins. Our own, the Elite Intel overlay cards and FrameShift's cards, are
  `.svplugin` WebAssembly components built against the same `starvizion-provider-api` and run in the same sandbox
  as any third-party plugin. They differ only in shipping with StarVizion, already installed and approved, so the
  Elite Intel integration still needs no setup (D4).

**Why:** our plugins are the first users of the plugin API and the sandbox, and we can change all three sides
freely before the first public release. Building them the way a third party would finds the gaps in the contract,
the permissions and the tooling before outside developers depend on them. It also leaves one plugin model to
build, test and secure instead of two.

**What it supersedes in D8:** bundled plugins as native Rust built into StarVizion. Bundled plugins are now
`.svplugin` files that ship with StarVizion.

## D13. Raw, per-OS input backends behind one interface

*Krondor, 2026-11-26. The backend is superseded by D20 (SDL3's joystick layer); the reasons and the one interface stand.*

StarVizion reads controllers through each OS's raw device interface: HID and DirectInput-class devices on Windows
(with XInput for Xbox-style pads), evdev on Linux. Each backend sits behind one interface in `crates/input`, so
nothing above the input layer knows which one is running (`docs/CODING_STANDARD.md`). Gamepad libraries that map
every device onto an Xbox-pad layout (`gilrs`, SDL's game-controller API) are not the backend.

**Why:** StarVizion's pilots fly HOTAS, throttles, pedals and button boxes with many more axes, buttons and hats than
a gamepad has. A gamepad layout drops or renames them. Raw access also gives the port path that tells two identical
sticks apart ([Multi-Device Identity](vizlet-and-node-system.md#multi-device-identity)).

**Follows from it:** on Linux, reading `/dev/input` needs permission. The `.deb` and `.rpm` can ship a udev rule for
game controllers (D6). Which crates each backend uses is settled in the Input brief. *2026-12-31: an AppImage cannot ship
one; see [D114](#d114-packages-releases-and-updates).*

## D14. VR overlays go through OpenVR

*Krondor, 2026-11-26. Superseded by D18.*

StarVizion's VR modes submit overlays through OpenVR's overlay API (SteamVR on Windows and Linux). OpenXR is not
used for overlays in the first release.

**Why:** OpenVR has a mature overlay API that any application can use alongside a running game. OpenXR overlays
need an extension that few runtimes implement. Desktop+ mode (`docs/vr-overlay.md`) stays as a convenience for
pilots who already use it, not as the main way into VR.

**Testing:** Krondor has no headset yet. Dawn tests VR on Windows until one is available for Linux.

**Open:** pilots who run a game on a non-SteamVR runtime (the Meta/Oculus runtime directly, or Monado/WiVRn on Linux)
will not see OpenVR overlays. How many of them there are, and whether that needs an answer, is not settled.

## D15. Rust is the plugin language; Python is not supported in the first release

*Krondor, 2026-11-26.*

Plugins are written in Rust. Rust is what StarVizion documents, templates and tests. Python is not supported. Other
languages that build a WebAssembly component (JavaScript, Go, C/C++, C#) may work against the same WIT contract,
but StarVizion does not document or test them in the first release.

**Why:** a Python plugin bundles an interpreter (tens of MB per plugin), starts slowly, uses much more memory, and
cannot use most packages with C extensions, which removes much of the reason to write it in Python. A slow plugin
cannot lower the frame rate: plugins run off the render thread under a time budget (D8). The cost is the pilot's
disk, memory and start-up time, and the support burden of a second toolchain.

**What it supersedes in D8:** Python as a supported plugin language, and the Python plugin in the D8 spike. The
spike proves WASI file and socket access with a Rust plugin only.

## D16. Linux desktop overlays target Wayland on KDE Plasma; GNOME is best effort

*Krondor, 2026-11-26.*

On Linux, the desktop overlay targets Wayland first, through the layer-shell protocol, tested on KDE Plasma. wlroots
compositors (Sway, Hyprland) support the same protocol. GNOME has no layer-shell, so it gets best-effort support,
most likely through XWayland, and StarVizion's site says plainly that KDE works better for gaming. X11 sessions are
not a target of their own.

**Why:** gaming distributions (Bazzite, Nobara, SteamOS desktop, CachyOS) mostly ship KDE Plasma. Some Elite Intel
users run GNOME, so it should work where it can, but it must not hold back the main path. Overlays draw over games
in borderless windowed mode, not exclusive fullscreen, on every OS. Pilots already expect that.

*Changed by [D52](#d52-on-linux-windows-open-through-xwayland-an-always-on-top-overlay-has-no-window-manager) (Krondor, 2026-12-20):* the overlay is an XWayland window on KDE Plasma and GNOME
alike, not a layer-shell surface. GNOME gets the same overlay as KDE.

## D17. A Stream Canvas for OBS, separate from what the pilot sees

*Krondor, 2026-11-26. Superseded by D18.*

StarVizion has a Stream Canvas: an ordinary window, at a resolution the pilot picks to match their OBS canvas, with
an opaque background (black by default) that streamers key out in OBS. Each Vizlet can be shown on it, at a position
there that is separate from its desktop and VR placement. Details are in
[Vizlet Windows — Streaming](vr-overlay.md#streaming), which describes what replaced it (D18).

**Why:** OBS cannot capture a click-through overlay window as a source (Elite Intel's native overlay has the same
problem), so today streamers can only capture the whole desktop. Streamers arrange their scenes differently from how
pilots arrange their cockpit, at 1920×1080, 3440×1440 or 4K. VR streams follow the pilot's head, so Vizlets in the
VR view come and go. A fixed canvas gives streamers one source to place, keyed the way they already key other
sources. Black is the usual key colour because green leaves a fringe around text.

**Not supported:** 180° and 360° VR video. Few viewers can watch it.

## D18. Vizlets are windows: an overlay for the desktop, a capture window for VR and OBS

*Krondor and Alan, 2026-11-27.*

StarVizion has no VR code of its own. Every Vizlet is drawn into ordinary desktop windows of two kinds, and a pilot
can show a Vizlet as either or both:

- **Overlay:** transparent, frameless, click-through and always on top, placed anywhere on the desktop. For pilots
  playing on a monitor.
- **Capture window:** a frameless window that other software captures. Its background is transparent, or a solid
  colour (black by default) for keying in OBS. For VR, Desktop+ captures it and places it in the headset, keeping
  its transparency. For streaming, OBS captures it as a source of its own.

VR on Linux waits until Krondor has a headset to try what works. It may be StarVizion's own solution or a
third-party tool StarVizion points pilots to.

**Why:** Desktop+ already does what the VR design was going to build: it is free, open source, places captured
windows in VR and lets the pilot position them there. Alan's Python prototype shows that Vizlet windows captured by
Desktop+ keep their transparency. OBS captures ordinary windows the same way, so each Vizlet is its own OBS source
and no separate stream canvas is needed. Click-through overlays cannot be captured as windows (Elite Intel's native
overlay has the same limit), which is why a capture window is a separate kind.

**What it supersedes:** D14 (OpenVR overlays), D17 (the Stream Canvas), the VR layout view, moving overlays with
VR controllers, and the four render modes (Desktop, VR, Desktop + VR, Desktop+). The `crates/vr` stub is removed.

**Reference:** Alan's Python prototype also has much of the Vizlet management UI worked out. When he shares it, it
is a source of ideas to cherry-pick, not code to port: it is slow and drifts out of sync, which is what Rust is for
(D2).

## D19. Logging goes through `tracing`

*Krondor, 2026-11-27.*

Every crate logs through the `tracing` facade, the "workspace's chosen logging facade" that
`docs/CODING_STANDARD.md` refers to. Library crates depend on `tracing` only. The app (`crates/starvizion`) installs
the subscriber that decides where log lines go.

**Why:** `tracing` carries structured fields and spans, not just text, so a log can say which Vizlet, NeuroNode or
plugin a message came from. That is what a support bundle needs. Its subscriber layers can also write a file for
the support bundle and the console at the same time. The simpler `log` crate has none of this.

**Follows from it:** keystrokes still never reach a log (D5). Choosing and setting up the subscriber is part of
whichever slice first needs it in the app.

## D20. Controllers are read through SDL3's joystick layer

*Alan, 2026-12-04.*

`crates/input` reads controllers with [SDL3](https://wiki.libsdl.org/SDL3/CategoryJoystick) through the Rust `sdl3`
crate, using SDL's **joystick** API only, never its gamepad (game controller) API. SDL3 does the per-OS work on
Windows and Linux, so StarVizion writes no HID, DirectInput, XInput or evdev reader of its own. Hot-plug is
event-driven: SDL reports a device added or removed. `hidapi` is kept only as a fallback for a device SDL reads
badly, and is not planned unless one turns up.

Every device is read generically, with no per-brand or per-model code: axis 1..N, button 1..N, and each hat
expanded into one button per direction. A device is identified by vendor ID, product ID and serial number, with the
device path as the tie-break when serials are missing or identical ([Signals](signals-and-synapses.md#signals)).

**Why:** the joystick API enumerates every device as numbered axes, buttons and hats, exactly the generic shape
StarVizion wants, and reports VID/PID, serial and path. D13 rejected SDL's *game-controller* API (and `gilrs`)
because it forces an Xbox layout. The joystick API does not. Alan has used SDL3 for the same job in BindForge.

*Changed by Input slice 1 and confirmed by Alan, 2026-12-06 (build Pick 1):* StarVizion uses the `sdl3-sys`
bindings, not the `sdl3` wrapper crate, which runs only on the main thread and does not expose a joystick's vendor
and product ID, serial or device path.

**What it supersedes in D13:** the hand-written per-OS backends. D13's reasons, "one interface in
`crates/input`" (nothing above the input layer knows SDL is there) and the Linux udev rule (D6) still apply.

## D21. UI and rendering: egui on wgpu, egui-snarl for the graph, redraw only on change

*Alan and Krondor, 2026-12-03; recorded 2026-12-04.*

- **egui**, run through its app framework **eframe**, for all of StarVizion's own UI.
- **wgpu** as eframe's renderer and for drawing Vizlet layers.
- **egui-snarl** for the node-graph editor ([UI Layout](ui-layout.md)).
- **Event-driven redraw.** A Vizlet window is redrawn, whole, only when something it shows changed. When nothing
  changed nothing is drawn. Anything that reads time redraws every frame while it animates, then stops.
- **Static layers are cached** (as wgpu textures) and redrawn only when they change or the window is resized.

**Why:** egui is immediate-mode and redraws only on request, which fits change-driven evaluation. egui-snarl gives
a Blueprint-style graph with typed pins on the same toolkit. Smoothness comes from frame rate and vsync, not from
redrawing less of a window.

**What it supersedes:** "the UI toolkit is not chosen yet" (roadmap, build plan), and "evaluated per frame" in the
StarCalc and node docs (see D22).

**Still to prove in the first window slice:** each Vizlet as its own native window (an egui viewport), and
transparent, always-on-top, frameless and click-through windows on Windows, including Desktop+ capture (D18).

## D22. Signal, Synapse, NeuroNode, Vizlet: one chain, evaluated on change

*Changed since (Krondor and Alan, 2026-12-30, [D109](#d109-no-neuronodes-drawings-go-straight-into-the-vizlet), Refactor slice 48):* NeuroNodes are gone, and Live and Static with them: a drawing goes from the Synapse straight into the Vizlet.

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* there is one kind of Synapse, not Sensory and Motor, and only a drawing comes out of it, so Synapses no longer pass values to Synapses ([D72](#d72-one-kind-of-synapse-and-only-its-drawing-comes-out)). The chain, change-driven evaluation, and Live and Static stand.

*Alan, 2026-12-02 to 2026-12-04.*

Data flows through one chain, described in [Signals and Synapses](signals-and-synapses.md):

- **Signals.** The input layer turns every input into a numbered Signal with no meaning attached. Controllers have
  two Signal types: **button** (on/off) and **axis** (a number). Every axis is normalized at the door from the
  device's own min/max to one standard range, **−1.0 to 1.0** (StarCalc's existing range; confirm at the sit-down).
  Labels such as "pitch" exist only where the user writes them.
- **Synapses** shape Signals. They are written in StarCalc, built either by typed script or by drag-and-wire, one
  engine underneath. A **Sensory Synapse** reads data (a Signal, directly or through another Synapse). A **Motor
  Synapse** reads only time and constants. The kind is worked out from what it reads, never set by hand. Synapses can
  feed Synapses; a loop is an editor error.
- **NeuroNodes** are a Vizlet's layers. A NeuroNode is **Live** only when data reaches it through a Sensory Synapse
  (or a Signal bound directly, a pass-through shortcut). Otherwise it is **Static**, even if it animates with a Motor
  Synapse. StarCalc is the only place NeuroNode behaviour lives.
- **Vizlets** are windows holding NeuroNodes (D18). A Vizlet gets its own live window the moment it is created.
- **Evaluated on change.** Only what a changed Signal reaches is re-evaluated and redrawn, in dependency order.
- **No hard limits.** A performance readout and soft warnings instead.

**What it supersedes:** "any binding makes a node Live", per-frame evaluation, bindings only from device inputs to
NeuroNodes, and the roadmap's Vizlet-wide shared locals (Synapses are the shared unit).

## D23. Template Library and User Library ship in the first release; CortexUnit is dropped

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* using a template copies it straight into the place where it is used, and no longer into the User Library first ([D60](#d60-the-start-screen)). The two libraries stand, and CortexUnit stays dropped ([D75](#d75-cortexes-folding-part-of-a-graph-away)).

*Alan, 2026-12-03.*

StarVizion ships a read-only **Template Library** of Synapses, NeuroNodes and Vizlets. Using a template copies it,
with everything inside it, into the user's **User Library**, where it is edited freely. Templates also teach how the
pieces fit, and include replicas of Elite Intel and Frameshift Command displays. Plugin-shipped Vizlet templates
(D8, D11) appear in the Template Library.

**What it supersedes:** CortexUnit on the roadmap. It is not needed: the two libraries cover it.

## D24. The editor: Library and graph Editor, autosave, no menus

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* the look is the four mockups in `mockups/device-nodes`, not the v2 mockup ([D58](#d58-version-05-what-it-is-for-and-the-ways-to-play)). The Signals panel becomes Input sources ([D61](#d61-the-graph-editor-input-sources-one-toolbar-row-a-folded-right-pane)). A Synapse is edited on its node and in its own tab, not only in the right panel ([D59](#d59-one-window-with-library-and-editor-engrams-and-synapses-open-in-tabs), [D76](#d76-starcalc-in-both-editors)). The start screen has no Properties column and no Library button, and its Vizlets are poster cards ([D60](#d60-the-start-screen)). Autosave without a Save button or menus stands.

*Alan, 2026-12-03 and 2026-12-04.*

StarVizion's main window has two views, **Library** (the landing page) and **Editor** (a Blueprint-style node graph).
Everything is saved the moment it changes, with Undo/Redo; there is no Save button and no File/Edit/View/Window/Help
menus. Layout and behaviour are in [UI Layout](ui-layout.md); the definitive mockup is
[mockups/StarVizion_Mockup_v2_Graph.html](mockups/StarVizion_Mockup_v2_Graph.html).

**How Undo is built** (*2026-12-25, Refactor slice 33, Krondor approving the plan; our picks, for Alan to change*)

- **One history for the whole app,** in memory until StarVizion closes (D77), and the last 500 steps of it. What it does for
  the user is in [UI Layout, Undo and Redo](ui-layout.md#undo-and-redo).
- **A step holds each Vizlet it changed whole,** before and after, so one Undo takes back everything one action did. The names
  and icons of devices are in it too.
- **What StarVizion changes by itself is no step:** a serial saved, an input renamed after its Signal, a device's details
  brought up to date. It happens again by itself after an Undo, and it does not clear Redo.
- **Undo saves like any other change.** A deleted Vizlet goes from the database at once, as before, and Undo writes it again.

**What it supersedes:** the two-tab Vizlet Editor, Node Stack Panel, Device Input Monitor and Signal Inspector.


## D25. The device identity type lives in `model`

*Krondor, 2026-12-04, in Input slice 1.*

`DeviceIdentity` (vendor ID, product ID, serial, device path, and the rule that matches a stored identity to a
connected device) is defined in `crates/model`. `crates/input` depends on `model` and fills it in from SDL.

**Why:** Vizlet files store the identity so a Vizlet finds its device again, and dependencies point towards `model`
(`docs/CODING_STANDARD.md`). Defining it in `input` would make `model` depend on the crate that reads devices.

**Follows from it:** `model` still reads no device; it only stores which device a Signal came from. While a device
is connected, Signals carry a short-lived device key from `input` instead of the whole identity
([Device identity](signals-and-synapses.md#device-identity)). The Signal kind (`SignalKind`, axis or button) moved
into `model` for the same reason (*Alan and Krondor, 2026-12-05, Model slice 1*); `input` re-exports it.

## D26. Engrams: what is drawn is its own node; Synapses change it; a NeuroNode is a blank pane

*Changed since (Krondor and Alan, 2026-12-30, [D109](#d109-no-neuronodes-drawings-go-straight-into-the-vizlet), Refactor slice 48):* NeuroNodes are gone. An Engram and a Synapse's drawing go straight into the Vizlet.

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* glow, edge fade, edge line and overall opacity leave the Engram for Glia, edge line and its colour are dropped, and an Engram may read the Vizlet's width and height ([D67](#d67-an-engram-is-only-a-shape-and-its-look), [D70](#d70-glia-effects)). It is edited on its node and in the Engram editor ([D61](#d61-the-graph-editor-input-sources-one-toolbar-row-a-folded-right-pane), [D76](#d76-starcalc-in-both-editors)). Motor and Sensory go ([D72](#d72-one-kind-of-synapse-and-only-its-drawing-comes-out)). An Engram straight into a NeuroNode is still drawn in the centre, and only a Synapse moves it.

*Alan, 2026-12-04. Shown in the v2 mockup.*

- **Engram** is a node kind holding one **stored drawing**: a shape (Circle, Square, Line, Arc, Bar, Text, a grid, a
  Bitmap, or a Parametric shape written in StarCalc) and its **base look** (size, colour, opacity, glow, glow colour,
  edge fade, edge line). It has **no input pins** and never reads data, time or position. It has one output, a
  visual object.
- **Synapses do all the changing.** A Synapse takes Signals (or other Synapses' values) and one or more Engrams on
  **Object** pins. For each drawable property (position, size, colour, glow, opacity, rotation) it has a **slot**
  holding a StarCalc formula; a blank slot keeps the Engram's own value. Example:
  `colour = (in.Axis + 1) / 2 > 0.9 ? red : engram.colour`. A Synapse can instead hold a longer StarCalc script whose
  variables are its pins and whose results fill the slots. Its **Draw** output is the changed Engram.
- **Synapses chain.** A Draw output can feed another Synapse's Object pin before it reaches a NeuroNode (XY Position →
  Edge Warning → Stick Dot). **One Engram can feed several Synapses**; each one changes its own copy.
- **A NeuroNode is a blank pane** the size of its Vizlet window, with no shape or look of its own. Whatever is wired
  into its **Draw** pin is drawn on it. An Engram wired straight into a NeuroNode is drawn unchanged, centred.
- **Motor Synapses** (time only) are unchanged and feed a slot the same way, for example Breathe into the Glow slot.
  There is no separate "effect" Synapse kind and no modifier nodes: Sensory and Motor are still the only kinds.
- **Node kinds** are now Signal, Synapse (Sensory or Motor), Engram, NeuroNode and Vizlet.
- **Data flow only.** The graph carries values; it has no events and no flow control. Conditions live inside StarCalc
  (`a ? b : c`).
- **The Parametric Engram is an open capability.** Alan expects it to cover a lot of what a fixed shape list cannot;
  how far it goes is worked out as StarCalc grows.

**What it supersedes:** a primitive chosen once on each NeuroNode (Dot, Bar, Text and so on) with its properties as
NeuroNode expressions and NeuroNode pin defaults. Those shapes and properties now belong to Engrams, and the
property expressions move into Synapse slots. Krondor's settled Bar and Bitmap properties
([Vizlets and the Node System](vizlet-and-node-system.md#bar-and-bitmap-properties)) carry over as Engram properties.
It answers Model slice 1 question 5 (shapes are Engram kinds, not NeuroNode types) and part of question 4 (an unwired
look slot keeps the Engram's value).

## D27. Graph groups

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* a group is now a Cortex. Only nodes that come before a NeuroNode go into one, and closed it is a box with a name and a preview ([D75](#d75-cortexes-folding-part-of-a-graph-away)).

*Alan, 2026-12-04. Shown in the v2 mockup.*

Any set of nodes in a graph can be boxed into a named **group**. A group can be collapsed into one node that shows
only the pins wired across its edge, copied, and **saved to the Library**, where a **Groups** filter lists saved
groups next to Synapses, Engrams and Vizlets. A saved group is a reusable piece of graph, such as "Stick
Dot with Halo".

## D28. Files: one shared format version; dates as sortable UTC timestamps

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* items are no longer files, so there is no version in each file: one database carries the version and layout ([D77](#d77-everything-the-user-makes-is-in-one-database)). Dates as UTC timestamps and the rest stand.

*Alan, 2026-12-04, answering Model slice 1 question 7.*

- **Format version in every file, from 0.01.** Every file StarVizion writes (Synapse, Engram, NeuroNode, Vizlet,
  HoloFrame, saved group, export packages and the placeholder Signals in them) carries one **shared format version**
  number. All files written by one release carry the same number. On load, an older version is upgraded, and a newer
  one is refused with a clear message rather than half-read. The version goes up when the file layout changes.
  *Open (Alan):* whether the format version simply follows StarVizion's own version or moves on its own.
  *Answered (Alan, 2026-12-06, [D35](#d35-build-picks-inputs-name-themselves-names-are-unique-files-carry-two-versions)):* it moves on its own.
  Every file carries **two stamps**: the StarVizion version that saved it (`"starvizion": "0.01"`) and the format
  version, which goes up only when the way that kind of file is written changes.
- **Dates.** Every date StarVizion stores is a UTC timestamp written year, month, day, hour, minute, second (ISO 8601,
  `2026-12-04T23:24:00Z`), so dates sort chronologically as text. Not Unix seconds.
- **Pin defaults** are stored as StarCalc literals with their type (`0.5`, `true`, `#FF0000`, `"text"`), checked when
  compiled: the same way a user types them in a formula, so one parser reads both.

**What it changes:** the Model slice 1 recommendation to store Unix seconds and to leave the version number until
after 0.01. D9 (formats change freely before 1.0) still holds; the version number is how those changes are detected.

## D29. Model slice 1 plan: wires in the Vizlet, Engram size, script = locals, and four UI asks

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* locals are called Variables ([D72](#d72-one-kind-of-synapse-and-only-its-drawing-comes-out)). How they work, and the colour picker, stand.

*Alan, 2026-12-05, answering Krondor's "Model slice 1 plan, after D26 to D28". The full replies are in
[Model-Slice-1-Plan-Answers-2026-12-05.md](decisions/Model-Slice-1-Plan-Answers-2026-12-05.md).*

- **The Vizlet graph holds every wire,** the Draw wire included, plus node positions, the layer order and groups.
  The NeuroNode stores nothing about what feeds it. Every part of a graph has an id. *Replaces Alan's earlier answer
  to Model slice 1 question 1.*
- **Engram size** is each shape's main measure: a Circle's radius, a Bar's length, a Text's font size. The shape's
  other values sit beside it. **A Synapse must also be able to drive a Bar's fill** (from one end or the centre,
  colour changing with the amount); how (a fill slot or shape-specific slots) is Krondor's call, and both approaches
  are tried once Vizlets can be built.
- **Dates** use the `jiff` library and the computer's clock as it is.
- **A Synapse's script is its locals,** shown as text. Simple formulas are typed on the node; **double-clicking a
  Synapse opens a Synapse editor** (tab or window) for longer scripts. Simple, but powerful for those who want it.
- **Colours** are stored as `"#RRGGBBAA"`. The editor gets a **colour picker**: palette, one way to dial a colour
  (wheel and brightness bar with RGB, HSL and hex fields), "Add to palette", OK. *Built in Refactor 7c (2026-12-26):
  the palette is kept in `settings.json`, outside the database ([D77](#d77-everything-the-user-makes-is-in-one-database)),
  and the wheel is our own drawing, as egui has none (Krondor, 2026-12-26). The rest is in
  [UI Layout — Colour Picker](ui-layout.md#colour-picker).*
- **Game modes** are stored as opaque ids from the provider, since 2026-12-31 as any other state of a plugin ([D113](#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)). The per-Vizlet mode list Alan wants is in
  [UI Layout — Elite Dangerous Modes](ui-layout.md#elite-dangerous-modes-v1-via-the-elite-intel-plugin).
- **Colour and text Synapse inputs** default to white and empty text.
- **Layer order** is an ordered list of NeuroNode ids, first = top (frontmost). A hand-edited, broken file is the
  user's problem; a message in Problems is enough.
- **Groups:** a node is in at most one group, groups don't nest, a collapsed group stores one position.

## D30. The User Library folder and autosave live in `model`

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* the User Library folder is replaced by the database ([D77](#d77-everything-the-user-makes-is-in-one-database)). Saving by itself, half a second after a change and off the render thread, stands.

*Krondor, 2026-12-05, in Model slice 2.*

`crates/model` reads and writes the User Library folder (`LibraryFolder`) and runs the debounced saver thread
(`Autosave`). The app only opens the folder at start, hands each changed item to `Autosave::mark_dirty`, and shows
the save status. The details (folder, file names, what is reported on load, the 500 ms delay) are in
[Vizlet Persistence](holoframes-and-persistence.md#vizlet-persistence).

**Why:** writing the user's files is `model`'s job, so the debounce and the failure reporting are tested with the
files they write, without a window. It also gives the saver a home before any editor code calls it (Render 3 is the
first caller). `model` still knows nothing about rendering, devices or windows. It returns load problems as typed
values instead of logging them, so it does not depend on `tracing`.

## D31. YouTube live chat is built in, like controller input

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* the YouTube tab becomes the plugin's icon in Input sources, with its connection under it ([D61](#d61-the-graph-editor-input-sources-one-toolbar-row-a-folded-right-pane)), and its fields are items on one Plugin node ([D71](#d71-one-plugin-node-described-by-the-plugin)). YouTube stays built in, and the key is still never logged.

*Krondor, 2026-12-05.*

StarVizion reads the pilot's own YouTube live chat and offers it as data a Vizlet can show: the latest chat line, the
latest Super Chat (or Super Sticker) and the latest membership event, as text and number fields. It is built in, in
`crates/youtube`, not a plugin: a casual user cannot write a YouTube connection, so StarVizion provides it the way it
provides HOTAS input. It is off until the pilot enters a YouTube Data API key and their stream's address in the
Signals panel's YouTube tab and clicks Connect. It only reads the chat; it never posts.

- **How:** one REST call (`videos.list`) finds the stream's live chat; then one gRPC stream
  (`liveChatMessages.streamList`) stays open and YouTube pushes messages down it. A dropped stream is reopened from
  its last page token, so nothing is shown twice. It runs on its own thread with its own tokio runtime; the render
  thread never waits on the network. Ported from Krondor's YouTubeVocalizer.
- **The fields** are listed in [YouTube Chat Signals](signals-and-synapses.md#youtube-chat-signals). Graphs have no
  events (D26), so each Super Chat and membership event also raises a count, which a Synapse can watch for change.
- **The API key** is saved in `StarVizion/youtube.json` in the per-user config folder, not in the User Library,
  which users share. On Linux only its owner can read the file. It is never logged.
- **"Try Super Chat" and "Try membership"** feed made-up events into the fields. YouTube has no test mode, and
  nobody should have to pay to try a Vizlet.

**Why:** a stream overlay is a natural use of StarVizion beyond hardware, and it shows that a Vizlet can show any
data, not only a controller's. Data plugins (D8, D12) cannot do this yet: there is no WebAssembly host, and the gRPC client
(tonic) does not build for a WebAssembly component today.

**What it changes:** D12 says data-driven content comes from plugins; YouTube chat is the exception, treated as
infrastructure. It also answers [Plugin Signals](signals-and-synapses.md#plugin-signals)' open question for this
source: these Signals carry text as well as numbers and booleans.

**Not yet:** the fields cannot be dragged onto the graph. A graph's Signal node stores a device Signal (device, kind,
number); a named, typed source Signal needs a model and file change, and graph evaluation (Render 5) comes first.
*Done 2026-12-21: [D53](#d53-data-source-fields-are-signals-on-the-graph-an-event-lasts-through-age-and-showing).*

## D32. OpenGL on Windows; one window per Vizlet

*Krondor and Alan, 2026-12-05, from Alan's tests on Windows.*

- **Windows draws with OpenGL** (eframe's `glow` renderer); Linux keeps wgpu. With wgpu, a Vizlet window was white
  on the Windows desktop, though Desktop+ and SteamVR captured it transparent: wgpu's default DirectX 12 swapchain
  cannot be transparent on the desktop. wgpu's DirectComposition mode made capture opaque too, because eframe does
  not create the window without its redirection bitmap. With OpenGL the window is transparent on the desktop, in OBS,
  and in VR through Desktop+ and SteamVR.
- **One window per Vizlet.** That one transparent window serves a pilot on a monitor, VR through Desktop+ and
  SteamVR, and OBS. Its settings (always on top, click-through, background) decide how it behaves. What the Overlay
  and Capture-window switches become is settled when their controls are built (Render and editor slice 11).

**Why:** a white box over the game makes desktop overlays useless on Windows, and OpenGL is a renderer eframe already
ships: every Vizlet is drawn with plain egui shapes, so nothing else changes. One window instead of two halves the
windows to manage, now that capture keeps transparency.

**What it changes:** D21 (egui on wgpu) holds on Linux only; on Windows egui draws through OpenGL. D18's two kinds of
window become two uses of one window. Whether a click-through window can still be captured is not tested yet.

*Amended by [D47](#d47-vizlet-windows-are-drawn-outside-eframe-on-starvizions-own-event-loop) (2026-12-15):* Vizlet
windows are no longer eframe viewports; they are StarVizion's own windows, drawn with OpenGL on every platform.

## D33. Engram shapes are formulas; Synapses drive their settings

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* X, Y, Rotation, Colour, Glow, Opacity and Text are not the Synapse's own any more ([D66](#d66-the-in-synapse-switch-and-the-synapse-properties-box)). The two anchors become one Pivot on Kinesis, which can be driven, and the Bar grows from its centre without one ([D69](#d69-kinesis-placing-and-moving)). Glow, edge fade, edge line, opacity and the gradient leave the Engram ([D67](#d67-an-engram-is-only-a-shape-and-its-look), [D70](#d70-glia-effects)), and a gradient has any number of stops. A setting picked from a list can be driven ([D66](#d66-the-in-synapse-switch-and-the-synapse-properties-box)). `engram.X` and `engram.Glow` become `kinesis.PositionX` and `glia.Glow` ([D76](#d76-starcalc-in-both-editors)). The 15 shapes, degrees, logical pixels and formulas without memory stand.

*Alan, 2026-12-06, answering Krondor's slot questions and build picks:
[StarCalc-Slot-Answers-2026-12-06.md](decisions/StarCalc-Slot-Answers-2026-12-06.md),
[Build-Pick-Answers-2026-12-06.md](decisions/Build-Pick-Answers-2026-12-06.md) (Pick 3, Engram changes) and the Matrix
follow-ups in [StarCalc-Slot-Followups-2026-12-06.md](decisions/StarCalc-Slot-Followups-2026-12-06.md), then his answers to the shape
questions in [Shape-Answers-2026-12-06.md](decisions/Shape-Answers-2026-12-06.md).*

- **A shape is a formula with settings.** An Engram holds a shape: a path its formula draws, with named settings (an
  Ellipse's Width and Height, a Polygon's number of Sides). The shape picker is a **library of
  presets**: picking one puts its formula and settings into the Engram, and an advanced user can change the formula,
  as with After Effects expressions. Shape kinds: Points/Line (a list of points; closed is a polygon), Formula
  (StarCalc), Text and, later, Bitmap. Every shape has Fill (on/off), Outline thickness, Colour, Opacity, Glow and two anchors. The
  picker also lists familiar names (Circle, Hexagon, Chevron) as presets that set a shape's values.
- **An Engram is not a box.** It has no width, height or size of its own; its shape's settings say how big it is.
  The Bar Engram type and the Bar fill slot go: a bar is a Rectangle that a Synapse grows by driving its setting (10
  high and 0 wide, its Width driven by an axis).
- **No position of its own; two anchors instead.** The **size anchor** is the point an Engram grows from, and the
  point a Synapse's X and Y place. The **rotation pivot** is the point it turns around; it follows the size anchor
  until the user moves it. Each is picked with 9 dots on the shape's box (corners, edge midpoints, centre) and stored
  as an X and Y from −1 to 1 on that box (0, 0 is the centre). Anchors are set on the Engram only: Synapses have no
  anchor slots.
- **Synapse slots.** Common to every shape: **X, Y, Rotation, Colour, Glow, Opacity and Text** (Text fills a Text
  Engram's words from a text Signal, `Text = Chat`; the Text Engram is the formatting). Beside them, the **settings
  of the shapes on its Object pins, by name**: `Width = Throttle * 200`. A setting drives every Engram on the
  Synapse whose shape has a setting of that name; the others ignore it. All Engrams on a Synapse's Object pins get
  the same changes; different movement needs separate Synapses. A blank slot keeps the Engram's value.
- **Position is two slots, X and Y,** so filling only one locks movement to that direction. Each has its own **Units**
  dropdown, saved with the Synapse: **Normalised** (the default: 1 is the NeuroNode's edge, −1 the opposite edge, 0
  the centre, each axis to its own edge, so a wide NeuroNode turns a stick's circle into an oval, as intended) or
  **Pixels** (1 is one pixel from the centre). 2D only; 3D is a far-future idea.
- **Pixels are logical pixels:** they follow the OS display scaling. Shape settings are in pixels.
- **Colour** is a single colour or a **gradient across the shape** (left to right, up to 5 stops). The gradient
  lives on the Engram only: a Synapse never changes it, though its Colour slot can replace it with a plain colour. A
  colour that changes with the input (hot/cold) is a formula, as `lerp` already allows.
- **Angles are degrees** wherever a user types one (Engram settings and slots): 0 right, 90 down, clockwise.
  StarCalc's maths functions stay in radians.
- **Formula names.** A slot formula reads the Synapse's inputs by their variable names (`Axis1`), never the Signal
  itself, so rewiring a pin never breaks a formula. The only dotted name is `engram.<name>`: that slot's or
  setting's value as it came in on the Engram this Synapse is changing. Names are one word with capitals, like input
  variables: "Outer radius" is `engram.OuterRadius`.
- **No self-remembering locals.** A local is a pure calculation; it cannot read its own last value, and the Toggle
  example is dropped. Controller buttons are momentary: StarVizion shows the input, it does not toggle things.
  Memory lives in the source (a chat Signal keeps its last lines) or inside built-in functions (`smooth()`,
  `rising()`), never in a user's local.
- **New functions:** `length(x, y)`, `rising(onoff)` and `dark(colour, amount)`.

**Why:** shapes stay open-ended. Users pick from a library, see that every shape is a formula, and can change it;
data drives a shape's own settings instead of one fixed size. Separate X and Y let a Vizlet lock movement to one
direction.

**What it changes:** D29's Engram size ("each shape's main measure") and its Bar fill requirement; the fill slot
from Model slice 1; the Engram shape list in `vizlet-and-node-system.md`, which becomes presets of four kinds; sizes
no longer scale with the window's shorter side. In code: `starvizion_model::Engram` and `Slots`, the Selected Node
panel and the window drawing.

**Settings:** Alan listed 15 shapes and their settings the same evening (folding a first list of 31, then splitting
Path from Line); they are in [Shape Presets](vizlet-and-node-system.md#shape-presets), with on/off settings drivable
from a Synapse and End caps set on the Engram only. Grid came later (Refactor slice 24, 2026-12-28, [D91](#d91-a-grids-cells-and-a-polar-grid-that-fills-the-window)).

## D34. Panels dock, tab or tear off; the Synapse editor is script only

*Alan, 2026-12-06, in [Shape-Answers-2026-12-06.md](decisions/Shape-Answers-2026-12-06.md), Synapse editor and panels.*

> **Changed for 0.5** by [D81](#d81-alans-answers-on-the-05-plan): tearing off onto other monitors comes after 0.5. A double-click on an empty part of the
> Synapse node opens its editor, and so does its Edit button.

- **Every panel can dock, sit in tabs, or tear off** as a floating window onto another monitor: Signals, Selected
  Node, the Synapse editor, Output Log and Problems. The layout is remembered between sessions.
- **The Synapse editor** opens on double-click and is **script only**: there is no Visual (drag-and-wire) mode. It
  shows the inputs with their live values, the locals and slot formulas in large boxes with syntax colouring and
  error marks, the live result of each line, and a side list of **blocks**: functions and snippets with short
  descriptions. Double-clicking a block, or dragging it in, inserts it at the text cursor with fill-in placeholders,
  as in `clamp(value, min, max)`.

**Why:** a pilot with several monitors wants the Signals and the Synapse editor beside the game or the Vizlet, not
inside one window; and a typed script with live values and insertable blocks gives what the Visual mode would, with
one surface to build.

**What it changes:** "two ways to build, one engine" (`signals-and-synapses.md`, `ui-layout.md`'s Script / Visual
switch) is dropped.

**Tear-off is real** (*Alan, 2026-12-06*): a torn-off panel is its own OS window that can go onto another monitor.
Window positions are remembered, and panels can dock in the main window or in any torn-off window. *Krondor's note:*
multiple OS windows already work with OpenGL on Windows (every Vizlet window is one), but egui_dock (0.22 for our egui
0.37) tears tabs off only into floating windows inside the main window, so showing a torn-off window in a viewport of
its own is StarVizion's to build, on top of egui_dock or without it. How is decided when the docking slice is
planned.
## D35. Build picks: inputs name themselves, names are unique, files carry two versions

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* a deleted node is gone, unless the user saved it to the Library ([D77](#d77-everything-the-user-makes-is-in-one-database)).

*Alan, 2026-12-06, answering Krondor's eight build picks in
[Build-Pick-Answers-2026-12-06.md](decisions/Build-Pick-Answers-2026-12-06.md). Pick 3 and the Engram answers are in D33, the
SDL bindings (Pick 1) in D20, the OpenGL renderer in D32.*

- **Synapse inputs name themselves (Pick 2).** Wiring a Signal onto a Synapse, or onto its "+ add input", creates the
  input: its label comes from the Signal ("Axis 1", or the Signal's user-given name once Signals can be renamed) and
  its variable from the label (`Axis1`). Editing the label updates the variable ("Lateral thrust" → `LateralThrust`)
  **until the variable is used in a formula**; from then on the variable stays fixed, so formulas never break.
  *Changed by [D43](#d43-graph-connections-are-puzzle-pieces-a-pins-name-is-its-formula-name):* one name, and
  renaming it updates the formulas. Bind
  names exported from BindForge are a future idea for Alan and Krondor.
- **One node per item per graph (Pick 4).** An Engram appears once in a graph and is wired to as many Synapses as
  needed; a separate Engram with its own shape and look is the user's choice, made by duplicating. *Changed by
  [D36](#d36-engrams-into-neuronodes-native-presets-old-engram-files-dropped):* Pick 4 also said Engrams wire only to
  Synapses; an Engram can now also go straight into a NeuroNode, for a static drawing.
- **Deleting (Pick 5).** Deleting a node removes it from that graph only; the User Library copy, saved chains and
  groups included, stays. Items are deleted for good only in the Library view, and that is final (a backup system may
  come later). *Since 2026-12-25 Undo brings a deleted Vizlet back until StarVizion closes ([D24](#d24-the-editor-library-and-graph-editor-autosave-no-menus)).* The shipped Template Library can never be deleted or changed by the user.
- **Refused wires (Pick 6)** show briefly above the graph and in the Output Log, never in Problems, which holds issues
  in saved work. *As Render slice 3 built.*
- **Graph zoom (Pick 7)** runs from 20% to 150%, and up to 200% on 4K-class screens if that is easy. egui already
  follows the OS display scaling, so whether that covers 4K is checked before adding anything. A visible zoom readout
  shows the current percentage and lets the user pick a level.
- **Ids and names (Pick 8).** Every saved item (Vizlet, Synapse, Engram, NeuroNode, template, group) has a generated
  UUID. A duplicate id can only come from outside StarVizion (a file copied by hand, an item imported twice), and the
  newcomer gets a fresh id instead of one being silently dropped. **Names are unique per kind:** a Synapse, an Engram,
  a NeuroNode, a Vizlet and a Signal may all be called "Throttle", but never two Synapses or two Vizlets. *Changed
  by [D45](#d45-our-own-file-extensions-one-file-per-device-names-unique-in-the-library-only):* unique in the
  Library only; a copy inside a Vizlet keeps its name. Naming,
  renaming and saving refuse a taken name, and new items number themselves ("New Synapse 2"). Autosave 500 ms after
  the first change is confirmed (D30).
- **File versions.** Every file carries the StarVizion version that saved it (`"starvizion": "0.01"`) and its format
  version (D28). An older format is recognised and upgraded on load. There is no per-item edit history.

**What it changes:** the input variable no longer stays fixed from the start (Render slice 10); two files with one id
no longer keep only the first (Model slice 2); the graph zoom no longer stops at 100% (Render slice 3).

**Confirmed with Alan (2026-12-07, [D36](#d36-engrams-into-neuronodes-native-presets-old-engram-files-dropped)):**
Pick 4 said Engrams "still wire only to Synapses, never straight to a NeuroNode". Alan reversed that: an Engram can
go straight into a NeuroNode's Draw pin, as D26 had it.

## D36. Engrams into NeuroNodes, native presets, old Engram files dropped

*Changed since (Krondor and Alan, 2026-12-30, [D109](#d109-no-neuronodes-drawings-go-straight-into-the-vizlet), Refactor slice 48):* an Engram that is not animated goes straight into the Vizlet, as there are no NeuroNodes.

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* editable shape formulas are needed now, for the Engram editor ([D76](#d76-starcalc-in-both-editors)). Presets are still drawn natively, and an Engram still goes straight into a NeuroNode.

*Alan, 2026-12-07, answering the three questions left open for Model slice 5.*

- **An Engram can plug straight into a NeuroNode's Draw pin.** This is for a completely static drawing, such as a
  background, and it is drawn exactly as stored. Signals still never plug into a NeuroNode. Anything animated or
  scripted goes Engram → Motor Synapse → NeuroNode.
- **Shape presets are drawn natively (in Rust) first,** but only if their settings still work as settings: rounded
  corners, star points and polygon sides. A preset that cannot support its settings natively is drawn through its
  StarCalc formula instead. If any preset needs the formula route, Alan is told before StarCalc slice 6 (the sweep)
  goes on the Path to 0.01.
- **Old Engram files are dropped, not upgraded.** An Engram saved as `"format": 1`, with a Bar type and a size, is
  not loaded: it is reported as a load problem in the log, and StarVizion does not crash. Until the first release,
  compatibility is not kept (D9), so anything can break.

**What it changes:** Pick 4 of D35 ("Engrams wire only to Synapses", in
[Build-Pick-Answers-2026-12-06.md](decisions/Build-Pick-Answers-2026-12-06.md)) is reversed and D26's rule stands. The Model
brief's open question on how 0.01 draws its presets is settled: StarCalc slice 6 stays off the Path to 0.01 unless a
preset needs its formula. D28's and D35's "an older format is upgraded on load" does not cover these Engram files.

## D37. File format 2: D33's Engram shapes and Synapse slots

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* glow, edge fade, edge line and overall opacity leave the Engram for Glia ([D67](#d67-an-engram-is-only-a-shape-and-its-look), [D70](#d70-glia-effects)).

*Krondor, 2026-12-11, Model slice 5. Confirmed by Alan the same day, every point as built, and the preset starting
values in `vizlet-and-node-system.md` with them
([Model5-StarCalc-Answers-2026-12-11.md](decisions/Model5-StarCalc-Answers-2026-12-11.md), answers 1 to 6).*

- **The shared format version goes to 2** (D28). Engrams and Synapse slots changed shape with D33, so files with the
  new layout carry a new number instead of sharing format 1 with the old one, which could cause strange problems
  later.
- **Upgrading format 1:** Engrams are dropped and reported (D36). A Synapse keeps everything except its Position,
  Size and Fill slots, which format 2 does not have: each one that held a formula is reported as a load problem,
  since X and Y cannot be read out of `(X, 0)`. NeuroNodes, Vizlets and the app's own settings files read as they
  are.
- **Fill can be driven by name.** A Synapse's setting slot called `Fill` reaches every Engram (every shape has
  Fill), beside the settings of the shapes on its Object pins (Shape-Answers 5).
- **Preset formulas wait for StarCalc slice 6.** Presets are drawn natively (D36); the formula field an advanced user
  edits is added when the sweep can evaluate and test it.
- **Native drawing is split off** into Render and editor slice 12, before Render 5 on the Path to 0.01. Model slice
  5 draws Ellipse, Rectangle and Text, which were already drawn before the rework.

**What it changes:** D28's "format 1 is the first, so nothing is upgraded yet"; the Model brief's slice 5, which
listed each preset's formula as data.

## D38. Licence: GPL-3.0-or-later

*Krondor and Alan, 2026-12-11. Numbered D25 on `main`, where this branch's D25 (the device identity type) did not
exist yet.*

StarVizion is licensed under the GNU General Public License, version 3 or (at your option) any later version
(SPDX `GPL-3.0-or-later`), replacing MIT. No release was made under MIT.

**Why:** Krondor and Alan agreed to move all their projects to GPL-3; Elite Intel moved on 2026-12-10.

**Plugins are not bound by the GPL** *(Krondor, 2026-12-11)*. StarVizion is an application, not a library. Plugin
authors ship their plugins, not StarVizion, and license them as they choose. Because a `.svplugin` contains the plugin
interface it was built against (the WIT bindings and `starvizion-provider-api`, D8, D15), this is granted explicitly
as an additional permission under GPL-3 section 7, in [LICENSE-PLUGIN-EXCEPTION](../LICENSE-PLUGIN-EXCEPTION). It
covers plugins only: StarVizion and modified versions of it stay under the GPL.

## D39. `rising()` and `dark()`: the details StarCalc slices 4 and 5 needed

*Alan, 2026-12-11, answers 7 to 10 in [Model5-StarCalc-Answers-2026-12-11.md](decisions/Model5-StarCalc-Answers-2026-12-11.md).*

- **`rising()` is false on its first frame,** even if the value is already on. It fires only when it has seen the
  value go from off to on, so opening a Vizlet with a button held is not a press.
- **`rising()` in a branch not taken stops watching,** the same rule as `smooth()`: the unused half of `a ? b : c`
  is never run, so its memory does not move. If the value turned on meanwhile and is still on when the branch is
  taken again, it fires then.
- **`dark(colour, amount)` blends toward black:** red, green and blue are each multiplied by `1 - amount`; alpha is
  unchanged. Half is exactly halfway to black.
- **`amount` is clamped to 0 to 1:** below 0 leaves the colour unchanged, above 1 is black. It is never an error,
  as with `smooth()`'s speed, so a driven value that overshoots never breaks the drawing.

**What it changes:** closes the StarCalc brief's two open questions.

## D40. NeuroNodes run no StarCalc; Synapse outputs fall back to their type's default

*Changed since (Krondor and Alan, 2026-12-30, [D109](#d109-no-neuronodes-drawings-go-straight-into-the-vizlet), Refactor slice 48):* NeuroNodes are gone. The rest stands.

*Alan, 2026-12-11, answering the plan for StarCalc slice 5 (recommendations 1 to 5, all A).*

- **StarCalc runs Synapses, not NeuroNodes.** Since D26 a NeuroNode is a blank pane with no property expressions, no
  locals and no pin defaults, so StarCalc's evaluator is built for a Synapse's inputs, locals and outputs only. The
  NeuroNode context stays for a Parametric primitive's `x` and `y` (StarCalc slice 6). StarCalc slice 5 is split: 5a
  evaluates a Synapse's locals and outputs, 5b adds Engram slots.
- *Since Refactor slice 5 a Synapse has no outputs ([D72](#d72-one-kind-of-synapse-and-only-its-drawing-comes-out)), so the
  next point no longer applies.*
- **An output that has never succeeded holds its type's default**, the same as an unwired input's (D29): 0, off,
  white or empty text.
- **A failed local fails only what reads it** on that evaluation, so a branch not taken that names it does not fail.
- **Kept values own their text,** reusing one buffer, so a Synapse still evaluates without allocating.
- **Evaluation goes through the Synapse set** (`CompiledSynapse`); evaluating one expression on its own is internal to
  `crates/starcalc` (D9).

**What it changes:** the StarCalc brief's "NeuroNode set" (locals, properties and window variables), and the open
question in `signals-and-synapses.md` on whether NeuroNode locals stay beside Synapses.

## D41. Engram slots: memory per Engram, a missing setting fails one Engram, a gradient is kept

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* the gradient is on Glia, so the rule about reading `engram.Colour` from an Engram with a gradient went with it in Refactor slice 17b (2026-12-27, [D70](#d70-glia-effects)). Memory for each Engram, and a missing setting failing one Engram, stand.

*Alan, 2026-12-11, answering the questions for StarCalc slice 5b
([StarCalc-5b-Answers-2026-12-11.md](decisions/StarCalc-5b-Answers-2026-12-11.md), 1A 2A 3B).*

- **Each Engram has its own memory** for the `smooth()` and `rising()` calls in a slot. A slot runs once per Engram
  on the Object pins, so a shared memory would move once per Engram each frame.
- **A slot reading a setting its Engram does not have fails for that Engram only** (`X = engram.Width` with an
  Ellipse and an Arc on the Object pins). That Engram keeps the slot's last good value, else its own; the other
  Engrams are changed, and Problems shows a warning. A slot *driving* a setting an Engram lacks still leaves that
  Engram alone without a warning (D33).
- **Reading `engram.Colour` on a gradient Engram keeps the Engram's own value**, gradient included, for that
  evaluation, and is not an error. So `Colour = fire ? #FF0000 : engram.Colour` shows red while firing and the
  gradient otherwise, and `dark(engram.Colour, 0.3)` leaves a gradient unchanged until StarCalc can work on
  gradients. *Alan, 2026-12-12 (confirming Krondor's build):* this holds for any slot that reads it, not only Colour.

**What it changes:** closes the three open questions in the StarCalc brief for slice 5b.

## D42. Live positions stop at the window edge, and `engram.X` is in the reader's units

*Since 2026-12-30 (Refactor slice 47)* the edge is that of the Synapse, which may be smaller than the Vizlet ([D108](#d108-a-synapse-has-a-drawing-size-of-its-own)).

*Partly replaced (Refactor slice 9, 2026-12-25, [D69](#d69-kinesis-placing-and-moving)):* what stops at the edge is the pivot of the
Kinesis. There is no `engram.X` or `engram.Y` any more: a later Synapse moves the drawing from where it is.

*Alan, 2026-12-12, approving the plan for Render and editor slice 5 (1A 2A 3A 4A, plus the edge rule).*

- **The Vizlet's edge is the furthest an Engram goes.** Its final X and Y, after every chained Synapse, are limited
  to the NeuroNode's edges, so it stops there. What is limited is the point X and Y place, the size anchor, so a
  shape centred on it is still cut off by half at the edge. Between Synapses the value is not limited: a later
  Synapse reads the real `engram.X`.
- **`engram.X` and `engram.Y` are in the units of the slot that reads them,** whatever Units an earlier Synapse used,
  so `X = engram.X` never moves an Engram.
- **Slice 5 is split.** 5a is live evaluation; 5b, what happens to a Vizlet whose device is unplugged, is low
  priority and completes 0.01. 5a also brings the Always on top, Click-through and Locked switches and a plain list
  of StarCalc errors in Problems forward from slice 11.

**What it changes:** `signals-and-synapses.md` (Engrams and slots), the Render and editor brief.

## D43. Graph connections are puzzle pieces; a pin's name is its formula name

*Changed since (Krondor and Alan, 2026-12-30, [D109](#d109-no-neuronodes-drawings-go-straight-into-the-vizlet), Refactor slice 48):* NeuroNodes are gone, and their double bump with them. The Vizlet node's socket says "drop an Engram or Synapse here".

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* a NeuroNode takes any number of drawings ([D74](#d74-a-neuronode-takes-any-number-of-drawings)). A Synapse has no value outputs and there is one kind of it ([D72](#d72-one-kind-of-synapse-and-only-its-drawing-comes-out)). A device is one node, not a node for each Signal ([D64](#d64-a-device-is-one-node)). A Signal dropped on a filled property row is added beside the one there ([D66](#d66-the-in-synapse-switch-and-the-synapse-properties-box)). The puzzle pieces, the wires and the rules for names stand.

*Alan, 2026-12-12, completed with Alan's answers of 2026-12-13. Built so far: serials and device names (Render and
editor slice 13a), one name per pin (13b), pieces, sockets and the three kinds (13c, 2026-12-16). Renaming on the
piece, 13d (2026-12-17). Dragging a pin onto a slot box is dropped by
[D48](#d48-the-synapse-node-engram-properties-box-outputs-box-fit-and-pixels).*

**Look**

- **Wires stay; every connection is a jigsaw piece that pulls off.** Smooth and rounded: a narrow neck, a rounded
  head, clean curves, no sharp corners or thin slivers. Outputs bump out on the right; inputs have the matching hole
  on the left. A piece shows its name, and clicking the name renames it.
- **The nib is what a connection carries**, on the piece and on its slot:

  | Carries | Nib | Colour |
  |---|---|---|
  | Axis Signal, or a number from a Synapse | round head | blue |
  | Button Signal (on/off) | round head | amber |
  | Text or chat Signal (the piece only; no text Signals exist yet) | round head | pink |
  | Colour value | teardrop | coral |
  | Engram | rounded square head | green |
  | Synapse drawing | rounded arrow head | purple |
  | NeuroNode layer | its own nib, for the Vizlet only: *a double bump (Alan, 2026-12-16)* | its own: *gold, the colour the Engram pin had* |

**Sockets**

- **Every receiver ends in a dashed drop socket.** Synapse: one for a Signal or a value, and "drop an Engram or
  Synapse here". NeuroNode: "drop an Engram or Synapse here". Vizlet: "drop a layer here" (*"drop a NeuroNode here" since D48*), the list order being the
  stack, first on top. Dropping a piece creates the input and draws the wire.
- **A Synapse's socket always adds a pin**, with no limit for now. Dropping on a filled slot replaces what is there.
- **One piece can feed many Synapses.** Engrams and Synapse drawings can also go to a NeuroNode; a Signal never can.
- **A Synapse's value outputs are pieces too**, shaped by what they carry; dropping one on another Synapse makes a
  named input there.
- **A NeuroNode takes exactly one drawing**, from a Synapse or a static Engram (D36), and its socket disappears once
  filled. Stacking is done with more layers. This answers whether a NeuroNode takes several Draw inputs.
- **Pulling a piece off** leaves the empty slot, which formulas read as its default; × removes the slot.
- *Settled while building 13c (2026-12-16):* a piece is pulled off by dragging its name off the slot (a right-click
  also takes it off); dragging an output's name, or a wire from its nib, takes a piece to drop; a Signal dragged from
  the Signals panel onto a slot or socket arrives as a Signal node left of the Synapse. A piece with no formula name
  (an Engram, a Synapse's drawing, a NeuroNode's layer) shows its item's name, and a slot for one shows what is
  plugged in. Motor means an Engram is plugged in, straight or as another Synapse's drawing.

**Three kinds of Synapse**, still worked out from what is plugged in, never set by hand. One "+ Synapse" button
replaces the Sensory and Motor buttons, and a new Synapse is empty: drop sockets only, no starting pins.

- **Plain:** no Signal and no Engram. It can still have locals and outputs that feed other Synapses.
- **Motor:** at least one Engram, no Signal.
- **Sensory:** a Signal, with or without Engrams.

**Names**

- **A pin has one name, the one formulas read.** *Built in 13b; details from Alan's 13b answers (2026-12-14, all
  A): characters StarCalc cannot read are dropped and a leading digit gets `_` ("Roll (L)" → `RollL`, "2nd" →
  `_2nd`); a wired input's name is read-only until 13d; output names are StarCalc names too; a name a local already
  has gets `_2`; no conversion code, files converted by hand.* The separate variable is gone. Spaces are removed ("Left stick" →
  `LeftStick`).
- **Renames flow through.** Renaming a source renames the pins it feeds and every formula that reads them. A Vizlet
  that loads with an old name is updated and saved, once. Dropping a new piece into an empty slot does the same:
  pull off Axis1, drop Axis2, and the formulas say `Axis2`.
- **Renaming a filled slot renames the piece plugged into it**, a Signal's new name going to the device names: one
  name everywhere.
- **Clashes.** A pin normally has the plain name (`Axis1`). When two clash, both get the device ID in front (*its name, if it has one,
  since [D64](#d64-a-device-is-one-node)*):
  VID_serial, or VID_PID without a serial. A StarCalc name cannot start with a digit, so a fixed letter goes first:
  `D3344_080E2000_Axis1`. The plain names come back once the clash is gone. Two Synapse outputs that clash get their
  Synapse's name in front; what is still tied gets `_2`.
- **Device names** live in one database keyed by device ID (VID, PID and USB serial; *one `.svdevice` file per
  device since [D45](#d45-our-own-file-extensions-one-file-per-device-names-unique-in-the-library-only)*), holding the user's names for
  each device and its axes, buttons and hats. Renaming a Signal's piece writes there. Vizlets pick the names up when
  they load, which is when a Vizlet's tab or window opens; other files are never rewritten for a rename. A hat's four
  directions are named like buttons. Alike devices without a serial are told apart by their path. Later: "name your devices" at
  first run, and importing names from BindForge and Elite Intel.
- **Serials come from SDL3** (*checked on Windows, 2026-12-13*). `SDL_GetJoystickSerial` returns nothing for a stick
  SDL reads through DirectInput, but `SDL_hid_enumerate`, in the SDL already built in, lists the serial under the
  same device path (ignoring case). No hidapi crate, no guessing per brand, nothing written to the Windows registry.
- ~~**A pin can be dragged onto a slot box**~~ (X, Y and the rest of "What it changes") to insert its name. *Dropped
  by D48 (2026-12-17): a Signal goes onto a property row instead.*

**What it changes:** D35's Pick 2 (a label and a variable, the variable fixed once a formula uses it) and Render
slice 10's two fields; D22's two kinds of Synapse, a time-only one without an Engram now being plain, not Motor; the
toolbar's starting pins; the pin shapes in `ui-layout.md`. Those describe the app until slices 13b to 13d are built.

## D44. Nothing is shared live between Vizlets

*Alan, 2026-12-13.*

- **Reuse always copies.** Using a Synapse or a group from the Library, copying and pasting between Vizlets, and
  duplicating a Vizlet each make an independent copy. Changing one never touches another, and each pin follows its own
  source. The same holds for Engrams and NeuroNodes.
- **Within one Vizlet nothing changes:** one Synapse, Engram or Signal can still feed many others in the same graph.
- **Files that share are separated when they are loaded.** The app never made two Vizlets use one item, but a file
  could say so. The oldest Vizlet keeps the item, the others get copies, wired the same.

**What it changes:** "Synapses are shared across Vizlets" (D22 and `StarVizion-Data-Flow.md`), and taking a removed
pin's wires off in every Vizlet (Render slice 10).

**Settled (Alan, 2026-12-14, [D45](#d45-our-own-file-extensions-one-file-per-device-names-unique-in-the-library-only)):** names are unique per kind in the Library
only, so a copy of "XY Position" in a second Vizlet keeps its name.

## D45. Our own file extensions; one file per device; names unique in the Library only

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* items and device names are in one database, not in a file each ([D77](#d77-everything-the-user-makes-is-in-one-database)). `.svvizlet`, `.svengram` and `.svsynapse` come back for export only ([D78](#d78-after-05-export-import-and-backups)), and `.svgroup` becomes `.svcortex` ([D75](#d75-cortexes-folding-part-of-a-graph-away)). Names unique in the Library only stands.

*Alan, 2026-12-14.*

- **Each kind of file has its own extension, with JSON inside:** `.svvizlet`, `.svsynapse`, `.svengram` and
  `.svneuronode`, and later `.svgroup` (a group saved to the Library) and `.svholoframe`. They replace
  `.vizlet.json` and the like. The name stays `{Name}-{ID}`, the ID kept while every Vizlet's pieces share one
  folder, where names can repeat. Older files are not read: before 1.0 nothing is kept compatible (D9), and Alan's
  own files were renamed by hand once, after a backup.
- **The app's own settings stay `.json`:** `youtube.json` and `shown-vizlets.json` are not things a user shares.
- **One file per device:** `{Name}-{VID}_{PID}_{serial}.svdevice` (without `_{serial}` when the device has none), JSON
  inside with the device's identity, its name and its axis, button and hat names, in `StarVizion/Devices` in the
  per-user config folder. It replaces `device-names.json`. The identity inside is what matches the stick; the file
  name is for people and follows the device's name, `Unnamed` until it has one. Two alike devices without a serial
  get `-2` and on. A file that cannot be read is reported in the Signals panel and never written over or removed;
  one that names a device another file already names is skipped the same way. A device left with no names loses its
  file.
- **Names are unique per kind in the Library only.** Two Synapses, two Engrams, two NeuroNodes, two groups or two
  Vizlets in the Library never share a name; a Synapse and an Engram may. A copy inside a Vizlet keeps its name, so
  using "XY Position" in two Vizlets needs no "XY Position 2". This settles D44's open point.
- **Planned, not built: a Vizlet holds its own pieces.** Since D44 nothing is shared between Vizlets, so a Vizlet's
  Synapses, Engrams and NeuroNodes can live inside its `.svvizlet`. One file is then a whole Vizlet to share, and the
  Library holds only what the user saves to it, whose files can drop the ID. Model slice 7, before copying from the
  Library is built.

**What it changes:** the file names in `holoframes-and-persistence.md` and the Model brief; `device-names.json`
(D43, Render slice 13a); D35's Pick 8, where names were unique across the whole Library, copies included.

## D46. Vizlet tabs split and float; the window layout is saved

*Alan, 2026-12-14, in conversation, while testing click-through on two Vizlets.*

- **Two Vizlets at once.** The Editor's Vizlet tabs are an `egui_dock` area (0.22, the one on egui 0.37). A tab
  dragged to an edge of the graph area splits it, so two graphs show side by side, both live; a tab dragged out of
  the tab bar floats inside the main window. Each graph keeps its own zoom, scroll and selection.
- **The graph in focus** is the one last clicked: the toolbar adds to it, Delete removes from it, and the right panel
  (Selected Node, Vizlet Window) shows it. A Signal dropped on a graph lands in that graph.
- **The window layout is saved** in `ui-layout.json` in the per-user config folder, beside `shown-vizlets.json`: the
  main window's place and size (and whether it is maximised), the Signals and right panel widths, the drawer's
  height, the view, right-panel tab and drawer shown, and the open Vizlet tabs with where each sits. StarVizion opens
  as it was closed. A tab whose Vizlet is gone is dropped; a file that cannot be read is logged and the built-in
  layout used.

**Why:** testing one Vizlet against another meant flipping between tabs; the UI should not reset on every start.

**What it changes:** D34's docking is begun for the graph tabs only. The Signals panel and the right panel stay fixed
panels; letting every panel dock, and tearing a tab off into its own OS window on another monitor, stay with D34's
docking slice. "+ New Vizlet" moves above the tabs, and a tab is renamed in a field there after a double-click.

*Alan, 2026-12-16:* a main window saved on a monitor that is no longer there (unplugged, or a laptop off its dock)
opens on the primary monitor instead: StarVizion moves it there when less than 100 × 100 pixels of it would show on
any monitor. A maximised window is left as it is.

## D47. Vizlet windows are drawn outside eframe, on StarVizion's own event loop

*Alan, 2026-12-15, after testing click-through Method 6 on Windows. Amends
[D32](#d32-opengl-on-windows-one-window-per-vizlet).*

- **StarVizion owns the one winit event loop** and runs eframe inside it with `eframe::create_native`. eframe draws
  only the main editor window and gets every event for it unchanged.
- **Every Vizlet window is StarVizion's own:** a winit window with its own OpenGL context (glutin) and egui context,
  painted with egui's glow painter (`crates/starvizion/src/own_window.rs`). After each batch of events StarVizion
  draws the windows that have something new and swaps their buffers at once, at most 120 frames a second and
  nothing while nothing changes. It never waits for `RedrawRequested` / `WM_PAINT`.
- **Same window as before:** frameless, transparent, always on top as set, same title, size and position, drawn with
  the same code. Click-through (winit's cursor hit-test off), Locked and Always on top stay separate per-Vizlet
  switches.
- **The Vizlet Window tab shows each window's frames per second and milliseconds per frame.**

**Why:** with Click-through on, a Vizlet window froze, and one frozen window froze them all. Windows holds back
`WM_PAINT` from a `WS_EX_TRANSPARENT` window, and eframe skips painting a window whose redraw does not arrive within
250 ms (`MISSED_REDRAW_TIMEOUT`), for all its windows in one cycle. Five ways of setting the window's styles did not
help ([click-through-problem.md](click-through-problem.md)). Drawing on StarVizion's own timer did: Alan's tests,
Windows, 2026-12-15: click-through works with one or several Vizlets, the windows keep updating, and OBS and
Desktop+ in SteamVR capture them.

**What it changes:** `main.rs` builds the event loop instead of calling `eframe::run_native`. eframe is built with
`glow` on every platform; the main window keeps wgpu on Linux (D32). OpenGL needs three `unsafe` calls (context and
surface creation, function loading), kept in `own_window.rs`. Linux is written for (EGL under Wayland) but **not yet
tested**; winit's click-through is reported not to work on X11
([winit issue 3509](https://github.com/rust-windowing/winit/issues/3509)), and Wayland is what matters. The
click-through experiment (methods 1-5, `click_through.rs`, the direct `windows-sys` dependency) is removed. The
design and the tests: [click-through-method-6.md](click-through-method-6.md),
[click-through-problem.md](click-through-problem.md).

*Alan, 2026-12-16 (code-integrity review of d3656a0):* the `unsafe` calls are in one function, `create_gl`, and
`main.rs` keeps `deny(unsafe_code)`, not `forbid`, so that function alone may make them. On Linux a Vizlet window asks
for a transparent OpenGL configuration without requiring one: a system without one shows the window with an opaque
background and a warning in the Output Log, instead of stopping StarVizion. A window whose OpenGL fails is closed and
logged once, and tried again when its window is switched off and on.

*Amended by Krondor, 2026-12-27 (Refactor slice 18a):* a second module may make `unsafe` OpenGL calls, `gpu_effects.rs`, which draws
what egui cannot: a Glia's glow, since slice 18b its inner glow, edge fade and blurs, and since slice 19 its blend mode ([D70](#d70-glia-effects)). `deny(unsafe_code)` stays for every other module.

*Since Refactor slice 18c (2026-12-28)* the event loop also has one window that is never shown, whose OpenGL `off_screen.rs` draws previews and cards with. It needed no third module with `unsafe` code.

*Amended by Krondor, 2026-12-28 (Refactor slice 26c):* a third module may make one `unsafe` call, `main_screen.rs`, only on Windows, to ask where the
taskbar is not ([D90](#d90-a-new-vizlet-opens-at-the-top-right-with-an-outline)). For it `windows-sys` is a direct dependency again, on Windows only.

*Amended by Krondor, 2026-12-31:* **while the main window is minimised, StarVizion's own loop runs the app's updates,** not eframe's. What a
Vizlet shows is worked out in those updates, and eframe lets a minimised window wait 100 ms for each, so the Vizlets moved at about 9 frames a
second. Now the loop keeps the requests for an update and has eframe run each when it is due, at most 120 a second, still without drawing the
main window. eframe sleeps 10 ms after each, which cannot be turned off, so it stays under 100. Measured on Linux with a debug build and one
Vizlet that moves all the time: 9 frames a second before and 89 after, against 73 with the window open. With nothing moving there are no updates.

*Changed by [D52](#d52-on-linux-windows-open-through-xwayland-an-always-on-top-overlay-has-no-window-manager) (Krondor, 2026-12-20):* on Linux the windows open through XWayland, not as Wayland
windows. winit 0.30.13 implements click-through on X11 (an empty input shape), so issue 3509 no longer applies.

## D48. The Synapse node: Engram properties box, Outputs box, Fit and Pixels

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* the box is called Synapse properties and holds the Vizlet's width and height and then whatever is switched on ([D66](#d66-the-in-synapse-switch-and-the-synapse-properties-box)). The Outputs side, constants Synapses and the MOTOR and SENSORY titles go ([D72](#d72-one-kind-of-synapse-and-only-its-drawing-comes-out)). A property row takes several Signals ([D66](#d66-the-in-synapse-switch-and-the-synapse-properties-box)). A number box in Fit shows a percentage ([D69](#d69-kinesis-placing-and-moving)). `engram.X` and `engram.Glow` get new names ([D76](#d76-starcalc-in-both-editors)). Fit and Pixels themselves, the outline and a Signal on a colour row stand. The mockup to follow is the one in `mockups/device-nodes` ([D58](#d58-version-05-what-it-is-for-and-the-ways-to-play)).

*Alan, 2026-12-17, answering the 13d questions ([Synapse-Answers-2026-12-17.md](decisions/Synapse-Answers-2026-12-17.md)).
Visual reference: [the StarVizion graph editor mockup](mockups/StarVizion_Graph_Editor.html) (was Mockup E, then Synapse-Mockup.html; one file, updated in place, Alan 2026-12-19), which replaces Mockup C; its nibs, colours and `* 200`
are stand-ins, and the app keeps the nibs and notches of D43. Built in Render and editor slices 13d (names), 13e (the
boxes) and 13f (pickers, outline, ants), all before 5b.*

**The node** (*since Refactor slice 50b every row has its name in words, and the button that turns a Signal round comes after it, [D110](#d110-what-a-first-time-user-sees-has-to-work-as-it-looks)*)

- **Split 50/50:** the Engram properties box on the left, the Outputs box on the right, the same width, rows the same
  height. *Alan, 2026-12-18:* no longer 50/50. The Outputs side is only as wide as its output rows and the "Output"
  column need; the Engram properties side gets the rest (330 px until the Synapse is resized, at least 180). The box has one row per property of the plugged Engrams; a row only some have says so ("New Square only").
- **One Signal per row.** No stacking and no "use in formula" notch. A Synapse's value output also drops onto a row,
  like a Signal. The Signal socket and "drag a pin onto a slot box" (D43) go.
- **An unwired row** leaves each Engram its own value, as a blank slot does today; its chip reads "not wired" (Alan, 2026-12-18: "No Signal Connected"). A row
  driven by a typed formula shows the formula's start ("ƒ time * 90") in place of the chip.
- **Warnings.** Wiring never warns: a row driving a property an Engram lacks skips that Engram. A typed formula that
  is wrong (it reads a setting an Engram lacks) gets a Problems entry and turns red where it was typed.
- **X and Y units:** each row has its own small square bevelled button beside ƒ, a little apart. "Normalised" is
  called **Fit** everywhere in the UI (1 = edge of the NeuroNode; icon: a frame with 8 arrows out from the centre);
  pressed it becomes **Pixels** (icon: a 4 × 4 dot grid). The tooltip names the state ("Fit: 1 = edge of NeuroNode",
  "Pixels: 1 = 1 pixel from centre"). The formula text does not change; the formula view may add "(fit)" or "(px)".
- **A Signal on a colour row:** a button flips between each Engram's own colour (off) and the picked colour (on); an
  axis blends from own (−1) to picked (1); with nothing picked, "on" is the Engram's own colour. Other looks come only
  from typed formulas. **Plugin Signals can carry a colour** (Elite Intel saying "look at this"), which a colour row
  takes directly. Signals never carry text style or font.
- **Outline:** every Engram gets an outline colour apart from its fill, a line style (solid, dashed, dotted) and the
  dash spacing; the outline picker sets thickness, colour, dashes and spacing, and the Synapse has rows for them.
  Old files may break (D9).
- **×:** on a property row it unplugs the Signal and the row stays; on an Engram notch it removes that Engram, and
  the last one takes the box with it; on an output piece it deletes the output.

**Outputs**

- Every Synapse has an Outputs box. Each row: a round bevelled button by type (number: Decimal, Whole number, Time as
  1:30, Percent, Angle; on/off: the button is the switch, Off at first, dark when On; colour: shows the colour and
  opens the picker, swatches plus "Any colour"; text: a style flyout with bold, italic, underline, strikethrough,
  font family and size, no font colour, previewed in a row that never grows); one text box "name = value or
  formula" (`timer = 60`), the name before `=` being the pull-off piece's name, a rename updating every row it is
  plugged into; ƒ beside the piece for a bigger editor; the piece on the right edge with × inside it on the left.
- Under the box, "+ output here" with four round bevelled buttons (#, ⏻, a colour wheel, A) adds an output named
  Out1, Out2 and on. *Alan, 2026-12-18:* it is a narrow dashed column, "Output" at the top and the four buttons
  stacked under it; a click adds the output row above it. Gradient outputs are undecided and not built.

**Kinds and chaining**

- **No Engram:** no Engram properties box and no draw piece, only "drop an Engram here" on the left and the Outputs
  side on the right. With only outputs it is a **constants Synapse** (`AxesMultiplier = 200`). A plain Synapse takes
  no Signals. Title kinds: no Engram = **SYNAPSE**, Engram only = **MOTOR SYNAPSE**, Engram and a Signal =
  **SENSORY SYNAPSE**.
- **Chaining drawings:** a Synapse's drawing plugs into another Synapse's Engram notches, and its Engrams add their
  rows. One Engram may feed several Synapses, both ends of a chain included; it is then drawn twice, and that is
  wanted.
- **Extra values in formulas:** plug a constants Synapse into another Synapse's "drop an Engram here" socket; its
  output names can then be read in any row formula there (`X = LateralThrust * AxesMultiplier`). Otherwise a formula
  reads only the Signals on its Synapse's rows.
- **The Selected Node panel stays as it is**, showing the same things the same way; what is wired on the node fills
  into it and the two stay in step, so the long list of everything on the node can still be seen.
- **Marching ants** on Signal wires always march while the main window is open and visible, and cost nothing while
  it is hidden or minimised; if that costs too much, dashed wires that do not move. What they cost is reported.

**Names** (slice 13d, from the brief): a new node's title opens for typing, its name selected, Escape keeping the
default; a piece is renamed in place by clicking its name; title bars carry kind tags; the Vizlet's empty socket
reads "drop a NeuroNode here".

**What it changes:** D33's slot list becomes the Engram properties box; D43's Signal socket, "drag a pin onto a slot
box" and the SENSORY / MOTOR / PLAIN badges; "Normalised" in D33, `signals-and-synapses.md` and `ui-layout.md` (the
stored value keeps its name until 13e). Undo (D24, Render slice 7) is not part of these slices; where it goes is asked in
`decisions/Questions-for-Alan-13d.md`.

**Stored as built in 13e** (*Claude, 2026-12-17*, within D48): a row keeps no copy of its Signal. A Signal or a
Synapse's value dropped on a row becomes an ordinary value input of the Synapse, wired as before, and
`Slots::rows` records which input is on which row (`field`, `input`, `inverted`). The row's formula is an ordinary
slot formula made for it (`Axis1`, `-Axis1`); typed by hand it stays the row's, and the input stays on the row.
The stored units value is `fit` (was `normalised`); files without `rows` or with `normalised` do not load, as
nothing is released yet.

## D49. "Open when StarVizion starts" is saved in the Vizlet's file

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* both settings are in the database ([D77](#d77-everything-the-user-makes-is-in-one-database)). "Open when StarVizion starts" is saved with the Vizlet and travels with it when it is exported. Which windows were on is left out of an export ([D78](#d78-after-05-export-import-and-backups)).

*Alan, 2026-12-18, asked whether it belongs in the per-user config beside `shown-vizlets.json` instead. Amends the
slice 4 note in `holoframes-and-persistence.md` that a shared Vizlet never arrives switched on.*

- **A Vizlet can be set to open its window whenever StarVizion starts** (`WindowSettings::open_at_start`), from a
  switch on the Vizlet node. At start the windows on at the last quit (`shown-vizlets.json`) open, then every Vizlet
  set to open at start that is not already among them.
- **The setting is in the Vizlet's file and travels with it:** a Vizlet shared with that switch on opens on its own
  at the receiver's next start. Which windows were on at the last quit stays in `shown-vizlets.json`, out of the file.
- **No file without `open_at_start` loads**, as nothing is released yet.

## D50. The Vizlet node sends its window's width and height

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* the two pieces on the Vizlet node go, and width and height are the first two property rows of every Synapse ([D66](#d66-the-in-synapse-switch-and-the-synapse-properties-box)). The names `VizletWidth` and `VizletHeight` stand, and reading them still makes nothing Live. Built 2026-12-25 (Refactor slice 6).

*Alan, 2026-12-18 (the request); how it is stored, Claude, 2026-12-18.*

- **Two outputs on the Vizlet node,** `VizletWidth` and `VizletHeight`: Number pieces at the bottom of the node,
  beside the W and H boxes and below every layer slot. X, Y and the switches stay under the title. A piece drops on
  an Engram property row or a free Synapse input like any value: the input is named after it, and any formula of
  that Synapse reads it (`Width = VizletWidth - 1`).
- **Read only.** No wire goes into the Vizlet node, so a Synapse that reads the size may draw on the same Vizlet's
  layers without a loop. The size is not data from a device: it makes no Synapse Sensory and no NeuroNode Live.
- **Live.** A resize goes into the Vizlet, the program is built again with the new size, and every Synapse runs.
- **Stored as a wire from `NodeId::VIZLET`** (`Port::VizletWidth`, `Port::VizletHeight`). The Vizlet node is still
  never a stored node; that one reserved id (`u32::MAX`) stands for it in wires, so everything that takes a wire
  takes these. `connect` refuses any other port on it and any wire into it, loading keeps such a wire, and
  evaluation order leaves the Vizlet node out.

## D51. A delete that cannot be done yet is owed until it is

*Replaced by the 0.5 design (Alan, recorded 2026-12-24):* not needed with a database, which deletes in one step ([D77](#d77-everything-the-user-makes-is-in-one-database)). That a deleted Vizlet never comes back stands.

*Alan, 2026-12-18 (code-integrity review of 43f3d10: "a Vizlet I deleted must never reappear on the next start");
how it is stored, Claude, 2026-12-18.*

- **Deleted stays deleted.** When the file of a deleted Vizlet, Synapse, Engram or NeuroNode cannot be removed (an
  antivirus or another program has it open), the delete is owed: it is listed in `pending-deletes.json` in the User
  Library folder, with the item's id and its file's name.
- **An owed item never loads.** At start the list is read first and its items are left out. Its file is removed
  again with every save and when the saver starts; once it is gone it leaves the list, and an empty list leaves no
  file.
- **The top bar shows it until it is done:** "Not deleted", the file and the reason on hover. A list that cannot be
  written is shown too ("Not saved").
- **A change to a deleted item is never written**, even one still on its way when the item was deleted.
- **Safe to edit by hand:** a list naming anything but a User Library file in that folder (a path, another
  extension) is refused whole and reported like any damaged file; nothing is deleted then.

## D52. On Linux, windows open through XWayland; an always-on-top overlay has no window manager

*Krondor, 2026-12-20, after testing Vizlet windows on KDE Plasma (Wayland): they could not be dragged and did not
stay on top. Changes [D16](#d16-linux-desktop-overlays-target-wayland-on-kde-plasma-gnome-is-best-effort) and
[D47](#d47-vizlet-windows-are-drawn-outside-eframe-on-starvizions-own-event-loop). Built by Claude, 2026-12-20.*

- **X11 whenever an X11 display answers:** XWayland on a Wayland desktop (KDE Plasma, GNOME, Sway, Hyprland), or an
  X11 session. StarVizion asks at start (`main.rs`) and logs which it chose. winit allows one event loop per process,
  so the main window goes through XWayland too.
- **An always-on-top Vizlet that is not a capture window is an X11 override-redirect window:** no window manager
  handles it, so it stays above every window, a fullscreen game included, never takes the keyboard and is in no
  taskbar. StarVizion drags it itself, asking the X server where the pointer is while the left button is held
  (`screen_pointer.rs`); Locked still stops the drag. Its position is saved and it reopens there.
- **A capture window, or a window not on top, stays a managed X11 window**, so OBS and Desktop+ can list it. The
  window manager drags it, and keeps it above other windows if Always on top is on. A focused game that fills the
  screen still covers it, a borderless one too: Proton marks that window as fullscreen (found by Krondor,
  2026-12-28). The Vizlet Window tab and the Vizlet node say so.
- **Switching Always on top or Capture window remakes the window** where it is, because X11 sets override-redirect
  only when a window is made.
- **Without XWayland, native Wayland as before**, with a warning in the Output Log: the windows cannot stay on top,
  be dragged or reopen where they were left.
- **Not done:** the layer-shell surface D16 planned. GNOME does not offer it, and XWayland covers every desktop.
  An editor window made with our own X11 code, leaving the main window on Wayland, waits until someone asks for it.

**Why:** Wayland gives a window no way to stay on top, place itself or learn where it is; winit's window level and
position calls do nothing there. X11 has all three, on every desktop that runs XWayland, and Elite Intel's HUD
overlay is already an override-redirect window under XWayland on KDE. Only the overlay goes through X11: the game
renders as before. The cost: an XWayland window can look slightly soft at fractional display scaling; pilots on
KDE can let applications scale themselves (System Settings, Display, Legacy Applications).

**Tested** by Krondor on KDE Plasma (Wayland): the overlay drags and stays on top (2026-12-20), also over Elite
Dangerous in borderless mode at full resolution, with Capture window off (2026-12-28). Exclusive fullscreen is not a
target (D16). **Not yet tested:** on GNOME, which stays best effort (D16).

## D53. Data source fields are Signals on the graph; an event lasts through `age` and `showing`

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* one Plugin node per plugin with its items as rows, and the plugin describes itself instead of StarVizion keeping a list ([D71](#d71-one-plugin-node-described-by-the-plugin)). `count`, `age` and `showing` stay.

*Krondor, 2026-12-21: streamers and V-tubers will drive Vizlets from YouTube and, next, Twitch, whose events (Super
Chats, memberships, subs, raids) trigger animations and later sounds. Built by Claude, 2026-12-21. Ends D31's
"Not yet".*

- **One node kind for every data source:** `NodeKind::Source`, a `SourceSignal` holding the source's id and the
  field's name (`youtube`, `superchat.author`). The sources and their fields, each with its type, are listed in
  `starvizion-model` (`DATA_SOURCES`), so a file names a field and never repeats its type. A source or field
  StarVizion does not have loads, shows "not a field StarVizion has" and gives nothing. Twitch, and later Elite
  Intel or FrameShift Command, add a list, not a node kind or a file change.
- **Each platform keeps its own wording:** YouTube's fields say Super Chat and membership, Twitch's will say Bits,
  sub and raid; they do not mean quite the same. A combined source for streamers on both can come later, as one
  more source.
- **To the rest of the chain an event is a button.** The graph has no events (D26), and an event has no release.
  So each kind of event (chat line, Super Chat, membership) has, besides its latest fields and a `count` rising by
  one with each:
  - **`age`:** seconds since the latest one, counting to 60 and staying there, which it also reads before the first
    one. For fading or moving something after an event (`opacity = 1 - SuperchatAge / 5`).
  - **`showing`:** true for a while after each one, like a button held that long, so a Synapse built for a button
    works on an event unchanged. The while is the node's own (1 to 60 s, 5 by default, in the Selected Node panel),
    saved with the node only when set.
  A shown Vizlet reading an `age` still counting or a `showing` still true is evaluated every frame until it stops;
  an idle stream costs nothing.
- **A field's piece is named after the field** (`SuperchatAuthor`, with `YouTube_` in front for a clash) and is not
  renamed: it is not the user's to name, as a device Signal is.
- **Tried without a stream:** "Try chat line", "Try Super Chat" and "Try membership" each feed the next of a few
  made-up examples, and "Type your own" sends a made-up event with exactly the text typed. None reaches YouTube.

**Open:** a queue, so a burst of events (a raid, then ten gift subs) each shows for its time in turn instead of
overwriting the last (*decided 2026-12-28 for YouTube: [D94](#d94-super-chats-and-memberships-take-turns-and-super-chats-are-in-the-chat-history)*); and sounds, a new capability, probably a node a true/false value fires. *Sounds are slice 44 since 2026-12-29 ([D104](#d104-triggers-sound-and-a-plugin-that-reacts-to-an-event)), and an Engram, not a node ([D105](#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy)).*

## D54. A Synapse takes any value for its formulas: "drop a Signal or value here"

*Replaced by the 0.5 design (Alan, recorded 2026-12-24):* the socket goes. Signals go on property rows, which take several ([D66](#d66-the-in-synapse-switch-and-the-synapse-properties-box)). Built 2026-12-25 (Refactor slice 6).

*Krondor, 2026-12-21, building a YouTube chat Vizlet: a chat message had nowhere to go on a Synapse whose Engram is
a Rectangle, as its rows take only numbers, on/off and colour. "The Synapse should be expanded to take the data sent
from YouTube/Twitch data nodes so that the users can design visualizations as they like." Built by Claude,
2026-12-21. Reverses part of [D48](#d48-the-synapse-node-engram-properties-box-outputs-box-fit-and-pixels) ("The
Signal socket … go"); to confirm with Alan.*

- **Every Synapse ends its left side with "drop a Signal or value here".** Any value dropped there, of any type, text
  included (a device Signal, a data source's field, another Synapse's output), becomes one of the Synapse's inputs,
  named after it (`ChatMessage`), listed under "Other inputs, read by formulas". It drives no row: any formula of the
  Synapse reads it, a row's ƒ, a local or an output (`SuperchatShowing ? SuperchatMessage : ChatMessage` on a Text
  Engram's Text row).
- **Rows stay as D48 has them:** one Signal per row, the quick way to drive one property. The socket is for what no
  single row takes, and for a Synapse with no Engram yet.
- **An Engram or a drawing dropped there is refused**, saying it goes into "drop an Engram here".

*Since StarCalc slice 7 (2026-12-21)* a formula also builds text: `ChatAuthor + ": " + ChatMessage`, or
`SuperchatAuthor + " sent " + SuperchatAmount`, with `format()` for numbers.

## D55. A Text Engram is drawn in an installed font, with bold, italic, a drop shadow and a type-writer

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* the drop shadow is on Glia only ([D70](#d70-glia-effects)), the type-writer on Kinesis ([D69](#d69-kinesis-placing-and-moving)), and Text becomes a Text box and a Text canvas ([D68](#d68-text-box-and-text-canvas)). Fonts, bold and italic, and how the type-writer types stand. *Since Refactor slice 11 (2026-12-26)* the Typewriter is on Kinesis, with its speed as `kinesis.Typewriter`; `TypeWriter` and `TypeWriterSpeed` are gone from the Text. *Since Refactor slice 15b (2026-12-26)* the drop shadow is on the Glia, with its alpha apart from its colour, and a Synapse can drive it; decision 3 stands for how it is drawn.

*Krondor, 2026-12-21, building YouTube chat Vizlets: chat text needs a font that suits the stream, bold and italic,
and a shadow to stay readable over a game. Built by Claude, 2026-12-21. Decision 2 overlaps the Glia node in Alan's
[Synapse mockup](mockups/StarVizion_Graph_Editor.html); to go over with Alan.*

1. **The font family is an installed font, picked from a list.** StarVizion looks for the installed fonts once, on
   a thread of its own at start (`fontdb`; on Linux its `fontconfig` feature finds the font folders as other apps
   do), and reads a face from disk the first time a Text uses it. Each Vizlet window gets the faces it draws (D47).
   A font not installed on this computer is drawn in the bundled font, and the Selected Node panel says so under
   the font.
2. **Bold and italic use the font's own bold and italic faces.** Where it has none, and always for the bundled font,
   italic is slanted by egui and bold is drawn twice, a twentieth of the size apart (at least half a point). Bold and
   Italic stay settings, so a Synapse row can switch them (bold while a Super Chat shows).
3. **The drop shadow is on the Engram's look, for every shape**, like glow: the drawing again behind it, in one
   colour whose alpha sets how dark it is, moved X right and Y down in logical pixels. Off by default; switched on
   it is 2 right, 2 down, black at 60%. A shadow does not blur yet, and a Synapse does not change it yet. The names
   follow the drop shadow of Alan's Glia proposal (ShadowX, ShadowY, ShadowColour), so it can move into a Glia node.
4. **The type-writer** (Alan, D33) shows new words a character at a time at `TypeWriterSpeed` characters a second.
   Words that are not the old ones with more added start again from their first character; words that only add to
   the old ones carry on from where the old ones had got to. A speed of 0 or less shows the whole text at once. The
   characters not reached yet keep their place, so the shown ones never move. While it types, the window is drawn
   every frame; then it stops.

**Not yet:** a soft (blurred) shadow; more text effects (fade in letter by letter, slide in, wave, shake, a scroll
for long lines), which move each letter on its own and wait for Krondor and Alan to choose them.

## D56. A chat history field, texts of several lines, and events that last up to ten minutes

*Item 3 extended with Refactor slice 50a (Krondor, 2026-12-30, [D110](#d110-what-a-first-time-user-sees-has-to-work-as-it-looks)):* only the lines after the last one already shown type in, also when something before them changes.

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* Text becomes a Text box and a Text canvas ([D68](#d68-text-box-and-text-canvas)). The lines of a history and the time of a Showing are set on the Plugin node, and in the panel ([D71](#d71-one-plugin-node-described-by-the-plugin)). The history, Lines grow and the ten minutes stand. *Since Refactor slice 21 (2026-12-28)* they and memberships take turns ([D94](#d94-super-chats-and-memberships-take-turns-and-super-chats-are-in-the-chat-history)). *Since slice 43b (2026-12-29)* Super Chats are not in the history, as item 1 has it; between the two slices they were.

*Krondor, 2026-12-21, trying a chat Vizlet without a live stream: it showed only the latest line, with no history,
and a Super Chat could not stay on screen for a few minutes above the chat. Built by Claude, 2026-12-21. Changes
[D53](#d53-data-source-fields-are-signals-on-the-graph-an-event-lasts-through-age-and-showing): its 60-second limit
is now ten minutes.*

1. **The chat history is a field of the data source, `chat.history`**: the latest chat lines as one text,
   `Author: message`, oldest first, one to a line. How many lines is set on its node (1 to 50, 5 by default), as a
   `showing` field's seconds are. Not on a Synapse, which keeps no memory (D33), and not on an Engram, which is the
   look only: two Engrams showing one chat would otherwise each keep their own copy. A Twitch source would offer the
   same field. A line break inside a message becomes a space. Super Chats and membership events are not in it; they
   have their own fields.
2. **A Text draws a line for each line break,** each line set left, centre or right by the Text's alignment, and
   the Text's **Lines grow** says which way more lines go from the point X and Y place: **up** (its last line stays
   there and older lines rise above it, as a chat box does), **both ways** (the point in its middle, as before) or
   **down**. Both ways is the default, and is left out of the file.
3. **A type-writer carries on when a history scrolls:** words whose first lines are gone and whose rest only adds
   keep what was typed, so only the new line types (D55's rule, extended).
4. **`showing` lasts up to ten minutes and `age` counts to ten minutes** (600 s), so a Super Chat can stay on screen
   a few minutes. A Vizlet reading an `age` is evaluated every frame for those ten minutes after an event.

A Super Chat shown on top for a few minutes with the chat below is two Synapses, each with its own Text Engram, in
one Vizlet: one with the Super Chat's fields and `superchat.showing` set to the minutes wanted, and one with
`chat.history`. Two, because a Synapse's Text row drives every Text Engram plugged into it.

**Not yet:** each chat line in its own style (the author's name in another colour), which needs one Engram drawn once
for each line, the copies of the reusable-pieces proposal; a queue that gives each Super Chat its full time instead
of the next one replacing it at once.

## D57. A Text has a box: the window or its WrapWidth, its lines aligned and wrapped inside it; a setting a shape gains loads with its default

*Partly replaced by the 0.5 design (Alan, recorded 2026-12-24):* Text becomes a Text box and a Text canvas ([D68](#d68-text-box-and-text-canvas)), and the size anchor becomes the Pivot on Kinesis ([D69](#d69-kinesis-placing-and-moving)). The box, its wrapping and alignment stand, for both. *Since Refactor slice 9 (2026-12-25)* Pivot X places the box and Lines grow decides up and down. *Since Refactor slice 12 (2026-12-27)* a Kinesis with Scroll long lines on turns the wrapping off while WrapWidth is 0: a line too long for the box goes by instead. *Reported by Alan as a fault, 2026-12-29:* that a turned Text wraps as if it were not turned. *Since Refactor slice 45 (2026-12-30)* it wraps along its own direction, as [D106](#d106-turned-text-has-its-room-along-its-own-direction) says. That also changed the box of a Text that is not turned, with its pivot right of the middle and WrapWidth 0, and lines that go by do so inside the box.

*Krondor, 2026-12-21, trying the chat box: a long chat message ran off the Vizlet, and "left" set the text's start on
its X and Y (the window's middle) where he expected the left edge, as in a word processor. Built by Claude,
2026-12-21.*

1. **A Text has a box**, as wide as its new **WrapWidth** setting (logical pixels), or the window when that is 0, the
   default. X and Y place the box by the Engram's size anchor, as they place any shape, and the box stops at the
   window's edges. Left, centre and right **align its lines inside the box**, and its words **wrap** at the box's
   edges, so they never run off the window. A narrower WrapWidth makes a chat box narrower than its window. Being a
   setting, a Synapse row can change it. The box is never narrower than the font size. A turned Text still wraps as
   if it were not turned. Before this, alignment said which end of the line sat on X and Y.
2. **A setting a shape gains is added with its default when an older file loads.** An Engram's settings are still
   checked on load, so an extra, repeated or retyped setting still refuses the file, but a missing one is no longer
   an error: new settings (WrapWidth now, more text effects later, D55) never stop old Vizlets loading. Changes the
   loading rule of the Engram rework (Model 5).

---

## The 0.5 design (D58 to D80)

*Recorded 2026-12-24 from Part 1 of [StarVizion-Refactor-Plan.md](StarVizion-Refactor-Plan.md), which Alan read, is
satisfied with and handed to Krondor to build. The plan has the full detail and the examples; each decision names its
section. The build order is in the [refactor brief](build-plan/refactor.md).*

*Each decision has two lists. **Decided** is Alan's, or is in the mockups made to Alan's instructions. **Chosen for
the plan** is what the plan marks "(ours)": details Alan's planning Claude chose. Alan was told that everything not
talked about is built as in the mockups and did not object, but has not gone through these one by one. Build them as
written. They are not Alan's own decisions, and Alan can change any of them.*

*Until the slice named in the brief is built, the app still works the old way.*

## D58. Version 0.5: what it is for, and the ways to play

*Alan, 2026-12-22 to 2026-12-24 (plan 1.1, 2.1, 2.2).*

**Decided**

- **0.5 is the version Alan can fly Elite Dangerous with, in VR:** gauges are built in the new graph, seen in the
  headset while flying, and found again the next day.
- **It is for everybody, not only for VR.** VR through Desktop+, borderless, windowed, exclusive fullscreen with the
  Vizlets on a second monitor, and OBS all work, and making one work never breaks another.
- **What works today keeps working,** except what a slice removes on purpose.
- **The visual reference** is the four linked mockups in [mockups/device-nodes](mockups/device-nodes). Where a mockup
  and the plan differ, the plan wins. Where the plan is silent, follow the mockup.
- **After 0.5:** HoloFrames, Twitch, export and import, and backups. 0.5 does not wait for them.
  *Amended (Krondor and Alan, 2026-12-26, [D84](#d84-everything-is-in-05-and-05-becomes-10)): all four are in 0.5.*

**Chosen for the plan**

- 0.5 does not draw over a game in exclusive fullscreen.
- A fix for one way to play may not take away a switch, or change what it does, for another.
- The last check: each way is tried once with Elite Dangerous, on Windows, before it is called 0.5.

**Replaces:** the v2 mockup as the definitive look (D24).

## D59. One window with LIBRARY and EDITOR; Engrams and Synapses open in tabs

*Alan, 2026-12-23 (plan 1.1).*

**Decided**

- The main window has two tabs at the top, LIBRARY and EDITOR. Clicking one swaps the middle of the window in place.
- **Edit** on an Engram node or in a Synapse's title bar opens its editor in a tab beside the Vizlet's tab. Nothing
  opens a popup or a new window for it.
- Pulling these tabs off onto other screens comes after 0.5. Splitting and floating inside the main window (D46) stays.

**Chosen for the plan**

- Double-clicking a Vizlet in the Library opens it in the EDITOR, as today. Clicking EDITOR opens the selected Vizlet,
  or the editor as it was left, or a blank graph.
- Each tab has an ×. Edit on something already open goes to its tab. Closing a Vizlet's tab closes its Engram and
  Synapse tabs. The panes follow the tab clicked last. A value is the same in every tab.

**Replaces:** editing a Synapse, StarCalc included, only in the right panel (D24).

**How the Engram's tab is built** (*2026-12-26, Refactor slice 23a; Krondor split slice 23 into 23a to 23e and approved the
plan; our picks, for Alan to change*)

- The tab is `EditorTab::Engram`, saved with the window's layout beside the Vizlet tabs, and opened just after its Vizlet's
  tab. It is called by the Engram's name. Its left pane is the shapes, with Input sources folded to one line above.
- Every tile is drawn in one look, light grey at 85%; the mockup's group subtitles and its note are left out (D80, rule 2).
- The preview had a window with a W and H of its own until slice 23e (D86). The node in the middle is not dragged, and its folds are its own and not saved.
- Undo of a change made in an Engram's tab stays on that tab. The details are in `ui-layout.md`, The 0.5 Layout.

## D60. The start screen

*Alan, 2026-12-22 and 2026-12-23 (plan 1.2).*

**Decided**

- Three columns: **Vizlets**, **HoloFrames**, **Library**. The Properties column and the bottom bar's Library button go.
- A Vizlet is a poster card with a still picture of the last thing it drew, an ON or OFF badge, a "···" menu, a play
  button and its name.
- The Library has the filters Vizlets, Nodes, Cortexes and Template, User, and a search box. Using a card, by its + or
  by dragging it out, always makes the user's own copy, straight into the place where it is used.
- There is one Synapse card.
- The Undo and Redo arrows stay lit while there is something to undo or redo, also after a save.
- Templates that must ship with 0.5: YouTube chat and a throttle gauge that adapts to the Vizlet's shape. Templates
  are there to teach, so each is built simply, and Alan wants many.

**Chosen for the plan**

- A card dropped on a column where it does not belong is refused with a short message.
- A second, simpler throttle gauge ships too. HoloFrame templates show under the Vizlets filter with their own tag.

**How it is built** (*2026-12-25, Refactor slice 27, Krondor approving the plan; our picks, for Alan to change*)

- **"+ New Vizlet"** is at the top of the Vizlets column too, and does what it does in the toolbar.
- **The picture is taken** when a Vizlet is switched off, when LIBRARY is opened (of those that are on), when StarVizion
  closes, and once for a Vizlet that is on and has none. Never during a flight, so nothing is saved then
  ([D77](#d77-everything-the-user-makes-is-in-one-database)). After a crash the card has the picture before.
- **It is drawn separately,** by the processor on a thread of its own, from what the window draws. It is not read back from
  the Vizlet's window, so a card changes nothing about the windows that VR and OBS capture. It shows the whole window, see-through
  parts too, on a dark background that is the same in every theme. It is a PNG of 264 pixels at most each way. *Since Refactor slice 18c
  (2026-12-28)* the graphics card draws one with a Glia's glows or blurs, also apart from the window ([D70](#d70-glia-effects)).
- **A click selects a card,** and a click on the selected one selects none. EDITOR opens the selected Vizlet; with none
  selected it is as it was left.
- **Duplicate** makes a separate Vizlet with parts of its own ([D44](#d44-nothing-is-shared-live-between-vizlets)), called "Throttle 2". It is switched off and
  selected, and has everything else of the original: its picture, and "Open when StarVizion starts".

**How the Library is built** (*2026-12-26, Refactor slice 28, Krondor approving the plan; our picks, for Alan to change*)

- **It is one panel in two places:** the start screen's Library column, and the first tab of the EDITOR's right pane. The
  filters and the search stay as they were left. With no Vizlet open, the right pane is the Library, open; after that it is as the
  user left it.
- **Save to Library** is in a Vizlet card's "···" menu, and a button in Selected Node for a Synapse, an Engram, a Kinesis,
  a NeuroNode and, since Refactor slice 13b (2026-12-26), a Plugin node, which keeps its switches, numbers and folds. The copy is separate. If its name is taken by the same kind of thing in the Library, it gets a number. The Library then shows it.
- **Save to Library is also in a node's right-click menu,** under Duplicate (*asked for by Alan, 2026-12-29; built the same day, Refactor slice 42a, Krondor approving the picks*).
  It is on the nodes that can be duplicated ([D97](#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place)), so a NeuroNode is saved from Selected Node only. It saves the node
  that was clicked, also when several are selected. While the right pane is folded it stays folded, and a line above the graph says "New Kinesis is saved to the Library", until the next edit, its × or Undo.
- **A saved Synapse is the node alone.** Its typed formulas and its Variables stay. Its Signals, and the formulas
  StarVizion wrote for them, do not, as the Signals belong to a device. A typed formula shows an error until a Signal
  of that name is plugged in. A Synapse together with its Engram and Signals is saved as a Cortex (Refactor slice 35; see below).
- **User** shows what was saved, not the user's own Vizlets, which are in the column beside it.
- **Template** has a Synapse, a Kinesis, a NeuroNode, a node of each plugin StarVizion has (since Refactor slice 13b, 2026-12-26;
  its card says "Data from a program, read by name in formulas") and an Engram of each shape in the shape picker. They are made in code, so they
  cannot be changed or deleted, and have no menu. The template Vizlets came with slice 29; see below.
- **Using a card:** its +, a double-click, or dragging it. In LIBRARY a Vizlet comes among the Vizlets, switched off and
  selected. In the EDITOR it opens in a tab, switched on. A node goes where it is dropped, or in the middle of the open graph.
- **A card in the wrong place** says where it goes: "Ring is an Engram. It goes inside a Vizlet, in the EDITOR." The column that takes a
  dragged card is outlined, and one that does not turns red.
- **Renaming and deleting** are in the "···" menu of the user's own cards. Deleting a Vizlet asks first; deleting a node does not.
  Undo takes back each of them, and saving.
- **The cards:** a Vizlet has its picture, an Engram the shape it draws, and the others a line on what they do.

**How Cortexes are in the Library** (*2026-12-29, Refactor slice 35. Krondor approved the sources and the six picks; all of it is ours, for Alan and Krondor to change*)

- **Save to Library** is in the menu of a right-click on a Cortex, open or closed, and a button in Selected Node. It takes only what is inside ([D75](#d75-cortexes-folding-part-of-a-graph-away)): a Signal from outside leaves an empty place. An Engram, a Kinesis,
  a Glia or a plugin outside stays behind, and a line above the graph names it, also when the Library is open.
- **It arrives as a pasted one does:** closed, plugged in nowhere, where it was dropped or in the middle of the graph, and with a number if a Cortex there has its name.
- **Its card** has a still picture of what goes out of the Cortex when it is saved, in a window of the Vizlet's size, with a small piece and a count for each kind of node in it at the bottom. Resting the pointer on it says the same in words. One that
  draws nothing has only the words.
- **The filter is Cortexes,** beside Vizlets and Nodes. There are no templates of Cortexes yet: no slice names any, though the mockup shows eight. To ask Alan.
- **Deleting one does not ask,** as for a node ([D80](#d80-rules-for-the-whole-interface)). Undo brings it back.
- **A device in it comes along,** with what it took the place of. One the user does not have shows as missing until another is picked and its Signals are matched ([D65](#d65-another-device-a-missing-device-an-unplugged-device)).
- **The database is not upgraded.** A saved Cortex is an item of the kind `cortex` with its nodes and one row in `cortexes`. An older build cannot list the Library once there is one in it.

**How the template Vizlets are built** (*2026-12-29, Refactor slice 29, Krondor approving the sources and the five picks; our picks, for Alan to change*)

- **Eight ship:** YouTube Chat, Super Chat on Top, Throttle Gauge, Throttle Bar, Stick Radar, Button Lights, Range Rings and Dot Grid.
  Twitch Chat and Streaming Chat came with slice 32c (2026-12-30, [D111](#d111-twitch-signed-in-with-five-kinds-of-event)), so there are ten. Left out of the mockup's list: Fuel Gauge, Heading Compass and Ship Radar, which need
  game data; Axis History, as no past values are kept; Chat Ticker, whose picture mixes in Elite Intel; Throttle Bars, which Throttle Bar
  covers; and Shared Gauge, which only shows a missing device, as four of the eight do.
- **They are made in code** (`crates/starvizion/src/templates.rs`), with the functions the editor uses, and kept in the database's template
  section, each with a description. No file is shipped beside the program.
- **A number says which set it is,** raised by hand with every change to a template. When the database has another number, the start
  replaces the whole section in one transaction. Nothing of the user's is touched, copies of templates included. If it fails, the log says so and the old ones stay. A test
  fails when a template changed and nobody looked at the number.
- **A Vizlet made from a template opens where a new Vizlet does** ([D90](#d90-a-new-vizlet-opens-at-the-top-right-with-an-outline)), with the outline on.
- **None has a sound yet,** as a sound is a file the user chooses ([D105](#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy)).
- **What a template needs** is said when the pointer rests on its card: "Needs YouTube: connect it under Input sources." Its
  device is one nobody has, so it shows as missing until the user picks theirs ([D65](#d65-another-device-a-missing-device-an-unplugged-device)).
- **Its card shows it with example values,** the axes moved, some buttons pressed and a few made-up chat lines. The picture is drawn the first time the card is in view.
- **The throttle gauge's I-bar has its points in a Synapse,** not in the Engram as in the mockup, because only a Synapse knows the
  window's size ([D86](#d86-the-engram-editor-previews-the-engram-alone-and-an-engram-does-not-read-the-vizlets-size)). Range Rings and Dot Grid are one Grid each, not copies of a shape.

**How + New Vizlet from template is built** (*2026-12-30, Refactor slice 30, Krondor approving the sources and the six picks; our picks, for Alan to change*)

- **The button is in the EDITOR's toolbar only,** beside + New Vizlet. The start screen has the same templates in its Library column.
- **It opens a list under itself, over the graph,** as in the mockup. That is one more thing than the four of [D80](#d80-rules-for-the-whole-interface). It closes when a template is picked, with a click elsewhere, Esc, or
  the button again.
- **Each template shows its picture, its name and its description,** so what it needs can be read without resting the pointer on it. The mockup has only the picture and the name.
- **One click makes the Vizlet,** where the mockup asks for a double-click or the +. Undo takes it back. The Library's cards keep the double-click, because they are dragged too.
- **Only StarVizion's own templates are in it,** by name, with no search. What the user saved stays in the Library, under User.
- **The copy opens as one from the Library does:** in a tab, switched on, where a new Vizlet opens, with the outline.
- **A Vizlet that cannot be read says so above the graph,** besides in the Library, which may be folded. That goes for a card used from the EDITOR's Library too.

**HoloFrames in the Library** (*2026-12-31, Refactor slice 31c, Krondor approving the sources and the eight picks*) are under [D113](#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them), with the two templates that ship. In the Library
their templates come before those of Vizlets. The list of + New Vizlet from template has Vizlets only.

**Replaces:** the Library view of D24 and `ui-layout.md`; copying a template into the User Library before it is used
(D23, `ui-layout.md`).

## D61. The graph editor: Input sources, one toolbar row, a folded right pane

*Alan, 2026-12-23 (plan 1.3).*

**Decided**

- **Input sources** is the left pane on a Vizlet's tab, with **Devices** and **Plugins** as icons with their names
  under them. Dragging an icon onto the graph makes a Device or a Plugin node. Clicking a streaming plugin's icon
  opens its connection under it, with no node needed.
- The left pane changes with the tab: the shapes on an Engram's tab, what is attached on a Synapse's tab, with Input
  sources folded to one line.
- StarVizion guesses a device's icon and the user can change it. The icons in 0.5 are temporary.
- The toolbar is one row: + New Vizlet, + New Vizlet from template, then "Add to the graph:" + Engram, + Synapse,
  + Glia, + Kinesis, + NeuroNode, Make Cortex.
- The right pane holds Library, Selected Node and Vizlet Window, and **starts folded**. Most editing is on the nodes.
  Selected Node shows the same rows and values as the node.
- Signal wires have moving dashes that show which way the data flows.
- The graph has no preview of the Vizlet: its real window is one.

**Chosen for the plan**

- The graph never zooms or moves by itself. **Fit all** brings everything into view and replaces double-clicking empty
  space. A graph is fitted only the first time it is opened. Each Vizlet remembers its zoom and place.
- The right pane is hidden on an Engram's and a Synapse's tab. The "Add to the graph" buttons are greyed there.
- The panel's lists of input pins and Object pins go. The dashes can be switched off and stop while the main window is
  hidden.

**Going to a node** (*Krondor, 2026-12-25, approving slice 26b; Alan can change it*)

- "Show in graph" and Ctrl+F are the one time the graph moves without the user moving it. The zoom stays, and it moves only if
  the node is not wholly in view.
- The field of Ctrl+F is in the toolbar's row, since nothing new opens over the window (D80). It searches the names of the nodes
  in the graph in focus.

**Replaces:** the Signals panel (D24), editing only in the Selected Node panel (D24, D26), fitting on a double-click
and at every opening (`ui-layout.md`).

## D62. Settings and themes

*Alan, 2026-12-22 (plan 1.2a).*

**Decided:** the gear opens a Settings dialog, with the theme first: dark, light and one friendly to colour-blind users.

**Chosen for the plan:** a fourth, high contrast theme; dark as the default; a line pattern for each kind of wire in the
last two; and that a theme changes StarVizion's own screens and never what a Vizlet draws.

D11, where the user's theme coloured what plugins show, is dropped ([D81](#d81-alans-answers-on-the-05-plan)).

**How it is built** (slice 26a, plan approved by Krondor, 2026-12-25)

- **The dashes also stop whenever the main window does not have the focus** (Krondor, 2026-12-25). Windows does not say that a
  borderless game covers a window, so they would go on costing something during a flight. This narrows "always march while the
  main window is open and visible" of 2026-12-17.
- The theme and the switch for the dashes are in `settings.json`, outside the database ([D77](#d77-everything-the-user-makes-is-in-one-database)).
- Dark keeps the colours the app had. The system's own theme is not followed.
- The dashes run on the wires of a device's Signals and of a data source's fields, at most 30 redraws a second. Those of a device
  that is not there stand still. Switched off, a wire is solid in dark and light and keeps its still pattern in the last two.
- In the last two themes, what has only a colour to tell it apart gets a sign: a dot in the round nib of on/off and a bar in that of
  text, a ring for "not connected", and ⚠ on a formula with an error.

## D63. What plugs into what: the Engram is the drawing, the Kinesis how it moves

*Alan, 2026-12-22 and 2026-12-23 (plan 1.4).*

**Decided**

| Piece | Plugs into |
|---|---|
| Engram | a Synapse or a NeuroNode, never a Kinesis |
| Kinesis, Glia, Plugin | a Synapse only |
| Signal, a pull-off on a Device | any number of property rows on any number of Synapses |
| Synapse | a NeuroNode, or another Synapse |
| NeuroNode | the Vizlet |

- An Engram straight into a NeuroNode is fixed, in the centre. Anything placed, moved, copied, driven or given an
  effect goes through a Synapse.
- Connections keep the puzzle-piece look (D43). Glia's piece is a diamond, for now.

**Chosen for the plan:** a piece dropped where it does not belong is refused with a message that says where it goes. The
Kinesis piece is a cross and the Plugin piece round and orange.

## D64. A device is one node

*Alan, 2026-12-23 (plan 1.4, Device).*

**Decided**

- A **Device** is one node with its Signals as pull-offs, in the folding sections AXES and BUTTONS (folding groups of
  eight). A bar and a number show each axis live, a light each button. There is no limit on wires.
- **In use only** shows only the Signals that have a wire. **Device Info**, at the bottom, holds the icon, model, VID,
  PID and serial.
- Double-clicking the title names the device, and double-clicking a Signal names the Signal. The names belong to the
  device and show in every Vizlet. The rules for names stay as they are (D43, D45).
- The × on a node takes its wires with it.
- Every device node has a picker, to choose another device for it (D65).

**Chosen for the plan**

- The same device can stand in a graph more than once. A folded section still shows the Signals that have a wire
  (*since slice 40a* the axes only: folded buttons have one wire together, [D100](#d100-one-look-for-many-buttons)). A
  folded group has a light that is on while a button in it is pressed. Device Info starts folded.
- How it is saved, the names of the Signals in use included.

**Two devices can each have a Signal with the same name** (*Alan, 2026-12-24, answering Krondor*), and the user must be able
to tell them apart. So the database does not make `signal_names.name` unique.

**In one Synapse they get the device's name in front** (*Alan, 2026-12-24, on Krondor's suggestion*): `LeftStick_Trigger` and
`RightStick_Trigger`. A device the user has not named keeps its id there, as today (`D3344_080E2000_Trigger`). This changes
D43, which always used the id. Built in slice 3a.

**How it is built** (*Refactor slice 3a, 2026-12-25; Krondor approved the plan*)

- A wire from a device holds the kind and the number of its Signal. The node holds the device, and a copy of its model, its
  counts, its name and the names of the Signals in use. While StarVizion knows the device, the names in the database win.
- **Every device seen is saved**, with its model and its icon, not only those with a name. Alike devices without a serial are
  told apart by their path, which changes on Linux; a saved one that the user gave nothing is then used again, so they do
  not add up.
- A device without a name is called by its model, in Input sources and on its node.
- `_2` still goes behind names that are the same after the device's name is in front, such as with two devices of one name.
- The nodes for single device Signals made before are removed with their wires, not converted (Krondor, 2026-12-25: all of it
  was for tests).

**Replaces:** one node for each Signal (D31, D43, D53), the device tabs of the Signals panel (D24).

## D65. Another device, a missing device, an unplugged device

*Alan, 2026-12-23 and 2026-12-24 (plan 1.4).*

**Decided**

- **Missing** (a shared Vizlet uses a device the user does not own): the node stays with its name, details, Signals and
  wires, marked with a question mark. The user picks one of their own devices on it and matches the Signals, all inside
  the node.
- **Unplugged:** the drawing freezes and carries on when the device is back. The Vizlet's window stays open.

**Chosen for the plan**

- The **Match Signals** list has one line for each old Signal with a wire: the Signal, what it drives, and a picker.
  Same number and type are filled in as a first guess. A line can also be set by moving the axis or pressing the
  button. Two lines never share a Signal; they trade places. What the new device lacks says "to match".
- ~~The change is for that node only.~~ *Changed by Alan, 2026-12-25: for the whole Vizlet, see below.* The list can be opened
  again, and picking the first device puts every wire back.
- *Changed by Krondor, 2026-12-30, for Alan to know:* picking a device on a missing one's node no longer switches **In use only** on, which the mockup does. See [D110](#d110-what-a-first-time-user-sees-has-to-work-as-it-looks).
- One Signal can be dropped on one line of a marked node. Signals still waiting count as 0 or off.
- An unplugged device gets one quiet line in Problems ~~and no question mark~~ *(Alan, 2026-12-25: its node has one too, see
  below)*. Effects that run on time go on.

**How it is built** (*Alan, 2026-12-25, approving slice 3b; Krondor the same day for Linux*)

- **For the whole Vizlet.** Another device, or another match, on one node changes every node of that device in the same
  Vizlet. Other Vizlets are not touched.
- **Marks.** "? unplugged" is the user's own device, "? missing" one they never had, "? 2 to match" what is still to do. An
  unplugged device can still be renamed. A missing one has no new name and no other icon until the user picks their own.
- **The picker** is near the top of every device node, and has the device in use too. A device that is not plugged in says so.
- **Move it / Press it:** an axis counts from a move of 0.5 on the scale of -1 to 1; a button held from before has to be pressed
  again.
- **What a Signal without a device reads.** One that is still to match, and one whose device was not there since StarVizion
  started, read 0 or off, never the input's own default. A device pulled out while StarVizion runs leaves its last values.
- **Alike sticks without a serial.** One device drives one device node, and the USB port says which; each socket of a hub is a
  port. On a port that is neither node's, nothing is guessed: the node without a device asks "This looks like the device
  that was here. Is it the same one?" Yes connects it and takes its names along, No leaves it to the picker **(ours:** until
  StarVizion closes**)**. A Vizlet with one node for that kind of stick works on any port. Sticks with serials never swap.
- **On Linux the port is read from `/sys`** (Krondor), because `/dev/input/event8` is another device after a restart. The path of a
  device's identity is then `usb-0000:2f:00.3-3.3.4/input0`. A Vizlet made before, with two alike sticks, asks once for each. On
  Windows SDL's path names the port already.
- **What is saved.** A wire of a device that was replaced keeps its old Signal, and which Signal does that job now is saved once
  for the device in the Vizlet (`Replacement`, tables `replaced_devices` and `replaced_signals`).

**Replaces:** closing the windows of an unplugged device (`vizlet-and-node-system.md`; Render 5b, never built);
placeholder Signals (`signals-and-synapses.md`).

## D66. The In Synapse switch and the Synapse properties box

*Alan, 2026-12-22 and 2026-12-23 (plan 1.4).*

*Partly replaced by Alan, 2026-12-27 ([D88](#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)):* a number changed on a Kinesis's or Glia's row counts in that Synapse only, in place of
one value in two places. Built in slice 17a.

**Decided**

- Engram, Kinesis, Glia and Plugin nodes list their own properties, each with an **In Synapse** switch. Switched on, it
  is a **property row** in the box **Synapse properties** on the Synapse the node is plugged into. Switched off, the
  node's own value applies.
- **Vizlet Width and Vizlet Height** are always the first two property rows. *Changed 2026-12-30 (Refactor slice 47, Krondor, for Alan to know):* the Synapse's own size and place are the first rows, and the Vizlet's size is one line under them ([D108](#d108-a-synapse-has-a-drawing-size-of-its-own)).
- A property row can take several Signals, each with its own ×. With one Signal it works as it does today.
- Settings picked from a list have the switch too, and formulas name the option without quotation marks:
  `OutlineStyle = Fire ? Dashed : Solid`. A button there gets two pickers, Off = and On = (called Released and Pressed since [D98](#d98-a-button-switches-a-row-between-a-released-and-a-pressed-value)). The choice of shape itself
  has no switch.
- An unwired property row of a Kinesis or a Glia has the same number box as the node: one value in two places.
- A property row belongs to the Engrams whose switch is on.
- *Changed 2026-12-30 (Refactor slice 50b, Krondor, for Alan to know):* the rows are no longer one list. They are in groups by the node they come from, [D110](#d110-what-a-first-time-user-sees-has-to-work-as-it-looks).

**Chosen for the plan:** a second Signal changes nothing until the formula uses it; an axis on a text row is written with
two decimals and a button as on or off; a typed formula stays, with an error, when its Signal is taken off.

**Replaces:** the Engram properties box with fixed rows and "+ More" (D48), the Synapse's own X, Y, Rotation, Colour,
Glow, Opacity and Text (D33, D48), one Signal per row (D43, D48), list settings that cannot be driven (D33), the socket
"drop a Signal or value here" (D54), the width and height pieces on the Vizlet node (D50).

**How it is built** (*2026-12-25, Refactor slice 5, Krondor approving the plan*)

- The switches are kept with the Engram. A new Engram has its Fill colour on, and a Text also its words. The Synapse's own
  X, Y, Rotation, Glow and Opacity are always rows until their slices. *Since slice 9* only Glow and Opacity are, and *since
  slice 15a* only Glow: Opacity is the Glia's (D70). *Since slice 18a* none is: Glow is the Glia's too.
- On a Vizlet saved before, every property a Synapse changed gets its switch on. A Signal plugged onto a row whose switch
  goes off is unplugged, and the row's formula goes too. A Text canvas keeps a typed one ([D68](#d68-text-box-and-text-canvas)).
- StarVizion writes the row's formula for the first Signal. On a colour row it goes from `engram.Colour` to the colour picked
  beside it. A gradient cannot be blended, so with an axis it stays as it is (D41), and with a button it gives way to the
  picked colour.
- × takes one Signal off. A formula StarVizion wrote is written again for the next Signal on the row. A typed one stays,
  and its ƒ turns red. *Until slice 6* a Signal another formula still read stayed wired, under "Other inputs".
- Bold and Italic have a switch each on the Style row. The typewriter's two switches were only in the Selected Node panel;
  since 2026-12-25 they are on the node too, because Krondor could not find them. *Since slice 11 (2026-12-26)* the Typewriter
  is on the Kinesis, where its switch turns it on (D69). Settings picked from a list have none until slice 7 (*since slice 7b they do, below*).

**How Vizlet Width and Vizlet Height are built** (*2026-12-25, Refactor slice 6, Krondor approving the plan; our picks, for
Alan to change*)

- They are the first two rows of every Synapse, also without an Engram, and "Filled only" does not hide them. Each shows the size
  now and what reads it. Formulas read `VizletWidth` and `VizletHeight` by name; there is no wire.
- The number dropped on an empty row becomes its formula. On a row in use, a message says which name to type. A
  Signal dropped on the two rows is refused.
- **Every Signal of a Synapse is on a row.** One taken off with ×, or whose row goes, moves to the first row whose formula reads
  it, itself or through Variables. If there is none it is unplugged. Saved Vizlets are changed the same way.
- `VizletWidth` and `VizletHeight` are reserved names. A Signal called "Vizlet Width" is `VizletWidth_2` in formulas.

**How settings picked from a list are built** (*2026-12-26, Refactor slice 7b; Krondor approved the plan of 7 and the sources of
7b. All of it is our picks, for Alan to change*)

- **Five have the switch:** Outline alignment (`OutlineAlign`) and Outline style (`OutlineStyle`) on every Engram, End caps
  (`EndCaps`) on a Line, and Lines align (`LinesAlign`) and Lines grow (`LinesGrow`) on a Text box and a Text canvas. The shape
  has none (above), nor the Font, whose names have spaces and depend on the computer. `LinesGrow` is our name; the mockup has none.
  *Since Refactor slice 24 (2026-12-28) a Grid has two more, `GridStyle` and `GridSize` ([D91](#d91-a-grids-cells-and-a-polar-grid-that-fills-the-window)).
  Since slice 46 (2026-12-31) a Text has `Direction` ([D107](#d107-text-has-a-direction-of-its-own)).*
- **The options, as a formula writes them:** `Inside`, `Centre`, `Outside`; `Solid`, `Dashed`, `Dotted`; `Flat`, `Round`,
  `Square`; `Left`, `Centre`, `Right`; `Up`, `Both`, `Down`. Lines align says `Centre`, as the node and Outline alignment do.
- **To StarCalc an option is text.** Only in the formula of its own row is a bare name that is one of its options that option:
  `Fire ? Dashed : Solid`. A Signal or a Variable of that name comes first. A Variable does not know the options, nor does
  another row, where `engram.OutlineStyle` reads as text, such as `"Dashed"`.
- **A name that is none of them** is refused, with a message that lists the real ones: "`Dashd` is not an option of
  OutlineStyle; write Solid, Dashed or Dotted". It is in Problems, and the Engram keeps its own option.
- **A text that is none of them,** from a text Signal for example, fails when it runs. The Engram keeps the last good option,
  or its own, and Problems lists it.
- **A button on a list row** gets the formula `Fire ? Dashed : Solid`, and the two pickers Off = and On = (Released and Pressed since [D98](#d98-a-button-switches-a-row-between-a-released-and-a-pressed-value)) on a line of their own
  under the row, as in the mockup. Off starts on the option of the first Engram the row changes, On on the first other one.
  The pickers are kept in the formula, as a colour row's picked colour is, so a formula typed in that form shows them too.
  × moves them to the next button; with no button left, the formula goes. An axis, a text or a colour is refused as the first
  Signal, and the Vizlet's width or height dropped there too. A second Signal can be of any type.
- **Nothing in the database changes:** the switches and the formulas are names and text in the tables there are. An older
  build opens it, without the new rows.

## D67. An Engram is only a shape and its look

*Alan, 2026-12-22 and 2026-12-23 (plan 1.4, Engram and Making your own shapes).*

**Decided**

- The node has WHAT IT DRAWS (the shape and its settings) and LOOK (Fill, Fill colour, Fill alpha; Outline on/off,
  thickness, alignment, style, dash spacing, colour, alpha), and Visible, which was called Shown.
- It has no position, no pivot, no glow, shadow, gradient, overall opacity or text effects.
- It may read `VizletWidth` and `VizletHeight`, and no other data. *Replaced 2026-12-27: it reads only its own settings
  ([D86](#d86-the-engram-editor-previews-the-engram-alone-and-an-engram-does-not-read-the-vizlets-size)).*
- The presets stay as they are built (D36). A user's own shape is a **Custom formula**, or a **Path** or **Closed
  outline** of points. A Path can have breaks, and each point can be a formula and has its own In Synapse switch.
- The user can add names to a custom shape's formula, such as `Spike`, each with a box and an In Synapse switch.

**Chosen for the plan:** a switched-on point gives two property rows, X and Y. Fill colour keeps the name `Colour` in
formulas, as in the mockup.

**How the look is built** (*Krondor, 2026-12-24, approving our picks for Refactor slice 4; Alan confirmed the two switches, D81*)

- **Fill and Outline are two switches,** already in slice 4 and not only in slice 7. Both can be on; the outline is drawn over
  the fill. Before, a shape without a fill was drawn as its outline. Shapes made before keep their look: without a fill,
  their outline is switched on. A Synapse that switches Fill off no longer brings the outline by itself.
- **The outline has the fill's colour until another is picked,** also while a Synapse drives the fill colour. "same as
  fill" goes back to that.
- **Alpha is a number of its own,** 0 to 1, that multiplies the colour's, also a colour a Synapse sets. The colour buttons
  for fill and outline no longer have an alpha. A gradient's stops have one each, on the Glia since slice 17b.
- **Lines and words have the fill's colour and alpha,** and are drawn with Fill off too: Line, Path, Crosshair, Tick marks,
  Bracket corners and Text. The outline settings do nothing on them.

**How the outline is built** (*2026-12-26, Refactor slice 7a; Krondor split slice 7 into 7a, 7b and 7c and approved the plan*)

- **Alignment, style and spacing** are `OutlineAlign` (Inside, Centre, Outside), `OutlineStyle` (Solid, Dashed, Dotted) and
  `DashSpacing`, as in the mockup. A new outline is Centre, Solid, 4 apart. A dash is three times as long as the outline is
  thick, a dot is as wide as it is thick, and Dash spacing is the gap between two of them, as the mockup draws them.
- **Centre lies on the edge for every shape, the ellipse too** (Krondor, 2026-12-26). egui draws an ellipse's outline wholly
  outside its edge and every other shape's on it, so before 7a a circle's outline was really Outside. The upgrade sets the
  ellipses saved before to Outside, so they look as they did; a new circle starts at Centre.
- **Lines and words still have no outline** (Krondor, 2026-12-26, reading the slice's "on a line"): the three do nothing on a
  Line, a Path, a Crosshair, Tick marks, Bracket corners and Text, and a Line's and a Path's own Dashed setting is what dashes
  them. Checking "on a line" means checking that it draws as before.
- Dashes and dots too small to see, or too many, are drawn as a whole line, as a Line's are. An inside outline thicker than its
  shape is not mended. Dash spacing is never below 0, also when a Synapse drives it.
- **Our picks, for Alan to change:** the dots and buttons on the node, named on hover; on a sharp corner the line's middle moves
  at most four times half its thickness, so a very sharp point is cut off.

**How reading the size is built** (*2026-12-25, Refactor slice 6, Krondor approving the plan; our picks, for Alan to change.
Since D86 an Engram's formula reads only its own settings; how the boxes work stands*)

- The boxes of the shape's own numbers (Width, Radius) take a formula. Fill alpha and the outline's numbers stay plain.
- A formula reads `VizletWidth`, `VizletHeight`, functions and signs. The Engram's own settings (`Radius * 2`) came with
  slice 22a, below. Signals, `time`, `smooth()` and `rising()` are refused with a message.
- The box shows ƒ and the number. It is not dragged or stepped; a click edits the formula, and a plain number replaces it.
- A wrong formula stays, red, and is listed in Problems. What is drawn is the number the box had when it was typed.
- It is worked out when the window's size or the Engram changes, never every frame, and makes nothing Live.

**How maths on an Engram's own settings is built** (*2026-12-25, Refactor slice 22a, Krondor approving the plan; our picks, for Alan
to change*)

- A formula also reads the Engram's own settings by name, the on/off ones too: `Radius * 2`, `RoundedCorners ? 9 : 4`. It does not
  read the look or a point.
- **Settings that use each other in a circle** are an error on each of them, which names the circle. Each keeps the number it had.
- **While a Signal drives a setting, the formulas that read it follow,** in that Synapse and in those after it. A number that is
  driven itself does not follow. If a formula has no number then, what is drawn is the number it has without the Signal, and
  Problems lists it.
- **Points are on the node and in Selected Node,** a row each with a box for X and one for Y. Each takes a number or a formula.
- **Names:** `P1X`, `P1Y`, `P2X` on a Path, counted from 1; `StartX`, `StartY`, `EndX`, `EndY` on a Line.
- **One In Synapse switch for each point,** a Line's two included. It gives the rows "P5 X" and "P5 Y".
- What is refused in an Engram says to use a Synapse.

**Replaces:** glow, edge fade, edge line and overall opacity on the Engram (D26, D33, D37; edge line and its colour do not
come back), the gradient there (D33, D41), the drop shadow there (D55), the two anchors (D33), the Bar growing from its
left end by itself (D33), an Engram that reads nothing at all (D26).

## D68. Text box and Text canvas

*Alan, 2026-12-23 (plan 1.4).*

*Changed with Refactor slice 50a (Krondor, 2026-12-30, [D110](#d110-what-a-first-time-user-sees-has-to-work-as-it-looks)):* where a Text canvas and YouTube meet on a Synapse, an empty formula becomes the chat's history.

**Decided:** two shapes with the same text settings. A **Text box** is for labels: its words are typed on it, or driven.
A **Text canvas** is for text from a plugin: its words come only from a formula in the Synapse, which starts empty. A
setting has the same name on screen and in formulas (`FontSize`, `WrapWidth`). Text typed in a box never shows in a canvas.

**Chosen for the plan:** switching between them keeps the size and width and clears the canvas formula. A Text made before
becomes a Text box.

**How it is built** (*2026-12-25, Refactor slice 10, Krondor approving the plan; our picks, for Alan to change*)

- The words of a Text canvas are the property `Canvas`: a row of its own, "empty" until something is on it. Its In Synapse
  switch is on at first. A Signal dropped on the row gives it a formula as on a Text row. `engram.Canvas` is what an earlier
  Synapse made.
- **Switched off,** a canvas is blank. Its Signals are unplugged as on any row, and a formula StarVizion made goes with them. A
  typed formula is kept (plan 1.4), and is not listed in Problems while the switch is off. Switched on again, it works once
  the same Signal is dropped on the row.
- **Between the two shapes** every setting stays, with its formula and its switch, and so do font, alignment, Lines grow and
  the anchors. Typed words do not: a Text box made from a canvas says "Text".
- **The canvas formula is cleared** then in every Synapse the Engram reaches, unless another Text canvas reaches it too.

**Like a paragraph** (*Alan, 2026-12-30, in [Answers-2026-12-30.md](decisions/Answers-2026-12-30.md)*): on a Text canvas a line that is too long wraps to the next one, Enter starts a new line, a
long chat message continues on the line below its own start, and long lines do not scroll sideways by default. How that compares with what is built:

- Wrapping, and no scrolling until Scroll long is set, are so already. So is a new line for each chat message.
- **Below its own start** holds only with Lines align on Left. A new Text canvas starts on Centre. Whether that becomes Left is question 2 in [Questions-for-Alan-2026-12-30.md](decisions/Questions-for-Alan-2026-12-30.md).
- **Enter** keeps the Canvas formula, as in the mockup, and a new line in it is written `"\n"`. A Text box takes one typed line. Alan is told, and can ask for Enter to make a new line while typing.

**Replaces:** the one Text shape (D55 to D57). What D55 to D57 say about fonts, wrapping, alignment and Lines grow
holds for both.

## D69. Kinesis: placing and moving

*Alan, 2026-12-22 and 2026-12-23 (plan 1.4, Kinesis).*

*Partly replaced by Alan, 2026-12-27 ([D88](#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)):* an effect works without its In Synapse switch, 0 turns it off, a new Kinesis has every
effect at 0, Leave the same way is a plain on/off setting, and in a chain the effects of the Kinesis nearest the NeuroNode count. Built in slice 17a: below, what says that a switch turns an effect on, or is waited for, no longer holds, nor do the starting values.

**Decided**

- A Kinesis plugs into a Synapse only, one per Synapse, and acts on every Engram there. Each Engram turns around its own
  pivot. A drawing from another Synapse turns as one piece.
- **TRANSFORM:** Position X and Y, Rotation, Scale X and Y. **PIVOT:** one point, 9 dots or typed numbers, which can lie
  outside the box and can be driven. **TRANSITIONS:** Typewriter, Fade in, Slide in, Leave the same way. **ANIMATIONS:**
  Wave, Shake, Scroll long lines. Effects combine.
- An effect's In Synapse switch turns it on, and the node never changes length.
- **Fit / Pixels** has a button for X and for Y, on the Kinesis and on the property row: one setting in two places. Fit
  is the default, and its number box shows a percentage. In a formula 1 is still the edge. Switching converts a plain
  number so the drawing stays where it is.
- The position stops at the Vizlet's edge (D42). Only copies, transitions and animations go past it. *In a Synapse smaller than the Vizlet (Refactor slice 47, 2026-12-30)* its own edge counts, and nothing
  it draws goes past that ([D108](#d108-a-synapse-has-a-drawing-size-of-its-own)).
- Dropping a second Kinesis asks "Reset it to defaults?". Either way the second one goes.

**Chosen for the plan:** a drawing from another Synapse turns around the Vizlet's centre; a formula is not converted
between Fit and Pixels; a Signal on an effect drives its value and does not switch it, so 0 stops it; Leave the same way
has only its switch.

*To test on purpose:* whether two Synapses in a chain, to turn several Engrams as one, is too clumsy (Alan).

**How TRANSFORM and PIVOT are built** (*2026-12-25, Refactor slice 9, Krondor approving the plan; our picks, for Alan to
change*)

- A new Kinesis leaves the drawing as it is. Position X and Y have their switch on, the rest off.
- **Position places the pivot.** Moving the pivot to another dot therefore moves the drawing, and a bar with its pivot at its left end
  keeps that end where it is as it fills. The pivot is a point of the drawing's own box, −1 to 1, and scale and rotation go
  around it.
- **A drawing from another Synapse** is moved, scaled and turned as one picture around the Vizlet's centre. There, −1 to 1 of the pivot is
  the window, and it says only what the picture turns and scales around.
- **The edge, in a chain:** each Engram's own pivot stops at the edge, not the picture as a whole. A picture pushed past the edge
  loses its form there.
- **A text:** Pivot X places its box, and Pivot Y does nothing, because Lines grow says which way lines go (*since Refactor slice 46 the other way round for a vertical Text, [D107](#d107-text-has-a-direction-of-its-own)*). A scaled text wraps
  earlier or later, so its words stay in the window. Only a later Synapse that moves, scales or turns the picture can push them out.
  *Since Refactor slice 45 (2026-12-30, [D106](#d106-turned-text-has-its-room-along-its-own-direction)):* with Wrap Width 0 a Text held by its right end ends at its Position, and
  one turned by its own Kinesis has the room along its own direction.
- **Fit / Pixels** also converts a plain number typed as the row's formula. Any other formula stays as typed.
- **A second Kinesis:** Yes puts the numbers and Fit / Pixels of the first one back to a new one's. Its name, its switches and what is
  on its rows stay. The second one leaves the graph, unless it is also plugged into another Synapse.
- A Kinesis can be plugged into several Synapses. Its rows show on a Synapse only while a drawing is plugged in there, before the
  Engram's.
- **Vizlets made before are converted:** a Synapse that used X, Y or Rotation, or had an Engram with a moved anchor, gets a Kinesis
  with the same formulas and pivot.

**How the effects are built** (*2026-12-26, Refactor slice 11, Krondor approving the plan and four picks; our picks, for
Alan to change*)

- **TRANSITIONS:** Typewriter (letters a second, 20) and Fade in (seconds, 0.5). **ANIMATIONS:** Wave (pixels, 4) and Wave
  speed (waves a second, 1). The names, units and starting values are the mockup's; in formulas `kinesis.Typewriter`,
  `kinesis.FadeIn`, `kinesis.Wave`, `kinesis.WaveSpeed`. The others came with slice 12, below.
- **A new Kinesis has every effect off** (Krondor, 2026-12-26), as a new one leaves the drawing as it is. The mockup has
  Typewriter on.
- **Wave speed has a switch of its own,** as in the mockup and as Glia's second values have (D70): Wave's switch turns the
  wave on, and Wave speed's only makes it a row in the Synapse. It cannot be switched on while Wave is off, is greyed then,
  and goes off with Wave (Krondor, 2026-12-26, reading the plan's "one switch" with the mockup).
- **What each does,** as in the mockup's preview: on a text, the Typewriter types letter n at (n + 1) / speed; Fade in fades
  each letter in over its seconds, after it is typed, or without a Typewriter one after another, the last starting at 70%
  of the time; Wave moves each letter up and down, each 0.55 radians behind the one before. On a shape, Fade in and Wave act on
  the whole drawing and the Typewriter does nothing. A Typewriter of 0 or less, or a Fade in of no time, shows the drawing at
  once. A wave may go past the window's edge.
- **They play again** when the drawing appears (its window comes on, it or its NeuroNode is shown), when its words change, and
  when Typewriter or Fade in is switched. Not when another part of the graph is edited: what has arrived stays.
- **Words that carry on** (D55, D56) keep the letters already there, also with Fade in; only the new letters arrive. *Since Refactor slice 50a* also when something before them changed (D110).
- **In a chain of Synapses** a drawing has its own Synapse's effects, and a later Synapse's Kinesis adds those that one has
  off (Krondor, 2026-12-26).
- **Once they have arrived nothing is drawn again,** unless a Wave moves: a height or a speed of 0 does not redraw.
- **The Typewriter is not carried over** from a Text made before (Krondor, 2026-12-26: Vizlets so far are test data); the
  upgrade only takes its two settings off, so the Text still loads.

**How the second set of effects is built** (*2026-12-27, Refactor slice 12, Krondor approving the plan and nine picks; our
picks, for Alan to change*)

- **TRANSITIONS:** Slide in (seconds, 0.5), Slide from (Left, Right, Top or Bottom; Left) and Leave same way (only its switch).
  **ANIMATIONS:** Shake (pixels, 2) and Scroll long (pixels a second, 60). Names, units and starting values are the mockup's. In
  formulas `kinesis.SlideIn`, `kinesis.SlideFrom`, `kinesis.Shake`, `kinesis.ScrollLong`; `SlideFrom = Fire ? Right : Left`. All
  are off on a new Kinesis.
- **Slide from goes with Slide in** as Wave speed goes with Wave: its own switch only makes it a row in the Synapse.
- **Slide in** starts with the whole drawing, its shadow too, just outside the window on that side, and slows down as it
  arrives. A text slides as one piece and keeps its line breaks. It slides again when its words change, but not when they
  carry on.
- **Leave the same way** plays the arrival backwards: it un-types, fades out and slides out on the side it came from. It has no
  row in the Synapse, as it has no value. It plays when Visible goes off, and when a text's words become empty, as a plugin's do
  when its item ends; then the last words leave. Shown again halfway, a drawing turns round from where it is. With no
  transition on, it is gone at once.
- **Gone at once all the same:** a hidden NeuroNode, a Vizlet switched off, and anything taken off the graph.
- **Shake** jumps to a new place 24 times a second, up and down and sideways, each drawing its own way. At 0 nothing redraws.
- **Scroll long lines** turns wrapping off while Wrap Width is 0 (it otherwise stands, [D57](#d57-a-text-has-a-box-the-window-or-its-wrapwidth-its-lines-aligned-and-wrapped-inside-it-a-setting-a-shape-gains-loads-with-its-default)).
  Each line that does not fit its box comes in on the right of the window, goes out on the left, and round again; a line that
  fits stays put. The box is the window, or less when the text is off its centre. *Since Refactor slice 45 (2026-12-30) it goes by inside
  the box only, [D106](#d106-turned-text-has-its-room-along-its-own-direction).* With a Wrap Width, or at a speed of 0, the
  text wraps.
- **In a chain of Synapses** Slide in and its side are taken together from the nearest Kinesis that has Slide in on; a later one can
  add leaving.
- **Only the window knows how long a line is,** as it lays the words out. It tells the app when a line starts or stops being too
  long, so nothing redraws while every line fits.

**Replaces:** X, Y and Rotation on the Synapse, `engram.X` (D33, D48), the two anchors (D33), Fit shown as 0 to 1 (D48),
Typewriter on the Text (D55).

## D70. Glia: effects

*Alan, 2026-12-23 (plan 1.4, Glia).*

*Partly replaced by Alan, 2026-12-27 ([D89](#d89-outer-glow-and-inner-glow-one-side-each-0-to-100-and-the-order-of-the-glia)), the sides built in Refactor slice 18e:* Glow is
called Outer glow, both glows go from 0 to 100% and light one side each, and the groups have another order. Built in slices 18d and 18e; below, the names, the limits of 400%, inner glow's Size 4 and the order no longer hold.

*Partly replaced by Alan, 2026-12-28 ([D92](#d92-every-engram-has-its-own-glows-and-words-have-both)), built the same day in Refactor slice 18e:* every Engram has its own outer and inner
glow. Below, "One glow for a picture", "One picture" for the inner glow, how the inner glow is measured, and the glow under every drawing no longer hold.

*Partly replaced by Alan, 2026-12-27 ([D88](#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)):* an effect works without its In Synapse switch, a new Glia has every effect at "no effect"
and every group folded, and in a chain the shadow of the Glia nearest the NeuroNode counts. Built in slice 17a: below, what says that a
switch turns an effect on, or is waited for, no longer holds, nor do the starting values.

**Decided**

- A Glia plugs into a Synapse only, one per Synapse, and holds every effect: Glow, Opacity and blending, Inner glow, Drop
  shadow, Blur, Colour tint, Gradient, Pulse and flicker.
- The switch of an effect's main value turns the effect on, with no Signal needed. Its other values come from the Glia
  unless their own switch is on. A glow uses the Engram's colour unless Glow Colour is on.
- Drop shadow and Gradient are only here. A gradient has any number of stops, is linear or radial, and can be driven.
- A second Glia asks the same question as a second Kinesis.

**Chosen for the plan:** every effect follows the pattern of Glow; a second one that is also plugged in elsewhere stays.

*First:* slice 16 tries whether glow, blur and blending can be drawn in every way to play. Slices 18 and 19 build only
what passed.

**Replaces:** the same effects on the Engram (see D67) and `engram.Glow` (D33, D48).

**How opacity is built** (*2026-12-26, Refactor slice 15a, Krondor approving the plan and its split into 15a and 15b; our
picks, for Alan to change*)

- **The node:** GLIA in the mockup's teal (`#14514a`), its piece a diamond, its group OPACITY AND BLENDING with Opacity only, as
  a percentage. Blend mode and Edge fade wait for slices 18 and 19, the drop shadow for 15b.
- **A new Glia has nothing switched on,** so plugging one in changes nothing until its switch is on. The mockup has Glow on,
  which comes with slice 18.
- **Opacity's switch turns it on** with no Signal: the drawing is then the Glia's opacity see-through. A Signal or formula on
  the row takes its place, kept between 0 and 1. Off, the drawing is solid and the row goes, with what was on it.
- **"Drop a Glia here"** is always there on a Synapse, after the Kinesis's socket, as the Kinesis's is. A Glia plugged in shows
  as a notch with ×.
- **In a chain of Synapses the opacities multiply:** a drawing at 50% that goes into a Synapse whose Glia is at 40% is drawn at
  20%. The drop shadow (15b) will be the nearest Glia's.
- **The second-Glia question** is the second Kinesis's, with Glia in its words. Yes resets the numbers and keeps the switches.
- **Nothing is carried over** (Krondor, 2026-12-26: Vizlets so far are test data): the upgrade drops the Engram's opacity, and a
  Synapse's Opacity formula stays, without a Glia to read until one is plugged in.

**How the drop shadow is built** (*2026-12-26, Refactor slice 15b, Krondor approving the plan; our picks, for Alan to change*)

- **DROP SHADOW** on the node and in Selected Node, after OPACITY AND BLENDING and open at the start (the mockup has it folded):
  Alpha, as a percentage, then Offset X and Offset Y in pixels (−100 to 100 in their boxes, as the Engram's were) and Colour.
  Formulas name them `glia.ShadowAlpha`, `glia.ShadowX`, `glia.ShadowY` and `glia.ShadowColour`; their rows on a Synapse are
  "Shadow alpha", "Shadow X", "Shadow Y" and "Shadow colour". Shadow blur waits for slice 18.
- **Alpha's switch turns the shadow on,** with no Signal. A new Glia's shadow falls 2 right and 2 down, black, alpha 0.6, as an
  Engram's did (D55). The other three are grey, and their switches too, until Alpha is on; each switch then only makes it a row.
  Alpha off takes their switches, rows and formulas with it, as Wave does Wave speed's (D69).
- **How dark:** the Colour's own alpha times Alpha, as Fill colour and Fill alpha. The colour picker leaves the colour's alpha
  alone. A driven Alpha is kept between 0 and 1; driven offsets are not limited by the boxes' range; a driven colour is used as it is.
- **Shadow colour is the first colour row of a node other than an Engram.** It works as the Engram's colour rows do: StarVizion
  writes `lerp(glia.ShadowColour, #FF0000FF, (Axis1 + 1) / 2)` for an axis and `Fire ? #FF0000FF : glia.ShadowColour` for a
  button, with the picked colour beside it. With nothing on the row it has the Glia's colour box: one colour in two places.
- **In a chain of Synapses the nearest Glia's shadow counts,** the one on the Synapse closest to the Engram with Alpha on. A later
  Synapse's Glia gives a shadow only to a drawing that has none.
- **Known limit:** each Engram gets its own shadow, as before. One shadow of a whole picture from a chain, behind all of it,
  needs the picture drawn apart first. Slice 18b does that for a blurred shadow only (below); a sharp one stays each Engram's own.
- **Nothing is carried over:** the upgrade (`0017__glia_shadow`) drops the Engram's shadow, and gives every Glia a shadow that is
  off, with a new one's values.

**How the glow is built** (*2026-12-27, Refactor slice 18a, Krondor approving the plan, its split into 18a, 18b and 18c, and the picks;
our picks, for Alan to change*)

- **GLOW** is the first group of the Glia: Amount (0 to 400%, 0 is off), Colour and Size (0 to 100 px, 8 on a new one). Size is what the
  mockup's is, twice the trial's number. Formulas name them `glia.Glow`, `glia.GlowColour` and `glia.GlowSize`; their rows on a
  Synapse are "Glow", "Glow colour" and "Glow size". Driven values are kept within the same limits.
- **Colour** says "as Engram" until one is picked, and a button puts that back. The glow then has the colours of what is drawn, a
  gradient's too. A picked colour's alpha makes the glow weaker. In a formula, `glia.GlowColour` is then the colour the drawing comes
  into the Synapse with, before that Synapse's own Colour row.
- **One glow for a picture:** the Engrams and copies of one Synapse that lie on each other and glow alike have one glow behind them
  all. Copies with a glow of their own each have one.
- **Back to front:** every shadow, the glow, the drawings. The shadow does not glow, and the glow has no shadow.
- **In a chain** Size and Colour go with Amount, as the shadow's do with its Alpha (D88).
- **How it is drawn:** as the trial did ([glow-blur-trial.md](glow-blur-trial.md)), in `gpu_effects.rs`, in each Vizlet's own window. A
  window in which nothing glows draws the way it did. If the graphics card cannot do it, the drawing shows without its glow and the
  Output Log says so once for that window.
- **In the preview and on cards:** since slice 18c, below.
- **Nothing is carried over:** the upgrade (`0025__glia_glow`) drops the Engram's glow, edge fade and edge line with their colours, none
  of which was ever drawn, and gives every Glia a glow that is off.

**How the inner glow, the edge fade and the blurs are built** (*2026-12-27, Refactor slice 18b, Krondor approving the plan, the picks and
how the inner glow is measured; our picks, for Alan to change*)

- **INNER GLOW** comes after OPACITY AND BLENDING: Amount (0 to 400%, 0 is off), Colour (white on a new one, its alpha makes it weaker) and
  Size (4). **Edge fade** is in OPACITY AND BLENDING, **Blur** is the last line but one of DROP SHADOW, and **BLUR** is a group
  after DROP SHADOW with Amount. All sizes are 0 to 100 px, measured as the glow's. Driven values are kept within that.
- **The names in formulas:** `glia.EdgeFade`, `glia.InnerGlow`, `glia.InnerGlowColour`, `glia.InnerGlowSize`, `glia.ShadowBlur` and
  `glia.Blur`. A custom shape cannot have a value with one of these names.
- **The order** is the mockup's, not the trial's: the inner glow, then the edge fade, then the blur. The glow and the shadow are those of
  the sharp drawing, and lie under it.
- **One picture:** as for the glow, the drawings of one Synapse that lie on each other and have the same effects are one picture, and their edges
  are those of the whole. A dot inside a filled panel has no inner glow of its own unless it has a Synapse of its own. The
  mockup does each Engram by itself.
- **The inner glow** is measured as in the trial and the mockup, so small words and thin lines take its colour altogether. Krondor
  picked this over the way the edge fade is measured, which lit only the ends of a letter's strokes.
- **The edge fade** is the trial's: a thin line keeps its middle.
- **How solid the drawing is changes neither:** one at 50% or fading in is lit and faded at its edges as a solid one is.
- **A blurred shadow** lies under all the drawings that share it. A sharp one is as before.
- **A new Glia** has Shadow blur 4, as in the mockup. One made before has 0, so its shadow stays as sharp as it was.
- **In a chain** each effect is that of the Glia nearest the NeuroNode that has it. Inner glow's Size and Colour go with its Amount, and
  Shadow blur with Shadow alpha, also when it is 0.
- **The database** (`0026__glia_soft_effects`) gives every Glia the new values, off.

**How the preview and the cards show them** (*2026-12-28, Refactor slice 18c, Krondor approving the plan and the picks; our picks, for
Alan to change*)

- **The same code as in the Vizlet's window** (`gpu_effects.rs`) draws them off screen, with OpenGL on a thread of its own
  (`off_screen.rs`), and the finished picture is read back. So it does not matter that the main window is wgpu on Linux
  ([D32](#d32-opengl-on-windows-one-window-per-vizlet)), and a new effect is drawn once for all three.
- **The OpenGL belongs to a window that is never shown,** made as a Vizlet's window is, when StarVizion starts. A context on Windows needs a window.
- **Only a picture with a glow, an edge fade or a blur** (*since slice 19 also a blend mode*) is drawn that way. Every other one is drawn as before.
- **The preview's picture comes a frame or so late.** One is drawn at a time, always the newest. Until the first is there, the
  drawing shows without its effects.
- **Sizes go with the picture:** a glow of 8 px is about 2 px on the card of a window 1000 px wide.
- **If the graphics card cannot do it,** the preview says so and cards show the drawing without them, and the Output Log says so.
- **Pictures already on cards** get their effects the next time they are taken.

**How the blend mode, the tint, the pulse and the flicker are built** (*2026-12-29, Refactor slice 19, Krondor approving the plan and four picks;
our picks, for Alan to change*)

- **Blend mode** is under Opacity in OPACITY AND BLENDING: Normal, Add, Screen or Multiply, and Normal on a new Glia. Its row on a Synapse is a
  list, and a button on it switches between two: `Fire ? Add : Normal`.
- **Each Engram and each copy is mixed by itself** (picked), so copies that overlap with Add light each other up. With any mode but Normal
  each Engram also has its shadow, its Edge fade and its Blur by itself. An Engram is never mixed with its own shadow.
- **It mixes only with what is in the same Vizlet,** never with the game behind the window. Where nothing is behind it, it looks as with Normal. No
  colour gets brighter than it is solid, so there is no box and no glare over the game.
- **COLOUR TINT:** Amount (0 to 100%, 0 is off) and Colour. Every colour goes that far towards the tint's: the fill, the outline, the stops of
  the gradient and a glow "as Engram". The drawing stays as see-through as it was; the Colour's own alpha counts as part of the Amount. The
  shadow is not tinted, the inner glow lies over the tint, and **emoji keep their own colours** (picked), as with the gradient.
- **PULSE AND FLICKER:** Pulse amount and Flicker (0 to 100%, 0 is off) and Pulse speed (0 to 10 a second, 1 on a new Glia). Both make the drawing
  more see-through, with its glows and its shadow, as the mockup draws it.
- **A pulse starts when the drawing appears, wholly there** (picked). A Signal can change the speed without a jump. At speed 0 it stays as it is.
- **Flicker changes 14 times a second** (picked), as in the mockup, for all drawings at the same time. Strong flicker can trigger seizures in people with
  photosensitive epilepsy, so the group's note says so.
- **Formulas** name them `glia.BlendMode`, `glia.TintAmount`, `glia.TintColour`, `glia.PulseAmount`, `glia.PulseSpeed` and `glia.Flicker`. Driven
  values are kept within the same limits.
- **In a chain** each is that of the Glia nearest the NeuroNode that has it, also at 0 or Normal if it is In Synapse ([D88](#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)). The tint's
  colour and the pulse's speed go with their amounts.
- **Cards** show a drawing that pulses or flickers wholly there.
- **Known limits:** a capture window with a colour behind it mixes with that colour too. The Synapse's preview has nothing behind the drawing, so
  a mode shows there only where its own Engrams overlap. A custom shape cannot have a value with one of the six new names. If the
  graphics card cannot do it, a drawing shows as with Normal.

## D71. One Plugin node, described by the plugin

*Alan, 2026-12-23 (plan 1.4, Plugin).*

**Decided**

- One **type** of node per plugin, with its items as rows in folding groups with In Synapse switches. A graph can have
  more than one of a type.
- **The plugin describes its node:** its items, their groups, how to use them. StarVizion hard-codes no plugin's list.
- **Krondor decides how YouTube is shown:** how the chat history looks, what happens when Super Chats arrive together, and
  whether they and memberships look special. *Decided 2026-12-28:* [D94](#d94-super-chats-and-memberships-take-turns-and-super-chats-are-in-the-chat-history).
- Every YouTube field the app has today stays available. Showing's seconds and the history's lines are set on the node.

**Chosen for the plan:** a streaming plugin also says what its connection needs and which Try buttons it has.

The description affects the public plugin interface, so it is shown to Alan and Krondor before it is built
([Questions-for-Alan-13.md](decisions/Questions-for-Alan-13.md), 2026-12-26).

**Vizlets made before are not converted** (*Krondor, 2026-12-26*): the upgrade that brings the Plugin node drops the YouTube
field nodes and their wires. Every Vizlet so far is test data, which Alan knows.

**Replaces:** one node per field and StarVizion's own list of fields (D53), the YouTube tab (D31), the time and line count
set in the panel only (D53, D56).

## D72. One kind of Synapse, and only its drawing comes out

*Alan, 2026-12-17 to 2026-12-23 (plan 1.4, Synapse).*

**Decided**

- There is one kind of Synapse, titled SYNAPSE.
- **Only the drawing comes out.** All value outputs go, and nothing replaces them for now.
- Any number of Engrams, one Kinesis, one Glia, and Plugins plug in. One Synapse does the same thing to all its Engrams.
- What the app calls Locals are **Variables**. They work as they do now and are read only in their own Synapse.
- Synapses chain. A later one can change the Engrams in the drawing it gets, for every property whose switch is on. An
  empty row changes nothing, and the later one wins.
- A plugin's switched-on items show as buttons at the Canvas property row and are dragged into its formula.

**Chosen for the plan:** in a chain, a later Kinesis moves the picture from where the earlier Synapse put it.

**How the plugin items' buttons are built** (*2026-12-26, Refactor slice 14, Krondor approving the plan; our picks, for Alan
to change. Since Refactor slice 50a one click adds an item, and a button is called "Chat History", see [D110](#d110-what-a-first-time-user-sees-has-to-work-as-it-looks)*)

- The buttons are under the Canvas row, one for each item switched on in the plugins plugged in, named as formulas name
  them (`YouTubeChatAuthor`) and in the colour of their type. A colour item has none, as a text row refuses a colour. With a
  plugin plugged in and nothing switched on, the row says "Switch items on in the YouTube node to get their buttons here".
- A button writes what a Signal of its type gives a text row: a text its name, a number `format(Name, 2)`, an on/off item
  `(Name ? "on" : "off")`. ` + ` joins it to a name, words or a bracket beside it, and it never goes inside "words" or a name.
- Let go in the formula's box, it goes where it was let go; on the Canvas row, or double-clicked, at the end. Let go on any
  other row, it is refused, saying where it goes.
- The Canvas formula is open from the start, a box of a few lines that wrap, and Enter keeps it, as in the mockup.
- **The live result is the running Vizlet's:** "= " and what its canvas shows, the lines joined with " · ", or the formula's
  error in red. While the Vizlet is off it says "Switch the Vizlet on to see what this gives", so StarVizion has one way of
  working out a formula, not a second one in the editor.
- Selected Node, a Text box's Text row and a Canvas row hidden by Filled only have no buttons yet.

A NeuroNode is still LIVE when a Signal or a plugin drives something in it, and STATIC otherwise.

**Replaces:** Sensory, Motor and plain Synapses (D22, D26, D43, D48), the Outputs side (D43, D48), constants Synapses
(D48), the word Locals (D29).

**How it is built** (*2026-12-25, Refactor slice 5, Krondor approving the plan*): on a Vizlet saved before, the outputs and
their wires go. A row fed only by an output goes back to the Engram's own value. A typed formula that read one stays and
shows an error.

## D73. Copies and the Multiplier

*Alan, 2026-12-22 and 2026-12-23 (plan 1.4, Copies).*

**Decided:** a Synapse has a **Copies** switch that shows the **Multiplier** box: `New Circle * 4`, or `Dot * (5, 3)` for a
grid, and under it what differs per copy. Any property that is switched on can differ. Only Engrams are copied. Copies
may go past the Vizlet's edge.

**Chosen for the plan:** the details of the spelling, which follow the mockup: `copy`, `copies`, `column`, `columns`,
`row`, `rows` (from 1), `spread(which, how many, distance)`, `OffsetX`, `OffsetY`; up to 100 copies of each Engram.

**Replaces:** `Plan-Synapse-Copies.md`, which was never built.

**How it is built** (*2026-12-27, Refactor slice 20, Krondor approving the plan; the picks are ours, so Alan can change
them*)

- **On the node,** Copies is under the property rows, with its switch. Switched on, it has a button for each Engram plugged
  straight in and for each word, the box, and a line that says what the box gives (`= 4 Ring, 5 × 3 Dot; Frame once`) or
  the first mistake with its line number. Every mistake is in Problems. "Filled only" does not hide it, the node gets no
  wider, and a long line scrolls. Typing takes effect at once. A Synapse saved to the Library keeps its switch and its text.
- **Later copies are in front.** The copies of one Engram stay together, and the order of the Engrams does not change.
- **`OffsetX` and `OffsetY`** are pixels, added after the stop at the Vizlet's edge. This Synapse's Kinesis moves the
  copies together, and turns and scales each around its own pivot. A later Synapse's Kinesis moves, turns and scales them as
  one picture, with the space between them. `PositionX` and `PositionY` are refused in the box, and so is `LeaveSameWay`:
  copies leave together.
- **A line of the box wins over the property row,** for the Engram it is under only. `engram.Width` there is the value as
  it came in, not what the row made of it.
- **Only what is switched on may differ.** A line for a property that is off says what to switch on, or to plug in.
- **Lines of one's own,** such as `Part = copy / copies`, work for the lines below them under the same Engram. One that nothing
  reads is an error, as it is most likely a mistyped property.
- **The six words work only in the box,** and nothing else can have their names. `spread()` works in every formula.
  *Since slice 40a* one line of the box can be read outside it: a property row reads `Pressed` ([D100](#d100-one-look-for-many-buttons)).
- **A mistake leaves out as little as it can:** a wrong count draws that Engram once, a wrong line leaves its property as it
  is without the box, and a line that fails while it runs keeps the copy's last good value.
- **Two Engrams of one name** are "Dot" and "Dot 2" in the box only. A new name is followed there, in the same step of Undo. The
  block of an Engram taken out stays, with a mistake, until it is plugged in again or the block is deleted.
- **An Engram that comes through another Synapse** cannot be copied by the later one; the copies made earlier go through it.

## D74. A NeuroNode takes any number of drawings

*Alan, 2026-12-23 (plan 1.4, NeuroNode and Vizlet node).*

*Changed since (Krondor and Alan, 2026-12-30, [D109](#d109-no-neuronodes-drawings-go-straight-into-the-vizlet), Refactor slice 48):* NeuroNodes are gone, and this list is the Vizlet's own. The rule for where a new line lands, and how lines are dragged, stand.

**Decided:** any number of Synapses and Engrams go into one NeuroNode, in one list that is the drawing order, top in
front, dragged into any order. The Vizlet node lists its NeuroNodes in the same way. The window's place on the screen is
set on the Vizlet node only.

**Chosen for the plan:** a new Synapse lands above the Engrams and under the other Synapses, a new Engram at the bottom, a
new NeuroNode in front.

**Replaces:** exactly one drawing per NeuroNode (D43).

**How it is built** (*2026-12-25, Refactor slice 8, Krondor approving the plan*)

- The order of the wires into a NeuroNode is its list, so nothing in the database's layout changes.
- **A line is dragged up or down on its node** and the picture follows while it is held. Dragged off the node, it is
  pulled off as before (D43) and plugs in where it is let go. × unplugs it. This holds for the Vizlet node's list too.
- A new Synapse lands just above the topmost Engram, as in the mockup. Where the user has moved an Engram above Synapses, it
  lands above those Synapses too.
- What is dropped on a filled line of a NeuroNode joins the list by the same rule and replaces nothing. A drawing that is
  already on the list is refused.
- A NeuroNode dropped on the Vizlet's socket goes in front, also when it was in the list already. Dropped on a line, it
  takes that place, as before.

## D75. Cortexes: folding part of a graph away

*Changed since (Krondor and Alan, 2026-12-30, [D109](#d109-no-neuronodes-drawings-go-straight-into-the-vizlet), Refactor slice 48):* there are no NeuroNodes, so every node but the Vizlet's can be in a Cortex.

*Alan, 2026-12-22 and 2026-12-23 (plan 1.4, Cortexes).*

**Decided**

- A **Cortex** is a grouping of nodes from one Vizlet: Devices, Plugins, Engrams, Synapses and what feeds them, never a
  NeuroNode or the Vizlet node. A node is in one Cortex at most, and Cortexes do not nest.
- Closed, it is a box with its name, a small preview and a sign of its parts. It has no settings of its own.
- Every wire that crosses its edge has its own piece on the closed box: in on the left, out on the right.
- Saved or copied, it takes only what is inside it. The place of a wire from outside stays, empty.
- A copy is never linked to what it was copied from (D44).
- **It has no relation to CortexUnit,** the template idea dropped in D23, which stays dropped.

**Chosen for the plan:** how the pieces are named; that an empty place counts as 0 or off and keeps its formula; the file
ending `.svcortex` for export.

**Replaces:** groups, their name and `.svgroup` (D27, D45), and any node being allowed in one (D27).

**How it is built** (*2026-12-29, Refactor slice 34a: making one, its open frame and Ungroup. Krondor approved the sources, splitting slice 34 in three, and the first four; all of it is ours, for Alan and Krondor to change*)

- **Selecting several nodes:** Ctrl+click adds a node or leaves it out, and a box dragged over the empty graph with Ctrl held adds the nodes it touches. Shift does the same as Ctrl. A drag without them still moves the graph.
- **Nothing is pushed aside.** The frame goes around its nodes, 14 pixels from them, so a node that was left out can lie on it and look as if it were in it.
- **A Cortex starts with two nodes or more.** With a NeuroNode, the Vizlet node, another Cortex or a node that is in one already among them, none is made and a line above the graph says why.
- **Delete on a selected Cortex deletes its nodes too,** and one Undo brings all of it back. Ungroup takes only the frame away. A Cortex that loses its last node goes with it.

In more detail:

- The selected nodes are StarVizion's own list (`Selection`), as egui-snarl's needs Shift and code can only read it. It does not see Ctrl and Shift any more, except on the piece a wire is pulled from.
- The frame's title bar has the name, CORTEX and Ungroup. A click on it selects the Cortex, a drag moves its nodes, and a double-click on the name renames it. A name another Cortex has is allowed, as for nodes; a blank one is not taken.
- Selected Node shows a Cortex's name and what is in it, and nothing to set.
- Each Cortex has a number of its own in its Vizlet, which is its `number` in the table `cortexes`. The table was there since slice 3, so the database is not upgraded.
- A copy of a node that is in a Cortex is not in it. Copying a whole Cortex is below.

**What is in front** (*Krondor, 2026-12-31: "whichever is selected is on top of anything that tries to occupy its space", as with nodes*)

- **An open Cortex goes in front as one thing,** its frame and its nodes together, when it or a node in it is selected, or when it is dragged by its title bar. Before, its nodes went in front and the frame stayed behind every node.
- **The frame is solid,** so what it lies over does not show through. A click there selects the Cortex; the rest of the frame is still as the empty graph.

*Ours, for Krondor and Alan to change:*

- **A node or closed box that lies wholly within the frame stays in sight on it,** behind the selected nodes. A node left out of a Cortex would be gone otherwise.
- **Wires show over the frame,** but for those of a node it hides.

**How the closed box is built** (*2026-12-29, Refactor slice 34b. Krondor approved the sources and these nine; all of it is ours, for Alan and Krondor to change*)

- **A Signal dropped on a piece at the left takes the old one's place on every row of that Synapse the old one is on,** as [D97](#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place) has it everywhere else. This replaces "that one property row only" in the plan's 1.4.
- **One piece for each wire, also for many buttons,** as Alan's rule says. A stick outside with 24 buttons on a Synapse inside gives 24 pieces. To ask Alan whether that is what he wants.
- **The box does not collapse further** to its title bar. It is the one exception to [D85](#d85-a-node-collapses-to-its-title-bar) besides the Vizlet node: a double-click on its bar opens the Cortex.
- **Nothing is pushed aside** when it opens or closes.
- **The picture is live while the main window has the focus,** as the moving dashes on the wires are. It shows what goes out of the Cortex, in a window of the Vizlet's size. Without OpenGL to draw it off screen, the box has none.
- **Going to a node in a closed Cortex** with Ctrl+F or "Show in graph" opens the Cortex, and it stays open.
- **Something let go on the box but not on a piece** opens it, and a line says to drop it where it goes, as on a collapsed node (D85).
- **Moving the box moves the nodes in it along,** so it opens where the box is.
- **A click on a name** renames the drawing or the Signal on a piece at the right, as on its own node. On a piece at the left it does nothing.

In more detail:

- **Collapse** is on the frame's title bar and **Expand** on the box's; a double-click on either bar does the same, but for the name. The box's corner is where the frame's was.
- A piece at the left has the name of the node it goes to, and the property row after a colon if that node takes several (`Move Marker: Position X`). Pointing at a piece says what comes from where.
- Pulling the piece off unplugs the wire, and the piece goes with it, as there is no wire any more.
- Opening and closing are saved and are no step for Undo, as folding is not. Moving and resizing the box are.
- A node selected as its Cortex closes gives the selection to the box.
- The box's size is in the table `cortexes`, as `width` and `height` (`0035__cortex_size.sql`).

**How copying is built** (*2026-12-29, Refactor slice 34c. Krondor approved the sources and these seven; all of it is ours, for Alan and Krondor to change*)

- **Duplicate and Copy are two things.** Duplicate (Ctrl+D, or a right-click) follows [D97](#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place): the copy has the same wires from outside, and draws at once, 20 pixels over. Copy and Paste follow the rule above: only what is inside, also within one Vizlet.
- **An Engram, a Kinesis, a Glia or a plugin left outside stays behind,** and a line above the graph names it. A Synapse in the copy loses the rows that node gave it, with their Signals and formulas, as when it is pulled off.
- **One drop fills one empty place.** What fed it is gone, so nothing tells which other places it fed too.
- **A pasted Cortex is plugged in nowhere.** Its drawings wait at the right of the box, and its picture shows what they are.
- **Copies arrive closed.** Ctrl+V puts one in the middle of the view, and Paste in the graph's menu where the click was.
- **Copy takes one Cortex at a time.** Nodes are copied too since slice 42b, but not together with a Cortex ([D97](#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place)). Ctrl+V pastes only while the system's clipboard still has the text that Copy put there, and the copy is gone after a restart.
- **Every closed Cortex shows its empty places,** not only a copy: also where a device was deleted, and a notch for an Engram with nothing in it.

In more detail:

- An empty place is a Synapse's input, or its notch for an Engram, that has no wire. A Signal's counts as 0 or off and keeps its formula, as it always did when a device was taken off the graph. *Since 2027-01-01 a device that is removed takes its Signals along ([D124](#d124-the-signals-of-a-device-go-with-its-node)), so such a place comes from a copy, or from a device removed before that.* Nothing new is saved, so the database is not upgraded. The wire without a start in the plan's 1.6 is not used.
- Its piece on the box is dashed and has the name it would have with a wire. On the Synapse's own node, the grey name takes a Signal too.
- A device in the Cortex comes along, with what it took the place of, so Match Signals still works in the copy.
- The copied Cortex is kept in StarVizion, as it was when it was copied (`WholeCortex` in `crates/model/src/cortex.rs`). The system's clipboard gets only the text `StarVizion Cortex: ` and its name.

Saving one to the Library is under [D60](#d60-the-start-screen), "How Cortexes are in the Library".

## D76. StarCalc in both editors

*Alan, 2026-12-22 and 2026-12-23 (plan 1.5, 1.5a, 1.6).*

**Decided**

- The Engram and the Synapse editor have the same **StarCalc** area: the text, its live result and a pane of pieces to
  drag in. An Engram's has no Signals, no time and no animation.
- **Engram editor:** everything on the Engram is a piece for every shape (`BendAmount = 20`), and a line can do maths on
  the Engram's other settings (`Width = Radius * 2`). Points of a Path and a Line's bend can be typed. A click adds a
  point at the end, Ctrl+click on an edge inserts one.
- **Synapse editor:** a value changed here changes what this Synapse draws, not the Engram's own box. There is an All
  formulas tab. The left pane shows only what is attached.
- **Names:** a value set on a node is written with the node's kind: `kinesis.PositionX`, `glia.OuterGlow`. The Engram's stay
  `engram.Width`.

**Chosen for the plan**

- One text for the whole Synapse. "Back to" the preset. Each value is one value shown in two places, and two settings
  that depend on each other are an error. A coordinate that is a formula does not change when its point is dragged.
- `smooth()` and `rising()` are not available in an Engram. Cells of a Grid are set by count or by size (*replaced
  by Fill or Pixels, D86*).
- Try it has sliders and test events, and never changes the real Signals.

**How the Custom formula shape is built** (*2026-12-26, Refactor slice 22b; our picks, for Alan to change*)

- **The text is typed in a plain field in Selected Node.** On the node, and for every preset, a formula is read only until slice 23.
- **`t` always goes from 0 to 1,** in `Steps` steps: 3 to 1000, 240 to start with. Filling 1000 points takes 1 to 2 ms and 2000 over 4 ms,
  so more would slow a window down.
- **A line that names a setting sets it,** and is the same value as in its box. Other lines are values for the lines below. A name is
  used once.
- **Values the user adds are numbers only** (a custom shape made from a preset keeps that preset's on/off settings, since
  Refactor 23b, below)**,** start at 0 and take any number from -10000 to 10000. Their names may not be a word of StarCalc, a
  setting or property of an Engram or a Kinesis, `x`, `y` or `t`. `Size`, `Wobble` and `Petals` of the flower it starts as are such values.
- **Open** it is a line with a `Thickness`; closed it is an area.
- **`walkx()` and `walky()`** go around two or more points and back to the first, with an equal part of `t` for each side.
- **A wrong formula draws nothing** and is in Problems. One that fails only for what a Signal gives is drawn as without the Signal, and is
  in Problems too.
- **A preset's formula gives the same outline as its built-in drawing,** checked by a test. The Rectangle's and the Polygon's leave rounded
  corners out, and say so.

**How the Synapse editor is built, first part** (*2026-12-27, Refactor slice 25a; Krondor approved the plan and these picks; ours, for
Alan to change*)

- **The live values and the preview come from a run of their own,** not from the running Vizlet: they work while the Vizlet is off, at
  another W and H, and leave what `smooth()`, `rising()` and the effects remember in the real window alone.
- **W and H** start at the Vizlet's own size, are not saved and never change the Vizlet. *Since Refactor slice 49 (Krondor, 2026-12-30) they are the Synapse's own size, and the preview has the Vizlet's: [D110](#d110-what-a-first-time-user-sees-has-to-work-as-it-looks).*
- **Two views,** In the Vizlet window and Close up. The mockup's "Show the Engram's own look" is left out; the Engram editor shows that.
- **A setting changed in the left pane changes the node itself;** a value on a row in the middle counts in this Synapse only (D88).
- **A row that changes several Engrams** shows the first one's value.
- **Synapses plugged into this one have a tile too,** which the plan's list leaves out.
- **The preview runs only while its tab is in view,** and is counted in the bottom bar's evaluations.

**How the Synapse's StarCalc text is built** (*2026-12-27, Refactor slice 25b; Krondor approved the plan and these picks; ours, for
Alan to change*)

- **One text, three kinds of line.** `Name = formula` sets a property that has a row on the node; any other name makes a Variable; an
  Engram's name with a count, `Dot * 4`, starts its copies. A formula can go on below when its line ends in a sign, or the next starts with one.
- **Taking a line away** gives the property its node's value back at once. Its Signals are unplugged when the text loses the cursor, so
  a line can be typed again without losing its wire. A Signal that another line still reads moves to that row, as with ×.
- **The order of the lines** stays as typed while the tab is open and nothing else changes the Synapse. Otherwise it is the Variables, the
  properties in the node's order, then the copies. Only the order of the Variables is saved.
- **A line put in and not changed** shows the node's value, follows it, and belongs to the tab only. Changed, it is this Synapse's
  formula. If several Engrams have different values, it starts as `engram.Width`.
- **A line that is wrong** is held back while typing: the Synapse keeps the last formula that worked there, so the Vizlet does not
  jump. When the text loses the cursor, the wrong one is saved, is red and is in Problems, as one typed on the node's row; the property then has
  its node's value.
- **Copies** are the text of the Multiplier box. Their lines start further in, which Enter does by itself; a line that does not is for the whole
  Synapse. The first copies typed switch Copies on. With Copies off, the lines are kept and a note says so.
- **A line that cannot be saved** (its In Synapse switch is off, its name is used twice) stays in the tab with its error, until it is
  put right or the Synapse is changed elsewhere.
- **Results:** a line for several Engrams shows the first one's value, a line for copies the first copy's.
- **Gaps:** a function is put in as `clamp(‹value›, ‹min›, ‹max›)`. The first gap is selected, and the next piece or what is typed takes its place.

**How All formulas, Try it and dragging a Signal are built** (*2026-12-27, Refactor slice 25c; Krondor approved the plan and these
picks; ours, for Alan to change*)

- **All formulas** is a tab beside STARCALC, with the same pane of pieces (the plan's; the mockup has none there). It lists the
  Variables, the copies while Copies is on, then every row. A click on a line goes to it in STARCALC; a row without a line gets one
  with its node's value. Variables have × and "+ Add a Variable". A piece double-clicked there goes into the text.
- **A piece let go on a line of All formulas, or on a row of the node,** fills a row that has no formula, as a Signal of its type
  would. Otherwise it goes into the formula's first gap, or at its end, after a `+` where it would run into what is there.
- **Try it** is between the preview and the tabs, and shows only what there is to try. It changes the preview only.
- **A Signal in Try it** is real until its slider (−1 to 1) or its button (on while held) is touched. The mockup's "moves" is left
  out. Only Signals on this Synapse's own rows are there.
- **A made-up event** of a plugin goes to a chat of the tab's own. From the first one the preview reads only that chat. The Try buttons
  under Input sources still feed the real one, and so every Vizlet that is on.
- **Back to real** lets go of all of it and runs the preview from the start.
- **Play again and Hide** show only with a Kinesis on the Synapse.
- **A device clicked in Input sources on a Synapse's tab** lists its Signals. One dropped on a row is attached. Its device's node is
  used if it is on the graph, and else added left of the Synapse. If the row refuses the Signal, no node is added.

**How the StarCalc area is built** (*2026-12-26, Refactor slice 23b; Krondor approved the plan and these picks; ours, for Alan
to change*)

- **Where:** at the bottom of PREVIEW in the Engram's tab, under STARCALC, with no other tabs (D86). Its
  height and the width of the pane of pieces on its right are dragged, and not saved. The area is one part of the app
  (`starcalc_area.rs`), which the Synapse editor uses with its own pieces (slices 25b and 25c, above).
- **The text.** For a custom shape it is its formula, which is saved, so lines dropped in are kept. For any other shape it
  is the lines dropped in or typed, which belong to the open tab, over the preset's formula, or a Line's `Start = (x, y)`
  and `End = (x, y)`, or a Path's `P1 = (x, y)` and on (since 23c, below). A Line's text always has its `BendAmount`. A
  shape the app draws in its own way (Crosshair, Tick marks, Bracket corners, Text) takes only lines that set a property.
- **How a value is written:** a number or a formula on a setting; `true` or `false`, as in 22b, not the mockup's on and off;
  an option by its name (`Dashed`); a colour as `#4FB3FF`, and `OutlineColour = Colour` for the fill's; words and a font in
  quotes. The look's numbers stay plain (D67); a formula there is refused with a message. A wrong line names its line and
  what it takes, and the property keeps its value. In a custom shape's formula a line that sets the look sets it, and is
  not part of the drawing.
- **Live result:** `= 40` beside each line whose property has a formula, `= (0, 100)` for a point, in a column right of the
  text; the first thing wrong under it, in red, with its line.
- **Editing a preset's formula** (a line that is not a property's, changed, and not only taken away) makes a custom shape
  made from that preset. Its settings become the shape's values, the on/off ones too (the Arrow's `Shaft`; only a preset's
  on/off setting can be one), with their formulas and In Synapse switches. It is drawn in 840 steps, so every corner of
  every preset lands on a step and stays sharp. The picker says "Custom formula (from Star)". **Back to Star**, beside the
  error line, puts the preset back with the values its settings have now and throws the formula away. The preset is kept in
  the column the preset always was, so the database is not changed.
- **The pieces:** WHAT IT DRAWS (the settings and the user's values, the shape's own lists, a Text box's words and a Text's
  font, a Line's and a Path's points, and `t` where there is a formula), LOOK, FUNCTIONS (the
  ones that give a number and remember nothing, from StarCalc, with `pi` and `e`) and SIGNS. Each is coloured as a Signal
  of its type is; hovering one shows its line. Dropped on an empty line, or below the last one, a property writes
  `Width = 40`; anywhere else, and every other piece, only its name (`sin(`). A double-click puts it at the cursor.
- **The plain field** for a custom formula stays in Selected Node. The node in the Engram's tab shows STARCALC read only, as
  the graph's node does.

**How placing a Path's points is built** (*2026-12-26, Refactor slice 23c; Krondor approved the plan and these five picks;
ours, for Alan to change*)

- **A Path's text is its points, in order,** as in the mockup. While typing, each line keeps the point it named when the
  typing began, with its In Synapse switch and Synapse rows; a line with a new name, or a name used a second time, is a
  new point, which stays the same one from key to key. Taking a point's line away takes the point away, with its rows. A
  point line that does not read leaves its point as it was and says how to write one. Fewer than two points changes
  nothing and says so. The names are put in order again when the text loses the cursor.
- **Handles only in Engram alone,** as in the mockup: 1, 2 and on, or S and E; a square with ƒ for a point with a formula,
  which is not dragged when both its coordinates are formulas. Dragging moves to whole pixels, and the preview's fit holds
  still while a point is dragged.
- **On a Path only:** a plain click adds a point at the end, Ctrl+click on a stretch (10 points on screen at most) puts one
  between its two ends, last on the stretch that closes a Closed Path, and a right-click takes one away while there are
  more than two. A Line keeps its two points.
- **Renumbering** happens in every Synapse the Engram reaches: the rows of the points that went are taken off first, with
  what was plugged onto them, then the rows, slots and the `engram.P5X` the formulas read take their new names, all at
  once (`starcalc::rename_fields`). A Synapse that two Paths reach has one `P5X` row for both, so it follows the Path
  that was changed.
- **No hint under the preview** (D80, rule 2), and no most points: the mockup's 100 is for its text only.
- **A change made in the Engram's tab takes off the Synapse rows that nothing takes any more,** as a change on the graph
  does. Before, a switch turned off there left its row and formula until the graph next changed.

**How bends and breaks in a Path are built** (*2026-12-26, Refactor slice 23d; Krondor approved the plan and these seven
picks; ours, for Alan to change*)

- **A Path's bend is a plain number:** no formula, no In Synapse switch and no box on the node. A Line's `BendAmount` has
  all three. It works as `BendAmount` does: the middle of the stretch moves that many pixels to the left of its direction.
- **A break is the line `Break`** between two points in the text, typed or put in from the pane's BENDS AND BREAKS. Anywhere
  else it is an error and does nothing. There is no mouse gesture for it.
- **Closed joins each part by itself.** The bend of a part's first point (`Bend1`, or `Bend4` where P4 follows a break) is
  that of the stretch that closes the part; it is kept, and not drawn, while Closed is off.
- **Each closed part is filled by itself,** so a part inside another is not a hole. A part of one point draws nothing. If
  the first point of a part goes, the next one starts the part.
- **A point put on a bent stretch leaves the line about where it was:** in the middle, each half gets about a quarter of
  the bend. The mockup gives each half, which makes the line bulge.
- **A Line has the diamond too,** for its `BendAmount`, which is not dragged while it is a formula.
- **The diamond, from the mockup:** whole pixels, less than 2 is straight, a right-click makes it straight, Ctrl+click puts
  a point there. Where a point's handle covers a diamond, the point is taken; the bend can still be typed.
- **A closed Path's bent stretches have about 800 points together at most,** at least 4 each, so that filling stays under 1 ms:
  100 bent stretches took 9 ms with 32 each.
- In the database, `engram_points` has the columns `bend` and `after_break`.

**Replaces:** `engram.X` and `engram.Glow` (D33, D48), shape formulas that read inputs and time
(`starcalc-expression-engine.md`), and "editable shape formulas are not needed yet" (D36).

## D77. Everything the user makes is in one database

*Alan, 2026-12-23, on Krondor's suggestion; the last two points Krondor, 2026-12-24 (plan 1.6a, 1.6b).*

**Decided (Alan)**

- The Vizlets with all their parts, and the Library, are in one database on the user's computer. The templates are in
  the same database, in a read-only section of their own.
- Deleting a node takes it out, unless it was saved to the Library, which is a separate copy.
- The database knows which StarVizion version wrote it and which layout it has. A version that changes the layout
  converts it **and makes a copy first**. There is no rule that every later version opens everything older.
- The YouTube key stays outside it, or Krondor encrypts it.
- The tables are a proposal. Krondor decides how the database is built.

**Decided (Krondor, 2026-12-24)**

- It is SQLite. A collection of JSON files is not manageable in the long term, and a database can be migrated.
- **Nothing stored before it is kept,** and no importer is written. The only installs are Alan's and Krondor's.

**Chosen for the plan:** a change is saved whole or not at all, within half a second as today; the drawing runs from
memory; only Vizlets that are on or open are loaded in full; a damaged database is reported and never replaced without
asking; the theme and the window's layout stay outside.

**How it is built** (*Krondor, 2026-12-24, before slice 3; built the same day in `crates/model/src/database.rs`*)

- **Upgrades as in Elite Intel,** where they are proven from version 0.5 to 2.0: numbered SQL scripts, run once each, in
  order, and recorded by name in the database. A script runs completely or not at all.
- **Before the first release** the database may be thrown away and started over. After it, never. The last three copies
  made before a change of layout are kept.
- **The copy** is made by StarVizion itself just before the first script that changes an existing database, in the same folder:
  `starvizion-copy-<date and time>-layout-<number>.db`. If it cannot be made, nothing is changed. Older copies go only after
  the upgrade worked (built in slice 4, 2026-12-24).
- **Real columns, no JSON.** We decide what the settings are, and plain SQL can change them later. What every node has is in
  `nodes`; what one kind has is in a table of its own; lists have a row for each entry. This replaces the JSON `settings`
  field of the plan. A plugin's values, whose names we cannot know, will have a row each.
- **One file, and one thread that uses it.** Nothing is read or written while Vizlets are only being shown. *Since Refactor slice 37a
  (Krondor, 2026-12-29, [D78](#d78-after-05-export-import-and-backups)): a backup reads it too, on a thread and a connection of its own. Only the one thread writes it.*
- **A node that cannot be read** is listed in Problems, the rest of its Vizlet loads, and its rows stay as they are.
- **Renaming a Signal** does not touch the Vizlets that are not in use. Wires hold the device, kind and number; the names in
  formulas follow when a Vizlet is opened or turned on.
- **A save that fails** (a full disk, a locked file) is shown in the top bar and tried again every 5 seconds. The change stays
  in memory.
- **A second StarVizion is refused** with a message, since two would write over each other's changes. `--data-folder FOLDER`
  starts one with a folder of its own, for development.
- **A damaged database, or one from a newer StarVizion,** is asked about. Starting a new one renames the old one and keeps it.
- **Undo** stays in memory. **The pictures** on the cards go in the database, in a table of their own. **The templates** are
  replaced all at once by a new version.
- **Outside the database:** the YouTube key, the theme and the layout of the main window. The Twitch channel name will
  probably be too. At worst the built-in ones are used. *So is the Twitch sign-in, since Refactor slice 32b (D111).*

*Claude's choices within that:* `rusqlite` with SQLite built in (approved by Krondor), WAL, `synchronous=FULL`, foreign keys
on, a wait of 5 seconds for a lock.

**Replaces:** one file per item and the User Library folder (D28, D30, D45), the planned one file per Vizlet (D45, Model
7), `.svdevice` files (D45), `pending-deletes.json` (D51), `shown-vizlets.json` (D49), a deleted node's item staying in
the User Library (D35). **Amends D9:** see there.

## D78. After 0.5: export, import and backups

*Alan, 2026-12-23 (plan 1.6a).* *Amended (Krondor and Alan, 2026-12-26, [D84](#d84-everything-is-in-05-and-05-becomes-10)): both are in 0.5,
not after it.*

**Decided:** a Vizlet or a part of one is exported to a file, and importing makes a separate copy. The file says a
device's name, model, VID, PID, numbers and Signal names, and **leaves the serial number out**. StarVizion makes a backup
on the first start of a day, up to a limit the user sets, and never removes one the user made. All of it or single parts
can be put back.

**Chosen for the plan:** the file types `.svvizlet`, `.svengram`, `.svsynapse` and `.svcortex` are for export only.
"Open when StarVizion starts" travels with an export (D49); whether a Vizlet is on does not.

**A backup is one file, `.svb`** (*Krondor, 2026-12-29, on the plan for Refactor slice 37*): a compressed archive with the database and
the files it refers to, not the database alone. It is a zip with an ending of our own. It needs nothing beside it, so it can be
kept on another disk or taken to another computer.

**How backups are made** (*2026-12-29, Refactor slice 37a. Krondor approved the sources, the new crates and the picks below, which are ours, for Alan and Krondor to change*)

- **In it are** `about.json` (the number of the format, now 1; the StarVizion version; the database's layout number; when, by the user's clock; automatic or the user's
  own), `starvizion.db`, and `sounds/` with every sound file a Vizlet or something in the User Library uses. Pictures for a Bitmap Engram
  get a folder `images/` once there is one. The pictures on cards are in the database.
- **Not in it:** the templates, which StarVizion puts back by itself, and what is outside the database: the theme, the colour palette, the layout of the window, the YouTube key and the Twitch sign-in.
- **Every backup has its own copy of the sounds.** That takes room: 50 MB of MP3s are 350 MB in 7 backups. In return each one is whole. So the limit starts at 7, not 30, and can be 1 to 99.
- **They are in `backups`,** next to the database: `starvizion-backup-2026-12-29-161805-automatic.svb`, and without `-automatic` for the user's own. The name says who made it, and only one with exactly
  such an automatic name is ever removed. One the user renames is the user's from then on.
- **A day** is a day where the user is, not in UTC, where a new one begins in the afternoon in America. Backups are the only thing in local time.
- **A lower limit** removes nothing until the next automatic one is made. If that cannot be made, none is removed.
- **While nothing is the user's, none is made.** Else a database started over after a damaged one would push out the good ones, one a day.
- **What is not saved yet is saved first** for "Back up now". If that fails there is no backup.
- **A sound file that is missing** does not stop a backup. It is left out, and the Output Log names it.
- **One that could not be made** is said in Settings and in Problems until one is.
- **It holds the serial numbers of devices,** so it is not for giving to others. Export (36) is.
- **There is no Delete** for the user's own. Resting the pointer on Backups in Settings says where they are.
- **New crates:** `zip`, and on Windows `jiff-tzdb`, the time zones.

**How things are put back** (*2026-12-29, Refactor slice 37b. Krondor approved the sources and the picks, which are ours, for Alan and Krondor to change*)

- **A click on a backup** in Settings shows what is in it, on a page in the same dialog, so nothing more opens over the window ([D80](#d80-rules-for-the-whole-interface)).
- **One thing never changes what is there.** A deleted Vizlet comes back as itself, switched off, and with a number if its name is taken. One that is still there gets a copy beside it. The same goes for the User Library. Undo takes it back.
- **The names of devices** are one line. They take the place of today's names, icons and Signal names of the devices in that backup. A device that had neither a name nor an icon in it keeps today's, as putting names back could else only erase them. So do devices that are not in it. Undo takes it back.
- **Everything** asks first, and makes a backup of now, kept like the user's own. If that fails, nothing is put back. The Vizlets that were on in the backup are on again. Undo does not take it back, and its steps from before are gone.
- **The database that was replaced** is removed once the new one is open, as the backup of now has what is in it. Kept, it would also keep its sounds for good. If the new one cannot be opened, the one from before is in use again.
- **A sound** whose name another file has by now gets a number, and its Engrams the new name.
- **The backup is only read.** Its database is copied into `backups/opened`, and an older one is upgraded there. The folder goes when the backup is closed.
- **Refused, with why, and nothing is changed:** a file that is no backup, a damaged one, one whose database StarVizion did not make (SQLite takes an empty file for a new database), and one of a newer format or database.
- **Not built:** a button for a `.svb` that is somewhere else, as copying it into `backups` does the same; and offering the newest backup when the database is damaged.

**What 1.0 exports, every later version imports** (*Krondor, 2026-12-30, on the plan for Refactor slice 36*). So a file is a zip with an ending of our own, not JSON, and in it is a small database like the
one StarVizion uses. A later version brings it up to date with the same numbered scripts that upgrade the user's database, so there is one way to convert and not two. What follows from it, from 1.0 on:

- **No script is ever removed, changed or put together with another.**
- **Whatever changes what is saved needs a script:** also a new name for a setting, for a function or a word in formulas, or for an item of a plugin.
- **A file made by each released version that changed what is in it is kept** in `crates/model/tests/files`, and a test imports them all. None of a released version is ever changed or removed.
- The other way round does not work: an older StarVizion refuses a file from a newer one whose database it does not know, and says which version made it.

**How export and import work** (*2026-12-30, Refactor slice 36. Krondor approved the sources and the picks, which are ours, for Alan and Krondor to change*)

- **What can be exported:** a Vizlet, a Cortex, an Engram, a Synapse, and also a Kinesis (`.svkinesis`) and a Glia (`.svglia`). One item is one file. A Plugin node is not: it is a template and some switches.
- **In it are** `about.json` (the number of the format, now 1; the StarVizion version; the kind and the name), `starvizion.db` with only this item, and `sounds/` with the sounds it uses.
- **Export…** is in the "···" menu of the user's own cards, for Vizlets and in the Library. To export a node or a Cortex of a graph, save it to the Library first.
- **Import…** is above the Vizlets and in the Library. Either takes files of any kind, several at once, and so does dropping them anywhere on the main window. A Vizlet goes to the Vizlets, everything else to the Library.
- **An imported Vizlet** is switched off, and its window will open where a new one does. "Open when StarVizion starts" comes along (D49), so one whose maker had it on opens at the next start.
- **Left out besides the serial number:** the USB port a device was in, as it says something of the computer too. Two sticks of one model stay two. The picture on the card is left out as well, as it can show the names of real viewers; a new one is drawn on arrival, with examples.
- **A friend with the same model of stick** can use the Vizlet at once. For anybody else the device is marked as missing ([D65](#d65-another-device-a-missing-device-an-unplugged-device)).
- **Each imported file is a step of its own for Undo.** A taken name gets a number.
- **Anybody can have made the file.** It is unpacked in a folder of its own, `exchange`, and its size is limited: 64 MB for the database, 10 MB for a sound and 512 MB for all of them. An export with more sounds is refused too. Its database has to have exactly the tables that StarVizion's scripts make, and nothing else in it, such as a trigger. A sound has to be one by its name and by what is in it.
- **A sound that is missing or cannot be used** does not stop an export or an import. It is said, and the Engram keeps the name.
- **Refused, with why, and nothing is changed:** a damaged file, one that is something else, a backup, and one from a newer StarVizion.
- **A HoloFrame** (*2026-12-31, Refactor slice 31c, [D113](#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)*) is one file too, `.svholoframe`, with all its Vizlets in its database. **Import…** is above the HoloFrames as well. One HoloFrame can be put back from a backup by itself.

## D79. Krondor decides the Linux side

*Alan, 2026-12-24 (plan 1.7a).*

- What Alan has said about how Vizlet windows behave is about **Windows**.
- **Krondor decides the Linux side,** without asking Alan, as long as nothing on Windows breaks.
- When Windows and Linux cannot both be right, Krondor and Alan work it out together. Claude does not pick one.
- Where Linux needs to differ from the plan, Krondor records it here as a decision for Linux.
- A change made for Linux in code Windows uses too is checked on Windows before it counts as done, and the other way round.

What is different on Linux today (D32, D47, D52) stays unless Krondor changes it.

## D80. Rules for the whole interface

*Alan, 2026-12-22 and 2026-12-23 (plan 1.7).*

**Decided**

- Choices are visible buttons, not hidden in dropdowns. The app has no explanatory notes; tooltips come later.
- Only four things open over the window: Settings, the colour picker (D29), the question about a second Kinesis or Glia,
  and the question before a Vizlet is deleted. *Since 2026-12-30 (Refactor slice 30) also the list of + New Vizlet from template, as in Alan's mockup ([D60](#d60-the-start-screen)).*
  *Since 2026-12-31 (Refactor slices 31a and 31c) the same question also before a HoloFrame is deleted, the user's own or one in the Library ([D113](#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)).*
- Anything that causes an effect goes through a Synapse. Nothing is shared live between Vizlets (D44). StarVizion never
  hard-codes what a plugin or a controller offers.
- Every number box is changed by typing, by dragging, or with up and down buttons.

**Chosen for the plan:** only a long list opens from a picker. A box that holds a formula does not drag. Shift makes bigger
steps, Alt finer ones.

## D81. Alan's answers on the 0.5 plan

*Alan, 2026-12-24 and 2026-12-25, in [Refactor-Answers-2026-12-25.md](decisions/Refactor-Answers-2026-12-25.md).*

- **Vizlet Window has no Overlay switch,** only Capture window with its background, transparent or a colour. A Vizlet has
  one window (D32), so Overlay had nothing left to do.
- **On the graph the wheel moves the view and Ctrl+wheel zooms,** as before, and not as in the mockup. A small tooltip
  tells people both.
- **Panels do not tear off onto other monitors in 0.5.** The Edit button opens the Synapse editor, and so does a
  double-click on an empty part of the Synapse node. A double-click on its title still renames it.
- **Fill and Outline stay two switches.** With both off, nothing is drawn (D67).
- **Problems with "Show in graph", and Ctrl+F, are in 0.5,** as slice 26b, after Settings and themes.
- **Keyboard and mouse as inputs come after 0.5.** Capturing keys can be taken for a keylogger, as Elite Intel has seen on
  Windows, so StarVizion could be taken for malware. This is settled before any keyboard input is planned or built (D5).
- **A plugin's colours do not come from the user's theme.** Its Vizlets keep the colours they come with, and the user
  changes them by hand. Themes in 0.5 change only StarVizion's own screens.

**Replaces:** D11; D34's tear-off, until after 0.5; the Overlay switch (D18, D32).

**Ideas for after 0.5** are in the plan, [section 2.8](StarVizion-Refactor-Plan.md#28-after-version-05).

## D82. Every node on the graph can be resized

*Alan, 2026-12-25.*

**Decided**

- **Every kind of node is resized by dragging its edges,** as the Synapse is: Engram, NeuroNode, Vizlet, Device and Kinesis,
  and every new kind from the slice that builds it, such as Plugin, Glia and a closed Cortex. The pointer over an edge
  shows the resize cursor.
- **The size is saved with the Vizlet,** and is the same after a restart.
- **It is only the size of the node on the graph.** It never changes the size of a drawing or of the Vizlet's window.
- **An Engram's node starts narrower** than the 360 points it has had since slice 4, which came from the mockup.

**Chosen for the plan:** corners can be dragged too, and a node stops at the smallest size its contents need, both as on the
Synapse. The Engram's node starts at 288 points, the width of the Kinesis's. A node nobody has resized keeps its
usual size.

**Replaces:** that only a Synapse can be resized and every other node fits what it shows (Alan, 2026-12-18).

Built in slice 9a of the [refactor brief](build-plan/refactor.md).

## D83. The plugin's description, and its names in formulas

*Alan, 2026-12-26, answering [Questions-for-Alan-13.md](decisions/Questions-for-Alan-13.md); Krondor, 2026-12-26. Both
are in [Plugin-Answers-2026-12-26.md](decisions/Plugin-Answers-2026-12-26.md).*

**Decided**

- **The description is built as asked** (answer 1A): who the plugin is, its groups, and its items with their type, how they
  behave over time, the number set on the node and a hint. It is in `starvizion-provider-api`, **as a draft**: it is not
  final or public until Alan and Krondor have talked about how Elite Intel sends its data. Until then it is only added to,
  so a later version breaks no plugin.
- **How an item behaves over time** is a value, a count, an age, a Showing or a history (2A, for YouTube). Alan meant
  something wider by "what kind of effect they have": what a plugin makes available to StarVizion and what StarVizion can
  do with it. That is for the talk.
- **Every plugin's names in formulas have its name in front,** YouTube's too (3C): `chat.author` of YouTube is
  `YouTubeChatAuthor`, and Twitch's is `TwitchChatAuthor`.
- **Several plugins plug into one Synapse,** such as YouTube and Twitch for one combined chat, **but not two nodes of one
  plugin** (4A). The plugin says whether it can be used more than once; YouTube cannot, in 0.5. Several nodes of one
  plugin in different Vizlets, or on different Synapses, always work.
- **Items are typed into formulas until slice 14** (5): Alan is fine with that, and the order is Krondor's.
- **Frameshift Command is left alone for now** (*Krondor*): Dominik, its developer, has his own VR overlays, and adding them
  to StarVizion would bring users little.
- **Twitch gets a plugin like YouTube's** (*Krondor*). Triggers for its events, such as raids, subs, follows and bits, are
  talked about later. It is in 0.5 ([D84](#d84-everything-is-in-05-and-05-becomes-10)). *Its items: [D111](#d111-twitch-signed-in-with-five-kinds-of-event).*

**Chosen for the plan**

- The description was checked against what Elite Intel and Frameshift Command send today. A list whose entries each have
  their own details (a route), the game mode, and "not running" can each be added later as a new kind of item, a new
  behaviour or a state of the whole plugin, without breaking a plugin. For Elite Intel, its Mobile HUD cards could come
  as a ready-made drawing for a Vizlet, so a user does not have to arrange every item. Both are for the talk.
- **A plugin's items are read by name, and are not wired onto a Synapse's rows.** The Plugin node has one piece, which goes
  only into the Synapse's "drop a Plugin here" (*"drop here to attach" since [D102](#d102-the-synapse-node-one-drop-zone-and-copies-that-fold)*). A plugin let go anywhere else is refused, saying where it goes.
  *Since Refactor slice 43a (2026-12-29) each Showing also has a piece of its own, which goes wherever a button goes ([D104](#d104-triggers-sound-and-a-plugin-that-reacts-to-an-event)).*
- **What the description says about a streaming plugin's connection** (its boxes, Try buttons and forms) **moves to
  slice 13b**, which builds that part. The connection stays under the YouTube icon in Input sources until then.
- A plugin's colour on the graph is the mockup's orange; its piece has the two prongs of a plug.
- A plugin StarVizion does not have keeps its node and what was set on it, which says it is not installed.

**Replaces:** that today's YouTube names stay (`ChatAuthor` is now `YouTubeChatAuthor`); D71's "every YouTube field stays
available" for the field nodes, whose items are now on the Plugin node.

Built in slice 13a of the [refactor brief](build-plan/refactor.md).

**How the connection is built** (*2026-12-26, Refactor slice 13b, Krondor approving the plan; our picks, for Alan to change*)

- The description says what a streaming plugin's connection needs: a hint, its boxes (one line, several lines or a secret), its
  Try buttons and its forms (whose boxes can also take a whole number or one of a few choices), each with an id that never
  changes. StarVizion builds the panel under the icon from that alone; how it asks the plugin to connect, try or send stays
  inside StarVizion until D8. *Since Refactor slice 32b (2026-12-30) it can also say that it connects by signing in ([D111](#d111-twitch-signed-in-with-five-kinds-of-event)).*
- The plugin keeps what is typed in its connection's boxes, and says whether Connect can be clicked and what is wrong with a
  box. What is typed in a form is StarVizion's, and lost at a restart.
- The line at the top of YouTube's panel became the connection's hint, shown over the icon (rule 2 of D80); a membership's
  kind is three buttons, not a drop-down (rule 1).
- A plugin's node can be saved to the Library, and each plugin has a template card ([D60](#d60-the-start-screen)). The
  database needs no upgrade for it: a saved plugin is a Library item with one plugin node.

## D84. Everything is in 0.5, and 0.5 becomes 1.0

*Krondor, 2026-12-26; Alan agreed the same day.*

**Decided**

- **0.5 has all the functionality we can think of.** Twitch (slice 32, with its data like YouTube's, D83), HoloFrames
  (31), export and import (36), and backups with putting things back (37) are in it. Nothing in the refactor brief is left
  for after 0.5.
- **We test it ourselves first:** Krondor on Linux and with OBS, Alan on Windows with OBS and in VR.
- **Then 0.5 goes to selected testers in our Matrix community.** Their feedback probably brings bug fixes, improvements to
  how it is used, and an extra feature here and there.
- **Once that is stable, it becomes 1.0, the first public release** (D9). That is the scope of 1.0.
- **The audience is wider than pilots.** StarVizion started as a way to see HOTAS controls in VR. Its goal is a studio
  for gamers and streamers of all sorts, to animate things on their OBS, in their VR headsets and elsewhere.

**Being talked about for after 1.0, not decided**

- **For 2.0, maybe: controlling OBS,** with code from Krondor's private YouTubeVocalizer, whose Android app takes the place
  of a Stream Deck, runs OBS and reads chat aloud.
- **Animating V-tuber avatars,** some time in the future.

**Chosen for the plan:** Twitch is built into StarVizion as YouTube is, which is how we read "the data thing for Twitch similar
to that of YouTube". Its two templates, Twitch chat and combined streaming chat, are part of slice 32. HoloFrames still start
with a talk with Alan about where their settings go, as slice 31 says. The new slices' places in the order are **(ours)**.

**Replaces:** that 0.5 does not wait for HoloFrames, Twitch, export and import, or backups (Alan, 2026-12-22 and 2026-12-23;
D58, D78, plan 1.8 and 2.8).

## D85. A node collapses to its title bar

*Krondor, 2026-12-26.*

A Vizlet that does little still fills the graph with big nodes, and the setup looks frightening. So:

- **Every node but the Vizlet node collapses to its title bar.** A double-click on the bar collapses it or opens it
  again, anywhere but on the name, where a double-click still renames (D43). The arrow at the bar's left does the same
  with one click, so it can be found.
- **A collapsed node keeps its piece at the right end of its bar,** as a Synapse's draw piece always is. A collapsed
  Engram, Kinesis, Glia, plugin or NeuroNode still plugs in. *Since 2027-01-01 the bar has two rows, which stay as they are, and the piece is always there ([D123](#d123-the-title-bar-of-every-node-has-two-rows)).*
- **Its wires stay.** Those into it end at the bar's left edge, those out of it start at its right edge.
- **Something let go on a collapsed node opens it,** and a message says to drop it where it goes, as "Filled only" on
  a Synapse already does. Nothing is plugged in until it is dropped again.
- **It stays collapsed:** saved with the Vizlet as one more folded section of the node, the whole node. The database
  needs no upgrade for it.
- *Since 2026-12-29 (Refactor slice 34b):* a closed Cortex does not collapse either. A double-click on its bar opens it ([D75](#d75-cortexes-folding-part-of-a-graph-away)).

**Also fixed with it (ours):** where nodes overlap, only the one in front takes what is let go. Before, the node behind
was drawn first and took it.

## D86. The Engram editor previews the Engram alone, and an Engram does not read the Vizlet's size

*Alan, 2026-12-27, in [Engram-Editor-Answers-2026-12-27.md](decisions/Engram-Editor-Answers-2026-12-27.md).*

In the Engram editor you build the Engram, not the end result. The end result is the real Vizlet window, which is open and
live while you edit.

**Decided**

- **One preview, the Engram alone,** without preview buttons and without a window size. It shows everything set on the node and
  typed in StarCalc as soon as it changes. A Text box shows its own words, a Text canvas sample text.
- **Under it only StarCalc.** A tab that holds nothing in the app is not shown. There are no demo drivers there.
- **`VizletWidth` and `VizletHeight` are only for a Synapse,** which is where a drawing is fitted to the Vizlet. An Engram's
  settings, points and formulas cannot read them.
- **A Grid (slice 24) is Fill or Pixels.** Fill covers the whole window with the columns and rows the user sets, also plugged
  straight into a NeuroNode; in the preview it is drawn in a square. Pixels has the size the user sets. Only the Grid has
  this choice for now. *Its cells in Pixels and a polar Fill grid:
  [D91](#d91-a-grids-cells-and-a-polar-grid-that-fills-the-window).*
- The mockup's "Ideas for this shape" text is left out.

**Chosen while building** (*Refactor slice 23e; Krondor approved the first; ours, for Alan to change*)

- The preview always fits the Engram, so a number typed very large by accident stays in view, and "shown at 400%" under it says
  how large it is shown. Without that, a Square of 100 and one of 200 would look the same.
- The sample text is "Sample", the mockup's word, in the Engram's own look, and is not saved.
- An Engram's formula that reads the size stays as typed, is red and in Problems, and says to use a Synapse.

**Suggested by Alan's Claude:** trying things out with a pretend stick or button belongs in the Synapse editor's Try it (slice 25).

**Replaces:** an Engram that reads the size (D67), the preview's window (D59), the VIZLET pieces of the Engram's StarCalc area
and a Grid's cells by count or by size (D76).

## D87. A lock between Width and Height on an Engram

*Alan, 2026-12-27, in [Questions-for-Alan-23f.md](decisions/Questions-for-Alan-23f.md). Built the same day, Refactor slice 23f.*

A user resizing a circle should be able to keep it a circle without entering the same thing twice.

**Decided**

- **A small chain sits on a line joining the Width and Height boxes.** A click locks or unlocks them. It is on every shape that
  has both, on the Engram's node in the graph editor and the Engram editor.
- **Locked, with plain numbers,** changing one changes the other in the same proportion.
- **Locked, with a formula in one box,** the other gives the same result in proportion, whichever box has the formula.
- **With a formula of its own in each box** the chain is greyed out and does nothing.
- **Unlocked,** the two boxes are separate.
- **A Synapse changes only what its rows name.** If it drives only Width, a locked Circle becomes an oval.
- **The lock remembers its proportion through 0,** so both sizes go to 0 and both come back. Only if a size is already 0 when
  the chain is locked does the edited box change alone.
- **Width and Height never end up in a loop, each depending on the other.** While a formula in one box reads the other, the
  chain is greyed out and the formula keeps working.

**Suggested by Alan's Claude, to be built so**

- Circle and Square start locked, every other shape unlocked.
- The proportion is the one from before the formula was entered, or from when the chain was locked if that came later.
- A box that follows the other's formula shows the result and cannot be typed in. Unlocking turns it into a plain number at its
  current size.
- The lock is saved with the Engram.

**Ours, which Alan is fine with**

- Trapezoid and Heart have no plain Width and Height, so no chain. A custom shape made from a shape that has them keeps them and
  the lock.
- A line in the StarCalc text follows the lock as its box does. A line for a box that follows a formula is refused, with a
  message that says to unlock first.
- Selected Node has the chain too.

**How it is built** (*2026-12-27, Refactor slice 23f; Krondor approved the sources and the first six; ours, for Alan to change*)

- **Engrams made before stay unlocked,** Circles too.
- **A grey chain only pauses a lock that is on.** When the formula that greyed it is replaced by a number, the lock goes on with the
  proportion it had: `Height * 2` in a Circle's Width, then 30, gives 30 x 30.
- **Locked while a size is 0,** each size changes alone until the two are unlocked and locked again, and the tooltip says so.
- **The edited box stops where the other would pass 10000,** the longest a box takes. The StarCalc text has no such stop, as before.
- **The line of a size that follows** says its number in the StarCalc text, not the mockup's `Width * 0.5`.
- **A custom shape of the user's own** has the chain once it has a value called `Width` and one called `Height`. Taking one of them
  away takes the lock off.
- **The size that follows has a formula of its own,** the other's in proportion: `(CornerRadius * 4) * 20 / 40`. It never reads the
  other size, which is what keeps a Synapse's change of one from reaching the other, and the two from a loop.
- **"Reads the other" counts through other settings too:** with `CornerRadius * 5` in Width, `Height / 10` in CornerRadius greys the
  chain.
- **A formula that cannot be worked out is not followed.** The other size stays as it is until the formula is right.
- **In the StarCalc text only the line that was changed sets a size;** the other's line is rewritten at once, and the cursor stays
  where it was. If both are changed in one go, the lower one counts.
- **Picking another shape** starts its lock over: on for Circle and Square, off for every other.
- A size worked out in proportion has four decimals at most, as a box holds. The proportion is kept apart, so it does not drift.

## D88. A node's settings always apply, and In Synapse hands them to the Synapse

*Alan, 2026-12-27, in [Gradient-Answers-2026-12-27.md](decisions/Gradient-Answers-2026-12-27.md). Slice 17a built the rule for what
there was, slice 17b the gradient on the Glia, slice 17c its place in the Synapse (all below), slice 18a the glow and slice 18b the inner glow, the edge fade and the blurs, and slice 19 the blend mode, the tint, the pulse and the flicker ([D70](#d70-glia-effects)). It wins wherever the plan or an older decision says something else.*

**Decided, for every node**

- **Whatever plugs into a Synapse brings its own settings:** Engram, Glia, Kinesis, Plugin, and the drawing from another Synapse.
  Device Signals are wired in as before.
- **In Synapse off:** the setting stays as it is on its node, and it applies to the drawing.
- **In Synapse on:** the Synapse gets control of the setting. It starts from the node's value, Signals and formulas change it from
  there, and what the Synapse says overrides the node.
- **An effect works without In Synapse,** on Glia and on Kinesis. Its value turns it off: 0 is no effect. There is no other switch.
- **Every effect on a new Glia or Kinesis starts at no effect:** Opacity at 100%, Blend mode at Normal, the others at 0.
- **Leave the same way** has no number, so it is a plain on/off setting on the Kinesis.
- **A number changed in the Synapse counts in that Synapse only.** The Glia or Kinesis keeps its own.
- **In a chain of Synapses the Glia nearest the NeuroNode counts,** for the gradient and the shadow, **and so does the Kinesis nearest
  it, for its effects.** An effect it does not have goes through from the one before it. Position, Rotation and Scale add up along the
  chain as before.
- **A setting that is In Synapse on the later Synapse is that Synapse's, also at 0.** Only with the switch off and the value at no
  effect does the earlier one go through.
- **An effect's other values are never grey,** and their switches do not wait for the main one's.
- **Glow colour is "same as Engram"** until the user picks one, with a button to go back. It follows the Engram's colour as drawn, so
  also one a Synapse changes.
- **Fit / Pixels** stays one setting for a Kinesis and its rows.
- **Every group on a new Glia starts folded.**

**Decided, for the gradient**

- **One In Synapse switch for the whole gradient.** On, all of it goes into the Synapse as an exact match of the Glia's: each stop's
  colour and place, the type, the angle and the amount. All of it can be changed there, by hand, with Signals or with formulas.
- **A driven stop that passes another:** the gradient is drawn in the order of their places.
- **What is not changed in the Synapse follows the Glia.** What is changed there stays.
- **An outline that is "same as fill" gets the gradient.** One with its own colour keeps it.
- **Words are drawn in the gradient too.**
- Gradients on Engrams made before are not kept.

**Suggested by Alan's Claude, not yet confirmed by Alan**

- Leave the same way starts off.
- When Fit / Pixels is switched, a number changed in a Synapse is converted too, so nothing jumps.
- The Synapse shows the same gradient bar as the Glia, folded into one group.
- Each stop has a name of its own in formulas, and adding or removing one never renames the others.
- The start and end stay at 0% and 100% in the Synapse too. Their colours can be driven.

**Ours, which Alan is fine with:** how the angle, Radial, the amount and the stops work, listed in the answers file.

**How the rule is built** (*2026-12-27, Refactor slice 17a, Krondor approving the plan and five picks; our picks, for Alan to change*)

- **A new Kinesis** has Typewriter, Fade in, Slide in, Wave, Shake and Scroll long at 0. **A new Glia** has Opacity at 100% and Shadow alpha
  at 0. Wave speed (1), Slide from (Left) and the shadow's offsets (2, 2) and colour (black) keep their values, so an effect shows as
  soon as its main value is raised. A new Glia has nothing switched on.
- **A value changed on a Synapse's row** is written as the row's formula, a plain number, colour or side. The row keeps its box and
  says "only here", with a × that puts the node's value back. It stays when the node's value changes, also if the two are alike.
- **A Signal dropped on a row with only such a value takes over,** and so does the Vizlet's width or height. Taken off
  again, the row has the node's value. Any other typed formula stays, as before. This is for the rows of a Kinesis and a Glia;
  an Engram's rows have no box and work as they did.
- **In a chain, an effect's second values go with its main one:** Wave speed with Wave, Slide from with Slide in, and the shadow's
  offsets and colour with its alpha. Only the main one's In Synapse switch makes the effect the later Synapse's at 0.
- **Leave same way** counts in a chain if either Kinesis has it on. It is off on a new one, and has no In Synapse switch.
- **Opacity still multiplies** down a chain (D70).
- **When an effect plays again:** Typewriter, Fade in and Slide in do when their value goes to 0 or from it, as they did when switched.
- **Fit / Pixels** converts a plain number on a row, as it did a typed one.
- **The database** (`0022__effects_by_value`) gets a column for Leave same way, off on every Kinesis there is. Nothing else is
  converted, so an effect that was switched off may show on a Vizlet made before.

**How the gradient on the Glia is built** (*2026-12-27, Refactor slice 17b, Krondor approving the plan and six picks; our picks, for Alan to
change*)

- **GRADIENT** comes after DROP SHADOW: Amount, the bar, Type (Linear or Radial) and Angle (−360 to 360). Its one In
  Synapse switch came with 17c, below.
- **A new Glia, and one made before,** has the mockup's red, amber (30%), green (65%) and blue, Linear at 0°, with Amount 0.
- **The bar:** a click adds a stop in the nearest one's colour. A stop between the ends is dragged from 1% to 99%, also past another, and
  let go more than 40 px under the bar it is gone. A click on any stop opens the colour picker, with its alpha. The start and the end
  cannot be moved or removed.
- **It lies over each Engram by itself,** and over each copy. The fill and an outline that is "same as fill" are each measured by
  themselves, as the Engram's gradient was. It turns with its shape. *Since slice 17d* it can lie over the whole Vizlet instead, and
  then stays where it is ([D103](#d103-a-gradient-can-lie-over-the-whole-vizlet)); this rule and the next two are for Shape.
- **Linear** goes over the box of what is drawn, whose farthest corners are the start and the end at a slant. **Radial** goes from the
  box's centre to its farther side; past that is the end's colour. Angle does nothing on Radial and is not grey.
- **Words** have one gradient over the whole block. A letter keeps its colour as it waves, types in or goes by. An emoji with colours
  of its own keeps them.
- **Amount** mixes the gradient into the drawing's own colour, also one a Synapse gives. Fill alpha and Outline alpha go on top. The
  shadow keeps its one colour.
- **In a chain** the gradient goes as the shadow does: the one nearest the NeuroNode, and the earlier one's while its Amount is 0.
- **The database** (`0023__glia_gradient`): an Engram that had a gradient gets the colour of its first stop.

**How the gradient in the Synapse is built** (*2026-12-27, Refactor slice 17c, Krondor approving the plan and seven picks; our picks, for
Alan to change*)

- **The switch** is at the top of the Glia's GRADIENT. On, the Synapse has a group GRADIENT (*since slice 50b* inside the Glia's group), folded at the start, with the bar and a row for
  each part: Amount, Type, Angle, Start colour, a colour and a place for each stop between, and End colour. They work as every row does.
- **The names in formulas:** `GradientAmount`, `GradientType` (`Fire ? Radial : Linear`), `GradientAngle`, `GradientStartColour`,
  `GradientEndColour`, and for a stop its number, `GradientStop1Colour` and `GradientStop1Place`. The number stays when another
  stop is added, moved or removed; the bar says it on hover. A new stop gets the highest number plus one. A custom shape cannot have a
  value with one of these names.
- **On the Synapse's bar** a stop is dragged or its colour picked, which counts in that Synapse only. Stops are added and removed on the
  Glia. A part that a Signal or a formula drives is shown as on the Glia, not live, and cannot be changed on the bar.
- **A stop removed on the Glia** takes its rows off the Synapses, with their Signals and formulas.
- **Limits:** a driven amount is kept between 0 and 1, a driven place from 1% to 99%. An axis dropped on a place gives its own
  value, so `0.5 + Axis1 / 2` sweeps the whole bar.
- **A Signal let go on the folded title** opens the group and asks to be dropped on a row. The wires of folded rows end at the title.
- **The Multiplier box** takes the names too, so each copy can have a gradient of its own.
- **The database** (`0024__gradient_in_synapse`) numbers the stops there are in the order they were added. The switch is off on every
  Glia made before.

**Replaces:** an effect's In Synapse switch turns it on, and its second values wait for that switch (D69, D70); one value in two
places on a Kinesis's or Glia's row (D66); the shadow of the Glia nearest the Engram (D70) and the
effects of the Kinesis nearest it (D69) count; a glow takes the Engram's colour until Glow Colour's switch is on (D70); separate switches for a
gradient's amount and angle (the plan and the mockup).

## D89. Outer glow and inner glow: one side each, 0 to 100%, and the order of the Glia

*Alan, 2026-12-27, in [Questions-for-Alan-26c.md](decisions/Questions-for-Alan-26c.md). Slice 18d built the names, the
percentage and the order (below), and slice 18e, 2026-12-28, each glow's own side. [D92](#d92-every-engram-has-its-own-glows-and-words-have-both)
says what words get, and what is inside when Engrams overlap.*

**Decided**

- **"Glow" is called "Outer glow".**
- **The Amount of both glows is a true percentage, 0 to 100%.** 100% is as strong as 400% was, and the maximum. The user should know what
  the number means, and the two should act the same. Glows made before are not converted.
- **The outer glow lights only the outside of the shape,** and **the inner glow only the inside,** from its edge inwards, each with a fill
  or with only an outline.
- **Both on, with only an outline,** gives light on both sides, as Glow alone gave before.
- **With no fill and no outline** there is no glow.
- **The order on the Glia,** from the top: Opacity, Blend mode, Outer glow, Inner glow, Drop shadow, Blur, Gradient. More effects will
  probably follow, so the list stays easy to add to.

**Suggested by Alan's Claude, for Alan to change**

- With an outline, the outer glow starts at its outside edge and the inner glow at its inside edge. The outline keeps its colour and lies on
  top of both. With a fill and no outline both start at the shape's edge, and the inner glow lies over the fill.
- The fill's alpha changes neither: no outer glow shows through a see-through fill, and the inner glow is not weaker.
- A shape with no inside, such as a Line or an open Path, has the outer glow all around its stroke and no inner glow. Words have the outer
  glow around each letter, and the inner glow in it (Alan, D92).
- Inner glow starts at Size 8 on a new Glia. Both Amounts start at 0 (D88).
- In a formula or from a Signal 1 is 100%, and more stays at 100%.
- The names in formulas follow: `glia.OuterGlow`, and so `glia.OuterGlowColour` and `glia.OuterGlowSize`.
- Other effects come after Gradient, in the order they had: Edge fade, then tint, pulse and flicker (slice 19). A Synapse's rows of the Glia
  have the same order.

**How the names, the percentage and the order are built** (*2026-12-27, Refactor slice 18d, Krondor approving the plan and the picks; our
picks, for Alan to change*)

- **Opacity and Blend mode are one group,** OPACITY AND BLENDING, as before. **Edge fade is a group of its own,** EDGE FADE, with one line,
  Amount, as BLUR has. On a Synapse its row comes after the group GRADIENT.
- **100%** is what 400% was for each glow by itself. The inner glow was then still twice as strong at a shape's edge as the
  outer one. Since slice 18e it has the outer one's strength (Alan, 2026-12-28, D92).
- **One list,** `GLIA_GROUPS`, gives the order to the node, Selected Node, a Synapse's rows and the Synapse editor.
- **The database** (`0027__outer_glow`): a glow made before keeps its number, so it is four times as strong, and one above 100% is at 100%. Its In
  Synapse switches are off. A formula with an old name is an error in Problems.

**Replaces:** Glow on both sides of an outline, an inner glow that only colours the outline, Amounts up to 400%, the names `glia.Glow…`, inner
glow's Size 4, and the order of the groups with Edge fade beside Opacity (D70, the plan and the mockups).

## D90. A new Vizlet opens at the top right, with an outline

*Alan, 2026-12-27, in [Questions-for-Alan-26c.md](decisions/Questions-for-Alan-26c.md). Built 2026-12-28 in Refactor slice 26c.*

A new Vizlet is empty, opened over the graph and was easy to lose.

- **It opens at the top right of the main monitor,** 10 pixels down and 10 in from the right edge, wherever StarVizion's own window is.
  It is always the main monitor, so it never opens off the screen. One that was moved comes back where it was left.
- **It has an outline around its window's edge,** on for a new Vizlet, switched by a button on the Vizlet node next to "Open when
  StarVizion starts". OBS and the headset show it too, which Alan wants.
- *Suggested by Alan's Claude:* while a new Vizlet is still there, the next opens a little further down and to the left. It is clear of a
  taskbar. The outline is thin, inside the edge, on top of everything, saved with the Vizlet, and off for Vizlets there were before.

**How it is built** (*2026-12-28, Refactor slice 26c, Krondor approving the plan and the picks; **(ours)**, for Alan to change*)

- **The main monitor is asked for each time a Vizlet is made** (`main_screen.rs`), so a monitor or taskbar changed since the start counts.
  The 10 pixels are StarVizion's own units, as X and Y on the Vizlet node: 15 screen pixels at 150% scaling.
- **The next one is 30 down and 30 to the left** (`new_vizlet_place.rs`) for each place where a Vizlet that is on has its window. A
  place left free is used again, and when the next would leave the screen, or all are taken, it is the corner again.
- **The outline is two lines of one screen pixel,** a dark one at the edge and a light one inside it, so one of them shows over whatever is
  behind or under it.
- **A duplicate, and a Vizlet made from the Library,** have the original's place and outline, as its other window settings. *One made from a
  template opens where a new Vizlet does (Refactor slice 29, 2026-12-29, [D60](#d60-the-start-screen)). Windows here can differ in width since then, so a place counts as taken by its
  top right corner.*
- **On Windows** `GetMonitorInfoW` says where the taskbar is not. That is one `unsafe` call, in `main_screen.rs`, and `windows-sys` as a
  dependency on Windows only, in the version eframe already builds (Krondor, 2026-12-28; amends
  [D47](#d47-vizlet-windows-are-drawn-outside-eframe-on-starvizions-own-event-loop)). winit already makes the same call.
- **On Linux** (*Krondor, 2026-12-28*) the X server says it (`_NET_WORKAREA`): one area for all monitors together, so with several of them a panel can
  be missed. Without XWayland a window cannot place itself (D52), so there it opens where the system puts it.

**Replaces:** the place 200, 200 (Krondor, 2026-12-05).

## D91. A Grid's cells, and a polar Grid that fills the window

*Alan, 2026-12-28, in [Engram-Editor-Answers-2026-12-27.md](decisions/Engram-Editor-Answers-2026-12-27.md). Built the same day in Refactor slice 24.*

**Decided**

- **In a Pixels grid the user sets the number of columns and rows,** not the size of one cell. So the only difference from Fill is that the
  user also sets the grid's size.
- **A polar Fill grid stretches into ovals,** so its outer ring touches all four edges of the window. Fill stretches a square grid to the
  window too, so both kinds work the same way. In Fit a stick moves a dot to every edge, so full stick straight up, down, left or right lands
  on the outer ring.
- **For round rings** the user makes the window square or uses Pixels.

This is the one exception to "a circle is never stretched into an oval" by the window (Alan, 2026-12-04). It is only for a polar Grid set to
Fill; every other shape keeps its proportions.

**How it is built** (slice 24, 2026-12-28). The settings, their starting values, their limits and the drawing are the mockup's. The rest is
**(ours)**, approved by Krondor and for Alan to change:

- **Two settings picked from a list,** each with an In Synapse switch: `GridStyle` (Lines, Dots, Polar) and `GridSize` (Fill, Pixels).
- **What each tile starts with:** Grid, Dot grid and Polar grid fill the window, as they are backgrounds. Radar is 160 × 100 pixels, as in
  the mockup, so its rings are ovals: the user sets that size, the window does not stretch it.
- **A setting the Grid does not use is not shown:** those of its other styles, and Width and Height in Fill. It keeps its value. Its In
  Synapse switch goes off and its row in a Synapse goes, as in the mockup.
- **A Synapse that changes the style or the size** draws with the values stored for it. A row can only be for a setting the Grid uses as
  it is stored.
- **In Fill the lines and dots of the Border lie wholly inside the window,** so none is cut in half. The lines between them stay at exact
  parts of the window. In Pixels the Border is on the edge of the box, as an outline is.
- **Alone,** in the editor's preview, on a tile and on a card, a Fill grid is drawn as one of 120 × 120.
- **Where two lines cross** in a see-through colour, or two of the fainter lines, both are painted, so the crossing is a little brighter.
  Cutting every line there would take far too many pieces with subdivisions.
- **The names** `Border`, `CentreLines`, `GridStyle` and `GridSize` cannot be given to a custom shape's own value any more, as other shapes'
  on/off settings and lists cannot.

**Replaces:** the mockups' choice of cells by Count or Size.

## D92. Every Engram has its own glows, and words have both

*Alan, 2026-12-28, in [Glow-Answers-2026-12-28.md](decisions/Glow-Answers-2026-12-28.md). Built the same day in Refactor slice 18e, with the sides of
[D89](#d89-outer-glow-and-inner-glow-one-side-each-0-to-100-and-the-order-of-the-glia).*

**Decided**

- **Words have the inner glow too.** Each letter is a shape with a fill: the light starts at the letter's edge and fades in towards the
  middle of its strokes, on top of the letter's colour. On thin or small letters the light from both edges may meet in the middle.
- **The hole in a letter** such as "O" is outside, so it has the outer glow.
- **Every Engram has its own inside and its own glows,** outer and inner, with a fill or with only an outline. One Synapse does the same
  thing to every Engram in it (D72), so a Glia on it gives each of them both.
- **Overlapping does not change what is inside.** The layers stay as they are, in a Synapse and in a NeuroNode, and their order decides
  what covers what.

**The reading of Alan's Claude, for Alan to change**

- Each Engram is drawn together with its glows before the next one in front. So the outer glow of the one in front falls on the one
  behind it, and the one in front covers the glow of the one behind.

**Replaces:** one glow shared by the Engrams of a Synapse that lie on each other, and an inner glow only at the edges of the whole (D70).

**Decided with the plan of slice 18e** (*Alan, 2026-12-28: "yes to all" to nine picks, in the same file*)

- **Strength:** the inner glow gets the outer glow's, so the two act the same. The outer glow stays as it was.
- **In a chain** a Glia on a later Synapse gives each Engram in the drawing its own glows. Edge fade and Blur stay on the whole picture.
- **Each copy** has its own glows.
- **Shadows** stay under all the glows and drawings that share the effects.
- **A dashed or dotted outline** counts as a whole line: the light follows the shape's edge and not each dash.
- **Opacity and Fade in** dim the light as much as the drawing. Before, a strong glow hardly dimmed.
- **Fill alpha at exactly 0** is no fill, so without an outline there is no glow. The tooltip of Fill alpha says so.
- **With Edge fade or Blur** the outer light goes on under the softened edge, so there is no dark ring. The light itself neither fades nor blurs.
- **Shapes that are only a stroke** (Crosshair, Tick marks, Bracket corners) are as a Line: an outer glow only. The hole in a full Arc is outside.

**How it is built** (*2026-12-28, Refactor slice 18e*)

- **By the shape, not by its pixels.** `layer.rs` draws two more parts of a layer: `Part::Silhouette`, everything inside its edge and
  solid, which the outer light shines from, and `Part::Inside`, what lies inside its outline, which the inner light stays in. So how
  see-through a fill is changes neither.
- **For each Engram:** its outer light, its drawing, its inner light over the fill, then the next Engram in front.
- **Engrams whose light does not meet** are drawn in one go, if they are equally see-through. That is what keeps many small copies cheap; many
  that lie on each other cost the most. The numbers are in the hand-off note of slice 18e in the [refactor brief](build-plan/refactor.md).

## D93. `spin()` adds up over time

*Alan, 2026-12-28, passed on by Krondor. Built in Refactor slice 22c, 2026-12-29. Alan answered the three questions in
[Questions-for-Alan-22c.md](decisions/Questions-for-Alan-22c.md) on 2026-12-29: 1A 2A 3A ([Alan's words](decisions/Requests-2026-12-29.md)).*

**Asked for by Alan:** a way in StarCalc to keep turning while a stick is held. Alan is building a Vizlet with a tunnel of squares that shows
pitch, yaw and roll; while roll is held the tunnel should keep rolling, not lean to an angle and stop.

**Why it cannot be done well today:** Rotation can only follow the stick's position, and `time * Roll` jumps whenever the stick moves, because
time is a large number by then.

**Suggested by Alan's Claude, for Alan to change**

- **`spin(value, speed)`** adds up over time. `speed` is in degrees per second when `value` is 1: with `spin(Roll, 180)` full stick turns 180
  degrees a second, half stick 90, and a negative value turns the other way. At 0 it stops and stays at the angle it reached.
- It starts at 0 when the Vizlet opens, and goes by the real time between frames, so it is as fast at any frame rate.
- **It remembers its angle inside the function,** as `smooth()` and `rising()` do. Variables still remember nothing (D33). Each Engram and each
  copy has its own memory (D41, D73).
- It can run for hours without a visible jump.
- **For Synapses only,** in property rows and in the Multiplier box, also around `smooth()`: `Rotation = spin(smooth(Roll, Lag), 180)`.

**Decided by Alan, 2026-12-29**

- **The number keeps counting past 360,** and below 0 the other way, as a ship keeps rolling for as long as the stick is held. Who wants 0 to 360 writes
  `% 360`. How fast it rolls is `speed`.
- **`deadzone(value, size)` comes with it,** for a stick that does not rest at exactly 0: it gives 0 while the value is within `size` of 0, and grows from 0
  after that, without a step. `spin(deadzone(Roll, 0.05), 180)`. The question called it `deadband`; Alan is fine with either, and players know "dead zone" from
  their games. `spin()` itself takes the value as it is.
- **The angle goes back to 0 when the Synapse is changed,** as the other functions forget what they remembered. Alan is fine with either way.

**Decided by Krondor, 2026-12-29**

- **Full stick stays full with `deadzone()`.** It is there so that a drawing does not jump around from small input within the dead zone, and full input still
  moves it the whole distance. So past `size` the value is stretched, not only made smaller by `size`: `deadzone(1, 0.05)` is 1. It is meant for a value from
  −1 to 1.

**How it is built (ours)**

- `spin()` works in a Variable too, as `smooth()` does; Engrams that read the Variable turn together. `deadzone()` remembers nothing, so an Engram's formulas
  may use it.
- A second pass in the same frame counts as no time, or `spin()` would add that time up twice (`crates/starvizion/src/runtime.rs`).

**Fits** D33, which keeps memory in built-in functions.

## D94. Super Chats and memberships take turns, and Super Chats are in the chat history

*The second half of the title no longer holds: Super Chats left the chat history in Refactor slice 43b (2026-12-29). The title stays because other
docs link to it.*

*Krondor, 2026-12-28, deciding how YouTube is shown (D71 leaves it to Krondor). Built in Refactor slice 21.*

**Decided**

- **The history stays one block of text** in one look, `Author: message`. A new line types or fades in by itself while the older
  ones stay. A name in a colour of its own would need a text of several looks, which is not planned.
- **A line leaves the history when newer ones push it out,** not after a time. `Visible = YouTubeChatShowing` hides the whole box when
  chat goes quiet.
- **Super Chats that arrive together take turns:** each has its full Showing time and the others wait, counted by `superchat.waiting`.
  **Memberships do the same,** in a line of their own, with `membership.waiting`.
- **Super Chats are in the history too,** from when they arrive and without waiting for their turn: `NightOwl ($5.00): Fly safe!`, or only
  `NightOwl ($5.00)` for a Super Sticker. Memberships are not.
  *Changed by Krondor, 2026-12-29: Super Chats leave the history, for everyone and without a switch. Chat can fly by fast while Super Chats
  queue, and the two are usually shown apart, perhaps as two Vizlets. Built in Refactor slice 43b the same day.*
- **`superchat.colour` is the colour of the Super Chat's tier,** for a formula such as `Colour = YouTubeSuperchatColour`. The template "Super Chat on Top"
  uses it (Refactor slice 29, 2026-12-29).

**How it is built**

- **A kind's items are those of the one whose turn it is,** and stay the last one's once nobody waits. `age` starts and `count` rises
  when a turn begins, so an animation plays for each one.
- **`showing` has no gap between two turns,** as in the mockup. So a shape that fades in with it does not fade in again for the second one;
  words that change do arrive again.
- **Each Plugin node has a line of its own,** by its own Showing's seconds, also with that item's switch off. Whose turn it is is worked
  out from when each arrived (`crates/streaming/src/turns.rs`, which Twitch uses too); nothing about it is stored. **Known limit:** more seconds, set during a
  stream, can bring back one that already had its turn.
- The latest 1000 Super Chats and the latest 1000 memberships are kept.
- **The colours are ours,** close to YouTube's, which sends only the tier: blue, light blue, green, yellow, orange, magenta and red.
  Tiers above 7 are red too. Before the first Super Chat it is the blue of tier 1, so a drawing can be seen while it is made.
- `starvizion-provider-api` is not changed.

**Replaces:** that the next Super Chat or membership replaces the last at once (D53). That Super Chats are not in the history (D56) was replaced
too, until slice 43b brought it back.

## D95. A Signal on a row in degrees or pixels works without a formula

*Krondor, 2026-12-28: a wire from Yaw to Rotation seemed to do nothing, and nobody can know that it needs a formula, or which. The same for
the rows of sizes and angles. How it is solved is ours, for Alan and Krondor to change.*

**Why nothing happened:** the row got the formula `Yaw`, −1 to 1. Rotation is in degrees and Width in pixels, so a full axis changed them by 1.

**How it is built**

| Row | An axis | A button | Starts with |
|---|---|---|---|
| Rotation | `kinesis.Rotation + Yaw * 90` | `kinesis.Rotation + (Fire ? 90 : 0)` | 90° |
| Angles: Start angle, Angle, the gradient's Angle | `engram.StartAngle + Yaw * 90` | `engram.StartAngle + (Fire ? 90 : 0)` | 90° |
| Bend amount, Top offset | `engram.BendAmount + Yaw * 20` | `engram.BendAmount + (Fire ? 20 : 0)` | 20 px |
| Sizes: widths, heights, lengths, radii, thicknesses, gaps, Font size, Wrap width, an arc's Sweep, the Glia's sizes in pixels | `(Throttle + 1) / 2 * 100` | `Fire ? 200 : engram.Width` | an axis: the size on the node; a button: twice that; 10 at least |

- **A size goes from nothing to full,** so a throttle on a Bar's Width fills it as it is drawn, and a centred stick shows half. It never goes
  below 0.
- **Rotation, an angle, a bend and an offset go either way from the value on the node,** so a star keeps pointing up while the stick is centred,
  and an Engram turned on its Kinesis stays so (*Krondor, 2026-12-28, for Rotation*).
- **A box on the row sets the amount,** with "°" or "px", and is written into the formula, as the picked colour of a colour row is (D48). A
  formula typed by hand has no box, and emptying it brings the made one back. A node too narrow for the box leaves it out.
- **Rotation's round button turns the other way,** as on Position X and Y: `kinesis.Rotation - Yaw * 90`. Its icon is a round arrow in place of the name. Below 0 in
  the box of an angle, a bend or an offset does the same there. A size has no such button.
- **Only Signals get an amount.** The Vizlet's width or height, or a Variable that is a number, dropped on such a row is taken as degrees or
  pixels.
- An axis by itself on one of these rows, `Yaw`, still works but has no box. Emptying the formula gives the new one.
- The drawing follows the axis and turns back with it. To keep turning while a stick is held is `spin()`
  ([D93](#d93-spin-adds-up-over-time)).

**Not changed:** the points of a Line or a Path, the shadow's offset, Position in Pixels, the Kinesis's effects, and counts such as Sides still
get the Signal's own value. *Since slice 39a* a button switches these, and the sizes above, between two values: [D98](#d98-a-button-switches-a-row-between-a-released-and-a-pressed-value).

In code: `crates/starvizion/src/signal_reach.rs`. The database is not changed.

## D96. An Arrow has an Angle and points up, and the shape list is from A to Z

*Krondor, 2026-12-28.*

- **An Arrow points up at first.** It has an `Angle` for that, as the Cross has: 270 is up, and 0 points right as every angle does (D33). A
  Chevron, an Arrow with no shaft, has it too. A Signal can drive it.
- **An Arrow made before points up as well,** as a setting a shape gains loads with its starting value
  ([D57](#d57-a-text-has-a-box-the-window-or-its-wrapwidth-its-lines-aligned-and-wrapped-inside-it-a-setting-a-shape-gains-loads-with-its-default)).
  Set Angle to 0 to have it point right again. The database is not changed.
- **The Shape list on an Engram is sorted by name,** the familiar names among the shapes. The tiles of the Engram editor keep their groups, and the
  Library its order.

## D97. A node can be duplicated, and a Signal dropped on another takes its place

*Changed since (Krondor and Alan, 2026-12-30, [D109](#d109-no-neuronodes-drawings-go-straight-into-the-vizlet), Refactor slice 48):* there are no NeuroNodes. What the first Vizlet showed goes in front in the other Vizlet's own list, in the order it had, and no node is made for it.

*Krondor, 2026-12-28, for a stick with two dozen buttons: an Engram could not be duplicated, so each had to be set up again. How it works is
**(ours)**, for Alan and Krondor to change, but for the two points marked as Krondor's. Built in Refactor slice 38.*

**Duplicate** is for an Engram, a Synapse, a Kinesis, a Glia and a plugin's node: Ctrl+D, a right-click on the node, or the button in Selected Node.

- **The copy is its own** ([D44](#d44-nothing-is-shared-live-between-vizlets)): the same settings, formulas, In Synapse switches, size and folds, with a numbered name.
- **What goes into the original goes into the copy.** Nodes duplicated together are wired to one another as their originals are.
- **A copied Synapse draws at once:** its drawing goes where the original's goes, just in front of it. A copied Engram, Kinesis, Glia or plugin's node
  by itself is plugged in nowhere.
- **It draws 20 pixels to the right and down** (*Krondor*), so that both can be seen, or the other way at the edge of the Vizlet. That is set on its Position rows, for this
  Synapse only ([D88](#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)), as the Kinesis is shared. A row that a Signal or a formula drives is left alone. With neither row to
  set, the copy lies on the original, and a line says so.
- **Not** for a device, as a second node of one comes from Input sources; for a NeuroNode, which is only a name, and whose copy would draw everything
  twice; or for the Vizlet node.

**A Signal dropped on the name of one on a row takes its place,** and the formula, the picked colour and the amount stay. The new name comes into the
formulas.

- **On every row of that Synapse the old Signal is on** (*Krondor*), so one drop makes a copied button the next one.
- Beside the name, the Signal is added to the row, as before.
- Only for a Signal of the same type: an axis dropped on a button's name is added. If one of the rows has the new Signal already, nothing is changed
  and a line says so.

The database is not changed.

**Copy to another Vizlet** (*Alan, 2026-12-30: 5A; built the same day, Refactor slice 42b*): what comes along is the nodes that were selected, with their settings and the wires between them, and **the device Signals that
were wired into them. The device's node is added to the other Vizlet if it is not there,** so the copy works with the stick at once. An Engram, a Kinesis, a Glia or a plugin that was not selected stays behind. A
copied Cortex keeps its own rule, that it takes only what is inside it ([D75](#d75-cortexes-folding-part-of-a-graph-away)).

**How copying nodes is built** (*2026-12-30, Refactor slice 42b. Krondor approved the sources and these seven; all of it is **(ours)**, for Alan and Krondor to change*)

- **What the first Vizlet showed, the other shows too.** A NeuroNode is not copied, so the drawings go into the front NeuroNode of the other Vizlet, in front of what is there and in the order they had. If it has none, one is made with
  the name of the original's and plugged into the Vizlet. An Engram that went straight into a NeuroNode is treated the same way.
- **In the same Vizlet** the drawing goes just in front of the original's and 20 pixels over, as with Duplicate. What was not selected stays behind there too; Ctrl+D is what keeps those wires.
- **What stays behind is named** in a line above the graph, a plugin whose trigger was on a row included.
- **Copy in the menu of a selected node** takes all that are selected, and of another node only that one.
- **A Cortex and nodes selected together are refused,** as the two have different rules for Signals.
- **On the graph** the copies are laid out as they were, with their top left corner at the click, or in the middle of the view for Ctrl+V, and are selected. A device that is added goes left of them, and a NeuroNode right of them.
- **A Signal that is still to match** ([D65](#d65-another-device-a-missing-device-an-unplugged-device)) brings a node of its device along, also when the Vizlet has one, as only there can it be matched. Pasted again, it uses that one.

In more detail, chosen while building:

- A Synapse whose drawing went through another one that was not copied goes into the NeuroNode itself. An Engram that only went into such a Synapse is plugged in nowhere, and so is what the first Vizlet did not show.
- A NeuroNode that is switched off is passed over, as nothing in it would show.
- Of two alike sticks without a serial, only the node on the same port is used; otherwise one is added.
- A device selected along that feeds none of the other nodes is not copied, and a line says so.
- The copy is kept in StarVizion as it was when it was copied, until StarVizion closes. The system's clipboard gets only the text `StarVizion nodes: ` and their names.

*Since 2026-12-29 (Refactor slice 34c):* a Cortex can be duplicated too, with the devices in it, and a Signal can be dropped on a grey name that nothing feeds
([D75](#d75-cortexes-folding-part-of-a-graph-away)).

## D98. A button switches a row between a Released and a Pressed value

*Krondor, 2026-12-28: nobody could find how to have something dim at rest and bright while a button is pressed. How it works is **(ours)**, for Alan and Krondor to
change, but for the point marked as Krondor's. Built in Refactor slice 39a.*

**Why:** a button gave a number row 0 or 1, whatever its node said. "35%, and 100% while pressed" took a typed formula.

A row of a number, a colour or an option that a button drives has two boxes, **Released** and **Pressed**. Both are in the row's formula and nowhere else, so
the database is not changed.

- **Released follows the node** until another value is set: `Fire ? 1 : glia.OuterGlow`, then `Fire ? 1 : 0.2`. A × goes back to following. A value set for this
  Synapse only ([D88](#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)) becomes Released when a button is dropped on it. An option is always
  written out: `Fire ? Dashed : Solid`.
- **A percentage or an alpha that is full on its node starts at 35% released** and 100% pressed (*Krondor*), as nothing would show otherwise.
- **Pressed starts at something that shows,** kept to what the row's box takes:

| Row | Pressed starts at |
|---|---|
| A percentage or an alpha | 100% |
| Position | half-way to the edge in Fit; 50 px in Pixels |
| Scale | 1.3 |
| Pivot | 1, the edge of the drawing |
| Fade in, Slide in | twice the node's value, or 1 s if that is 0 |
| Sizes | twice the node's value, 10 at least, as in [D95](#d95-a-signal-on-a-row-in-degrees-or-pixels-works-without-a-formula) |
| Any other number | twice the node's value, or 10 if that is 0 |
| A colour | red |
| An option | the first other one |

  Where that is what the node has already, it is half the node's value.
- **The round button of Position X and Y swaps the two** while a button drives the row.
- **Switching a position between Fit and Pixels** takes both values along, as it does a typed number (D69).
- **× on the button gives both values to the next button** on the row. Another button dropped in its place
  ([D97](#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place)) has them too.
- **A formula of this form typed by hand shows in the boxes.** So does what a button got before, `(Fire ? 1 : 0)`: Released 0, Pressed 1. It stays as it is
  until a box is changed.
- **The words replace Off = and On =** of Alan's mockup ([D66](#d66-the-in-synapse-switch-and-the-synapse-properties-box)), so that one pair of words is used everywhere.

**Not changed:** axes; on/off rows, which are on while pressed; words; and Rotation, angles, bends and offsets, whose one box says how far the button goes from the node's value
(D95).

In code: `crates/starvizion/src/button_values.rs`.

## D99. When pressed: one button, and what the drawing does

*Krondor, 2026-12-28: an outline that fills in when a button is pressed worked, but nobody found it without a manual. Krondor approved the plan with its four picks (marked). The
rest is **(ours)**, for Alan and Krondor to change. Built in Refactor slice 39b.*

**Why:** the user had to know to switch on In Synapse for Fill on the Engram, and then to drop the button on the row that came. Each further effect took the same again,
with a wire of its own.

**WHEN PRESSED** is a group at the top of Synapse properties, there while an Engram reaches the Synapse. One button goes on it, and six buttons say what happens:

| Effect | Row | Released, then Pressed |
|---|---|---|
| Fill in | Fill | an outline, then filled |
| Change colour | Colour | the Engram's, then red until another is picked |
| Light up | Outer glow | the Glia's, then 100% |
| Brighten | Opacity | 35%, then 100% |
| Grow | Scale X and Y | the Kinesis's, then 1.3 times that |
| Appear | Visible | hidden, then shown |

- **An effect is only formulas** ([D98](#d98-a-button-switches-a-row-between-a-released-and-a-pressed-value)) that read the button by its name, so there is one wire. Which effects are
  on is read back from the formulas. The button is on a row called `WhenPressed`, which no formula can read. The database is not changed.
- **A click turns an effect on, another takes it off,** and its rows are as before. The In Synapse switches stay on, and so does a Glia or a Kinesis it added.
  × on the button takes all of it off.
- **Switches:** if no Engram on the Synapse has the switch on, it goes on for all the effect shows on. If one has, that choice of the user's stays.
- **Fill in keeps an outline on in this Synapse only** where the Engram has none (*Krondor*;
  [D88](#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)). Its formula is `Fire ? true : true`, and not `true`, which could be the user's own and would be
  taken off with the effect.
- **A button let go anywhere on the Synapse** but on a row or a socket goes on WHEN PRESSED and opens it. With no effect on yet, Fill in goes on at once, or Light up for a shape
  with no inside (*Krondor*).
- **What the user has on a row is never written over:** the effect's button is grey and says why. Fill in is grey on a Line and other shapes with no inside. A Signal
  dropped on a row an effect fills is refused.
- **An axis is refused,** with the rows that take one. A second button dropped on the first one's name takes its place, with the effects
  ([D97](#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place)). Dropped anywhere else on the Synapse it was refused; *since slice 40a* it makes a second
  copy ([D100](#d100-one-look-for-many-buttons)).
- **Two pictures,** Released and Pressed, are in one scale, with every other Signal at rest. They are worked out again only when something in the library changes, and not
  while the group is folded or the node is collapsed or out of view.
- **"Filled only" hides the group** while it has no button.

**Measured** in a release build on Krondor's Linux computer, 24 Synapses in view: 3.3 ms to work out all the pictures after a change, 3.7 ms at worst, and about 25 ms to draw 48 of them with glows,
on the thread that draws off screen. An idle graph does neither.

In code: `crates/starvizion/src/when_pressed.rs`, `crates/starvizion/src/graph_editor/when_pressed_box.rs`.

## D100. One look for many buttons

*Krondor, 2026-12-28: a stick has two dozen buttons that look and behave the same, and all of it had to be made again for each. Krondor approved the plan with its five picks
(marked). The rest is **(ours)**, for Alan and Krondor to change. Built in Refactor slice 40a: part 1, and part 2, which is Arrange and one wire for a folded group.*

**All the buttons of a stick are dragged onto a Synapse at once,** by the piece at the right of BUTTONS on its node, or of one group of eight. The Synapse then draws its Engram once
for each button. The look is set once, in WHEN PRESSED ([D99](#d99-when-pressed-one-button-and-what-the-drawing-does)), and each copy follows its own button.

**StarVizion writes the Multiplier box** ([D73](#d73-copies-and-the-multiplier)), which stays open to typing:

```
Capsule * 24
  Pressed = pick(copy, Button1, Button2, ...)
  Around = (copy - 1) / copies
  OffsetX = 120 * sin(Around * 2 * pi)
  OffsetY = -120 * cos(Around * 2 * pi)
  Rotation = kinesis.Rotation + Around * 360 - 90
```

- **`pick(which, first, second, ...)`** gives the value at that place, from 1, in any formula. The values are of one type: numbers, on/off, colours or text. A place that is not there
  is an error while it runs.
- **`Pressed` is the button of the copy being drawn.** The effects read it as they read the button's name while there is one: `OuterGlow = Pressed ? 1 : glia.OuterGlow`. It is the only
  line of the box that a property row can read. It is a reserved word, so a Signal of that name becomes `Pressed_2`. An Engram that is not copied has no `Pressed`, and keeps its
  own values on those rows.
- **Only the top Engram plugged straight in is copied** (*Krondor*). Others are drawn once. *Since slice 44b* it is the top one that is drawn: an Audio is
  never copied for a button ([D105](#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy)).
- **A second button dropped on the Synapse makes a second copy** (*Krondor*), one by one or a group at a time; one that is on it already is left out. × on a button takes its
  copy along. × on the last one takes the effects and all that StarVizion wrote in the box.
- **The first ring just fits the window.** The first copy is at the top, and the others follow clockwise.
- **The copies turn with the ring** (*Krondor*), by their long side, unless the Engram is as wide as it is tall. A Kinesis is added if there is none, and its Rotation is
  switched on In Synapse. If the user has something on Rotation, it is left alone and the copies stay upright.
- **A line the user typed is never written over.** Which lines are StarVizion's is read back from the text, so the database is not changed. The count and the list of
  `Pressed` follow the buttons.
- **Refused, with the reason:** more than 100 buttons; an Engram with copies of its own in the box; a box switched off with lines in it; a Synapse whose drawing comes
  only from another Synapse; buttons let go anywhere but on a Synapse.
- **A device that is missing** has no such piece. Its buttons that are plugged in count as off.
- **The two pictures show one copy,** without the ring, as they are about the look.

**Arrange** (*part 2, 2026-12-28; Krondor approved the plan and the four picks marked*) is under the effects in WHEN PRESSED, once there is a copy for each button:

- **Ring, Row, Column and Grid,** the one in use lit, with number boxes: the radius; the spacing; or the columns and the spacing across and down. All in pixels.
- **It is read back from `OffsetX` and `OffsetY`,** so nothing else is kept. A row is `OffsetX = 40 * (copy - (copies + 1) / 2)`. A grid counts from `copy`, as the count stays plain (`* 23`):

```
  OffsetX = 40 * ((copy - 1) % 6 - 2.5)
  OffsetY = 30 * (floor((copy - 1) / 6) - (ceiling(copies / 6) - 1) / 2)
```

- **Another arrangement starts so that the copies fit the window** (*Krondor*), a little apart if there is room. The numbers of the one before are not remembered; Undo brings them back.
- **"Turn with the ring"** is a switch, for a ring only. In a row, a column or a grid the copies are upright, and a ring picked again turns as the first one does.
- **What the user typed stays** (*Krondor*). An `OffsetX` or `OffsetY` of the user's makes Arrange grey, with the reason, and so does a box that is switched off. A `Rotation` of the user's, in the box or
  on the row, makes only the switch grey. Other lines, such as `Width = 60 + copy`, stay and are in the way of nothing.

**One wire for buttons that are folded away** (*Krondor*), on a device's node: they all start at the line of their group, or of BUTTONS, and wires that lie on each other are drawn once. This changes
[D64](#d64-a-device-is-one-node) for buttons: their rows fold away also with a wire, a single one too (*Krondor*). Axes, "In use only" and a missing device stay as they were. *Alan agrees, 2026-12-30 (6A).*
**A right-click on that wire** takes off every button it stands for, in one Undo (*Krondor*).

**Measured** in a release build on Krondor's Linux computer, 24 round copies, all lit with an outer glow: 0.1 ms to work out a press, and 0.6 to 1.8 ms to draw them, 4.9 ms at worst, in windows of
300 and 1000 pixels, also with all of them on each other. The test that prints it is `twenty_four_lit_copies`.

**Not there:** places are in pixels, so the copies do not follow a window whose size is changed. The last line of a grid starts at the left. [D101](#d101-each-button-its-own-place-and-engram) settles both: places can be in Fit, and the last line is picked and moved.

In code: `crates/starvizion/src/many_buttons.rs`, `arrangement.rs`, `when_pressed.rs`, `graph_editor/when_pressed_box.rs` and `graph_editor/arrange_box.rs`; `graph_editor/device_node.rs` and
`graph_editor/wires.rs` for the wire; `pick` and `Pressed` in `crates/starcalc`.

## D101. Each button its own place and Engram

*Krondor, 2026-12-28: users want to put each button wherever they want on the Vizlet, and may show some as a capsule, some as a triangle or anything else. Krondor approved the plan with its four
picks (marked), and on the same day that of part 2 with its three. The rest is **(ours)**, for Alan and Krondor to change. Built in Refactor slice 40b: part 1, the list, and part 2, dragging them in a picture.*

**BUTTONS is a tab in a Synapse's editor,** beside STARCALC and ALL FORMULAS, while the Synapse draws a copy for each button ([D100](#d100-one-look-for-many-buttons)). It has a line for each:
its lamp, its name, its Engram, X, Y and its angle.

- **The Engram is picked from those plugged straight into the Synapse.** Every Engram with a button is copied, once for each of its buttons. One without a button is still drawn once.
- **Lines are picked** with a click, Ctrl, Shift or All. What is changed on a picked line is changed on all of them.
- **Arrange is for the picked ones** and touches no other. Some are arranged around the middle of where they are, in about half the window; all of them around the middle of the window.
- **Fit or Pixels is one switch for all the buttons** (*Krondor*), as on Position X and Y. It starts in Pixels. In Fit the buttons go along when the window is resized.
- **A button is turned by itself, but not sized** (*Krondor*). A size for each would take the place of what Grow does, and a duplicated Engram gives another size. An angle adds a Kinesis if
  there is none and switches its Rotation on In Synapse, as the ring does.
- **The effects of WHEN PRESSED are the same for every Engram** (*Krondor*). The In Synapse switches, or a line typed in one Engram's block, can make one differ. An Engram that gets its first button
  has switched on what the effects need; after that its switches are the user's.

**All of it is in the Multiplier box,** so the database is not changed. Each Engram has a block, and each copy a value in a list:

```
Capsule * 2
  Pressed = pick(copy, Button1, Button4)
  OffsetX = pick(copy, 0, -120)
  OffsetY = pick(copy, -120, 0)
  Rotation = kinesis.Rotation + pick(copy, -90, 180)

Triangle * 2
  Pressed = pick(copy, Button2, Button3)
  OffsetX = pick(copy, 120, 0)
  OffsetY = pick(copy, 0, 120)
```

In Fit the lists are parts of half the Synapse: `OffsetX = SynapseWidth / 2 * pick(copy, 0, -0.8)`. Those made before Refactor slice 47 (2026-12-30) say `VizletWidth`, which is still read ([D108](#d108-a-synapse-has-a-drawing-size-of-its-own)). Pixels are rounded to 0.01, and Fit to 0.0001.

- **The first change turns the arrangement into places.** A ring becomes a list with every copy where it was, so nothing else moves. After that Arrange on the node is grey and points to the tab.
  Arrange for all of them, while they have one Engram and are in Pixels, writes the formulas of D100 again.
- **A button added later** gets the top Engram and a free place near the middle. One taken off moves no other.
- **An Engram that is unplugged** keeps its block, which the box reports as a mistake (D73). The tab says "(taken out)", and its buttons can be given another Engram.
- **A line the user typed is never written over.** An `OffsetX`, `OffsetY` or `Rotation` of the user's shows as "in the box" with the reason. An Engram whose block has lines of the user's keeps
  at least one button: the move of its last one is refused.

**Place buttons** (*part 2, 2026-12-28*) is a third view of PREVIEW in that editor, while the Synapse draws a copy for each button. It is the whole Vizlet, with all but this Synapse's drawing dimmed
behind it, and the buttons on top.

- **A button is dragged to its place,** by whole pixels, in Fit too. A picked one takes all the picked ones along; one that is not picked is picked and goes alone. A click picks as in BUTTONS, and what is
  picked is the same in both. One drag is one Undo.
- **The middle of a button stops at the edge of the Synapse** (*Krondor; the window's until Refactor slice 47*), so none gets lost; with several, all stop as the first gets there. X and Y in BUTTONS go further.
- **Each has a thin box around it,** also while it is hidden, as Appear leaves it when released, so it can still be dragged. The box of a picked one is thick.
- **The button pressed on the device, or held in TRY IT,** has a second box around it, with its name.
- **A handle turns the one picked,** when it is the only one, by whole degrees, and with Shift in steps of 15°. With several picked there is none: the Angle box in BUTTONS sets one angle for all.
- **It has the Vizlet's own size** (*Krondor*), so W and H are grey there: the places are kept. *Since slice 49 every view has the Vizlet's own size, and W and H are the Synapse's, [D110](#d110-what-a-first-time-user-sees-has-to-work-as-it-looks).*
- **If a Synapse after this one moves or changes the drawing,** the buttons show where this Synapse puts them (*Krondor*), as In the Vizlet window does, and a line says so.
- **What the user typed** is not dragged over: such a button stays, and says why on hover.
- **The rest of the Vizlet runs only in this view,** apart from the Vizlet's window, and not while nothing changes.

In code: `crates/starvizion/src/button_blocks.rs` reads and writes the blocks, `each_button.rs` changes them, `graph_editor/buttons_tab.rs` is the tab; `show_on` in `when_pressed.rs`. Place buttons is
`graph_editor/place_buttons.rs`, in the preview of `graph_editor/synapse_preview.rs`.

## D102. The Synapse node: one drop zone, and Copies that fold

*Alan, 2026-12-29, in [Requests-2026-12-29.md](decisions/Requests-2026-12-29.md), with a picture; Krondor agrees. Built 2026-12-29, Refactor slice 41. Alan is fine with it as planned, also with Copies switching on by itself and staying folded when a whole stick's buttons are dropped (2026-12-30).*

**Decided, for attaching**

- **One drop zone, "drop here to attach",** at the end of the Synapse's list takes the place of the empty rows "drop an Engram here", "drop a Kinesis here", "drop a Glia here" and "drop a Plugin here".
- **It takes an Engram, a Synapse's drawing, a Kinesis, a Glia or a plugin,** which joins the list above it as a row of its own. The drop zone stays for the next one.
- **Every rule stays:** one Kinesis and one Glia for a Synapse, and what an attached row does.
- *Alan's Claude's reading:* Signals still go on the property rows (*an axis on the drop zone too, since [D112](#d112-an-axis-on-the-drop-zone-gets-a-receptor)*), and a second Kinesis or Glia asks what it asks today (D69, D70).

**Decided, for Copies:** it folds and opens as the other sections of the node do.

**Suggested by Alan's Claude, for Alan to change**

- The Copies line is the header, with the fold arrow, and its switch stays on it.
- Folding hides the box only: the copies are still drawn, and the text is kept.
- Folded, the header still says what the box gives, such as "10 Tunnel", and has a clear mark if a line has a mistake.
- Switching Copies on opens it. After that StarVizion remembers whether it is open, saved with the Vizlet.

**Ours, for Alan and Krondor to change**

- The list keeps its order: Engrams and drawings, the Kinesis, the Glia, the plugins. The order of the Engrams is still what is in front.
- Several plugins can still be attached, but not two nodes of one plugin (D83).
- When buttons dropped on a Synapse switch Copies on ([D100](#d100-one-look-for-many-buttons)), it stays folded, as the user did not ask for the box.

**How it is built** (*2026-12-29, Refactor slice 41; Krondor approved the plan with the picks marked. The rest is ours, for Alan and Krondor to change*)

- **The drop zone** is dashed in a blue of its own, taller than a row, and has no hole, as it takes pieces of five shapes. All of it takes a piece, a plugin's icon or a wire, and it lights up while something it takes is held over it.
- **A button let go on it goes onto WHEN PRESSED,** as it does beside the rows (*Krondor*, D99). An axis or any other value is refused, saying that it goes onto the row it should drive. *Since 2026-12-31 an axis gets a row of its own there, [D112](#d112-an-axis-on-the-drop-zone-gets-a-receptor).*
- **A card from the Library is not attached** (*Krondor*). Let go there it becomes a node on the graph, as anywhere on the graph.
- **A second plugin node, a second Kinesis or a second Glia** meets the same rules on the drop zone as on a notch.
- **Copies while it is off** is only its title, without an arrow, and says "off, the box is kept" if there is text in the box (*Krondor*). Its switch on the node always opens it.
- **Selected Node** has Copies as before, without a fold, and its switch leaves the node's fold alone (*Krondor*).
- **Folded,** the title says "10 Tunnel", or ⚠ and the first mistake, cut short to fit, in full when pointed at.
- The fold is one more folded section of the node, `copies`, so the database needs no upgrade. A build older than this one does not know the word, and cannot read a Synapse whose Copies is folded.

**Replaces:** a socket for each kind (D48, D69, D70, D71, D83), and the box that always shows while Copies is on (D73).

## D103. A gradient can lie over the whole Vizlet

*Alan, 2026-12-29, in [Requests-2026-12-29.md](decisions/Requests-2026-12-29.md). Built 2026-12-29, Refactor slice 17d. Alan is fine with it as planned: with Vizlet the gradient does not turn with the shape, and all copies share the one gradient (2026-12-30).*

**Asked for by Alan:** a bar that grows up or down from the centre of the Vizlet with a stick, and uncovers colours that stay in place: green in the centre, yellow further out, red at both ends.

**Suggested by Alan's Claude, for Alan to change:** one more setting in the Glia's GRADIENT, **Stretch over**, as two buttons:

- **Shape,** as it works now (D88), and the default.
- **Vizlet:** the gradient covers the whole Vizlet and stays there. The shape shows the part it is on top of, wherever it moves and however big it is.

It works the same with the gradient's In Synapse switch on or off.

**Ours, for Alan and Krondor to change**

- With Vizlet, the gradient does not turn, scale, slide or wave with the shape. Copies, and the letters of words, show the colour of the place they are at.
- Linear goes over the box of the Vizlet, and Radial from its centre to its farther side, as both do over a shape.
- In the Synapse it is a row as Type is, `GradientOver` in formulas (`Fire ? Vizlet : Shape`). In a chain it goes with the gradient it belongs to.

**How it is built** (*2026-12-29, Refactor slice 17d; Krondor approved the plan and the first five, our picks, for Alan to change*)

- **Its place** is after Angle: Amount, the bar, Type, Angle, Stretch over. The Synapse's rows have the same order.
- **Past the window's edge,** where a copy or a drawing that slides in may be, a drawing has the colour the gradient ends in on that side.
- **A later Synapse's Kinesis** moves the drawing and not the gradient, which stays on the Vizlet.
- **While it slides, shakes or waves** a drawing changes colour as it crosses the gradient.
- **The Vizlet's size** is the window's own. In the Synapse editor's preview it is the size set there.
- **D88's rule** that a gradient turns with its shape, and that a letter keeps its colour as it moves, is for Shape only.
- **A copy** can still have its own `GradientOver` in the Multiplier box. Without one, all copies share the gradient over the Vizlet.
- A glow "as Engram" shines in the colour of the place. An emoji keeps its own colours and the shadow its one, as with Shape.
- **The database** (`0031__gradient_over`): Shape on every Glia made before.

**Before it was built** the bar could be made with formulas that work the colours out again as it grows. They are in [Questions-for-Alan-42.md](decisions/Questions-for-Alan-42.md). *Checked 2026-12-29 in a test that was not
kept:* at 13 places of the stick, every colour was within 2 of 255 of a fixed gradient's.

## D104. Triggers, sound, and a plugin that reacts to an event

*Krondor, 2026-12-29, in [Requests-2026-12-29.md](decisions/Requests-2026-12-29.md). Triggers are built in Refactor slices 43a and 43b, sound in 44a and 44b.*

**Decided**

- **A trigger is a concept, not an animation:** something happens on a stream, such as a follow, a sub, a raid or a Super Chat, and it starts what the user made. It works much as a button does.
- **Triggers do not wait for moving pictures.** The "dancing hamster" stands for any animation.
- **StarVizion should play sound.** It had no audio playback then.

**Probably, and final once Krondor has used it:** a trigger is on for the seconds set on the Plugin node, and triggers are built before the templates.

**Wanted for later:** a trigger that goes to a third-party plugin, which picks what is shown, perhaps with sound, by the amount given. Third-party plugins do not run yet (D8), and nothing goes from StarVizion to a plugin
in the contract so far. It is an open question in [plugin-development.md](plugin-development.md#open-questions).

**Ours, for Krondor and Alan to change**

- A trigger is the Showing an event has already (D53), with a piece that goes wherever a button goes. There is no new kind of value.
- The simple case needs no plugin: what is shown can depend on the Super Chat's tier in a Synapse, which slice 43b makes easy to set.
- Sound is a slice of its own, 44, after the triggers and in 0.5 (D84).

**Changes:** that a plugin's items are not wired onto rows (D83), for triggers, since slice 43a; and, since slices 44a and 44b, that sounds are out of scope for 0.5 (the plan, 2.6).

**How a trigger is built** (*2026-12-29, Refactor slice 43a. Krondor approved the sources, and that picking by a Super Chat's tier is a slice of its own, 43b; the rest is ours, for Krondor and Alan to change*)

- **Every Showing of a plugin's description is a trigger,** and has a piece at the right end of its row on the Plugin node: a small box with a button's nib, without a name, as the row has it. Nothing in it is
  YouTube's, so Twitch gets the same, and `starvizion-provider-api` is not changed. While its group is folded, its wires start at the group's line.
- **It goes wherever a button goes:** on a row with Released and Pressed (D98), on WHEN PRESSED (D99), and beside other buttons there, each with a copy of its own (D100). The plugin need not be plugged into the
  Synapse for it.
- **On WHEN PRESSED, Appear goes on first,** where a button gets Fill in or Light up: what an event starts is not there before it. *Confirmed by Krondor, 2026-12-29.*
- **Its name in formulas is the item's,** `YouTubeSuperchatShowing`. With the plugin plugged in as well, the piece and the item read by name are one, so what was typed before goes on working. Where the Synapse
  reads that item from another node of the plugin, the piece is `YouTubeSuperchatShowing_2`.
- **A wire keeps the item, not its place in the description.** The node has a list of its triggers, and a wire the place in that list, which never changes. A node gets a piece for an item that a newer plugin
  brings once its Vizlet is open. A plugin that is not installed keeps its wires, and its triggers are off.
- **The pictures of WHEN PRESSED** show it off and on, as a button up and pressed. Try it has the plugin's Try buttons as soon as one of its triggers is on the Synapse.

**Picking by a Super Chat's tier** (*2026-12-29, Refactor slice 43b. Krondor decided the first three, and approved the sources; the rest is ours, for Krondor and Alan to change*)

- **Seven small squares in the tiers' colours** under the Super Chat's Showing on the Plugin node, all on at first, each clicked on or off.
- **A Super Chat of a tier that is off still takes its turn** (D94): only the trigger stays off.
- **Its Showing is then off everywhere:** the piece, the value on its row and `YouTubeSuperchatShowing` typed in a formula, as those are one
  name. The author, the message, the amount, the tier, the colour, the count, the waiting and the age go on as for any other.
- **What can be picked is in the plugin's description,** as `Item::picks` in `starvizion-provider-api`: an id, a label and a colour for each, for a
  Showing only. It is an addition, and a plugin that has none needs no change. Twitch can use it for bits. How a plugin says which pick an
  event is stays inside StarVizion until D8.
- **The node keeps the picks that are off,** by their ids, so one that a newer plugin brings starts on. Every node made before has them all on.
- A tier YouTube did not give counts as the first square, and one above 7 as the last, as for `superchat.colour`.
- **By tier, not by amount:** the tier compares across currencies, and the amount as a number does not.

## D105. A sound is an Engram, and its file is StarVizion's own copy

*Changed since (Krondor and Alan, 2026-12-30, [D109](#d109-no-neuronodes-drawings-go-straight-into-the-vizlet), Refactor slice 48):* there are no NeuroNodes to hide. An Audio on a Synapse plays whether that Synapse is on the Vizlet's list or not.

*Krondor, 2026-12-29, on the plan for Refactor slice 44. Built in two parts: 44a (the Audio Engram, its file, Listen and what is said of a file that is gone) and 44b (a stream event plays it, mute, the overall volume). Both are built.*

**Decided by Krondor**

- **Audio is a shape of an Engram,** beside Bitmap. There is no node of its own, which D53 thought of. So a Vizlet can be silent and see-through until an event comes, then show its animation and play the sound with it.
- **A trigger plays it once** (44b). Only the events of YouTube, and of Twitch later, do; a controller's button "probably not".
- **WAV, MP3, Ogg Vorbis and FLAC.**
- **A file that is missing or damaged is said to the user,** and nothing empty is ever given to the player.
- **Chat read aloud is not part of this.** It gets a spec and slices of its own; the sound crate has to be ready for it.
- `rodio` plays the sounds and `rfd` opens the system's window to choose a file: two new dependencies.

**Where the files are** (*Krondor left this to us*): in a folder, `sounds`, next to the database, which has only the file's name.

- Some users will have many sounds. In the database they would make it, and each copy made before an upgrade, as large as all of them together.
- StarVizion copies the file chosen, so the user's own can be moved or deleted. It is what "Bitmap Asset Handling" in [vizlet-and-node-system.md](vizlet-and-node-system.md#bitmap-asset-handling) planned for pictures.
- The same file chosen twice is there once. Another file of the same name gets a number: `airhorn (2).mp3`. What Windows does not allow in a name becomes `_`.
- A copy no Engram uses any more stays until the next start, as Undo may still need it. *Since Refactor slice 37a (2026-12-29)* it is removed then, if nothing uses it: no Vizlet, nothing in the User Library, no copy of the database made before an upgrade and none that was set aside.
  If one of those cannot be read, no file is removed. A backup has its own copy and needs none here.
- Export takes the files along, as a backup does (*Refactor slice 36, 2026-12-30*, [D78](#d78-after-05-export-import-and-backups)).

**A file that is gone or damaged** (*Krondor asked for it; how is ours and was shown to them*)

- **The link stays.** The file may come back, and without the name nobody would know which it was. A missing device or plugin is treated the same way.
- It is said on the Engram's node, where Listen is greyed, and in Problems. The drawing beside it goes on as always.
- A file is decoded to its end when it is chosen, and one that cannot play is refused and not copied. It is read again each time a Vizlet with it is switched on or opened. That is also when a file put back is found.
- Only a file that was read to its end without trouble becomes a `Sound` in `crates/sound`, and only a `Sound` can be played. `rodio` leaves out what it cannot read without saying so. So a file that turns out much shorter than it claims is damaged; a small hole in the middle is not noticed, and is heard as a click.

**Ours, for Krondor and Alan to change**

- At most 10 MB for a file. The system's default output, with nothing to pick.
- Audio has a Volume, from 0 to 1, which is a setting like any other: it takes a formula and has an In Synapse switch. It has no look, no Visible and no sections. Where an Engram is shown alone, a loudspeaker stands for it.
- **One thread owns the output and mixes all that plays.** The output is opened for a sound and let go 5 seconds after the last one, so StarVizion costs nothing while it is silent. It is not closed between sounds that follow each other, and starts with 20 ms of silence: both keep it from popping, as found in the vocalization of our other projects.
- **Ready for chat read aloud:** `crates/sound` knows nothing of Engrams, and each sound it plays can be stopped and says when it is over. A voice can be a second source beside the effects, with a queue of its own.
- On Linux it plays through ALSA, which PipeWire and PulseAudio take over. Building then needs ALSA's headers.

**How an event plays it** (*2026-12-29, Refactor slice 44b. Krondor approved the sources, the first four with the plan of 44, and the next six, our picks, for Alan and Krondor to change*)

- **A trigger on WHEN PRESSED plays every Audio on that Synapse once,** as its turn begins (D94). A controller's button plays none, and with only those there the node says "stays silent".
- **One that still plays starts again** from its beginning, and different ones play at once.
- **It plays to its end,** also when the event's seconds are over. Switching the Vizlet off stops it.
- **Its Volume** is the one its Synapse gives it at that moment, times the overall volume.
- **Hidden layers:** an Audio plays if its Synapse goes to no NeuroNode, so a sound alone needs none. If every NeuroNode it goes to is hidden, or is not on the Vizlet, it is silent.
- **Mute** is 🔊 in the top bar. It covers Listen too, stops what plays, and is remembered after a restart. An event missed while muted is not played later.
- *Added 2026-12-31 (Krondor, Refactor slice 31d, [D113](#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)):* the sounds of a hidden Vizlet are not heard. They fade with its picture.
- **The overall volume** is in Settings, from 0 to 100%, and 100% at first. It counts from the next sound on. Both are in `settings.json`, not in the database.
- **Every Showing is such an event,** a chat line too. In a fast chat the sound keeps starting again.
- **Only WHEN PRESSED** plays sounds, not a trigger on a single row.
- **In a chain** a trigger also plays the Audios that come in from an earlier Synapse, as its effects reach those drawings too.

In more detail (*ours*):

- **An event is new when its group's count rises,** as Showing has no gap between two turns. For a plugin without a count it is when Showing goes on. Both come from the plugin's description, and nothing in it is YouTube's.
- **Nothing is played twice or late:** not what was on already when the Vizlet was switched on, the trigger wired in or a tier switched on, and not one that has its turn again because more seconds were set.
- **An Audio is left out** of the copies for many buttons (D100) and of the Engrams a button can be given (D101). With only Audios on the Synapse the six effects are grey. Copies of one that the user types in the Multiplier box play as one.
- **Previews and Try it are silent,** as only the Vizlets' windows are asked for what is due (`Runtime::sounds_due`).

**Changes:** that sounds are probably a node (D53).

## D106. Turned text has its room along its own direction

*Alan, 2026-12-29 and 2026-12-30, in [Requests-2026-12-29.md](decisions/Requests-2026-12-29.md#turned-text) and [Answers-2026-12-30.md](decisions/Answers-2026-12-30.md): 1A 2A 3A. Built 2026-12-30, Refactor slice 45.*

**Decided**

- **A Text turned by its own Kinesis has the room along its own direction:** at Rotation -90 or 90 that is the Vizlet's height. Position X moves it only sideways, and Position Y only up and down.
- **It stops at the Vizlet's edge,** as text that is not turned does, and vertical text too ([D107](#d107-text-has-a-direction-of-its-own)).
- **Its lines change only when it passes 45 degrees,** so the words stay still while it rocks. A long text at a slant can stick out of the window, as before.
- **It turns around the pivot:** in the centre like a windmill, at the left centre like a needle, and at the right centre like a needle held by its other end. So the right end works as a pivot also with Wrap Width 0. Alan wants to try it and see.
- **A later Synapse turns it as one piece** and gives it no new lines. "What comes out of a Synapse is a picture. It is no longer text to be handled as text."

**Ours, for Alan and Krondor to change**

- **The right end does not conflict with stopping at the edge.** Held at its left end, a Text has the room from its pivot to the edge in front of it. Held at its right end it gets the room on the other side, where today it gets the whole Vizlet.
- **That holds for text that is not turned as well,** or it would jump when it starts to turn. So with the pivot at the right end and Wrap Width 0, its words end at its Position.
- The words touch the pivot of a needle only with Lines align on that side.

**How it is built** (*2026-12-30, Refactor slice 45; Krondor approved the first four, our picks*)

- **Held by its right end, a Text ends at its Position,** turned or not, with Wrap Width 0. This is only for a pivot right of the middle: one typed between the middle and the right end lets the Text go that much past its Position. Held in the middle or left of it, its box is as before, or a Text placed left of the middle would get narrower lines.
- **A later Synapse never makes new lines,** also when it moves or resizes the Text, as a Synapse smaller than the Vizlet did already. So a Text moved far enough by a later one runs past the edge and is cut there, where it wrapped again before.
- **A long line of Scroll long goes by only in the Text's own box,** from where its short lines can start to where they end, and is cut there. Before, it went from edge to edge. The box ends at the edge of the Synapse, as before.
- **Upside down, a Text has the room on the side it runs to.**
- **The direction is one of four:** as not turned up to and with 45 degrees either way, down or up to and with 135, and upside down beyond that. Only the rotation of the Text's own Kinesis counts.
- **Copies** still wrap alike: the box is worked out without their `OffsetX` and `OffsetY`, and goes with each copy.

**Open:** a later Synapse's Typewriter, Wave and Scroll long work on the letters of a text from an earlier one (D69, [D88](#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)). Whether they still should, now that a drawing
is a picture, is question 3 in [Questions-for-Alan-2026-12-30.md](decisions/Questions-for-Alan-2026-12-30.md). Until Alan answers, they do.

**Changes:** "a turned Text still wraps as if it were not turned" (D57), and what the right end of the pivot does to a Text (D69).

## D107. Text has a direction of its own

*Alan, 2026-12-29 and 2026-12-30, in [Requests-2026-12-29.md](decisions/Requests-2026-12-29.md#text-direction) and [Answers-2026-12-30.md](decisions/Answers-2026-12-30.md). Refactor slice 46, built 2026-12-31.*

**Decided**

- **Direction** is a setting of the text itself, on the Text box and the Text canvas, with an In Synapse switch. A row of five picture buttons: Horizontal (the default), upside down, vertical reading up, vertical reading down, and
  vertical upright, with the letters not turned and stacked from top to bottom.
- **The pivot does not matter for how the text is turned.** Direction turns it in its own place.
- Vertical text has the Vizlet's height as the room for a line, wraps there and stops at the edge. Wrap Width and Lines align follow the text's own direction. Several lines are side by side.
- What was filled in for Lines grow, Upright, Scroll long lines, Wave, a Kinesis on top of the direction, and the names in formulas, as slice 46 in the [refactor brief](build-plan/refactor.md) has it.

**Ours, for Alan and Krondor to change**

- **Upside down** is horizontal text turned half round: the letters stand on their heads, the line runs to the left and the next line is above. Left means the right side. A long line that goes by comes in at the left. In formulas it is `UpsideDown`.
- **Kept as two parts:** the way the line runs and the way the letters are turned. The five buttons are mixes of the two.

| Direction | The line runs | The letters | The next line |
|---|---|---|---|
| `Horizontal` | right | upright | below |
| `UpsideDown` | left | turned half round | above |
| `Up` | up | turned left | to the right |
| `Down` | down | turned right | to the left |
| `Upright` | down | upright | to the left |

**An idea of Alan's for later, not for slice 46:** the two parts as two settings, with the buttons as ready-made mixes. Slice 46 has to leave room for it.

**Open until it is tried:** whether Pivot Y still says which part of a vertical Text sits at its Position, as Pivot X does for a horizontal one. It is question 1 in [Questions-for-Alan-2026-12-30.md](decisions/Questions-for-Alan-2026-12-30.md).
Krondor and Alan did not settle it: "we need to see it in action having both direction and pivot available" (Krondor, 2026-12-31). So slice 46 is built with both, the pivot working as in answer A **(our pick)**, and they decide after using it.

**How it is built** (*2026-12-31, Refactor slice 46. Krondor approved the sources and the five picks*)

- **Drawing.** A Text is laid out as one horizontal text, whatever its direction, and then turned as a whole by quarters, before its Kinesis turns or resizes it. So Lines align, Lines grow, Typewriter, Wave, Scroll long, a cut at a Synapse's edge and
  the next line work the same in all five. `Written` in `crates/starvizion/src/vizlet_picture.rs` holds the two parts, the quarters the line is turned by and those the letters are.
- **Upright** has its letters put under each other after egui has laid them out (`crates/render/src/stacked.rs`).
- **The pivot, as A:** Pivot Y places the box of a vertical Text along its length, and Pivot X does nothing. For answer B only `text_box` in `vizlet_picture.rs` changes: a vertical Text gets 0 as its pivot along the line.
- **In the database** Direction is a column of an Engram (upgrade `0039__text_direction`). Every Text from before is horizontal.
- **Our five picks, for Alan and Krondor to change:**
  1. A gradient over the words turns with the text, as it does when a Kinesis turns it. On Upright it runs along the column.
  2. A Kinesis's Scale X and Scale Y stay across and down the window, so Scale Y makes a vertical text longer.
  3. On Upright each letter takes the height of one line, whatever the letter, and a space takes as much.
  4. The room for a line changes only once the Kinesis turns the text more than 45 degrees away from its own direction, so a vertical text can rock without its lines jumping.
  5. The Direction row is the first of a Text's rows for its lines, above Lines align.

## D108. A Synapse has a drawing size of its own

*Asked for by Krondor, 2026-12-29 ([the request](decisions/Requests-2026-12-29.md#a-synapse-smaller-than-the-vizlet)); Alan agrees, 2026-12-30 ([Answers-2026-12-30.md](decisions/Answers-2026-12-30.md)): 4A. Built 2026-12-30, Refactor slice 47.*

**Decided**

- **A Synapse has a width, a height, an X and a Y** inside the Vizlet. It is as large as the Vizlet until that is changed, never larger, and never less than 1 pixel each way (Krondor). Several can be side by side or on top of each other.
- **An anchor says which point of the Synapse X and Y place** (Krondor, 2026-12-30): its middle, a corner or the middle of a side. That point stays in place when the size changes.
- **They are on the Synapse, in a section that folds** (Alan). *Since slice 49 it is open at the start, and since 2026-12-30 it folds again (Krondor and Alan, [D110](#d110-what-a-first-time-user-sees-has-to-work-as-it-looks)).* Everything comes together there, so it knows its own drawing size and does not look for it elsewhere. (The NeuroNode is gone since, [D109](#d109-no-neuronodes-drawings-go-straight-into-the-vizlet).)
- **A Synapse is always wholly inside its Vizlet** (Krondor, 2026-12-30). Whatever its size, X, Y or anchor say, it is moved in until all of it is there. The Vizlet's size is the limit: "the edge of the universe in which things are being displayed".
- **Nothing the Synapse draws goes past its area** (Alan): shapes too, and effects that move things over the edge, such as Wave, Shake and Typewriter.
- **A size with an X and a Y, not a margin** (Krondor, 2026-12-30, on Alan's question about one). A margin implies that everything is centred in the Vizlet's window. An X, a Y and a size let the user put things anywhere in it.

**What it solves,** in Krondor's example: with Scroll long on, a long chat line runs from one edge of the Vizlet to the other, over both sides of the frame the chat is in.

![A long chat line runs past both sides of its frame](decisions/chat-past-its-frame-2026-12-30.png)

**Ours, for Alan and Krondor to change**

- **The section is called "Drawing size and place",** after Alan's word "drawing size", as X and Y are in it too.
- **In Fit the edge is the edge of the Synapse's own area** (Alan's Claude's suggestion). Only the Synapse's own size and place are measured in the Vizlet.
- **The anchor is nine dots,** as the Pivot of a Kinesis has, and starts in the middle. It is a plain choice, which Signals and formulas do not change.

The rest of what was filled in is with slice 47 in the [refactor brief](build-plan/refactor.md).

**How it is built** (*2026-12-30, Refactor slice 47; Krondor approved the first eight, our picks*)

- **Wrap Width at 0 says whose edge it is:** "Synapse edge" on an Engram that goes into a Synapse, "Vizlet edge" on one straight in the Vizlet.
- **The Synapse's own size and place are the first rows,** Synapse Width, Height, X and Y. The Vizlet's size is one plain line under them, "The Vizlet is 600 x 300 pixels", whose two numbers are still dragged into a formula. This changes [D66](#d66-the-in-synapse-switch-and-the-synapse-properties-box), which is Alan's.
- **W and H in PREVIEW** tried another size of the Vizlet until slice 49, and are the Synapse's own since ([D110](#d110-what-a-first-time-user-sees-has-to-work-as-it-looks)).
- **Moving a Synapse moves everything in it,** also a picture from an earlier Synapse.
- **In a chain each Synapse's size is measured in the Vizlet.** The chat of a full-size Synapse that goes into a smaller one still wraps at the Vizlet's width, and is then cut.
- **Arrangements of buttons ([D101](#d101-each-button-its-own-place-and-engram)) are written with `SynapseWidth` and `SynapseHeight`.** Those made before keep `VizletWidth` and look the same, until a button in them is placed again.
- **The size and the place cannot read themselves:** a formula on one of the four rows that reads `SynapseWidth`, `SynapseHeight`, `SynapseX` or `SynapseY`, also through a Variable, is a mistake that says so. The number set counts then.
- **The preview shows a thin dashed line** around a Synapse smaller than the Vizlet. The real window never does.
- **What is set is kept.** Only what is drawn is moved in or made smaller, so the numbers count again in a larger Vizlet. `SynapseWidth` and the others read what is drawn.
- **A Signal on Synapse Width or Height** goes from nothing to the number set, as on an Engram's Width. A button's Released is the number set.
- **`SynapseWidth`, `SynapseHeight`, `SynapseX` and `SynapseY` are reserved names,** in a Synapse only. An Engram does not know them, as with the Vizlet's size (D86).
- **A later Kinesis can still move the picture of a smaller Synapse over the edge of its own Synapse.** It is cut there, so nothing is drawn outside.
- **The cut** (`Cut` in `crates/render`) is a shape with straight sides, which turns with the picture. Shapes and words are cut before they are painted. A glow, a blur or a blend mode goes into a picture of its own first, so no light shines along the cut.

## D109. No NeuroNodes: drawings go straight into the Vizlet

*Krondor and Alan, 2026-12-30 ([their chat](decisions/NeuroNodes-2026-12-30.md)). Built the same day in Refactor slice 48.*

**Decided**

- **There is no NeuroNode any more.** It is one more thing to manage, and does nothing that the Vizlet's own list cannot.
- **A Synapse's drawing goes straight into the Vizlet node, and so does an Engram that is not animated.**
- **Their order in the Vizlet's list is the layers:** the top one is in front.
- **What each is for:** a Vizlet shows the layers it is given. A Synapse combines elements and data, animates and triggers. An Engram gives a thing: text, a shape, a picture or a sound. A Kinesis, a Glia and the like go into a Synapse. A Cortex is a part to use again.
- **The Vizlet node gets no new features for it** (Alan). What a layer needs, its size and place among them ([D108](#d108-a-synapse-has-a-drawing-size-of-its-own)), is on the Synapse.

![Four Synapses of different sizes on top of each other in one Vizlet](decisions/synapse-size-2026-12-30/synapses-stacked-in-a-vizlet.png)

**Replaces:** [D74](#d74-a-neuronode-takes-any-number-of-drawings), the NeuroNode in [D22](#d22-signal-synapse-neuronode-vizlet-one-chain-evaluated-on-change), [D26](#d26-engrams-what-is-drawn-is-its-own-node-synapses-change-it-a-neuronode-is-a-blank-pane), [D36](#d36-engrams-into-neuronodes-native-presets-old-engram-files-dropped), [D40](#d40-neuronodes-run-no-starcalc-synapse-outputs-fall-back-to-their-types-default) and [D43](#d43-graph-connections-are-puzzle-pieces-a-pins-name-is-its-formula-name), and where a copied drawing goes in [D97](#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place).

Older decisions still say NeuroNode here and there. Read the Vizlet's own list for it.

**How it is built** (*2026-12-30, Refactor slice 48; Krondor approved the first four, our picks*)

- **A new line lands as in D74:** a Synapse above the Engrams and under the other Synapses, an Engram at the bottom, whichever line it is let go on. It replaces nothing, and one that is there already is refused.
- **"Shown" has no successor:** pull the line off, or use Visible on the Engram.
- **LIVE and STATIC are gone.** They were only information.
- **Vizlets made before are not carried over.** One that is opened all the same has everything but its NeuroNodes, and an empty list (`0037__no_neuronodes.sql`).
- **A place on the list is not a wire** (`Graph::layers`), so what goes by the wires has to ask the list too: what passes a Cortex's edge (`WayOut::Vizlet`), what a Synapse that has nothing left to draw loses, and what a copy is plugged into.
- **A sound plays also when its Synapse is not on the list** ([D105](#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy)). Pulling such a Synapse off no longer makes it silent, as hiding its NeuroNode did. *Follows from the above; ours, for Krondor and Alan to change.*

## D110. What a first-time user sees has to work as it looks

*Decided by Krondor, 2026-12-30, after setting up a chat Vizlet in the app. It changes choices of Alan's, named below, so he is told.*

Krondor looked at the Synapse "as someone who has never seen it", and found too much that a user has to know already:

- A size that can be typed in the editor and is then ignored. "As a user, when I see that I have two options. One is to file a bug report. Two is ignore the application completely because it seem broken. I would expect that when I change size that change takes affect immidiatly."
- A size and place behind a section title that nobody knows to open.
- A Text canvas and YouTube wired together that show nothing, until an item is double-clicked. "Alan might know to do it, because he designed that way, but Alan is not going to be there explaining things to every user."
- A Canvas row that does not look as if it belongs to the Engram, and arrows for Position X and Y that look like width and height.

**Decided for the size and place** (Refactor slice 49)

- **What looks like a size is the size.** W, H, X and Y at PREVIEW in the Synapse's editor are the Synapse's own, and change it at once, in the preview and in the Vizlet's window. This ends trying another size of the Vizlet there (plan 1.6, the mockup): the real Vizlet can be resized, and the result is live.
- **It is moved and resized with the mouse** in the preview: dragged to its place, and by a corner to its size. It stops at the Vizlet's edge.
- **The four rows and the anchor always show on the node,** also with "Filled only". This changes "in a section that folds" in [D108](#d108-a-synapse-has-a-drawing-size-of-its-own), which was Alan's.
  *Asked for by Alan and agreed by Krondor, 2026-12-30:* the section folds again, but is open on every new Synapse, "as long as user can see it first, and collapse later". Folding it is saved with the Vizlet.
  Folded, its title says "(whole Vizlet)", "(changed)", "(in use)" or that a formula has an error, and a Signal let go on it opens it.
- **The Vizlet's size is plain words** on the Synapse, "The Vizlet is 600 x 300 pixels", and no boxes. Formulas read it as before.

**Decided for the first chat** (Refactor slices 50a and 50b)

- **A chat shows as soon as it is connected.** When a Text canvas and YouTube meet on a Synapse, an empty Canvas formula becomes `YouTubeChatHistory` and History is switched on. A formula that is there is never changed, and one Undo takes it back. This changes "starts empty" in [D68](#d68-text-box-and-text-canvas), which is Alan's.
- **Only what is new in a text arrives,** also when something before it changes (now [D56](#d56-a-chat-history-field-texts-of-several-lines-and-events-that-last-up-to-ten-minutes): other words start again).
- **The rows of a Synapse are in groups by the node they come from,** each with that node's name and the colour of its header. This changes the one list of [D66](#d66-the-in-synapse-switch-and-the-synapse-properties-box), which is Alan's.
- **Position X and Position Y say so in words,** and start folded on a Synapse with a plugin and no device.
- **One click adds an item to the Canvas,** under a line that says so.
- **A new Engram is named after its shape** until the user names it, so a Text canvas is not called "New Circle".

**Decided for a stick's buttons** (*Krondor, 2026-12-30, after picking a stick with 83 buttons on a template's node*)

- "When I expand the buttons section I get nothing. Unless I drag all the buttons over. After that I have to remove 80 buttons to keep the 3 I want." StarVizion had switched **In use only** on by itself, without saying so.
- **Picking a device never switches In use only on.** Only the user does. This changes [D65](#d65-another-device-a-missing-device-an-unplugged-device).
- **With In use only on, AXES or BUTTONS is left out while nothing in it is in use,** so there is no line that opens to nothing. "Filled only" does the same on a Synapse.
- **In a template the device stands last in its column,** as the user's own can have a much taller node.

**How slice 49 is built** (*2026-12-30; ours, for Krondor to change*)

- The boxes at PREVIEW have the units of the rows on the node, % or px. A size or a place that a Signal or a formula sets shows what it is now, with an ƒ, and neither the box nor the mouse changes it.
- A corner that is dragged leaves the opposite one where it is, whatever the anchor. The mouse makes a Synapse no smaller than 10 pixels, so that it can be taken hold of again; a number can.
- A drag goes by whole pixels of the Vizlet. In Fit the number is kept to a hundredth of a percent.
- One line over the picture says what the mouse does. While the Synapse fills the Vizlet there is nowhere to move it, and the line says to drag a corner first.
- The mouse does this in "In the Vizlet window" only. "Close up" follows the drawing, so it would move under the pointer.

**How slice 50a is built** (*2026-12-30, Krondor approving the split and seven picks*)

- **The first text is the first history of the plugin,** by what its description says, and no name of YouTube's is fixed in StarVizion. Another plugin with a history gets it for free.
- **It is given only as the two meet:** by a wire, a drop, or an Engram there that becomes a Text canvas. A formula the user empties afterwards stays empty. A copied Synapse is as its original. Only a Text canvas plugged straight into the Synapse counts, as one from an earlier Synapse may have its text there.
- **New is what comes after the last line already shown.** A single line that changes, such as a score, plays again, and so does a history with other text after it. Where only something before the last line changes and nothing comes after it, nothing plays. The first line counts as shown when only its beginning changed and more lines follow, as with the author before the second message of a chat. Of a text with the same line more than once, it is the place with the most lines before it as they were.
- **An item added at the end gets a space before it,** by a click or by a drop on the row, unless the formula ends in a `+` or in words that end in a space. Let go inside the formula it is put in as it is. A double-click adds it once.
- **An item's button is called by its group and its word,** "Chat History". The formula keeps `YouTubeChatHistory`. Its hint has what the plugin says of the item, its value now, and that name.
- **An empty Canvas says** "Nothing to show yet: click a button above".
- **The name of a new Engram** is "New" and its shape, "New Text canvas", numbered where that is taken. It follows a change of shape while it is still such a name; there is no setting for it.

**How slice 50b is built** (*2026-12-30, Krondor approving the sources and seven picks*)

- **Three groups, in the order the nodes are listed under them:** the Engrams, the Kinesis, the Glia. Each has a bar in the colour of that node's title bar, with its name. The size and place and WHEN PRESSED stay above them, as they are the Synapse's own.
- **Several Engrams are one group,** with all their names on the bar, because one row drives them all. "New Square only" stays on a row that needs it.
- **A click on the bar folds a group,** and that is saved. Folded, the bar says "(in use)" or that a formula has an error, and what is in it: "· Position X, Position Y". The wires of its rows end there, and a Signal let go on it opens it.
- **The Kinesis's group folds by itself once,** when a plugin and a Kinesis meet on a Synapse with no Signal wired in and no formula on the Kinesis's rows. Opened, it stays open. All of the group folds, also a Typewriter that is In Synapse, which the bar then names.
- **Every row has its name in words,** also Rotation and Fill colour. The round button that turns a Signal the other way comes after the name once there is a Signal. Fill colour keeps its disc.
- **"on New Kinesis" is gone from the rows,** as the bar says it. Its hint is on the row's name. "only here" stays.
- **"Filled only" leaves out a group** with no row in use.

## D111. Twitch: signed in, with five kinds of event

*Krondor, 2026-12-30, approving the split of Refactor slice 32, the way to connect and six picks. Alan is to agree the list of what Twitch
offers ([Questions-for-Alan-32a.md](decisions/Questions-for-Alan-32a.md)); it was built before his answer, and is his to change.*

**Decided**

- **Slice 32 is three slices.** 32a: the icon, the node, its items, its triggers and its Try buttons, all of which work without Twitch.
  32b: signing in, and the live channel. 32c: the templates Twitch Chat and Streaming Chat, and how the two chats are mixed.
- **StarVizion signs in to Twitch** (32b), with the code that Twitch shows for an app without a secret, and reads the channel's events as Twitch
  sends them (EventSub). It asks to read only. Reading the chat without signing in, as older apps do (IRC), would have no follows, does
  not say how many subscriptions a gift was, and rests on a guest login that Twitch does not describe.
- **Five kinds of event,** each a group on the node: Chat, Cheer, Subscription, Follow and Raid; and Connection, as YouTube has.
- **What is their own:** a cheer has its Bits; a subscription its Kind (new, renewed, gifted), Tier, Months and Gifts; a raid its Viewers.
- **All but chat lines take turns,** each kind in a line of its own, as Super Chats do ([D94](#d94-super-chats-and-memberships-take-turns-and-super-chats-are-in-the-chat-history)).
- **Fifty gifted subscriptions are one event,** with Gifts at 50, not fifty alerts.
- **Cheers are not in the chat history,** as Super Chats are not.
- **No Go live until 32b,** so there is no Connect that does nothing. *It is there since 32b, the same day.*

**How slice 32a is built** (*ours, for Krondor to change*)

- **Who did it is always "Author",** also for a raid and a follow, so a formula made for one kind works for another after changing one word.
- **The tier is a text,** "Tier 1", "Tier 2", "Tier 3" or "Prime", ready to show. Neither bits nor tiers have picks of their own yet, as a Super
  Chat's tiers do (D104).
- **YouTube and Twitch share how events are kept** (`crates/streaming`): the turns, the chat history, how long an event shows, and the
  words for what every kind has. An event of one platform lasts and waits exactly as one of the other does. A plugin made by others does not use
  that crate, and `starvizion-provider-api` is not changed.
- **The two histories are two texts.** A Synapse with both plugins can show both, one after the other; one chat with the lines of both in the order
  they came is the Streaming plugin of 32c, below.

**How slice 32b is built** (*2026-12-30, Krondor approving the plan, the two new libraries and six picks*)

- **Connect has nothing to fill in.** The first time, Twitch's page opens in the user's browser, and the panel shows its code and a button to open it
  again. After that Connect goes straight through, until **Sign out**.
- **StarVizion's name at Twitch,** its Client ID, is in `crates/twitch/src/api.rs`. Krondor registered it, as a Public app: the ID is no secret, and there is no
  Client Secret.
- **The sign-in is kept in `twitch.json`,** which only the user's own account on the computer can read, as `youtube.json`. It is not encrypted. It
  is not in the database, a backup or a log, and neither is the code. Sign out also tells Twitch that it is no longer used.
- **It connects only when the user clicks Connect,** never by itself at the start.
- **No browser opens by itself in the middle of a stream.** When Twitch no longer accepts the sign-in then, the panel says so, and Connect signs in again.
- **Only the user's own channel is shown** while several stream together with a shared chat.
- **A gift to many is one event,** and what each viewer got of it is left out. A gift to one viewer has Gifts at 1. Who gives without a name is "Anonymous".
- **Who goes on paying after a gift or Prime counts as "new".** Twitch does not say for how many months, so Months is 0, nor for a gift which tier, so
  Tier is empty.
- **Not read:** deleted messages, bans, channel points, hype trains and polls.
- **A plugin can say that it connects by signing in** (`Connection::signs_in` in `starvizion-provider-api`), which is false unless it says so, and so
  changes nothing for the others.
- **New libraries:** `tokio-tungstenite` for the connection on which Twitch sends the events, and `webbrowser`, which opens web addresses only.
- **Known limit:** what happens while the connection is down is not sent again by Twitch.

**How the two chats are one** (*Krondor, 2026-12-30: "go with A definitely", of three ways; built in Refactor slice 32c*)

- **One mixed chat, with the lines of both in the order they came.** Not chosen: a chat of each in one Vizlet, and only the latest line of either, as in
  Alan's mockup, where a line of YouTube is not seen while one of Twitch shows.
- **It is a plugin of its own, Streaming,** with an icon under Input sources and a node, because the history of each platform is one finished text without times. This is the combined source of
  [D53](#d53-data-source-fields-are-signals-on-the-graph-an-event-lasts-through-age-and-showing). It connects to nothing: YouTube and Twitch are connected with their own icons, and its panel says which of them are.
- **Each line says where it is from,** with the letters of the icon: `YT NightOwl: hello`, `TW JunoFlies: nice run!`. The text has one look, so a colour cannot say it. Author has no mark; Platform says "YouTube" or "Twitch".
- **Only chat lines are mixed.** Super Chats, cheers, raids and the rest stay on their own nodes.
- **What is tried on YouTube or Twitch comes here too,** so a Vizlet is tried as it will run. Its own Try button has lines of both.
- **Two templates more, ten in all** ([D60](#d60-the-start-screen)): Twitch Chat, as YouTube Chat, and Streaming Chat, with the one Streaming node. The list of + New Vizlet from template is now as high as the window has room for, so all ten are seen.
- Two plugins on one Synapse work as before (D83).
- **Known limits:** two lines of different platforms that arrive within the same frame come with YouTube's first. More than 50 lines of one platform within one frame lose the oldest, and a history holds no more.

## D112. An axis on the drop zone gets a receptor

*Decided by Krondor, 2026-12-31, after dropping an axis on a Synapse with only an Arrow on it. It changes [D102](#d102-the-synapse-node-one-drop-zone-and-copies-that-fold), so Alan is told.*

The axis was refused: "a Signal or a value goes onto the row it should drive". There was no such row, as the Synapse had no Kinesis. "When axis dropped there we create a receptor. Receptor should allow user to configure
if this is up/down, left/right or yaw (rotation)." That a Kinesis has to be there first "is another hidden knowledge users will spend hours trying to discover. Most will give up."

**Decided**

- **An axis let go on "drop here to attach" gets a receptor at once.** Nothing has to be added or switched on first.
- **What the axis does is picked on the receptor:** Left/right, Up/down or Rotation.

**How it is built** (*ours, for Krondor and Alan to change*)

- **The receptor is the row of Position X, Position Y or Rotation,** with the axis on it and the formula it would get dropped there. The Kinesis whose row it is, is added if there is none, its switch goes on In Synapse, and its group opens.
- **The first axis gets Left/right, the second Up/down, the third Rotation,** so that the drawing moves before anything is picked. What has a Signal or a formula on it is passed over, and a fourth axis is refused, saying why.
- **The list is in the place of the row's name,** on all three rows while an axis is on them, also one that was dropped on the row itself.
- **Picking a movement that another Signal does already has the two change places.** How far each goes starts again, as degrees and the Vizlet's width are not alike. Whether it is turned round stays.
- **A formula the user typed is never moved or written over.** A row with one has its name and no list, and in the list of another it is grey and says why.
- **Any other number goes the same way,** such as one from a plugin. A colour or a text is refused as before, and so is an axis on a Synapse without an Engram, as there is nothing to move.
- An axis let go beside the rows, not on the drop zone, is still told where to go.

In code: `crates/starvizion/src/axis_receptor.rs` and `crates/starvizion/src/graph_editor/axis_box.rs`.

## D113. A HoloFrame turns its Vizlets on and off, and shows and hides them

*Krondor and Alan, 2026-12-31 ([the main points of their discussion](decisions/HoloFrames-2026-12-31.md)). HoloFrames are Refactor slice 31, in five parts, all built (2026-12-31): 31a, making, filling, turning on and off, and deleting them, 31b, the HoloFrame Editor, 31c, HoloFrames in the Library, 31d, hiding a Vizlet that is ON, by hand, and 31e, the show/hide triggers. The words and the rules for triggers were made exact by Krondor the same day, at the start of 31b.*

**The words, which are never mixed up** (Krondor, 2026-12-31)

- **OFF:** the window does not exist. OBS and Desktop+ lose it, and do not pick it up again when it comes back. Only the user turns something ON or OFF, a Vizlet or a HoloFrame.
- **ON, shown:** the window exists, and they capture the drawing.
- **ON, hidden:** the window exists, in the same place and with the same size, but completely transparent, and the mouse goes through it. They still capture it, as an empty panel. A trigger only ever shows or hides. It never turns anything ON or OFF. The user can also hide and show a HoloFrame by hand (31d).

**Two types of trigger** (Krondor, 2026-12-31; the two names are ours)

| | Event trigger | Show/hide trigger |
|---|---|---|
| **What it is** | A moment: a raid, a Super Chat, bits | A state that lasts: on the Star Map, in the SRV |
| **What it does** | Plays an animation once, and not again until the next event | Shows or hides the whole Vizlet, with its fade or motion |
| **Where it is set** | Inside the Vizlet, on its Synapses | On the Vizlet itself, or on a HoloFrame |
| **Built** | Slice 43 ([D104](#d104-triggers-sound-and-a-plugin-that-reacts-to-an-event)) | Slice 31e, below |

- **A HoloFrame takes only show/hide triggers,** and never touches the event triggers in its Vizlets.
- **Both have to agree.** A Vizlet with a show/hide trigger of its own that is also in HoloFrames is shown when its own says "show" and at least one HoloFrame that is ON says "show". A HoloFrame without a trigger always says "show", and one that is OFF has no say. A Vizlet without a trigger of its own always says "show".
- **An event while the Vizlet is hidden plays unseen and unheard,** and is not played again when the Vizlet is shown. A Vizlet for raids is ON and shown all the time, and draws nothing between raids.
- **Showing and hiding, and their animation, are the Vizlet's own settings,** not those of its Synapses, as a Vizlet can have any number of Synapses. A Vizlet's own show/hide trigger can come from any plugin, not only from a game. *Widened in 31e (Krondor, 2026-12-31): the plugin does not have to be on the Vizlet's graph.*

**Decided: HoloFrames**

- **A HoloFrame is a group of Vizlets that are turned ON and OFF, and shown and hidden, together.** That is all it controls. It does not control where they are: each Vizlet remembers its own position.
- **Starting a HoloFrame turns its Vizlets on,** whatever each one's own settings say.
- **Turning it off turns the Vizlets it started OFF,** not hidden. *Since 2027-01-02 all that follow it, however they were turned on ([D125](#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)).*
- **The user turns it ON,** in StarVizion, much as a Vizlet. **A state sent by a plugin shows and hides it** while it is ON. With a plugin for Elite Dangerous, a HoloFrame can hide its Vizlets while the user is on the star map.
- **Any number of HoloFrames run at the same time,** and none depends on another. Each follows its own trigger.
- **A Vizlet in several HoloFrames stays shown until all of them signal it to hide.**
- **A HoloFrame is in the Library as Vizlets are.**
- **Deleting a Vizlet that is in a HoloFrame** gives a warning. If the user agrees, it is deleted everywhere: from its HoloFrames and from StarVizion.

**Decided: showing and hiding a Vizlet.** This is for a state that shows or hides it, not for the user turning it on or off.

- **The window is not closed and does not change its size or place,** as that causes problems in OBS. It becomes fully transparent, and click-through is on while it is hidden, also when it is off in the Vizlet's settings. OBS and Desktop+ still see the window.
- **It can be animated,** with a fade in and out or with motion. The animation is a property of the Vizlet. A HoloFrame only changes the Vizlet's state and runs no animation.
- **Every Vizlet window has a title of its own,** as OBS and Desktop+ find a window by its title.

**After the refactoring, in the near future:** the plugins that send the state. Elite Intel and FrameShift Command will have it, and there is to be a small Elite Dangerous plugin that sends only that, so that nobody needs either of them for it. Krondor, 2026-12-31, on the first two:

- **The Elite Dangerous plugin** is the real test of show/hide triggers. It asks for the journal directory, follows the game's state and sends it. The logic exists, in Java, in Elite Intel, which hides its HUD by it.
- **Elite Intel is another plugin,** later. It could get the same state, but that needs changes to Elite Intel 2.1, to the protocol for its HUD cards.

**Replaces**

- The **window kind override** of a HoloFrame ([D18](#d18-vizlets-are-windows-an-overlay-for-the-desktop-a-capture-window-for-vr-and-obs)): it controls nothing but ON and OFF, shown and hidden.
- That turning a HoloFrame off only hides its Vizlets and leaves their windows open. That now holds for hiding by a state.
- That one HoloFrame is switched off and another on when the game mode changes. A state shows or hides each one.
- That the first release has the game modes of Elite Dangerous through Elite Intel ([D7](#d7-game-agnostic-anything-game-specific-comes-from-a-provider)): the plugins come after the refactoring.
- For this one thing, that the Vizlet node gets nothing new ([D109](#d109-no-neuronodes-drawings-go-straight-into-the-vizlet)): the show and hide animation is the Vizlet's.

**Our reading, for Krondor and Alan to change**

- **"The HoloFrame turns off its children" on the star map means hidden,** as it is a state that does it.
- **Motion moves the drawing inside the window,** as the window keeps its place.
- **The Vizlet's own click-through setting is not changed** by hiding, and holds again once it is shown.
- **A solid background and the outline become transparent too,** as the window is completely transparent.
- **Without a signal a running HoloFrame's Vizlets are shown,** such as while the plugin is not running.
- **Deleting a HoloFrame** still deletes only the group, and asks first.

**Answered by Krondor, 2026-12-31**

- **A Vizlet that was on before its HoloFrame was started stays on** when that HoloFrame is turned off. *Since 2027-01-02 only if it does not follow it ([D125](#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)).*
- **A Vizlet in two HoloFrames that are on stays on until the last one is off.** Hiding goes the same way: all of them have to signal "hide", and it remains shown while one says "show".
- **A HoloFrame has an editor of its own, the HoloFrame Editor.** It is similar to the Vizlet Editor, but the only things in it are the Vizlets and the plugins that have game state triggers. So that is where its trigger is set.

**How the first part is built** (slice 31a; Krondor approved the picks, 2026-12-31)

- **StarVizion remembers who turned each Vizlet on,** the user or a HoloFrame. A HoloFrame turned off turns off the Vizlets that the user did not turn on and that are in no other HoloFrame that is on. *Changed 2027-01-02 ([D125](#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)): who turned a Vizlet on is no longer kept or asked.*
- **A Vizlet can be turned off by hand while its HoloFrame is on,** and the HoloFrame stays ON. If the user then turns that Vizlet on again, it is theirs and stays on when the HoloFrame goes off. *Since 2027-01-02 only with Follow HoloFrame off ([D125](#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)).*
- **A Vizlet put into a HoloFrame that is on goes on at once.** One taken out stays on, as if the user had turned it on, so that OBS does not lose its window. *Changed in 31b (Krondor, 2026-12-31): in 31a it went off.* *Since 2027-01-02 one put into a HoloFrame that is off goes off, unless another keeps it on, and one taken out of one of several follows the others ([D125](#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)).*
- **Deleting a HoloFrame that is on turns it off first.**
- **After a restart, HoloFrames that were on come back on,** as Vizlets do. A Vizlet set to open when StarVizion starts counts as turned on by the user. *Since 2027-01-02 that setting does not count for a Vizlet that follows a HoloFrame ([D125](#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)).*
- **Undo takes back** making, renaming and deleting a HoloFrame, and putting a Vizlet in or taking it out, but not turning on or off. A deleted HoloFrame comes back off. A deleted Vizlet comes back into its HoloFrames in the same Undo, on or off as it was. *Since 2027-01-02 every Vizlet that follows its HoloFrames is as they are after an Undo ([D125](#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)).*
- **Only the user's own Vizlets go into a HoloFrame.** A Vizlet's card from the Library dropped on the HoloFrames is refused, and the message says where it goes.
- **Names** are unique among HoloFrames. A Vizlet may have the same name.

**How the HoloFrame Editor is built** (slice 31b; Krondor approved the picks, 2026-12-31)

- *Changed since (Alan, agreed with Krondor, 2027-01-01, [D117](#d117-the-holoframe-editor-runs-from-left-to-right)):* the HoloFrame's node is on the right, and its Vizlets are on the left with the plugins.
- **It is a tab in EDITOR with a graph:** the HoloFrame's node on the left, and a plain line from it to each of its Vizlets. The signal goes from a plugin to the HoloFrame, and from there to the Vizlets. The lines have no pieces to pull at: to be on the graph is to be in the HoloFrame, so there is no loose Vizlet there.
- **The left pane lists the user's Vizlets,** to drag onto the graph or put in with **+**. There is no right pane.
- **Taking a Vizlet out never deletes it.** The HoloFrame's own node cannot be removed.
- **Nodes stay where they are put,** saved with the HoloFrame. One drag is one Undo. A Vizlet put in without a place, from a card or in the Vizlet Window tab, goes below the others.
- **The tab** follows a new name, closes when its HoloFrame is deleted or undone away, and is open again after a restart.
- **"+ New HoloFrame…" in the Vizlet Window tab** makes one with that Vizlet in it, and the user stays where they are.

**How HoloFrames in the Library are built** (slice 31c; Krondor approved the picks, 2026-12-31)

- **A saved HoloFrame has its own copies of its Vizlets.** Using it makes a new HoloFrame and new Vizlets each time, with a number if a name is taken. All of that is one Undo.
- **Its card** is under the **Vizlets** filter with a HOLOFRAME tag, and shows the pictures of up to four of its Vizlets. **Delete…** asks first, as for a Vizlet.
- **Using it:** in LIBRARY, a drop on HoloFrames or a click on its **+** adds it OFF. In EDITOR it opens in its own tab and is ON, as a Vizlet from the Library is.
- **Where the windows open:** from a template or a file, they keep their arrangement and go as one to the top right, where new Vizlets open ([D90](#d90-a-new-vizlet-opens-at-the-top-right-with-an-outline)). If they do not fit on the screen together, each opens as a new Vizlet does. One the user saved keeps its places.
- **Two templates:** **Streaming** (Streaming Chat, Stick Radar and Button Lights) and **Flight Deck** (Stick Radar, Throttle Bar and Button Lights). The mockup's Fuel Gauge needs game data.
- **Export and import:** one `.svholoframe` file with the HoloFrame, all its Vizlets and their sounds ([D78](#d78-after-05-export-import-and-backups)). An imported one arrives OFF among the HoloFrames, and its Vizlets among the Vizlets.
- **One out of a backup** takes the Vizlets the user still has, as they are now, and only the missing ones come back from the backup. *Since 2027-01-02 those follow it, and StarVizion asks first if that closes windows ([D125](#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)).* If the HoloFrame itself is still there, the user gets a second one with a number, with the same Vizlets in it.
- **If one of its Vizlets cannot be read at all,** saving or exporting is refused, and the message names that Vizlet.

**How showing and hiding is built** (slice 31d; Krondor decided the sounds and approved the other picks, 2026-12-31)

- **A hidden Vizlet is silent** (Krondor: "fade visual -> fade sound"). Its sounds fade out and in with its picture, over the same time, also when it slides. With None they are cut at once. Our pick was that they play.
    - A sound that plays when the Vizlet is hidden goes on unheard. If the Vizlet is shown again before the sound ends, the rest fades in, as its picture does **(ours)**.
    - An event while it is hidden plays unheard **(ours)**. Listen in the editor is not affected.
- **How it goes:** None, Fade, or Slide to the left, right, top or bottom, with one time for both ways, 0.1 to 5 seconds. A new Vizlet fades in 0.3 seconds, and so do those there were before.
- **Everything in the window goes together,** the solid background and the outline too. A fade is even: a drawing does not show through one that lies over it. Turned round halfway, it goes on from where it is.
- **A HoloFrame that is ON has a Hide button,** or Show, apart from ON and OFF: on its card and on its node in the HoloFrame Editor. It is not saved: a HoloFrame that is turned ON is shown, also after a restart. Undo does not cover it.
- **A Vizlet is hidden when every HoloFrame that is ON and has it is hidden,** also one the user turned on. One in no HoloFrame that is ON is shown. *Since 2027-01-02 only a HoloFrame it follows hides it ([D125](#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)).*
- **The cards say "ON, hidden",** a Vizlet's and a HoloFrame's.
- **The settings are in the Vizlet Window tab,** with **Try**, which hides the Vizlet and shows it again. For a hidden one it is the other way round **(ours)**. It is grey while the Vizlet is OFF.
- **Turning ON and OFF is not animated:** the window opens or closes at once. One that is turned on while its HoloFrame is hidden is hidden from the start.
- **A hidden window draws nothing** until it is shown again. The Vizlet itself goes on running, so it shows what is true then.
- **Names of Vizlets,** as each is the title of a window: "Throttle" and "throttle" are the same name, and "StarVizion" is refused. A new, copied or imported Vizlet gets a number. Two that differ only in capitals already stay as they are until one is renamed. Nothing else that has a name has these rules.

**How show/hide triggers are built** (slice 31e; Krondor approved the picks, 2026-12-31)

- **What can be a trigger:** every on/off item of a plugin that lasts. Nothing in `starvizion-provider-api` had to change for it. Today that is only **Connected**, of YouTube and of Twitch. An event, such as a raid, is not offered.
- **Always, Show while or Hide while,** with a tick box for each state. With several ticked, any one of them being on is enough. A HoloFrame has only Show while and Hide while: without a plugin in it, it has no trigger.
- **On a Vizlet** it is "When to show" in the Vizlet Window tab, with the states of all plugins.
- **On a HoloFrame** it is in the HoloFrame Editor. The left pane lists the plugins that have such a state, above the Vizlets. A plugin's node goes left of the HoloFrame's, with its states to tick. If it has only one, that is ticked at once. Show while and Hide while are on the HoloFrame's own node. It starts with Hide while.
- **Hide always wins.** A HoloFrame the user hides stays hidden until they click Show. Then it follows its trigger again.
- **The user cannot show what a trigger hides:** the HoloFrame's button is then a grey Show, and hovering over it says why. Hovering over "ON, hidden" on a Vizlet's card names what hides it.
- **A change counts once it has lasted a quarter of a second,** the same for every trigger, so that nothing flickers. There is no setting for it. What is turned ON while it is to be hidden is hidden from the start.
- **Without a signal it is shown:** with nothing ticked, without the plugin, or while the plugin says nothing. "Not connected" is a signal: Show while Connected hides until it is connected.
- **Undo** covers changing a trigger, not the hiding and showing it does.
- **It is saved** with the Vizlet and the HoloFrame, also in the Library, in files and in backups, by the plugin's id and the item's id. A state StarVizion does not have stays ticked, is listed by its ids, does nothing, and can be unticked **(ours)**.

**The five points that were open are settled:** what the HoloFrame Editor looks like and which trigger wins, in 31b; sounds, motions, and hiding by hand, in 31d.

What is on after a restart was also open, and was settled by Krondor on 2026-12-31 as we had picked: see "How the first part is built".

**What is there already:** the user's Vizlets cannot have the same name, a window's title is its Vizlet's name, and it follows a new name. On Windows, OBS and Desktop+ in SteamVR capture a click-through window (Alan's tests, 2026-12-15, [D47](#d47-vizlet-windows-are-drawn-outside-eframe-on-starvizions-own-event-loop)).
There were two gaps, both closed in 31d: names that differ only in capitals counted as different, and a Vizlet could be called "StarVizion", the title of the main window.

## D114. Packages, releases and updates

*Krondor, 2026-12-31. It changes the packages of [D6](#d6-native-installers-only). To be built as Refactor slices 51 and 52, before 0.5 goes to the testers ([D84](#d84-everything-is-in-05-and-05-becomes-10)).*

**Packages**

- **Linux: an AppImage,** one file that runs on every distribution, Arch-based ones too. It installs nothing for the whole system and needs no root. It is not a sandbox, so the reason in D6 against Flatpak and Snap does not hold for it. Those two stay ruled out.
- **`.deb` and `.rpm` perhaps later,** beside the AppImage, if testers ask for them. They cover only Debian- and Fedora-based distributions, install for the whole system, and could not update themselves without root: they would only get the notice, with a link.
- **Windows: a setup `.exe` for one user,** which does not ask for an administrator. It is not signed with a certificate. SignPath Foundation, which signs open-source projects at no cost, is the way to one, but StarVizion does not qualify until it is better known, and that will take a long time.
- **What follows from that on Windows:** SmartScreen warns about the setup, and the user has to click More info and then Run anyway. Smart App Control, where it is on, can block it with no way round. The download page explains it, and each release has SHA-256 checksums.
- **Built on Ubuntu 22.04,** so that the AppImage also starts on older distributions. GitHub takes its 22.04 runner away on 2027-04-17, with planned failures on four days from 2027-03-23 ([its notice](https://github.com/actions/runner-images/issues/14254)), so the build runs in an `ubuntu:22.04` container on a newer runner.
- **Access to controllers:** systemd's own rules give the user who is logged in access to every device it takes for a joystick (seen on Krondor's computer, `70-uaccess.rules`). One it does not take for a joystick needs a udev rule, which an AppImage cannot install. StarVizion says so and shows the command (*Refactor slice 53, below*).

**Releases**

- **Only a tag `v-X.Y.Z` makes files for users,** such as `v-0.5.1`. Everything else only builds and tests. The tag has to be the version in `Cargo.toml`, or the build stops. Cargo takes no leading zeros, so the last number is not padded as in Elite Intel.
- **Beta and production are the same files.** A tag's release is published as a **pre-release**, which is the beta. Once Krondor and Alan have installed it, updated to it and found that it works, they take the pre-release mark off and make it the latest. That is production. Nothing is built again, so users get exactly what was checked. One that does not work stays a pre-release, and the next version follows.
- **One form of tag, not two:** with a beta tag and then a production tag, the second would be a new build that nobody has tried.
- **Betas are public,** as the repository is. Anyone who opens the Releases page can take one.

**Updates**

- **StarVizion looks for a new version when it starts.** A switch in Settings turns that off. It asks GitHub only for the newest version, and sends nothing about the user.
- **A notice in the top bar** names the new version, with what is new and an **Update** button. Nothing is ever installed by itself: a restart closes every Vizlet window, and OBS would lose them in the middle of a stream.
- **Update** downloads the whole file, checks it, puts it in place of the old one and starts StarVizion again. There is no delta: the program is about 10 MB compressed (a release build of 2026-12-25).
- **Updates are signed with a key of our own,** as FrameShift Command's are, which costs nothing. StarVizion refuses a file that is not signed with it. The private key is a GitHub secret, and Krondor keeps a copy in a safe place: without it, no StarVizion that is installed can update itself again. This is not a certificate, so Windows warns as before.
- **"Also offer beta versions"** is a switch in Settings. Off, StarVizion offers only production versions, and nothing shows that there are others. On, it offers the newest of both. It is on by default before 1.0, as everything is a beta until then, and off from 1.0.
- **StarVizion never goes back to an older version.** One that turns the switch off stays on its beta until production has caught up. A new version may convert the database, and an older one cannot open it then; going back means putting the copy made before it back by hand.

**How the packages are made** (*2026-12-31, Refactor slice 51, Krondor approving the sources and the five picks*)

- **Not `cargo-packager`,** the candidate in D6. Its last release was in November 2025, its AppImage step downloads tools without checking them, and its updater brings a second `reqwest`. StarVizion is one program, an icon and the licence notices, so `appimagetool` and Inno Setup are enough. `appimagetool` and the start of the AppImage (the "runtime") are pinned by checksum. Inno Setup is the one on GitHub's Windows runner.
- **No version in the file names:** `StarVizion-Setup.exe` and `StarVizion-x86_64.AppImage`. An AppImage that replaces itself keeps a name that is right, and a link can always lead to the latest one.
- **What is new is in `packaging/release-notes.md`,** in the repository. The release stops if its first line does not name the version. 52 can show the text from the release.
- **Signed with minisign.** The signed comment names the version and the file, so 52 can refuse an older file that is given out as a new one. The key has no password, as GitHub would have to hold that too. It is a secret of a GitHub environment that only `v-*` tags may use, and the job that signs builds nothing, so no dependency's code runs beside it. What was signed is checked with the public key in the repository before it is published.
- **All checks of CI run first,** and nothing is published if one fails. The release is a draft until all its files are there.
- **Windows:** the C runtime is built into the program, or it would need Microsoft's `VCRUNTIME140.dll`, which a new Windows does not have. The workflow checks that, and installs and uninstalls the setup, with a file in the user's data that has to stay.
- **Linux:** the AppImage has no libraries in it. ALSA's has to be the system's own, as it finds PipeWire or PulseAudio through the system's settings. It is built with libudev's headers, or SDL would find controllers in another way than in our own builds. It is about 16 MB, and needs glibc 2.35, which Ubuntu 22.04, Debian 12 and Fedora 36 have.
- **Licence notices:** `cargo-about` writes them from `Cargo.lock`, and a licence that is not on the list in `packaging/about.toml` stops the release. SDL, each of egui's fonts and the start of the AppImage are added by `packaging/notices.sh`, as it does not find those.
- **A controller StarVizion may not read on Linux** is a slice of its own, 53: see "How a controller that Linux does not show is named".

**How updates are built** (*2026-12-31, Refactor slice 52, Krondor approving the sources, the two crates and the eight picks*)

- **A crate of its own, `crates/updates`,** looks, downloads, checks and replaces. `minisign-verify` checks the signature, and `semver` says which version is newer.
- **The notice** is on the left of the top bar: "StarVizion 0.5.1 is here", **What is new**, and **Update and restart**, so that the button says what it does. What is new folds out under the top bar and moves the rest down, as it may not open over the window ([D80](#d80-rules-for-the-whole-interface)). It is the text of the release above "## Install it on Windows".
- **Update is grey while something is not saved,** with the reason on hover. If saving fails during the download, StarVizion waits with the restart until it works.
- **While it downloads** the notice shows how far it is. If anything fails, it says why and that nothing was changed, and offers **Try again** and the download page.
- **A failed look is silent,** but for a line in the Output Log. It looks again at the next start, and at once when a switch is changed.
- **Betas are only saved as on or off once the user clicks that switch.** All settings are saved together, so the "on" of 0.5 would otherwise still be there in 1.0.
- **Only an AppImage or an installed StarVizion looks.** One that was built and started by hand does not, and its Settings have no Updates. An AppImage made with `build-appimage.sh` does look. That it is StarVizion's own AppImage is checked by where the program runs from, as a program started from another AppImage, such as an editor, has that one's variables.
- **A signature counts only with its comment:** it has to name the version offered and the file, so an older file cannot be given out as a new one.
- **Linux:** the new file is downloaded beside the AppImage, under a hidden name, and takes its place by being renamed, with its name and permissions. StarVizion ends, lets go of its data folder and starts the new one. In a folder it may not write to it says so, with the download page in place of Update. The old AppImage stays open until the new one is closed, which holds about 16 MB of disk **(ours)**.
- **Windows:** the setup is downloaded into `updates` in the data folder and started with `/SILENT /WAITFOR=` and StarVizion's process number. It shows its progress, waits up to a minute for StarVizion to end, installs, and starts the new one. The next start removes it. If the setup itself fails, it says so, and StarVizion has to be opened by hand.
- **A data folder named at the start** is kept.
- **GitHub gets no more than any page does:** the address of the computer and the name "StarVizion", not even the version.

**How a controller that Linux does not show is named** (*2026-12-31, Refactor slice 53, Krondor approving the sources and the five picks*)

- **Access is only half of it.** SDL looks only at a device that udev marks with `ID_INPUT_JOYSTICK`, also if the user may read it. So the rule sets that mark and gives access, and one that only gave access would change nothing.
- **Which ones:** systemd leaves out a device with fewer than two of a joystick's axes and buttons, such as a handbrake, pedals with only X, Y and Z, and a box whose buttons are general ones. StarVizion names those, by what the kernel lists in `/sys/class/input`, without opening a device. Whether the mark is there is read in `/run/udev/data`, which is udev's own file and not a promised interface; the other way was a dependency on libudev.
- **When in doubt it says nothing.** Mice, keyboards, touchpads, tablets, and whatever is not on USB or Bluetooth, are never named. So a button box that poses as a keyboard is not named either.
- **One that has the mark and still may not be read is not named,** as the rule would not help: without systemd's login, or while another user is at the screen.
- **The command has nothing in it that the device says of itself but its vendor and product number,** as it runs as root. StarVizion never runs it. A keyboard or a mouse with the same numbers stays as it is.
- **One entry for each model,** under DEVICES in Input sources, with **Copy**. Once the command has run, the entry goes and the device is there, without a restart. It is an error with its fix, and so no explanatory note of [D80](#d80-rules-for-the-whole-interface).
- **Windows** has no such thing, and nothing is looked for there.

## D115. Small text is larger, and the whole application has a text size

*Krondor, 2026-12-31, who approved the sources and the five picks. Built in Refactor slice 54. It changes what Alan sees too.*

- **Small text is 11 points,** where egui has 9. Normal text stays 13. *Since 2027-01-01 they are 13 and 14 ([D122](#d122-text-on-the-nodes-is-larger-and-its-grays-are-lighter)).*
- **Everything starts at 120%.**
- **Seven buttons under Theme in Settings,** from 90 to 150% in steps of ten ([D80](#d80-rules-for-the-whole-interface)). The size is saved with the other settings.
- **Ctrl and + or − go one step, and Ctrl and 0 goes back to 120%,** also over the graph. The graph's own zoom stays on Ctrl and the wheel.
- **The smallest window stays 960 × 600.** That every button can be reached at 150% is checked in a window of 1400 × 860.

**How it is built**

- **It enlarges everything, not only the text** (egui's `zoom_factor`): rows, icons and nodes keep their proportions. Larger text alone would have moved every row that counts on its height.
- **The window does not follow it.** Its place and size are saved as they would be at 100%, so another text size neither moves nor resizes it, and it opens again where it was.
- **A Vizlet's window does not follow it,** nor the larger small text. What is in it is the user's own. egui's own Ctrl and + is off in every window: it would have enlarged a Vizlet that has the focus, and was forgotten at a restart.
- **What no longer fits scrolls:** the left pane, and the settings in the dialog, with **Close** always in view. In the Engram editor the settings also scroll sideways.
- **In the Engram and the Synapse editor each pane stops where the others would have too little left.** In a small window PREVIEW lay over TRY IT, and StarCalc had no room for its text.
- **Some nodes are a little wider** ([D82](#d82-every-node-on-the-graph-can-be-resized)), as their small text is larger: a Kinesis starts at 290 points, which is also its smallest, and a Glia's smallest is 272.

## D116. The Vizlet node has an On/Off button

*Alan, 2027-01-01.*

- **The first round button on the Vizlet node opens and closes the Vizlet's window.** *Since 2027-01-02 the second, after Follow HoloFrame, and grayed out while that is on ([D125](#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)).* On, the window is there, and OBS, SteamVR and Desktop+ can find it. Off, there is no window.
- **On and Off are not visible and invisible** ([D113](#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)). A Vizlet that is on and invisible still has its window, so the button says it is on.
- **It is the same on and off as in the Library** and in the window's own menu, not a setting of the Vizlet: Undo does not cover it, and "Open when StarVizion starts" is apart from it.
- **The tooltip says what a click will do:** "Turn on (opens the Vizlet's window)" or "Turn off (closes the Vizlet's window)".
- **The Vizlet node's smallest width is 182,** where it was 170, for six buttons to fit.

## D117. The HoloFrame Editor runs from left to right

*Alan, agreed with Krondor, 2027-01-01. It changes where the nodes are in [D113](#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them).*

- **The HoloFrame is on the right of its graph, and its Vizlets are on the left,** as in a Vizlet's graph, where everything flows from left to right. A line goes from the right side of each Vizlet to the left side of the HoloFrame.
- **Plugins stay on the left,** in one column with the Vizlets. What is put in without a place goes left of the HoloFrame, under the lowest one there.
- **The title bar of its node says what the HoloFrame is, in badges:** OFF, or ON, with "hidden" beside it while it is hidden. The buttons are on a line of their own below it, which leaves room for plugins to be attached to the node later. *Since 2027-01-01 that line is the second row of the title bar ([D123](#d123-the-title-bar-of-every-node-has-two-rows)). The room is under it.*
- **Nothing moves when it is turned on or off, hidden or shown,** neither on the node nor on the card in LIBRARY. There is always room for the longest label and for the wider of "Show" and "Hide", measured from the text.
- **HoloFrames there were before are turned round once,** by the script `0045__holoframe_on_the_right`, also those in files. The Vizlets stay where they are. The HoloFrame goes to the right of them, and its plugins go under the lowest. One that was right of its Vizlets is left as it is.

## D118. Every node that can be removed has a cross

*Alan, 2027-01-01.*

- **The × that a device's node had is on every node of a Vizlet's graph,** folded or open: Engram, Synapse, Kinesis, Glia, plugin and device, and the box of a closed Cortex. The Vizlets and plugins in a HoloFrame's graph have the same one.
- **The node a graph belongs to has none:** the Vizlet, the HoloFrame, and the Synapse in its own editor. Nor has an open Cortex, which is a frame and not a node.
- **It is the last on the title bar** after the name, the kind and a button. The piece stays at the bar's right end, with the × left of it. *Since 2027-01-01 it is a button that says Remove, on the second row, and the last item of the node's menu ([D123](#d123-the-title-bar-of-every-node-has-two-rows)).*
- **It does what Delete does,** to its own node only: the node goes with its wires, a Cortex with all its nodes, and nothing in the User Library changes. Like Delete, it does not ask ([D80](#d80-rules-for-the-whole-interface)).
- **A line above the graph says that Undo brings it back until StarVizion closes,** after the × and after Delete. A node that was not saved to the Library is nowhere else ([D77](#d77-everything-the-user-makes-is-in-one-database)). It is not said of a device, nor of a Vizlet taken out of a HoloFrame: neither loses settings.
- **A press on it that is dragged away does nothing.** It neither removes nor moves the node.

## D119. StarVizion counts its installations

*Krondor, 2027-01-01. The switch, the separate count and the picks under "How it is built" are ours, for him to change.*

- **Once a day StarVizion sends its version, and whether it runs on Windows or Linux.** Nothing else about the computer, the user or what they make. It shows how many use it, and which versions are still around.
- **It uses what Elite Intel has:** the same Firebase project, the same nightly job (`elite-intel-nightly`) and the same unlisted page, where StarVizion has a tab of its own.
- **The two are never added up.** Who has both would be counted twice.
- **It is on at first, and a switch in Settings turns it off:** "Count this installation". Elite Intel has no such switch. Settings already has one for looking for updates, which sends less.
- **The website says so,** in "What leaves your computer" and in the privacy policy, before the first version that counts is out. 0.5.0 does not count.

**How it is built**

- **A random id tells one installation from another.** It is an anonymous Firebase account, and the record is `starvizion-installs/{id}`, with `appVersion`, `os` and the server's time. The rules of the database let an account write only its own record, in that form, and read nothing. As with any request, Google sees the address of the computer.
- **The key in the program is no secret.** It names the project, and is in every copy of Elite Intel too.
- **The id is in `install-count.json`,** beside the settings and outside the database, so it is in no backup. One put back on another computer does not make one installation of two.
- **It is saved before it is used.** If it cannot be, StarVizion is not counted, or every start would be a new installation.
- **Counted are only an AppImage and an installed StarVizion,** as with updates ([D114](#d114-packages-releases-and-updates)), and none with a data folder named at the start: that is a second one beside the daily one, or the one the release workflow starts to try the setup.
- **A crate of its own, `crates/install-count`,** makes the requests, and a thread of its own calls it. Without internet only the Output Log says so, and it tries again in an hour.
- **Switching it off stops it, and removes nothing.** That installation counts as gone after 30 days.

## D120. A power button turns on and off, and play means start with StarVizion

*Alan, 2027-01-01.*

- **On and Off have one sign, the power button** of the Vizlet node ([D116](#d116-the-vizlet-node-has-an-onoff-button)): also on a HoloFrame's node, on its card, and on the Vizlets' cards in LIBRARY. Play and stop are gone. What a click does is as it was.
- **Play means "open when StarVizion starts".** A HoloFrame has that button too, beside the power button on its node and its card. While it is on, StarVizion turns the whole HoloFrame on at every start, as a click on its power button does, and shown unless its show/hide trigger says to hide. A click opens or closes nothing now.
- **It is a setting of the HoloFrame,** off at first, and for those there were before (script `0046__holoframe_start`). Undo covers it. A copy out of the Library or a file has it off, and one put back from a backup keeps it.
- **A Vizlet's own setting is never changed.** It opens if its own or its HoloFrame's is on, once. If its own is on, it stays on when the HoloFrame is turned off. *Decided by Alan, 2027-01-01:* a Vizlet turned off by hand while its HoloFrame is set to start with StarVizion comes back on with the rest of the HoloFrame at the next start. *Replaced 2027-01-02 by [D125](#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons):* a Vizlet that follows its HoloFrame is always as the HoloFrame is, and the HoloFrame leaves any other alone.
- **What was on when StarVizion closed still comes back on,** whatever this setting is.
- **Green is on and white is off,** with a dark sign, for these buttons and all the round ones on the Vizlet node. The green is that of the label ON, the same in every theme. The round buttons on other nodes stay as they were.

## D121. The title bar of an Engram is laid out as a Synapse's

*Alan, 2027-01-01.*

- **Edit and the piece are on the Engram's title bar:** its name, ENGRAM, Edit, the × and the piece at the right end. The piece stays there when the node is folded or opened. *Since 2027-01-01 in two rows, and a Synapse too keeps Edit however narrow it is ([D123](#d123-the-title-bar-of-every-node-has-two-rows)).*
- **Visible is the first row of WHAT IT DRAWS,** with its In Synapse switch in the column of the others. So it is on the node, in Selected Node and in the Engram's editor.
- **"Synapse properties" is as far under the title bar** as the first line of an Engram.

**Chosen while building:** an Engram too narrow for Edit does not leave it out, as a Synapse does, because nothing else on the graph opens its editor. Its node starts at 330 points, as a Synapse's, where it was 288 ([D82](#d82-every-node-on-the-graph-can-be-resized)). A width with a part of a point is drawn as the next whole one, or egui warns "Unaligned" in a debug build; what is saved stays.

## D122. Text on the nodes is larger, and its grays are lighter

*Alan, 2027-01-01.*

- **Small text is 13 points and all other text 14,** where they were 11 and 13 ([D115](#d115-small-text-is-larger-and-the-whole-application-has-a-text-size)). The text size in Settings enlarges that as before.
- **Words read clearly in every theme:** at least 4.5 to 1 against what is behind them, also weak ones and the faded ones that follow another value. Dark and Colour-blind friendly have lighter grays for it; Light and High contrast had that already.
- **What cannot be used stays at half strength,** so it still looks different.
- **Rows have a little more space** on every node. A box in a row is 20 points high instead of 18, with 4 between rows instead of 3. A Synapse's rows are 36 high, the line of a further Signal 30, and that of Released and Pressed 28.
- **No node of a saved graph is moved.** Each keeps its top left corner and grows to the right and down, so nodes that were close together can overlap. Moving them would change a layout the user made.

**How it is built:** in the text styles and colours of the main window (`theme.rs`), not on each label, so LIBRARY, Settings and the panels have them too. A Vizlet's window has neither. Nodes start a little wider and stop a little wider: a Synapse and an Engram start at 350 points, a Kinesis at 318. `graph_editor/readable.rs` checks the words as they are drawn. Some nodes of four templates stand lower, so the template set is number 14.

**Left as it is:** egui's red for errors in Dark, which has 4.3 to 1.

## D123. The title bar of every node has two rows

*Alan, 2027-01-01.*

- **The first row has the collapse arrow, the name and the kind.** The name gets all the room that is left. On one row, a name such as "Left Stick Buttons" pushed Edit off the node.
- **The second has the buttons, and the piece at its right end:** Edit, for an Engram and a Synapse, then Remove, which is the × of [D118](#d118-every-node-that-can-be-removed-has-a-cross) as a word. Both are always there in full.
- **It is the same for every node,** on a Vizlet's graph and on a HoloFrame's, folded or open. A closed Cortex has Expand there, an open one Collapse and Ungroup, the Vizlet its six round buttons, (*seven since 2027-01-02, [D125](#d125-a-vizlet-follows-its-holoframes-or-its-own-buttons)*) and the HoloFrame power, play, and Hide or Show. The piece of a Kinesis, a Glia and a plugin is there too, where an open one had it on a line of its own. Unplugged, missing and to match are said after Remove.
- **The HoloFrame's ON and OFF stay on the first row,** after the name, where other nodes have their kind.
- **A node is as wide as its name needs until the user resizes it,** as before. Made narrower, a name ends in "…", on the bar and on the piece, and the pointer on it shows it whole. A device's name is always cut to its node.
- **Both rows drag the node,** but not from a button, the arrow or the piece: a press on a button that is dragged away does nothing.
- **The menu of a right-click has Edit first,** for an Engram and a Synapse, and Remove last.
- **No node of a saved graph is moved.** Most are one row taller, about 28 points, so nodes that were close together can overlap. An open Cortex's bar grows upwards.

**Chosen while building:** a width the user set is kept also where a long name made the node wider before. A Synapse stops at 200 points, where its rows still fit; its title held it wider. Vizlets put in a HoloFrame without a place are 230 points apart, where they were 200. Some nodes of one template stand lower, so the template set is number 15.

**How it is built:** `graph_editor/title_bar.rs` draws both rows of every node of a Vizlet's graph, and gives `holoframe_editor.rs` the heights and Remove.

## D124. The Signals of a device go with its node

*Alan, 2027-01-01.*

- **Removing a device's node takes its Signals off every Synapse they are on,** as × on each would. They used to stay on the rows, without a wire.
- **It is the same for every way of removing it:** Remove, the menu, Delete and Backspace, several nodes at once, and a closed Cortex with the device in it.
- **A plugin's triggers go in the same way.**
- **Signals of other devices stay,** and so do the row and its settings. The formula StarVizion wrote goes with the Signal, or is made again for the next one on the row. WHEN PRESSED loses its effects with its last button, as it does with ×.
- **A formula the user wrote is never deleted.** One that still reads the Signal turns its ƒ red and is in Problems while the Vizlet is on. Before, it counted the Signal as 0 and nothing said so.
- **A device that is unplugged, switched off or missing keeps its node, its Signals and its wires** ([D65](#d65-another-device-a-missing-device-an-unplugged-device)).
- **What an earlier removal left on a graph stays.** It looks the same as the empty places a copied Cortex has on purpose ([D75](#d75-cortexes-folding-part-of-a-graph-away)). × takes it off, and a Signal dropped on its name takes its place.

**Chosen while building:** × on one Signal moves it to another row whose formula reads it. Here it goes from that row too, as its device is gone. A Synapse removed together with the device keeps its rows as they are.

## D125. A Vizlet follows its HoloFrames, or its own buttons

*Alan, 2027-01-02.* A HoloFrame turned off left some of its Vizlets on: those with "Open when StarVizion starts" of their own counted as turned on by the user at every start. So a Vizlet now has one switch that says who turns it on and off.

- **Follow HoloFrame is a round button before power and play,** on the Vizlet node. A thin gray line is between these three and the other round buttons. It is also on the Vizlet's card in LIBRARY, beside power, and a tick box in the Vizlet Window tab, above "Open when StarVizion starts".
- **While it is on, the Vizlet is on exactly when one of its HoloFrames is,** whoever or whatever turned it on before, also after a restart and after a backup is put back. Its own power and play are grayed out, and so is Close in its window's menu. Alt+F4 does nothing. They show what is true, and the tooltip names the HoloFrames that control it. At start only the HoloFrames count. The Vizlet's own start setting is kept, and ignored.
- **While it is off, a HoloFrame leaves the Vizlet alone:** it neither turns it on or off nor hides it, by its button or by its trigger. The Vizlet stays in the HoloFrame, and its own "When to show" works.
- **Putting a Vizlet into a HoloFrame turns it on.** So a Vizlet that is on goes off in a HoloFrame that is off, unless another that is on has it. Turning it on makes the Vizlet as its HoloFrames are at once. Turning it off closes and opens nothing, but shows a Vizlet that only a HoloFrame hid.
- **In several HoloFrames it follows all of them, or none.** It is on while one of them is, and opens at start if one of them does.
- **In none, the button is grayed out.** Taken out of its last HoloFrame, a Vizlet stays as it is, and its own buttons work again.
- **Deleting a HoloFrame that is on, or undoing that it was made, closes the Vizlets that follow it,** unless another keeps them on. The question before deleting says so.
- **Undo covers the switch.** A deleted HoloFrame comes back off, with what each Vizlet had. A deleted Vizlet comes back with it too, and without Follow HoloFrame on or off as it was. After an Undo or Redo, each Vizlet that follows is as its HoloFrames are, which can open or close its window, and the others stay as they are.
- **One HoloFrame out of a backup** comes back off. The Vizlets the user still has go into it as if put in by hand. If that closes windows, StarVizion names them and asks first.
- **A HoloFrame that was on when StarVizion closed is on at the next start,** as before.
- **Grayed out, on and off differ in shape:** a flat, dimmed green disc with a dark sign, or an empty ring with a light sign. Pale green and pale white alone were too close, most of all for the color-blind (1.4 to 1).

**For what there was before:** every Vizlet in a HoloFrame follows it (script `0047__follow_holoframe`), and the start settings stay. Who turned a Vizlet on is no longer kept.

**How it is built:** the switch is saved with the HoloFrame, for each Vizlet in it, and is the same in all HoloFrames a Vizlet is in. `SwitchedOn::follow` makes the Vizlets as their HoloFrames are, after every change and at start. The templates have it too, so their set is number 16.
