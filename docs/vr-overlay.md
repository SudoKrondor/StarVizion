# StarVizion — Vizlet Windows, VR and Streaming

Every Vizlet is drawn into ordinary windows on the desktop. StarVizion has no VR code of its own: VR players use
Desktop+ to bring Vizlet windows into the headset, and streamers capture them in OBS
([Decisions — D18](DECISIONS.md#d18-vizlets-are-windows-an-overlay-for-the-desktop-a-capture-window-for-vr-and-obs)).
A plan to render through Elite Intel's native overlay or Swing windows, from when StarVizion was to be an Elite
Intel feature, is superseded by [Decisions — D1 and D2](DECISIONS.md).

(This file keeps its old name, `vr-overlay.md`, so links to it still work.)

## Windows and Linux: Who Decides

*Alan, 2026-12-24 ([D79](DECISIONS.md#d79-krondor-decides-the-linux-side)).* What Alan has said about how Vizlet windows behave is about **Windows**. **Krondor decides
the Linux side** and does not have to ask Alan, as long as nothing on Windows breaks. When the two cannot both be right,
Krondor and Alan work it out together. A change made for one in code the other uses too is checked on both before it
counts as done. Where Linux differs, Krondor records it in [DECISIONS.md](DECISIONS.md).

## The Ways to Play (0.5)

*Alan, 2026-12-24 ([D58](DECISIONS.md#d58-version-05-what-it-is-for-and-the-ways-to-play)). On Windows; on Linux Krondor decides what each needs.* One Vizlet window serves all of these
(D32), and making one work never breaks another:

| Way to play | What 0.5 promises |
|---|---|
| **VR** | Desktop+ captures each Vizlet's window. It is see-through and keeps moving while the game has focus or another window covers it |
| **Borderless** | The Vizlet lies over the game, see-through and on top. With click-through on, the mouse goes to the game |
| **Windowed** | The same as borderless. A Vizlet can also stand beside the game's window |
| **Exclusive fullscreen** | The Vizlets are on another monitor and move there while the game has focus. 0.5 does not draw over the game |
| **OBS** | Each Vizlet is a source of its own, see-through, and keeps moving while covered |

Alan tested VR, borderless and OBS on 2026-12-14 and 2026-12-15. On 2026-12-24 Alan
reported that Vizlets stay visible over the game in a window, and that exclusive fullscreen covers them, so it needs a
second monitor, where they keep moving.

## Two Kinds of Vizlet Window

| Kind | For | What it is |
|---|---|---|
| **Overlay** | Pilots playing on a monitor | Transparent, frameless, click-through, always on top. Placed anywhere on the desktop. |
| **Capture window** | VR through Desktop+, and OBS | Frameless. Transparent background, or a solid colour for keying. Captured by other software as a window of its own. |

A Vizlet can show as an overlay, as a capture window, or as both at once. Each is a per-Vizlet switch on the
[Vizlet Window panel](ui-layout.md#vizlet-window-panel). A HoloFrame does not
set them for its members (Krondor and Alan, 2026-12-31, [D113](DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)).

*One window per Vizlet, 2026-12-05 ([D32](DECISIONS.md#d32-opengl-on-windows-one-window-per-vizlet)):* the same
transparent window is captured by Desktop+, SteamVR and OBS with its transparency, so a Vizlet has one window, and
its settings (always on top, click-through, background) decide how it behaves. Only Capture
window has a switch; there is none for Overlay (Alan, 2026-12-24, [D81](DECISIONS.md#d81-alans-answers-on-the-05-plan)). On Windows, OBS and
Desktop+ capture a **click-through** window too (Alan's tests, 2026-12-15, [D47](DECISIONS.md#d47-vizlet-windows-are-drawn-outside-eframe-on-starvizions-own-event-loop)).

*Hiding a Vizlet by a state (Krondor and Alan, 2026-12-31, D113):* its window stays open with the same size and place, and becomes completely
transparent and click-through, so OBS and Desktop+ keep it ([UI Layout](ui-layout.md#showing-and-hiding-never-closes-a-window)).

Overlays draw over a game in borderless windowed mode, not exclusive fullscreen, on every OS. Pilots already expect
that.

### Overlay

- **Transparent and click-through.** Clicks pass through to the game, so the overlay never takes the mouse away
  from it.
- **Always on top**, over the game.
- **Placed by the pilot** anywhere on the desktop. The position is saved with the Vizlet.
- **Linux:** an XWayland override-redirect window that no window manager handles, the same on KDE Plasma and GNOME
  ([D52](DECISIONS.md#d52-on-linux-windows-open-through-xwayland-an-always-on-top-overlay-has-no-window-manager);
  replaces D16's layer-shell surface). Without XWayland it cannot stay on top or be moved.
- **Cannot be captured** by OBS or Desktop+ as a window. Capturing the whole desktop does show it.

### Capture Window

- **A normal window without decorations.** Not click-through, not always on top. It stays open, usually behind the
  game, while Desktop+ or OBS captures it.
- **Background:** transparent, or a solid colour chosen by the pilot, black by default. Desktop+ keeps a
  transparent background (shown by Alan's prototype). For OBS, streamers usually key out black: green leaves a fringe
  around text. Dark theme colours close to the key colour can be keyed out too; the pilot tunes the background and
  the key until it looks right, and StarVizion does not warn about it.
- **Its size is the Vizlet's own size.** Where it sits on the desktop does not matter: Desktop+ places it in VR, and
  OBS places it in the scene.

## VR

**Windows:** the pilot runs [Desktop+](https://github.com/elvissteinjr/DesktopPlus), captures a Vizlet's capture
window and positions it in the headset with Desktop+'s own tools. Desktop+ keeps the position between sessions.
StarVizion does not talk to the VR runtime.

**Linux:** not in the first release. It waits until Krondor has a headset to try what works: StarVizion's own
solution, or a third-party tool StarVizion points pilots to (D18).

## Streaming

OBS captures each capture window as a source of its own, and the streamer arranges them in their scene and keys out
the background. Streaming 180° or 360° VR video is not supported: few viewers can watch it.

## Rendering Pipeline

Built on egui ([D21](DECISIONS.md#d21-ui-and-rendering-egui-on-wgpu-egui-snarl-for-the-graph-redraw-only-on-change)). Each Vizlet window is StarVizion's own window, drawn with OpenGL on Windows and Linux ([D47](DECISIONS.md#d47-vizlet-windows-are-drawn-outside-eframe-on-starvizions-own-event-loop)); on Linux only the main window uses wgpu. Nothing is drawn while nothing changes:

1. A Signal changes, or something that reads time ticks. StarCalc re-evaluates only the Synapses that change reaches, once ([When things run](signals-and-synapses.md#when-things-run-change-driven-evaluation)).
2. Each affected Vizlet is drawn, whole, into each of its open windows: the overlay, the capture window, or both. Caching Static layers as textures comes later.
3. Each window presents its frame.

A Vizlet that works as an overlay works the same as a capture window, with no extra authoring. Showing both costs a
second draw, not a second evaluation.

## Open

- **egui viewports as Vizlet windows.** Transparent, frameless, always-on-top and click-through windows through eframe/winit on Windows, captured by Desktop+ and OBS, are to be proved in the first window slice (D21).
  *Partly proved 2026-12-04 by the proof-of-concept Vizlet (Render and editor slice 9):* an egui deferred viewport
  works as a frameless, transparent, always-on-top window that is dragged with the left button and follows a stick
  while another app has focus, checked by Krondor on Linux and by Alan on Windows. eframe gives a viewport a
  transparent surface only when the **main window** is created transparent, so the main window is transparent too,
  with a fully transparent clear colour, and its panels paint it opaque. Still to prove: click-through, Desktop+ and
  OBS capture, and covered windows (below).
  *Windows transparency, 2026-12-05 (Alan's tests, [D32](DECISIONS.md#d32-opengl-on-windows-one-window-per-vizlet)):*
  with wgpu the window was white on the Windows desktop, though Desktop+ and SteamVR captured it transparent (wgpu's
  default DX12 swapchain is opaque on the desktop). wgpu's DirectComposition mode (`WGPU_DX12_PRESENTATION_SYSTEM=Visual`)
  made it opaque in capture too and left a stale frame, because eframe does not create the window without its
  redirection bitmap. With eframe's OpenGL renderer (glow) it is transparent on the desktop, in OBS and in VR through
  Desktop+ and SteamVR, so Windows uses glow. On KDE Plasma (wgpu) the same kind of window is transparent on the
  desktop and in OBS (Krondor's YouTubeVocalizer chat window). Still to prove: click-through, and covered windows;
  since Render and editor slice 5a (2026-12-12) the Click-through switch and a moving dot are there to check both with.
  *Alan's tests, Windows, 2026-12-14:* a covered window keeps moving in OBS and in Desktop+ in SteamVR. **Click-through
  freezes the window** (the game borderless): the window stops updating once Click-through is ticked. Cause, from
  winit 0.30.13's source: `set_cursor_hittest(false)` gives the window `WS_EX_TRANSPARENT | WS_EX_LAYERED`, and
  Windows does not show new OpenGL frames in a layered window drawn this way, so StarVizion keeps drawing and the
  screen keeps the last picture. *Solved 2026-12-15
  ([D47](DECISIONS.md#d47-vizlet-windows-are-drawn-outside-eframe-on-starvizions-own-event-loop),
  [click-through-problem.md](click-through-problem.md)):* the real cause was that Windows holds back `WM_PAINT` from a
  click-through window and eframe skips painting a window whose redraw does not come. Vizlet windows are now drawn
  outside eframe, on StarVizion's own event loop and timer. Alan's tests, Windows: click-through works with one or
  several Vizlets, and OBS and Desktop+ in SteamVR capture them. Linux not tested yet; winit's click-through is
  reported not to work on X11 (winit issue 3509).
- **Covered windows.** A capture window sits behind the game. Some compositors stop redrawing a window that is fully
  covered, which would freeze it in Desktop+ and OBS. Windows usually keeps drawing; KDE on Wayland may not.
  *Windows: settled, 2026-12-14 (Alan):* a fully covered window keeps moving in OBS and in Desktop+ in SteamVR. KDE on
  Wayland is still to test.
- **Arranging click-through overlays.** A click-through overlay cannot be dragged or right-clicked, so the
  [live Vizlet context menu](ui-layout.md#live-vizlet-context-menu) and left-click drag need another way in.
  *Settled (Alan, 2026-12-04):* **Locked** and **Click-through** stay two separate switches. Locked is about position
  (the window cannot be moved); click-through is a state (the mouse passes through to the game). Turning
  click-through off, to drag or right-click a window, is done from StarVizion's main window (the Vizlet Window
  panel). The earlier proposal to make Lock/Unlock the click-through switch is dropped.
- **Both backgrounds at once.** A pilot who wants the same Vizlet transparent in Desktop+ and on black in OBS would
  need two capture windows. Not in the first release unless it proves cheap.
- **Whether OBS keeps transparency** when capturing a window. *Yes, 2026-12-05:* on KDE Plasma with wgpu, and on
  Windows with OpenGL (D32). Streamers may not need a key colour; the solid capture background stays for those who
  want one.
- **Linux VR**, as above.
